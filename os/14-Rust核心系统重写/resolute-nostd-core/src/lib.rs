// SPDX-License-Identifier: MIT
#![no_std]

pub mod debian_version;
pub mod gzip;
pub mod input;
pub mod mmap_alloc;
pub mod hash;
pub mod openpgp;
pub mod regex;

use resolute_os_rt::{sys_mmap_anon, sys_munmap};

/// Growable mmap-backed byte vector for `#![no_std]` without global allocator.
pub struct MmapVec {
    ptr: *mut u8,
    len: usize,
    cap: usize,
}

impl MmapVec {
    pub const fn empty() -> Self {
        Self { ptr: core::ptr::null_mut(), len: 0, cap: 0 }
    }

    pub fn with_capacity(cap: usize) -> Option<Self> {
        let alloc = cap.max(4096).next_multiple_of(4096);
        let addr = sys_mmap_anon(alloc);
        if addr < 0 || (addr as usize) == 0 {
            return None;
        }
        Some(Self { ptr: addr as *mut u8, len: 0, cap: alloc })
    }

    pub fn reserve(&mut self, extra: usize) -> bool {
        let needed = match self.len.checked_add(extra) {
            Some(v) => v,
            None => return false,
        };
        if needed <= self.cap {
            return true;
        }
        let mut new_cap = if self.cap == 0 { 4096 } else { self.cap };
        while new_cap < needed {
            new_cap = match new_cap.checked_mul(2) {
                Some(v) => v,
                None => return false,
            };
        }
        let new_addr = sys_mmap_anon(new_cap);
        if new_addr < 0 || (new_addr as usize) == 0 {
            return false;
        }
        let new_ptr = new_addr as *mut u8;
        if self.len > 0 && !self.ptr.is_null() {
            unsafe { core::ptr::copy_nonoverlapping(self.ptr, new_ptr, self.len) };
        }
        if !self.ptr.is_null() && self.cap > 0 {
            let _ = sys_munmap(self.ptr as usize, self.cap);
        }
        self.ptr = new_ptr;
        self.cap = new_cap;
        true
    }

    pub fn push(&mut self, b: u8) -> bool {
        if !self.reserve(1) {
            return false;
        }
        unsafe { *self.ptr.add(self.len) = b };
        self.len += 1;
        true
    }

    pub fn extend_from_slice(&mut self, data: &[u8]) -> bool {
        if data.is_empty() {
            return true;
        }
        if !self.reserve(data.len()) {
            return false;
        }
        unsafe { core::ptr::copy_nonoverlapping(data.as_ptr(), self.ptr.add(self.len), data.len()) };
        self.len += data.len();
        true
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn as_slice(&self) -> &[u8] {
        if self.ptr.is_null() || self.len == 0 {
            &[]
        } else {
            unsafe { core::slice::from_raw_parts(self.ptr, self.len) }
        }
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        if self.ptr.is_null() || self.len == 0 {
            &mut []
        } else {
            unsafe { core::slice::from_raw_parts_mut(self.ptr, self.len) }
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Drop for MmapVec {
    fn drop(&mut self) {
        if !self.ptr.is_null() && self.cap > 0 {
            let _ = sys_munmap(self.ptr as usize, self.cap);
            self.ptr = core::ptr::null_mut();
            self.cap = 0;
            self.len = 0;
        }
    }
}

/// Read an entire file descriptor into an `MmapVec` (up to `max_bytes`).
pub fn read_fd_all(fd: usize, max_bytes: usize) -> Option<MmapVec> {
    let mut out = MmapVec::with_capacity(4096)?;
    let mut tmp = [0u8; 4096];
    loop {
        if out.len() >= max_bytes {
            return None;
        }
        let n = resolute_os_rt::sys_read(fd, &mut tmp);
        if n == -4 {
            continue;
        }
        if n < 0 {
            return None;
        }
        if n == 0 {
            return Some(out);
        }
        let got = n as usize;
        if out.len() + got > max_bytes || !out.extend_from_slice(&tmp[..got]) {
            return None;
        }
    }
}

/// Read an entire path into an `MmapVec`.
pub fn read_path_all(path: &[u8], max_bytes: usize) -> Option<MmapVec> {
    let fd = resolute_os_rt::sys_open(path, resolute_os_rt::O_RDONLY, 0);
    if fd < 0 {
        return None;
    }
    let res = read_fd_all(fd as usize, max_bytes);
    let _ = resolute_os_rt::sys_close(fd as usize);
    res
}
