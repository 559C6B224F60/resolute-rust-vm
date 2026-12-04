// SPDX-License-Identifier: MIT
use core::{arch::naked_asm, sync::atomic::{AtomicU32, Ordering}};
use resolute_os_rt::syscall6;

pub const NUMBERS: [usize; 2] = [2, 15];
const SA_RESTORER: usize = 0x0400_0000;
static PENDING: AtomicU32 = AtomicU32::new(0);

#[cfg(target_arch = "x86_64")]
const RT_SIGACTION: usize = 13;
#[cfg(target_arch = "aarch64")]
const RT_SIGACTION: usize = 134;

#[cfg(target_arch = "x86_64")]
#[unsafe(naked)]
unsafe extern "C" fn restore() -> ! {
    naked_asm!("mov eax, 15", "syscall", "ud2");
}

#[cfg(target_arch = "aarch64")]
#[unsafe(naked)]
unsafe extern "C" fn restore() -> ! {
    naked_asm!("mov x8, #139", "svc #0", "brk #0");
}

extern "C" fn receive(signal: usize) {
    PENDING.fetch_or(1 << signal, Ordering::Relaxed);
}

pub fn interrupt() {
    receive(NUMBERS[0]);
}

pub fn pending() -> bool {
    PENDING.load(Ordering::Relaxed) != 0
}

pub fn take() -> u32 {
    PENDING.swap(0, Ordering::Relaxed)
}

pub fn set(signal: usize, action: &[u8]) -> bool {
    let (handler, flags, restorer) = match action {
        b"-" => (0, 0, 0),
        b"" => (1, 0, 0),
        _ => (receive as *const () as usize, SA_RESTORER, restore as *const () as usize),
    };
    let disposition = [handler, flags, restorer, 0];
    unsafe { syscall6(RT_SIGACTION, signal, disposition.as_ptr() as usize, 0, 8, 0, 0) == 0 }
}
