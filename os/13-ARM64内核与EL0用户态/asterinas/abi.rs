#![no_std]
#![no_main]

use core::arch::{asm, naked_asm};

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn close(fd: i32) -> i32;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    finish(2, b"ARM64-ABI-FAIL panic\n")
}

#[unsafe(no_mangle)]
#[unsafe(naked)]
pub unsafe extern "C" fn _start() -> ! {
    naked_asm!("bl {entry}", "brk #0", entry = sym entry);
}

extern "C" fn entry() -> ! {
    let tp: usize;
    unsafe { asm!("mrs {tp}, tpidr_el0", tp = out(reg) tp, options(nostack, nomem)); }
    let errno = unsafe { __errno_location() };
    if tp == 0 || errno.is_null() {
        finish(2, b"ARM64-ABI-FAIL TLS unavailable\n");
    }
    unsafe { errno.write_volatile(0); }
    if unsafe { close(-1) != -1 || errno.read_volatile() != 9 } {
        finish(2, b"ARM64-ABI-FAIL errno\n");
    }
    finish(0, b"ARM64-ABI-PASS glibc interpreter, TPIDR_EL0, TLS errno and close syscall\n")
}

fn finish(status: usize, message: &[u8]) -> ! {
    unsafe {
        asm!("svc #0", in("x8") 64usize, inlateout("x0") 1usize => _,
             in("x1") message.as_ptr(), in("x2") message.len());
        asm!("svc #0", "brk #0", in("x8") 94usize, in("x0") status, options(noreturn));
    }
}
