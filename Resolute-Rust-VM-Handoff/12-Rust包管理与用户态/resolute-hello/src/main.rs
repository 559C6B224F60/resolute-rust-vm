// SPDX-License-Identifier: MIT
#![no_std]
#![no_main]

use core::arch::global_asm;
use resolute_os_rt::{sys_exit, write_str};

#[cfg(target_arch = "x86_64")]
global_asm!(
    ".section .text.entry,\"ax\",@progbits",
    ".global _start",
    "_start:",
    "and rsp, -16",
    "call entry_main",
    "ud2",
);

#[cfg(target_arch = "aarch64")]
global_asm!(
    ".section .text.entry,\"ax\",@progbits",
    ".global _start",
    "_start:",
    "mov x0, sp",
    "and sp, x0, #-16",
    "bl entry_main",
    "brk #0",
);

#[unsafe(no_mangle)]
extern "C" fn entry_main() -> ! {
    write_str(1, b"Hello, world!\n");
    sys_exit(0)
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    sys_exit(1)
}
