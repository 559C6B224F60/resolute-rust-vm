// SPDX-License-Identifier: MIT
use alloc::vec::Vec;
use resolute_nostd_core::input::Input;
use resolute_os_rt::sys_read;

pub fn input(fd: usize) -> Input<impl FnMut(&mut [u8]) -> Option<usize>> {
    Input::new(move |buffer| loop {
        let read = sys_read(fd, buffer);
        if read != -4 {
            return usize::try_from(read).ok();
        }
    })
}

pub fn read_line<F: FnMut(&mut [u8]) -> Option<usize>>(
    input: &mut Input<F>, line: &mut Vec<u8>, limit: usize,
) -> Option<bool> {
    line.clear();
    loop {
        let pending = input.available()?;
        if pending.is_empty() {
            return Some(!line.is_empty());
        }
        let newline = pending.iter().position(|&byte| byte == b'\n');
        let count = newline.unwrap_or(pending.len());
        if line.len() + count > limit {
            return None;
        }
        line.extend_from_slice(&pending[..count]);
        input.consume(count + usize::from(newline.is_some()));
        if newline.is_some() {
            return Some(true);
        }
    }
}
