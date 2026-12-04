// SPDX-License-Identifier: MIT
use crate::terminal::{self, Key, Raw};
use alloc::vec::Vec;
use resolute_os_rt::*;

const PATH: &[u8] = b"/root/.history";

pub struct History {
    entries: Vec<Vec<u8>>,
}

impl History {
    pub fn load() -> Self {
        let mut entries = Vec::new();
        let fd = sys_open(PATH, O_RDONLY, 0);
        if fd >= 0 {
            let mut line = Vec::new();
            let mut buf = [0; 4096];
            let size = sys_lseek(fd as usize, 0, 2);
            if size > 65536 {
                sys_lseek(fd as usize, size - 65536, 0);
            } else {
                sys_lseek(fd as usize, 0, 0);
            }
            let mut skip = size > 65536;
            loop {
                let n = sys_read(fd as usize, &mut buf);
                if n <= 0 {
                    break;
                }
                for &byte in &buf[..n as usize] {
                    if byte == b'\n' {
                        if !skip && !line.is_empty() {
                            entries.push(core::mem::take(&mut line));
                        }
                        line.clear();
                        skip = false;
                    } else if !skip && line.len() < 1024 {
                        line.push(byte);
                    }
                }
            }
            sys_close(fd as usize);
        }
        if entries.len() > 128 {
            entries.drain(..entries.len() - 128);
        }
        Self { entries }
    }

    fn add(&mut self, data: &[u8]) {
        if data.is_empty() || self.entries.last().is_some_and(|line| line == data) {
            return;
        }
        self.entries.push(data.to_vec());
        if self.entries.len() > 128 {
            self.entries.remove(0);
        }
        let fd = sys_open(PATH, O_WRONLY | O_CREAT | O_APPEND, 0o600);
        if fd >= 0 {
            let mut record = data.to_vec();
            record.push(b'\n');
            write_all(fd as usize, &record);
            sys_close(fd as usize);
        }
    }
}

pub enum Line {
    Accepted(usize),
    Cancelled,
    End,
}

fn repaint(prompt: &[u8], line: &[u8], cursor: usize) {
    use alloc::format;
    write_str(1, b"\r");
    if !prompt.is_empty() {
        write_str(1, format!("\x1b[{}C", prompt.len()).as_bytes());
    }
    write_str(1, line);
    write_str(1, b"\x1b[K");
    let remaining = line[cursor..].iter().filter(|&&b| b & 0xc0 != 0x80).count();
    if remaining > 0 {
        write_str(1, format!("\x1b[{remaining}D").as_bytes());
    }
}

fn next(line: &[u8], pos: usize) -> usize {
    let mut cursor = (pos + 1).min(line.len());
    while cursor < line.len() && line[cursor] & 0xc0 == 0x80 {
        cursor += 1;
    }
    cursor
}

fn previous(line: &[u8], pos: usize) -> usize {
    let mut cursor = pos.saturating_sub(1);
    while cursor > 0 && line[cursor] & 0xc0 == 0x80 {
        cursor -= 1;
    }
    cursor
}

pub fn read(history: &mut History, prompt: &[u8], path: &[u8], output: &mut [u8]) -> Option<Line> {
    let raw = Raw::acquire()?;
    let mut line = Vec::new();
    let mut pos = 0;
    let mut selected = history.entries.len();
    let mut draft = Vec::new();
    let result = loop {
        match terminal::key() {
            Key::Eof => break Line::End,
            Key::Byte(b'\r' | b'\n') => {
                write_str(1, b"\n");
                output[..line.len()].copy_from_slice(&line);
                history.add(&line);
                break Line::Accepted(line.len());
            }
            Key::Byte(3) => {
                write_str(1, b"^C\n");
                break Line::Cancelled;
            }
            Key::Byte(4) if line.is_empty() => {
                write_str(1, b"\n");
                break Line::End;
            }
            Key::Byte(12) => {
                write_str(1, b"\x1b[2J\x1b[H");
                write_str(1, prompt);
            }
            Key::Left => pos = previous(&line, pos),
            Key::Right => pos = next(&line, pos),
            Key::Home | Key::Byte(1) => pos = 0,
            Key::End | Key::Byte(5) => pos = line.len(),
            Key::Delete | Key::Byte(4) => {
                let end = next(&line, pos);
                line.drain(pos..end);
            }
            Key::Byte(8 | 127) if pos > 0 => {
                let start = previous(&line, pos);
                line.drain(start..pos);
                pos = start;
            }
            Key::Byte(23) => {
                let mut start = pos;
                while start > 0 && line[start - 1].is_ascii_whitespace() {
                    start -= 1;
                }
                while start > 0 && !line[start - 1].is_ascii_whitespace() {
                    start -= 1;
                }
                line.drain(start..pos);
                pos = start;
            }
            Key::Up if selected > 0 => {
                if selected == history.entries.len() {
                    draft.clone_from(&line);
                }
                selected -= 1;
                line.clone_from(&history.entries[selected]);
                pos = line.len();
            }
            Key::Down if selected < history.entries.len() => {
                selected += 1;
                line.clone_from(history.entries.get(selected).unwrap_or(&draft));
                pos = line.len();
            }
            Key::Byte(b'\t') => {
                let start = line[..pos]
                    .iter()
                    .rposition(|&byte| byte.is_ascii_whitespace())
                    .map_or(0, |i| i + 1);
                if let Some(bytes) = complete(&line[start..pos], start == 0, path) {
                    if line.len() + bytes.len() <= output.len() {
                        line.splice(pos..pos, bytes.iter().copied());
                        pos += bytes.len();
                    }
                }
            }
            Key::Byte(byte) if byte >= 32 && byte != 127 && line.len() < output.len() => {
                let at_end = pos == line.len();
                line.insert(pos, byte);
                pos += 1;
                if at_end {
                    write_str(1, &[byte]);
                    continue;
                }
            }
            _ => continue,
        }
        repaint(prompt, &line, pos);
    };
    drop(raw);
    Some(result)
}

fn complete(prefix: &[u8], command: bool, path: &[u8]) -> Option<Vec<u8>> {
    let slash = prefix.iter().rposition(|&b| b == b'/');
    let (folder, pattern) = match slash {
        Some(0) => (b"/".as_slice(), &prefix[1..]),
        Some(i) => (&prefix[..i], &prefix[i + 1..]),
        None => (b".".as_slice(), prefix),
    };
    let folders: Vec<&[u8]> = if command && slash.is_none() {
        path.split(|&b| b == b':').collect()
    } else {
        alloc::vec![folder]
    };
    let mut matches: Vec<(Vec<u8>, bool)> = Vec::new();
    for dir in folders {
        let fd = sys_open(
            if dir.is_empty() { b"." } else { dir },
            O_RDONLY | O_DIRECTORY,
            0,
        );
        if fd < 0 {
            continue;
        }
        let mut buf = [0; 4096];
        loop {
            let n = sys_getdents64(fd as usize, &mut buf);
            if n <= 0 {
                break;
            }
            let mut offset = 0;
            while offset + 19 < n as usize {
                let row = &buf[offset..n as usize];
                let len = u16::from_ne_bytes([row[16], row[17]]) as usize;
                if len < 20 || len > row.len() {
                    break;
                }
                let name = row[19..len].split(|&b| b == 0).next().unwrap_or_default();
                if name.starts_with(pattern)
                    && !matches!(name, b"." | b"..")
                    && (!name.starts_with(b".") || pattern.starts_with(b"."))
                    && !name
                        .iter()
                        .any(|b| b.is_ascii_whitespace() || b"'\";|<>$*?[]&\\()".contains(b))
                    && !matches.iter().any(|(found, _)| found == name)
                {
                    if !command || slash.is_some() || row[18] != 4 {
                        matches.push((name.to_vec(), row[18] == 4));
                    }
                }
                offset += len;
            }
        }
        sys_close(fd as usize);
    }
    let (first, dir) = matches.first()?;
    let common = matches
        .iter()
        .skip(1)
        .fold(first.len(), |length, (other, _)| {
            first[..length]
                .iter()
                .zip(other)
                .take_while(|(a, b)| a == b)
                .count()
        });
    let mut suffix = first[pattern.len()..common].to_vec();
    if matches.len() == 1 {
        suffix.push(if *dir { b'/' } else { b' ' });
    }
    Some(suffix)
}
