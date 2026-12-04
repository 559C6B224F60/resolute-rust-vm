// SPDX-License-Identifier: MIT
use crate::{
    guest::{Fd, O_NOFOLLOW, Result, TempFile},
    terminal::{self, Key, Raw},
};
use alloc::{format, vec::Vec};
use resolute_nostd_core::read_fd_all;
use resolute_os_rt::{O_RDONLY, write_str};

const MAX_DOCUMENT: usize = 512 * 1024;

struct Editor<'a> {
    path: &'a [u8],
    data: Vec<u8>,
    cursor: usize,
    dirty: bool,
    insert: bool,
    top: usize,
}

impl Editor<'_> {
    fn start_of_line(&self) -> usize {
        self.data[..self.cursor]
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |p| p + 1)
    }

    fn end_of_line(&self) -> usize {
        self.data[self.cursor..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(self.data.len(), |p| self.cursor + p)
    }

    fn vertical(&mut self, down: bool) {
        let start = self.start_of_line();
        let column = self.cursor - start;
        let next = if down {
            let end = self.end_of_line();
            if end == self.data.len() {
                return;
            }
            end + 1
        } else {
            if start == 0 {
                return;
            }
            self.data[..start - 1]
                .iter()
                .rposition(|&b| b == b'\n')
                .map_or(0, |p| p + 1)
        };
        self.cursor = next;
        self.cursor += column.min(self.end_of_line() - next);
    }

    fn insert_byte(&mut self, byte: u8) {
        if self.data.len() < MAX_DOCUMENT {
            self.data.insert(self.cursor, byte);
            self.cursor += 1;
            self.dirty = true;
        }
    }

    fn delete(&mut self) {
        if self.cursor < self.data.len() {
            self.data.remove(self.cursor);
            self.dirty = true;
        }
    }

    fn render(&mut self, status: &[u8]) {
        let (rows, columns) = terminal::size();
        let rows = rows.saturating_sub(1).clamp(1, 199);
        let columns = columns.clamp(1, 300);
        let row = self.data[..self.cursor]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
        let col = self.cursor - self.start_of_line();
        if row < self.top {
            self.top = row;
        }
        if row >= self.top + rows {
            self.top = row + 1 - rows;
        }
        let left = (col / columns) * columns;
        write_str(1, b"\x1b[H\x1b[2J");
        let mut lines = self.data.split(|&b| b == b'\n').skip(self.top);
        for line in 0..rows {
            if let Some(text) = lines.next() {
                let skip = if self.top + line == row { left } else { 0 };
                let buf: Vec<_> = text
                    .iter()
                    .skip(skip)
                    .take(columns)
                    .map(|&b| if b.is_ascii_control() { b' ' } else { b })
                    .collect();
                write_str(1, &buf);
            } else {
                write_str(1, b"~");
            }
            write_str(1, b"\r\n");
        }
        if status.is_empty() {
            write_str(
                1,
                if self.insert {
                    b"-- INSERT --"
                } else {
                    b":w to save   :q to quit"
                },
            );
        } else {
            write_str(1, status);
        }
        write_str(
            1,
            format!("\x1b[{};{}H", row - self.top + 1, col - left + 1).as_bytes(),
        );
    }

    fn save(&mut self) -> Result<()> {
        let mode = Fd::open(self.path, O_RDONLY | O_NOFOLLOW, 0)
            .and_then(|fd| fd.stat())
            .map_or(0o644, |info| info.st_mode as usize & 0o777);
        let file = TempFile::adjacent(self.path)?;
        file.fd.write(&self.data)?;
        file.commit(self.path, mode)?;
        self.dirty = false;
        Ok(())
    }

    fn search(&mut self, pattern: &[u8]) -> bool {
        if pattern.is_empty() {
            return false;
        }
        let start = (self.cursor + 1).min(self.data.len());
        let result = (start..self.data.len())
            .chain(0..start)
            .find(|&pos| self.data[pos..].starts_with(pattern));
        if let Some(index) = result {
            self.cursor = index;
            return true;
        }
        false
    }
}

fn command(prefix: u8) -> Vec<u8> {
    write_str(1, b"\x1b[999;1H\x1b[2K");
    write_str(1, &[prefix]);
    let mut line = Vec::new();
    loop {
        match terminal::key() {
            Key::Eof | Key::Escape | Key::Byte(3) => return Vec::new(),
            Key::Byte(b'\r' | b'\n') => return line,
            Key::Byte(8 | 127) => {
                if line.pop().is_some() {
                    write_str(1, b"\x08 \x08");
                }
            }
            Key::Byte(byte) if byte >= 32 && line.len() < 1024 => {
                line.push(byte);
                write_str(1, &[byte]);
            }
            _ => {}
        }
    }
}

pub fn run(args: &[&[u8]]) -> Result<usize> {
    let [path] = args else {
        return Err("usage: vi FILE");
    };
    let raw = Raw::acquire().ok_or("vi requires a terminal")?;
    let data = match resolute_os_rt::sys_open(path, O_RDONLY | O_NOFOLLOW, 0) {
        -2 => Vec::new(),
        fd => {
            let file = Fd::new(fd)?;
            read_fd_all(file.0, MAX_DOCUMENT + 1)
                .ok_or("cannot read file or exceeds 512 KiB")?
                .as_slice()
                .to_vec()
        }
    };
    let mut editor = Editor {
        path,
        data,
        cursor: 0,
        dirty: false,
        insert: false,
        top: 0,
    };
    let mut status = b"".as_slice();
    let mut pending_delete = false;
    write_str(1, b"\x1b[?1049h");
    let result = loop {
        editor.render(status);
        status = b"";
        let key = terminal::key();
        if key == Key::Eof {
            break usize::from(editor.dirty);
        }
        if editor.insert {
            match key {
                Key::Escape | Key::Byte(3) => editor.insert = false,
                Key::Byte(8 | 127) if editor.cursor > 0 => {
                    editor.cursor -= 1;
                    editor.delete();
                }
                Key::Byte(b'\r' | b'\n') => editor.insert_byte(b'\n'),
                Key::Byte(byte) if byte >= 32 || byte == b'\t' => editor.insert_byte(byte),
                Key::Left => editor.cursor = editor.cursor.saturating_sub(1),
                Key::Right => editor.cursor = (editor.cursor + 1).min(editor.data.len()),
                Key::Up => editor.vertical(false),
                Key::Down => editor.vertical(true),
                _ => {}
            }
            continue;
        }
        let delete_line = pending_delete && key == Key::Byte(b'd');
        pending_delete = key == Key::Byte(b'd') && !delete_line;
        match key {
            Key::Left | Key::Byte(b'h') => editor.cursor = editor.cursor.saturating_sub(1),
            Key::Right | Key::Byte(b'l') => {
                editor.cursor = (editor.cursor + 1).min(editor.data.len())
            }
            Key::Up | Key::Byte(b'k') => editor.vertical(false),
            Key::Down | Key::Byte(b'j') => editor.vertical(true),
            Key::Home | Key::Byte(b'0') => editor.cursor = editor.start_of_line(),
            Key::End | Key::Byte(b'$') => editor.cursor = editor.end_of_line(),
            Key::Byte(b'i') => editor.insert = true,
            Key::Byte(b'a') => {
                editor.cursor = (editor.cursor + 1).min(editor.end_of_line());
                editor.insert = true;
            }
            Key::Byte(b'o') => {
                editor.cursor = editor.end_of_line();
                editor.insert_byte(b'\n');
                editor.insert = true;
            }
            Key::Delete | Key::Byte(b'x') => editor.delete(),
            Key::Byte(b'd') if delete_line => {
                let start = editor.start_of_line();
                let end = (editor.end_of_line() + 1).min(editor.data.len());
                editor.data.drain(start..end);
                editor.cursor = start;
                editor.dirty |= end > start;
            }
            Key::Byte(b'/') => {
                let pattern = command(b'/');
                if !pattern.is_empty() && !editor.search(&pattern) {
                    status = b"Pattern not found";
                }
            }
            Key::Byte(b':') => match command(b':').as_slice() {
                b"q!" => break 0,
                b"q" if !editor.dirty => break 0,
                b"q" => status = b"Unsaved changes. Use :wq or :q!",
                action @ (b"w" | b"wq") => {
                    if editor.save().is_err() {
                        status = b"Write failed";
                    } else if action == b"wq" {
                        break 0;
                    } else {
                        status = b"Written";
                    }
                }
                b"" => {}
                _ => status = b"Unknown command",
            },
            _ => {}
        }
    };
    write_str(1, b"\x1b[?1049l");
    drop(raw);
    Ok(result)
}
