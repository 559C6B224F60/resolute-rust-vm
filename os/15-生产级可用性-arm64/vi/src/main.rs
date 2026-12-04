// SPDX-License-Identifier: MIT
#![no_main]
#![no_std]

use resolute_os_rt::{
    O_CREAT, O_EXCL, O_RDONLY, O_WRONLY, Stat, S_IFMT, S_IFREG, cstr_slice, parse_stack,
    sys_close, sys_exit, sys_fsync, sys_open, sys_read, sys_rename, sys_stat, sys_unlink,
    write_all, write_str, write_u64,
};

#[path = "../../terminal/tty.rs"]
mod tty;

const CAPACITY: usize = 16384;

#[unsafe(naked)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.entry")]
unsafe extern "C" fn _start() -> ! {
    core::arch::naked_asm!("mov x0, sp", "bl {entry}", "brk #0", entry = sym entry);
}

struct Buffer {
    bytes: [u8; CAPACITY],
    len: usize,
    cursor: usize,
    first: usize,
    dirty: bool,
}

impl Buffer {
    fn open(path: &[u8]) -> Option<Self> {
        let mut buffer = Self { bytes: [0; CAPACITY], len: 0, cursor: 0, first: 0, dirty: false };
        let fd = sys_open(path, O_RDONLY, 0);
        if fd == -2 {
            return Some(buffer);
        }
        if fd < 0 {
            return None;
        }
        let fd = fd as usize;
        let result = loop {
            match sys_read(fd, &mut buffer.bytes[buffer.len..]) {
                0 if buffer.len < CAPACITY => break Some(buffer),
                0 => break (sys_read(fd, &mut [0]) == 0).then_some(buffer),
                -4 => continue,
                n if n > 0 => buffer.len += n as usize,
                _ => break None,
            }
        };
        sys_close(fd);
        result
    }

    fn line_start(&self, at: usize) -> usize {
        self.bytes[..at].iter().rposition(|&byte| byte == b'\n').map_or(0, |i| i + 1)
    }

    fn line_end(&self, at: usize) -> usize {
        self.bytes[at..self.len].iter().position(|&byte| byte == b'\n').map_or(self.len, |i| at + i)
    }

    fn vertical(&mut self, down: bool) {
        let start = self.line_start(self.cursor);
        let end = self.line_end(self.cursor);
        let column = self.cursor - start;
        if down && end < self.len {
            self.cursor = (end + 1 + column).min(self.line_end(end + 1));
        } else if !down && start > 0 {
            self.cursor = (self.line_start(start - 1) + column).min(start - 1);
        }
    }

    fn insert(&mut self, byte: u8) {
        if self.len < CAPACITY {
            self.bytes.copy_within(self.cursor..self.len, self.cursor + 1);
            self.bytes[self.cursor] = byte;
            self.cursor += 1;
            self.len += 1;
            self.dirty = true;
        }
    }

    fn delete(&mut self) {
        if self.cursor < self.len {
            self.bytes.copy_within(self.cursor + 1..self.len, self.cursor);
            self.len -= 1;
            self.dirty = true;
        }
    }

    fn save(&mut self, path: &[u8]) -> bool {
        let mut stat = Stat::default();
        let mode = match sys_stat(path, &mut stat, true) {
            -2 => 0o644,
            0 if stat.st_mode & S_IFMT == S_IFREG => (stat.st_mode & 0o777) as usize,
            _ => return false,
        };
        let suffix = b".vi-tmp";
        let mut temporary = [0u8; 256];
        if path.len() + suffix.len() >= temporary.len() {
            return false;
        }
        temporary[..path.len()].copy_from_slice(path);
        temporary[path.len()..path.len() + suffix.len()].copy_from_slice(suffix);
        let temporary = &temporary[..path.len() + suffix.len()];
        let fd = sys_open(temporary, O_WRONLY | O_CREAT | O_EXCL, mode);
        if fd < 0 {
            return false;
        }
        let fd = fd as usize;
        let ok = write_all(fd, &self.bytes[..self.len]) >= 0 && sys_fsync(fd) == 0;
        sys_close(fd);
        if ok && sys_rename(temporary, path) == 0 {
            self.dirty = false;
            return true;
        }
        sys_unlink(temporary, false);
        false
    }

    fn draw(&mut self, rows: usize, cols: usize, status: &[u8]) {
        if self.cursor < self.first {
            self.first = self.line_start(self.cursor);
        }
        while self.bytes[self.first..self.cursor].iter().filter(|&&b| b == b'\n').count() >= rows - 1 {
            self.first = self.line_end(self.first) + 1;
        }
        let cursor_line = self.line_start(self.cursor);
        let column = self.cursor - cursor_line;
        let shift = column.saturating_sub(cols - 1);
        let row = self.bytes[self.first..self.cursor].iter().filter(|&&b| b == b'\n').count() + 1;
        write_str(1, b"\x1b[H");
        let mut start = self.first;
        for _ in 0..rows - 1 {
            write_str(1, b"\x1b[2K");
            if start <= self.len {
                let end = self.line_end(start);
                for &b in self.bytes[start + shift.min(end - start)..end].iter().take(cols - 1) {
                    // Avoid replaying terminal control sequences from the file.
                    write_str(1, &[if (32..127).contains(&b) { b } else { b'?' }]);
                }
                start = end + 1;
            } else {
                write_str(1, b"~");
            }
            write_str(1, b"\r\n");
        }
        write_str(1, b"\x1b[2K\x1b[7m");
        write_str(1, &status[..status.len().min(cols - 1)]);
        write_str(1, b"\x1b[0m\x1b[");
        write_u64(1, row as u64);
        write_str(1, b";");
        write_u64(1, (column - shift + 1) as u64);
        write_str(1, b"H");
    }
}

fn edit(path: &[u8]) -> usize {
    let Some(mut buffer) = Buffer::open(path) else {
        write_str(2, b"vi: cannot read file (16 KiB maximum)\n");
        return 1;
    };
    let Some(_terminal) = tty::Tty::raw() else {
        write_str(2, b"vi: an interactive terminal is required\n");
        return 1;
    };
    let (rows, cols) = tty::Tty::size();
    write_str(1, b"\x1b[?1049h\x1b[2J");
    let mut insert = false;
    let mut status = b"i insert   :w write   :q quit".as_slice();
    loop {
        buffer.draw(rows, cols, if insert { b"-- INSERT --" } else { status });
        let Some(key) = tty::byte() else { break };
        status = b"";
        if insert {
            match key {
                27 => insert = false,
                8 | 127 if buffer.cursor > 0 => {
                    buffer.cursor -= 1;
                    buffer.delete();
                }
                b'\n' | b'\t' | 32..=126 => buffer.insert(key),
                _ => {}
            }
            continue;
        }
        match key {
            b'h' => buffer.cursor = buffer.cursor.saturating_sub(1),
            b'l' => buffer.cursor = (buffer.cursor + 1).min(buffer.len),
            b'j' => buffer.vertical(true),
            b'k' => buffer.vertical(false),
            b'0' => buffer.cursor = buffer.line_start(buffer.cursor),
            b'$' => buffer.cursor = buffer.line_end(buffer.cursor),
            b'i' => insert = true,
            b'a' => {
                buffer.cursor = (buffer.cursor + 1).min(buffer.line_end(buffer.cursor));
                insert = true;
            }
            b'x' => buffer.delete(),
            b':' => {
                write_str(1, b"\x1b[");
                write_u64(1, rows as u64);
                write_str(1, b";1H\x1b[2K:");
                let mut command = [0; 16];
                let mut n = 0;
                while let Some(b) = tty::byte() {
                    if matches!(b, b'\n' | 27) {
                        if b == 27 { n = 0; }
                        break;
                    }
                    if n < command.len() && (32..127).contains(&b) {
                        command[n] = b;
                        n += 1;
                        write_str(1, &[b]);
                    }
                }
                match &command[..n] {
                    b"q!" => break,
                    b"q" if !buffer.dirty => break,
                    b"q" => status = b"Unsaved changes. Use :w or :q!.",
                    b"w" | b"wq" => {
                        if buffer.save(path) {
                            if &command[..n] == b"wq" { break; }
                            status = b"Written";
                        } else {
                            status = b"Write failed";
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    write_str(1, b"\x1b[?1049l");
    0
}

extern "C" fn entry(stack: *const usize) -> ! {
    let (argv, argc, _, _) = parse_stack(stack);
    if argc != 2 {
        write_str(2, b"usage: vi FILE\n");
        sys_exit(2);
    }
    let path = unsafe { cstr_slice(*argv.add(1) as *const u8) };
    sys_exit(edit(path))
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    write_str(2, b"vi: internal error\n");
    sys_exit(1)
}
