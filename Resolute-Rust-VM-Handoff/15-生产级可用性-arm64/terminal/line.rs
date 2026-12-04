// SPDX-License-Identifier: MIT
use resolute_os_rt::{
    O_CREAT, O_DIRECTORY, O_RDONLY, O_TRUNC, O_WRONLY, read_file_into, sys_close,
    sys_getdents64, sys_open, sys_rename, write_all, write_str, write_u64,
};

use crate::tty::{self, Tty};

const HISTORY: &[u8] = b"/root/.history";
const HISTORY_TEMP: &[u8] = b"/root/.history.tmp";

pub enum ReadLine {
    Line(usize),
    Interrupt,
    End,
}

fn save_history(history: &[u8], line: &[u8]) {
    if line.is_empty() || line[0] == b' '
        || history.strip_suffix(b"\n").and_then(|h| h.rsplit(|&b| b == b'\n').next()) == Some(line)
    {
        return;
    }
    let mut saved = history;
    while saved.len() + line.len() >= 8192 {
        let Some(i) = saved.iter().position(|&b| b == b'\n') else {
            saved = &[];
            break;
        };
        saved = &saved[i + 1..];
    }
    let fd = sys_open(HISTORY_TEMP, O_CREAT | O_WRONLY | O_TRUNC, 0o600);
    if fd < 0 {
        return;
    }
    let fd = fd as usize;
    let written = write_all(fd, saved) >= 0
        && write_all(fd, line) >= 0 && write_all(fd, b"\n") >= 0;
    sys_close(fd);
    if written {
        let _ = sys_rename(HISTORY_TEMP, HISTORY);
    }
}

fn repaint(prompt: &[u8], line: &[u8], cursor: usize) {
    write_str(1, b"\r\x1b[");
    write_u64(1, prompt.len() as u64);
    write_str(1, b"C\x1b[K");
    write_str(1, line);
    if cursor < line.len() {
        write_str(1, b"\x1b[");
        write_u64(1, (line.len() - cursor) as u64);
        write_str(1, b"D");
    }
}

fn complete(line: &mut [u8], len: &mut usize, cursor: &mut usize) {
    let start = line[..*cursor].iter().rposition(u8::is_ascii_whitespace).map_or(0, |i| i + 1);
    let word = &line[start..*cursor];
    let (leading, prefix) = word.iter().rposition(|&b| b == b'/')
        .map_or((&b""[..], word), |i| word.split_at(i + 1));
    let mut candidate = [0; 256];
    let mut common = 0;
    let mut matches = 0;
    let mut directory_match = false;
    let dirs: &[&[u8]] = if !leading.is_empty() {
        &[leading]
    } else if start == 0 {
        &[b".", b"/bin", b"/usr/local/bin"]
    } else {
        &[b"."]
    };
    for directory in dirs {
        let fd = sys_open(directory, O_RDONLY | O_DIRECTORY, 0);
        if fd < 0 {
            continue;
        }
        let mut buf = [0; 1024];
        loop {
            let n = sys_getdents64(fd as usize, &mut buf);
            if n <= 0 {
                break;
            }
            let mut records = &buf[..n as usize];
            while records.len() >= 20 {
                let count = u16::from_le_bytes([records[16], records[17]]) as usize;
                if count < 20 || count > records.len() {
                    break;
                }
                let raw = &records[19..count];
                let name = &raw[..raw.iter().position(|&b| b == 0).unwrap_or(raw.len())];
                if name.starts_with(prefix) && name != b"." && name != b".."
                    && !name.is_empty() && name.iter().all(|b| b.is_ascii_alphanumeric()
                        || matches!(b, b'_' | b'-' | b'.' | b'+'))
                    && (!prefix.is_empty() || name[0] != b'.')
                {
                    if matches == 0 {
                        candidate[..name.len()].copy_from_slice(name);
                        common = name.len();
                        directory_match = records[18] == 4;
                    } else if name != &candidate[..common] {
                        common = candidate[..common].iter().zip(name).take_while(|(a, b)| a == b).count();
                    }
                    matches += 1;
                }
                records = &records[count..];
            }
        }
        sys_close(fd as usize);
    }
    if matches == 0 {
        return;
    }
    let suffix = &candidate[prefix.len()..common];
    let append = usize::from(matches == 1 && *cursor == *len);
    let added = suffix.len() + append;
    if *len + added > line.len() {
        return;
    }
    line.copy_within(*cursor..*len, *cursor + added);
    line[*cursor..*cursor + suffix.len()].copy_from_slice(suffix);
    if append == 1 {
        line[*cursor + suffix.len()] = if directory_match { b'/' } else { b' ' };
    }
    *cursor += added;
    *len += added;
}

pub fn read_line(prompt: &[u8], line: &mut [u8]) -> Option<ReadLine> {
    let _terminal = Tty::raw()?;
    let mut history = [0; 8192];
    let n = read_file_into(HISTORY, &mut history).unwrap_or(0);
    let history = &history[..n];
    let mut selection = n;
    let mut len = 0;
    let mut cursor = 0;
    while let Some(key) = tty::byte() {
        match key {
            b'\n' | b'\r' => {
                write_str(1, b"\r\n");
                save_history(history, &line[..len]);
                return Some(ReadLine::Line(len));
            }
            3 => {
                write_str(1, b"^C\r\n");
                return Some(ReadLine::Interrupt);
            }
            4 if len == 0 => return Some(ReadLine::End),
            8 | 127 if cursor > 0 => {
                line.copy_within(cursor..len, cursor - 1);
                cursor -= 1;
                len -= 1;
            }
            12 => {
                write_str(1, b"\x1b[2J\x1b[H");
                write_str(1, prompt);
            }
            23 => {
                let end = cursor;
                while cursor > 0 && line[cursor - 1].is_ascii_whitespace() {
                    cursor -= 1;
                }
                while cursor > 0 && !line[cursor - 1].is_ascii_whitespace() {
                    cursor -= 1;
                }
                line.copy_within(end..len, cursor);
                len -= end - cursor;
            }
            b'\t' => complete(line, &mut len, &mut cursor),
            27 if tty::byte() == Some(b'[') => match tty::byte() {
                Some(b'D') => cursor = cursor.saturating_sub(1),
                Some(b'C') => cursor = (cursor + 1).min(len),
                Some(b'H') => cursor = 0,
                Some(b'F') => cursor = len,
                Some(up @ (b'A' | b'B')) => {
                    if up == b'A' {
                        let before = selection.saturating_sub(1);
                        selection = history[..before].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
                    } else {
                        selection = history[selection..].iter().position(|&b| b == b'\n')
                            .map_or(n, |i| selection + i + 1);
                    }
                    let row = history[selection..].split(|&b| b == b'\n').next().unwrap_or_default();
                    len = row.len().min(line.len());
                    line[..len].copy_from_slice(&row[..len]);
                    cursor = len;
                }
                _ => {}
            },
            32..=126 if len < line.len() => {
                let at_end = cursor == len;
                line.copy_within(cursor..len, cursor + 1);
                line[cursor] = key;
                cursor += 1;
                len += 1;
                if at_end {
                    write_str(1, &[key]);
                    continue;
                }
            }
            _ => continue,
        }
        repaint(prompt, &line[..len], cursor);
    }
    Some(ReadLine::End)
}
