// SPDX-License-Identifier: MIT
// All callers use aligned physical RAM, mapped flash or MMIO on the pinned board.
#[inline(always)]
pub fn rd8(addr: u32) -> u32 {
    unsafe { core::ptr::read_volatile(addr as *const u8) as u32 }
}
#[inline(always)]
pub fn rd16(addr: u32) -> u32 {
    unsafe { core::ptr::read_volatile(addr as *const u16) as u32 }
}
#[inline(always)]
pub fn rd32(addr: u32) -> u32 {
    unsafe { core::ptr::read_volatile(addr as *const u32) }
}
#[inline(always)]
pub fn wr8(addr: u32, value: u32) {
    unsafe { core::ptr::write_volatile(addr as *mut u8, value as u8) }
}
#[inline(always)]
pub fn wr16(addr: u32, value: u32) {
    unsafe { core::ptr::write_volatile(addr as *mut u16, value as u16) }
}
#[inline(always)]
pub fn wr32(addr: u32, value: u32) {
    unsafe { core::ptr::write_volatile(addr as *mut u32, value) }
}
#[inline(always)]
pub fn dma_fence() {
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
}

// The pinned stdarch implementation lowers __wfi through llvm.aarch64.hint.
#[inline(always)]
pub fn wait_for_interrupt() {
    unsafe { core::arch::aarch64::__wfi() }
}
