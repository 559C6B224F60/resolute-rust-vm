// SPDX-License-Identifier: MIT
use core::arch::asm;

#[inline(always)]
pub fn rd8(addr: u64) -> u8 {
    unsafe { core::ptr::read_volatile(addr as *const u8) }
}
#[inline(always)]
pub fn rd16(addr: u64) -> u16 {
    unsafe { core::ptr::read_volatile(addr as *const u16) }
}
#[inline(always)]
pub fn rd32(addr: u64) -> u32 {
    unsafe { core::ptr::read_volatile(addr as *const u32) }
}
#[inline(always)]
pub fn rd64(addr: u64) -> u64 {
    unsafe { core::ptr::read_volatile(addr as *const u64) }
}
#[inline(always)]
pub fn wr8(addr: u64, value: u8) {
    unsafe { core::ptr::write_volatile(addr as *mut u8, value) }
}
#[inline(always)]
pub fn wr16(addr: u64, value: u16) {
    unsafe { core::ptr::write_volatile(addr as *mut u16, value) }
}
#[inline(always)]
pub fn wr32(addr: u64, value: u32) {
    unsafe { core::ptr::write_volatile(addr as *mut u32, value) }
}
#[inline(always)]
pub fn wr64(addr: u64, value: u64) {
    unsafe { core::ptr::write_volatile(addr as *mut u64, value) }
}
#[inline(always)]
pub fn dma_fence() {
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
}
#[inline(always)]
pub fn wait_for_interrupt() {
    unsafe { core::arch::aarch64::__wfi() }
}
#[inline(always)]
pub fn dsb_sy() {
    unsafe { asm!("dsb sy", options(nostack, preserves_flags)) }
}
#[inline(always)]
pub fn isb() {
    unsafe { asm!("isb", options(nostack, preserves_flags)) }
}
#[inline(always)]
pub fn tlbi_vmalle1() {
    unsafe { asm!("dsb ishst", "tlbi vmalle1", "dsb ish", "isb", options(nostack)) }
}
#[inline(always)]
pub fn write_mair_el1(v: u64) {
    unsafe { asm!("msr mair_el1, {}", in(reg) v, options(nostack, preserves_flags)) }
}
#[inline(always)]
pub fn write_tcr_el1(v: u64) {
    unsafe { asm!("msr tcr_el1, {}", in(reg) v, options(nostack, preserves_flags)) }
}
#[inline(always)]
pub fn write_ttbr0_el1(v: u64) {
    unsafe { asm!("msr ttbr0_el1, {}", in(reg) v, options(nostack, preserves_flags)) }
}
#[inline(always)]
pub fn read_sctlr_el1() -> u64 {
    let v: u64;
    unsafe { asm!("mrs {}, sctlr_el1", out(reg) v, options(nostack, preserves_flags)) }
    v
}
#[inline(always)]
pub fn write_sctlr_el1(v: u64) {
    unsafe { asm!("msr sctlr_el1, {}", in(reg) v, options(nostack, preserves_flags)) }
}
#[inline(always)]
pub fn write_vbar_el1(v: u64) {
    unsafe { asm!("msr vbar_el1, {}", in(reg) v, options(nostack, preserves_flags)) }
}
#[inline(always)]
pub fn read_cntpct_el0() -> u64 {
    let v: u64;
    unsafe { asm!("mrs {}, cntpct_el0", out(reg) v, options(nostack, preserves_flags)) }
    v
}
#[inline(always)]
pub fn read_cntfrq_el0() -> u64 {
    let v: u64;
    unsafe { asm!("mrs {}, cntfrq_el0", out(reg) v, options(nostack, preserves_flags)) }
    v
}

pub fn psci_system_off() -> ! {
    // PSCI_0_2_FN_SYSTEM_OFF = 0x84000008 via HVC (verified in QEMU virt-10.0 DTB)
    unsafe {
        asm!(
            "hvc #0",
            in("x0") 0x8400_0008u64,
            options(noreturn)
        );
    }
}
