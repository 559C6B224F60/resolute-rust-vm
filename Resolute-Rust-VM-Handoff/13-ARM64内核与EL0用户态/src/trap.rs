// SPDX-License-Identifier: MIT
use core::arch::global_asm;
use crate::console::{put_hex, put_str};
use crate::hal::*;

#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct TrapFrame {
    pub x: [u64; 31],
    pub sp_el0: u64,
    pub elr_el1: u64,
    pub spsr_el1: u64,
    pub esr_el1: u64,
    pub far_el1: u64,
    pub is_irq: u64,
    pub _pad: u64,
}

impl TrapFrame {
    pub const fn empty() -> Self {
        Self {
            x: [0; 31],
            sp_el0: 0,
            elr_el1: 0,
            spsr_el1: 0,
            esr_el1: 0,
            far_el1: 0,
            is_irq: 0,
            _pad: 0,
        }
    }
}

global_asm!(
    ".section .text",
    ".balign 2048",
    ".global vector_table",
    "vector_table:",
    // 0x000: Current EL with SP0
    ".balign 128",
    "b el1_sync_trap",
    ".balign 128",
    "b el1_irq_trap",
    ".balign 128",
    "b el1_sync_trap",
    ".balign 128",
    "b el1_sync_trap",
    // 0x200: Current EL with SPx
    ".balign 128",
    "b el1_sync_trap",
    ".balign 128",
    "b el1_irq_trap",
    ".balign 128",
    "b el1_sync_trap",
    ".balign 128",
    "b el1_sync_trap",
    // 0x400: Lower EL using AArch64
    ".balign 128",
    "b el0_sync_entry",
    ".balign 128",
    "b el0_irq_entry",
    ".balign 128",
    "b el0_sync_entry",
    ".balign 128",
    "b el0_sync_entry",
    // 0x600: Lower EL using AArch32
    ".balign 128",
    "b el1_sync_trap",
    ".balign 128",
    "b el1_sync_trap",
    ".balign 128",
    "b el1_sync_trap",
    ".balign 128",
    "b el1_sync_trap",

    // run_el0_asm(tf: *mut TrapFrame)
    // Saves kernel callee-saved x19..x30 + tf pointer on SP_EL1, then erets to EL0.
    ".global run_el0_asm",
    "run_el0_asm:",
    "sub sp, sp, #112",
    "stp x19, x20, [sp, #0]",
    "stp x21, x22, [sp, #16]",
    "stp x23, x24, [sp, #32]",
    "stp x25, x26, [sp, #48]",
    "stp x27, x28, [sp, #64]",
    "stp x29, x30, [sp, #80]",
    "str x0, [sp, #96]",
    // Load user state from TrapFrame (x0 = tf)
    "ldp x10, x11, [x0, #256]", // elr_el1, spsr_el1
    "msr elr_el1, x10",
    "msr spsr_el1, x11",
    "ldp x30, x9, [x0, #240]", // x30, sp_el0
    "msr sp_el0, x9",
    "ldp x2, x3, [x0, #16]",
    "ldp x4, x5, [x0, #32]",
    "ldp x6, x7, [x0, #48]",
    "ldp x8, x9, [x0, #64]",
    "ldp x10, x11, [x0, #80]",
    "ldp x12, x13, [x0, #96]",
    "ldp x14, x15, [x0, #112]",
    "ldp x16, x17, [x0, #128]",
    "ldp x18, x19, [x0, #144]",
    "ldp x20, x21, [x0, #160]",
    "ldp x22, x23, [x0, #176]",
    "ldp x24, x25, [x0, #192]",
    "ldp x26, x27, [x0, #208]",
    "ldp x28, x29, [x0, #224]",
    "ldp x0, x1, [x0, #0]",
    "eret",

    "el0_sync_entry:",
    "msr tpidrro_el0, x0",
    "mov x0, #0",
    "b el0_trap_common",

    "el0_irq_entry:",
    "msr tpidrro_el0, x0",
    "mov x0, #1",
    "b el0_trap_common",

    "el0_trap_common:",
    "msr tpidr_el1, x1",
    "ldr x1, [sp, #96]", // tf pointer saved on SP_EL1
    "str x0, [x1, #288]", // tf.is_irq
    "mrs x0, tpidrro_el0",
    "str x0, [x1, #0]",
    "mrs x0, tpidr_el1",
    "str x0, [x1, #8]",
    "stp x2, x3, [x1, #16]",
    "stp x4, x5, [x1, #32]",
    "stp x6, x7, [x1, #48]",
    "stp x8, x9, [x1, #64]",
    "stp x10, x11, [x1, #80]",
    "stp x12, x13, [x1, #96]",
    "stp x14, x15, [x1, #112]",
    "stp x16, x17, [x1, #128]",
    "stp x18, x19, [x1, #144]",
    "stp x20, x21, [x1, #160]",
    "stp x22, x23, [x1, #176]",
    "stp x24, x25, [x1, #192]",
    "stp x26, x27, [x1, #208]",
    "stp x28, x29, [x1, #224]",
    "mrs x9, sp_el0",
    "stp x30, x9, [x1, #240]",
    "mrs x10, elr_el1",
    "mrs x11, spsr_el1",
    "stp x10, x11, [x1, #256]",
    "mrs x10, esr_el1",
    "mrs x11, far_el1",
    "stp x10, x11, [x1, #272]",
    // Restore kernel callee-saved registers and return to run_el0 caller
    "ldp x19, x20, [sp, #0]",
    "ldp x21, x22, [sp, #16]",
    "ldp x23, x24, [sp, #32]",
    "ldp x25, x26, [sp, #48]",
    "ldp x27, x28, [sp, #64]",
    "ldp x29, x30, [sp, #80]",
    "add sp, sp, #112",
    "ret",

    "el1_sync_trap:",
    "mrs x0, esr_el1",
    "mrs x1, elr_el1",
    "mrs x2, far_el1",
    "bl rust_el1_fault",
    "1: wfi",
    "b 1b",

    "el1_irq_trap:",
    "mrs x0, esr_el1",
    "mrs x1, elr_el1",
    "mrs x2, far_el1",
    "bl rust_el1_fault",
    "1: wfi",
    "b 1b",
);

unsafe extern "C" {
    static vector_table: u8;
    fn run_el0_asm(tf: *mut TrapFrame);
}

pub fn init() {
    let vbar = &raw const vector_table as u64;
    write_vbar_el1(vbar);
    isb();
}

pub fn run_el0(tf: &mut TrapFrame) {
    unsafe { run_el0_asm(tf as *mut TrapFrame) }
}

#[unsafe(no_mangle)]
extern "C" fn rust_el1_fault(esr: u64, elr: u64, far: u64) {
    put_str("\n[ARM64 EL1 FAULT] ESR=");
    put_hex(esr);
    put_str(" ELR=");
    put_hex(elr);
    put_str(" FAR=");
    put_hex(far);
    put_str("\n");
    psci_system_off();
}
