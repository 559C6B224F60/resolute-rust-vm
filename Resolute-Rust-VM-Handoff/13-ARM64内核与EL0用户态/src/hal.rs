// SPDX-License-Identifier: MIT
use core::arch::asm;

// Device accesses must use a single register and an unmodified base. Stage-2
// data aborts for writeback or pair instructions have no syndrome for HVF.
#[inline(never)]
pub fn rd8(addr: u64) -> u8 {
    let value: u32;
    unsafe {
        asm!("ldrb {value:w}, [{addr}]", value = out(reg) value, addr = in(reg) addr,
            options(nostack, preserves_flags));
    }
    value as u8
}
#[inline(never)]
pub fn rd16(addr: u64) -> u16 {
    let value: u32;
    unsafe {
        asm!("ldrh {value:w}, [{addr}]", value = out(reg) value, addr = in(reg) addr,
            options(nostack, preserves_flags));
    }
    value as u16
}
#[inline(never)]
pub fn rd32(addr: u64) -> u32 {
    let value;
    unsafe {
        asm!("ldr {value:w}, [{addr}]", value = out(reg) value, addr = in(reg) addr,
            options(nostack, preserves_flags));
    }
    value
}
#[inline(never)]
pub fn rd64(addr: u64) -> u64 {
    let value;
    unsafe {
        asm!("ldr {value}, [{addr}]", value = out(reg) value, addr = in(reg) addr,
            options(nostack, preserves_flags));
    }
    value
}
#[inline(never)]
pub fn wr8(addr: u64, value: u8) {
    unsafe {
        asm!("strb {value:w}, [{addr}]", value = in(reg) u32::from(value), addr = in(reg) addr,
            options(nostack, preserves_flags));
    }
}
#[inline(never)]
pub fn wr16(addr: u64, value: u16) {
    unsafe {
        asm!("strh {value:w}, [{addr}]", value = in(reg) u32::from(value), addr = in(reg) addr,
            options(nostack, preserves_flags));
    }
}
#[inline(never)]
pub fn wr32(addr: u64, value: u32) {
    unsafe {
        asm!("str {value:w}, [{addr}]", value = in(reg) value, addr = in(reg) addr,
            options(nostack, preserves_flags));
    }
}
#[inline(never)]
pub fn wr64(addr: u64, value: u64) {
    unsafe {
        asm!("str {value}, [{addr}]", value = in(reg) value, addr = in(reg) addr,
            options(nostack, preserves_flags));
    }
}

pub fn sync_executable_page(addr: u64, size: usize) {
    let ctr: u64;
    unsafe { asm!("mrs {}, ctr_el0", out(reg) ctr, options(nostack, preserves_flags)) };
    let line = 4usize << ((ctr >> 16) & 0xf);
    for offset in (0..size).step_by(line) {
        unsafe { asm!("dc cvau, {}", in(reg) addr + offset as u64, options(nostack, preserves_flags)) };
    }
    // The ELF is written through the identity mapping and fetched through its EL0 alias.
    unsafe { asm!("dsb ish", "ic ialluis", "dsb ish", "isb", options(nostack, preserves_flags)) };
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
pub fn read_cntvct_el0() -> u64 {
    let v: u64;
    unsafe { asm!("mrs {}, cntvct_el0", out(reg) v, options(nostack, preserves_flags)) }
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
