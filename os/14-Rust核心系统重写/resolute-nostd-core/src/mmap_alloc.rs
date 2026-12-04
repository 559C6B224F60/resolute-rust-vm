// SPDX-License-Identifier: MIT
use core::{alloc::{GlobalAlloc, Layout}, ptr::null_mut};
use resolute_os_rt::{sys_mmap_anon, sys_munmap};

/// A page-aligned allocator for small guest programs using direct Linux syscalls.
pub struct MmapAllocator<const MAX_ALLOCATION: usize>;

unsafe impl<const MAX_ALLOCATION: usize> GlobalAlloc for MmapAllocator<MAX_ALLOCATION> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() > 4096 || layout.size() > MAX_ALLOCATION {
            return null_mut();
        }
        let address = sys_mmap_anon(layout.size());
        if address < 0 { null_mut() } else { address as *mut u8 }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        let _ = sys_munmap(pointer as usize, layout.size());
    }
}
