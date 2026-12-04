// SPDX-License-Identifier: MIT
use alloc::vec::Vec;
use core::{ops::Range, str};
use resolute_nostd_core::{input::Input, read_path_all, regex::Regex};
use resolute_os_rt::{
    O_CREAT, O_EXCL, O_WRONLY, S_IFMT, S_IFREG, Stat, sys_close, sys_fsync, sys_open,
    sys_rename, sys_stat, sys_unlink, write_all, write_str, write_u64,
};

use crate::records;

const FILE_LIMIT: usize = 256 * 1024;
const LINE_LIMIT: usize = 8192;

struct Editor<'a> {
    document: Vec<u8>,
    filename: &'a [u8],
    current: usize,
    dirty: bool,
    silent: bool,
}

impl<'a> Editor<'a> {
    fn open(filename: &'a [u8], silent: bool) -> Option<Self> {
        let mut document = Vec::new();
        if !filename.is_empty() {
            let mut stat = Stat::default();
            match sys_stat(filename, &mut stat, true) {
                -2 => {}
                0 if stat.st_mode & S_IFMT == S_IFREG => {
                    let data = read_path_all(filename, FILE_LIMIT - 1)?;
                    document.extend_from_slice(data.as_slice());
                }
                _ => return None,
            }
        }
        if !document.is_empty() && !document.ends_with(b"\n") {
            document.push(b'\n');
        }
        let current = document.iter().filter(|&&byte| byte == b'\n').count();
        if !silent && !filename.is_empty() {
            write_u64(1, document.len() as u64);
            write_str(1, b"\n");
        }
        Some(Self { document, filename, current, dirty: false, silent })
    }

    fn lines(&self) -> usize {
        self.document.iter().filter(|&&byte| byte == b'\n').count()
    }

    fn boundary(&self, line: usize) -> Option<usize> {
        if line == 0 { return Some(0); }
        self.document.iter().enumerate().filter(|&(_, &byte)| byte == b'\n')
            .nth(line - 1).map(|(index, _)| index + 1)
    }

    fn range(&self, first: usize, last: usize) -> Option<Range<usize>> {
        if first == 0 || first > last { return None; }
        Some(self.boundary(first - 1)?..self.boundary(last)?)
    }

    fn replace(&mut self, range: Range<usize>, bytes: &[u8]) -> Option<()> {
        if self.document.len() - range.len() + bytes.len() > FILE_LIMIT { return None; }
        self.document.splice(range, bytes.iter().copied());
        self.dirty = true;
        Some(())
    }

    fn print(&mut self, first: usize, last: usize, numbered: bool) -> Option<()> {
        let part = &self.document[self.range(first, last)?];
        for (offset, line) in part.split_inclusive(|&byte| byte == b'\n').enumerate() {
            if numbered {
                write_u64(1, (first + offset) as u64);
                if write_all(1, b"\t") < 0 { return None; }
            }
            if write_all(1, line) < 0 { return None; }
        }
        self.current = last;
        Some(())
    }
}

fn address(command: &[u8], current: usize, last: usize) -> Option<(Option<usize>, &[u8])> {
    let command = command.trim_ascii_start();
    if let Some(command) = command.strip_prefix(b".") { return Some((Some(current), command)); }
    if let Some(command) = command.strip_prefix(b"$") { return Some((Some(last), command)); }
    let digits = command.iter().take_while(|byte| byte.is_ascii_digit()).count();
    if digits == 0 { return Some((None, command)); }
    let number = str::from_utf8(&command[..digits]).ok()?.parse().ok()?;
    Some((Some(number), &command[digits..]))
}

fn input_text<F: FnMut(&mut [u8]) -> Option<usize>>(input: &mut Input<F>) -> Option<(Vec<u8>, usize)> {
    let mut data = Vec::new();
    let mut line = Vec::new();
    let mut count = 0;
    while records::read_line(input, &mut line, LINE_LIMIT)? {
        if line == b"." { return Some((data, count)); }
        if data.len() + line.len() + 1 > FILE_LIMIT { return None; }
        data.extend_from_slice(&line);
        data.push(b'\n');
        count += 1;
    }
    None
}

fn replace_matches(part: &[u8], command: &[u8]) -> Option<Vec<u8>> {
    let (&delimiter, pattern) = command.split_first()?;
    if delimiter.is_ascii_whitespace() || delimiter == b'\\' { return None; }
    let mut words = pattern.splitn(3, |&byte| byte == delimiter);
    let pattern = Regex::compile(words.next()?, false, false, false, false)?;
    let replacement = words.next()?;
    let global = match words.next()? {
        b"" => false,
        b"g" => true,
        _ => return None,
    };
    let mut output = Vec::new();
    let mut changed = false;
    for record in part.split_inclusive(|&byte| byte == b'\n') {
        let line = record.strip_suffix(b"\n")?;
        let mut offset = 0;
        let mut search = 0;
        while let Some(found) = pattern.find(line, search) {
            changed = true;
            output.extend_from_slice(&line[offset..found.start]);
            for &byte in replacement {
                if byte == b'&' {
                    output.extend_from_slice(&line[found.start..found.end]);
                } else {
                    output.push(byte);
                }
                if output.len() > FILE_LIMIT { return None; }
            }
            offset = found.end;
            if !global || (found.start == found.end && found.end == line.len()) { break; }
            search = found.end + usize::from(found.start == found.end);
        }
        if output.len() + line.len() - offset + 1 > FILE_LIMIT { return None; }
        output.extend_from_slice(&line[offset..]);
        output.push(b'\n');
    }
    changed.then_some(output)
}

fn write_document(path: &[u8], contents: &[u8]) -> Option<()> {
    let mut stat = Stat::default();
    let mode = match sys_stat(path, &mut stat, true) {
        -2 => 0o644,
        0 if stat.st_mode & S_IFMT == S_IFREG => (stat.st_mode & 0o777) as usize,
        _ => return None,
    };
    let mut storage = [0; 256];
    storage.get_mut(..path.len())?.copy_from_slice(path);
    storage.get_mut(path.len()..path.len() + 7)?.copy_from_slice(b".ed-new");
    let temp = &storage[..path.len() + 7];
    let fd = usize::try_from(sys_open(temp, O_WRONLY | O_CREAT | O_EXCL, mode)).ok()?;
    let saved = write_all(fd, contents) >= 0 && sys_fsync(fd) == 0;
    let _ = sys_close(fd);
    if saved && sys_rename(temp, path) == 0 {
        return Some(());
    }
    let _ = sys_unlink(temp, false);
    None
}

fn edit<F: FnMut(&mut [u8]) -> Option<usize>>(
    editor: &mut Editor<'_>, command: &[u8], input: &mut Input<F>,
) -> Option<bool> {
    let lines = editor.lines();
    let (first, rest) = address(command, editor.current, lines)?;
    let (first, last, rest) = if let Some(rest) = rest.trim_ascii_start().strip_prefix(b",") {
        let (last, rest) = address(rest, editor.current, lines)?;
        (Some(first.unwrap_or(1)), Some(last.unwrap_or(lines)), rest)
    } else {
        (first, first, rest)
    };
    let command = rest.trim_ascii_start();
    if command.is_empty() {
        let next = first.unwrap_or(editor.current + 1);
        editor.print(next, last.unwrap_or(next), false)?;
        return Some(false);
    }
    let (&opcode, operands) = command.split_first()?;
    let start = first.unwrap_or(editor.current);
    let end = last.unwrap_or(editor.current);
    match opcode {
        b'a' | b'i' | b'c' if operands.is_empty() => {
            let range = if opcode == b'c' {
                editor.range(start, end)?
            } else {
                let line = if opcode == b'a' { end } else { start.saturating_sub(1) };
                let boundary = editor.boundary(line)?;
                boundary..boundary
            };
            let starting_line = if opcode == b'a' { end } else { start.saturating_sub(1) };
            let (text, count) = input_text(input)?;
            editor.replace(range, &text)?;
            editor.current = (starting_line + count).min(editor.lines());
        }
        b'p' | b'n' if operands.is_empty() => editor.print(start, end, opcode == b'n')?,
        b'd' if operands.is_empty() => {
            editor.replace(editor.range(start, end)?, b"")?;
            editor.current = start.min(editor.lines());
        }
        b's' => {
            let range = editor.range(start, end)?;
            let replaced = replace_matches(&editor.document[range.clone()], operands)?;
            editor.replace(range, &replaced)?;
            editor.current = end;
        }
        b'w' => {
            let (quit, filename) = if let Some(path) = operands.strip_prefix(b"q") {
                (true, path.trim_ascii())
            } else {
                (false, operands.trim_ascii())
            };
            let path = if filename.is_empty() { editor.filename } else { filename };
            if path.is_empty() || (quit && first.is_some()) { return None; }
            let contents = if first.is_some() {
                &editor.document[editor.range(start, end)?]
            } else {
                &editor.document
            };
            write_document(path, contents)?;
            if !editor.silent {
                write_u64(1, contents.len() as u64);
                write_str(1, b"\n");
            }
            if first.is_none() { editor.dirty = false; }
            return Some(quit);
        }
        b'=' if operands.is_empty() => {
            write_u64(1, last.unwrap_or(lines) as u64);
            write_str(1, b"\n");
        }
        b'q' if operands.is_empty() && !editor.dirty => return Some(true),
        b'Q' if operands.is_empty() => return Some(true),
        _ => return None,
    }
    Some(false)
}

pub fn run(args: &[&[u8]]) -> usize {
    let (silent, args) = if args.first() == Some(&b"-s".as_slice()) {
        (true, &args[1..])
    } else {
        (false, args)
    };
    let filename = match args {
        [] => b"".as_slice(),
        [file] if !file.starts_with(b"-") => file,
        _ => return 2,
    };
    let Some(mut editor) = Editor::open(filename, silent) else {
        write_str(2, b"?\n");
        return 2;
    };
    let mut input = records::input(0);
    let mut command = Vec::new();
    let mut error = false;
    while records::read_line(&mut input, &mut command, LINE_LIMIT).unwrap_or(false) {
        match edit(&mut editor, &command, &mut input) {
            Some(true) => return usize::from(error),
            Some(false) => {}
            None => {
                write_str(2, b"?\n");
                error = true;
            }
        }
    }
    usize::from(error || editor.dirty)
}
