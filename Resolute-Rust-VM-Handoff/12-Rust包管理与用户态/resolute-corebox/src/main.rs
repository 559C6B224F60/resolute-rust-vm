// SPDX-License-Identifier: MIT
#![no_std]
#![no_main]

use core::arch::global_asm;
use resolute_os_rt::*;

#[cfg(target_arch = "x86_64")]
global_asm!(
    ".section .text.entry,\"ax\",@progbits",
    ".global _start",
    "_start:",
    "mov rdi, rsp",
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
unsafe extern "C" fn entry_main(stack: *const usize) -> ! {
    let (argv_ptr, argc, envp_ptr, envc) = parse_stack(stack);
    let mut arg_slices: [&[u8]; 64] = [b""; 64];
    let n = argc.min(64);
    for i in 0..n {
        let p = unsafe { *argv_ptr.add(i) } as *const u8;
        if !p.is_null() {
            arg_slices[i] = unsafe { cstr_slice(p) };
        }
    }
    let envp = unsafe { core::slice::from_raw_parts(envp_ptr as *const *const u8, envc) };

    let base = if n > 0 { basename(arg_slices[0]) } else { b"corebox" };
    let (applet, args) = if base == b"corebox" || base == b"resolute-corebox" {
        if n < 2 {
            write_str(
                1,
                b"resolute-corebox v0.9 (no_std Rust)\napplets: cat chmod cp echo env false grep head ln ls mkdir mv printf ps pwd rm sync tail test true uname vm-status wc\n",
            );
            sys_exit(0);
        }
        (arg_slices[1], &arg_slices[2..n])
    } else {
        (base, &arg_slices[1..n])
    };

    let code = match applets::dispatch_applet(applet, args, envp) {
        Some(c) => c,
        None => {
            write_str(2, b"corebox: unknown applet: ");
            write_str(2, applet);
            write_str(2, b"\n");
            127
        }
    };
    sys_exit(code as usize)
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    write_str(2, b"resolute-corebox: panic\n");
    sys_exit(125)
}
