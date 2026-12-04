#![no_std]

use core::arch::naked_asm;

// Linux userspace looks up these names through AT_SYSINFO_EHDR. The probe uses
// the ordinary kernel syscalls so the vDSO does not depend on Linux vvar layout.
#[unsafe(no_mangle)]
#[unsafe(naked)]
pub extern "C" fn __kernel_clock_gettime(_: i32, _: *mut u8) -> i64 {
    naked_asm!("mov x8, #113", "svc #0", "ret");
}

#[unsafe(no_mangle)]
#[unsafe(naked)]
pub extern "C" fn __kernel_clock_getres(_: i32, _: *mut u8) -> i64 {
    naked_asm!("mov x8, #114", "svc #0", "ret");
}

#[unsafe(no_mangle)]
#[unsafe(naked)]
pub extern "C" fn __kernel_gettimeofday(_: *mut u8, _: *mut u8) -> i64 {
    naked_asm!("mov x8, #169", "svc #0", "ret");
}

#[unsafe(no_mangle)]
#[unsafe(naked)]
pub extern "C" fn __kernel_rt_sigreturn() -> ! {
    naked_asm!("mov x8, #139", "svc #0", "brk #0");
}
