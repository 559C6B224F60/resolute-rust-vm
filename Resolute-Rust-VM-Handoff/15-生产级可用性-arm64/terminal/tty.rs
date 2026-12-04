// SPDX-License-Identifier: MIT
use resolute_os_rt::{sys_read, syscall6};

pub struct Tty([u8; 36]);

fn ioctl(request: usize, state: *mut u8) -> isize {
    // Linux AArch64 ioctl on stdin.
    unsafe { syscall6(29, 0, request, state as usize, 0, 0, 0) }
}

impl Tty {
    pub fn raw() -> Option<Self> {
        let mut old = [0; 36];
        if ioctl(0x5401, old.as_mut_ptr()) != 0 {
            return None;
        }
        let mut raw = old;
        // Disable canonical input, terminal echo and kernel-generated signals.
        raw[12] &= !(1 | 2 | 8);
        (ioctl(0x5402, raw.as_mut_ptr()) == 0).then_some(Self(old))
    }

    pub fn size() -> (usize, usize) {
        let mut size = [0; 8];
        if ioctl(0x5413, size.as_mut_ptr()) == 0 {
            let rows = u16::from_le_bytes([size[0], size[1]]) as usize;
            let columns = u16::from_le_bytes([size[2], size[3]]) as usize;
            if rows > 1 && columns > 1 {
                return (rows, columns);
            }
        }
        (24, 80)
    }
}

impl Drop for Tty {
    fn drop(&mut self) {
        ioctl(0x5402, self.0.as_mut_ptr());
    }
}

pub fn byte() -> Option<u8> {
    let mut buffer = [0];
    loop {
        match sys_read(0, &mut buffer) {
            1 => return Some(buffer[0]),
            -4 => continue,
            _ => return None,
        }
    }
}
