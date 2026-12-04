// SPDX-License-Identifier: MIT
#![no_std]
#![no_main]
#![feature(stdarch_arm_hints)]

mod block;
mod console;
mod elf;
mod ext2;
mod fdt;
mod hal;
mod mmu;
mod net;
mod proc;
mod random;
mod trap;
mod virtio_net;

use console::{put_str, put_u64};
use hal::psci_system_off;

unsafe extern "C" {
    static mut __bss_start: u8;
    static mut __bss_end: u8;
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.entry")]
pub extern "C" fn firmware_main() -> ! {
    unsafe {
        let start = &raw mut __bss_start;
        let end = &raw mut __bss_end;
        let len = end.offset_from(start) as usize;
        core::ptr::write_bytes(start, 0, len);
    }

    console::uart_init();
    put_str("Resolute Rust ARM64 Kernel v0.2 (EL1->EL0 + Writable ext2)\n");

    let ram_size = fdt::boot_ram_size();
    let effective_ram = if ram_size >= 8 * 1024 * 1024 {
        ram_size
    } else {
        8 * 1024 * 1024
    };
    put_str("[arm64] RAM: ");
    put_u64(effective_ram >> 20);
    put_str(" MiB\n");

    proc::set_total_ram(effective_ram);
    mmu::init(effective_ram);
    trap::init();
    proc::init_clock();
    random::init();

    let Some(sectors) = block::init() else {
        put_str("[arm64] FATAL: VirtIO-MMIO block device not found\n");
        psci_system_off();
    };
    put_str("[arm64] VirtIO block: ");
    put_u64(sectors);
    put_str(" sectors\n");

    if net::init() {
        put_str("[arm64] VirtIO-net IPv4 ready (10.0.2.15/24)\n");
    }

    if !ext2::init() {
        put_str("[arm64] FATAL: ext2 superblock invalid\n");
        psci_system_off();
    }
    put_str("[arm64] ext2 rootfs mounted\n");

    if !proc::spawn_init() {
        put_str("[arm64] FATAL: failed to load EL0 /sbin/init\n");
        psci_system_off();
    }
    put_str("[arm64] entering EL0 /sbin/init...\n");
    proc::run_scheduler();
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    put_str("\n[arm64] kernel panic\n");
    psci_system_off();
}
