// SPDX-License-Identifier: MIT
use resolute_os_rt::{nr, sys_read, syscall6, write_str};

pub fn ioctl(fd: usize, request: usize, value: *mut u8) -> isize {
    unsafe { syscall6(nr::IOCTL, fd, request, value as usize, 0, 0, 0) }
}

pub fn is_tty(fd: usize) -> bool {
    ioctl(fd, 0x5401, [0u8; 36].as_mut_ptr()) == 0
}

pub struct Raw([u8; 36]);

impl Raw {
    pub fn acquire() -> Option<Self> {
        let mut original = [0; 36];
        if ioctl(0, 0x5401, original.as_mut_ptr()) != 0 {
            return None;
        }
        let mut raw = original;
        let input = u32::from_ne_bytes(raw[0..4].try_into().unwrap());
        raw[..4].copy_from_slice(&(input & !(0x100 | 0x400 | 0x20)).to_ne_bytes());
        let local = u32::from_ne_bytes(raw[12..16].try_into().unwrap());
        raw[12..16].copy_from_slice(&(local & !(0x1 | 0x2 | 0x8 | 0x40 | 0x8000)).to_ne_bytes());
        raw[22] = 0;
        raw[23] = 1;
        (ioctl(0, 0x5402, raw.as_mut_ptr()) == 0).then_some(Self(original))
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        ioctl(0, 0x5402, self.0.as_mut_ptr());
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Key {
    Byte(u8),
    Escape,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Delete,
    Eof,
}

fn byte() -> Option<u8> {
    let mut value = [0];
    loop {
        match sys_read(0, &mut value) {
            1 => return Some(value[0]),
            -4 => continue,
            _ => return None,
        }
    }
}

fn ready(timeout: usize) -> bool {
    let mut pollfd = [0u8; 8];
    pollfd[4] = 1;
    unsafe { syscall6(7, pollfd.as_mut_ptr() as usize, 1, timeout, 0, 0, 0) > 0 }
}

pub fn key() -> Key {
    match byte() {
        None => Key::Eof,
        Some(27) if ready(80) => {
            if !matches!(byte(), Some(b'[' | b'O')) {
                return Key::Escape;
            }
            let mut sequence = [0; 12];
            for index in 0..sequence.len() {
                if !ready(80) {
                    break;
                }
                let Some(next) = byte() else { break };
                sequence[index] = next;
                if (0x40..=0x7e).contains(&next) {
                    return match &sequence[..=index] {
                        b"A" => Key::Up,
                        b"B" => Key::Down,
                        b"C" => Key::Right,
                        b"D" => Key::Left,
                        b"H" | b"1~" | b"7~" => Key::Home,
                        b"F" | b"4~" | b"8~" => Key::End,
                        b"3~" => Key::Delete,
                        _ => Key::Escape,
                    };
                }
            }
            Key::Escape
        }
        Some(27) => Key::Escape,
        Some(key) => Key::Byte(key),
    }
}

pub fn size() -> (usize, usize) {
    let mut dimensions = [0u16; 4];
    ioctl(0, 0x5413, dimensions.as_mut_ptr().cast());
    let [rows, columns, ..] = dimensions;
    (
        if rows == 0 { 24 } else { rows as usize },
        if columns == 0 { 80 } else { columns as usize },
    )
}

pub fn resize(args: &[&[u8]]) -> Result<usize, &'static str> {
    let _raw = Raw::acquire().ok_or("tty-resize needs an interactive terminal")?;
    let (rows, cols) = match args {
        [] => {
            // Preserve the original cursor before measuring the terminal bounds.
            write_str(1, b"\x1b7\x1b[999;999H\x1b[6n");
            let mut reply = [0; 32];
            let mut index = 0;
            while index < reply.len() && ready(if index == 0 { 800 } else { 80 }) {
                let Some(value) = byte() else { break };
                reply[index] = value;
                index += 1;
                if value == b'R' {
                    break;
                }
            }
            write_str(1, b"\x1b8");
            let reply = reply[..index]
                .strip_prefix(b"\x1b[")
                .and_then(|r| r.strip_suffix(b"R"))
                .ok_or("terminal did not return its size")?;
            let split = reply
                .iter()
                .position(|&b| b == b';')
                .ok_or("invalid size reply")?;
            (parse(&reply[..split])?, parse(&reply[split + 1..])?)
        }
        [rows, cols] => (parse(rows)?, parse(cols)?),
        _ => return Err("usage: tty-resize [ROWS COLS]"),
    };
    let mut dimensions = [rows, cols, 0, 0];
    if ioctl(0, 0x5414, dimensions.as_mut_ptr().cast()) != 0 {
        return Err("TIOCSWINSZ failed");
    }
    Ok(0)
}

fn parse(value: &[u8]) -> Result<u16, &'static str> {
    core::str::from_utf8(value)
        .ok()
        .and_then(|s| s.parse().ok())
        .filter(|&n| n != 0)
        .ok_or("invalid terminal dimension")
}
