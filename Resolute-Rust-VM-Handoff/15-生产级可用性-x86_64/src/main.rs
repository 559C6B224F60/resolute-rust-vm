// SPDX-License-Identifier: MIT
#![no_std]
#![no_main]

extern crate alloc;

mod bridge;
mod fetch;
mod guest;
mod service;
mod terminal;
mod vi;

use alloc::{format, vec::Vec};
use resolute_nostd_core::mmap_alloc::MmapAllocator;
use resolute_os_rt::{basename, cstr_slice, parse_stack, sys_exit, write_str};

#[global_allocator]
static ALLOC: MmapAllocator<{ 16 * 1024 * 1024 }> = MmapAllocator;

#[unsafe(naked)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.entry")]
unsafe extern "C" fn _start() -> ! {
    core::arch::naked_asm!("mov rdi, rsp", "and rsp, -16", "call {}", "ud2", sym entry)
}

extern "C" fn entry(stack: *const usize) -> ! {
    let (argv, argc, env, envc) = parse_stack(stack);
    let args: Vec<&[u8]> = (0..argc)
        .map(|i| unsafe { cstr_slice(*argv.add(i) as _) })
        .collect();
    let name = basename(args.first().copied().unwrap_or(b""));
    let args = args.get(1..).unwrap_or_default();
    let environ = guest::Env {
        ptr: env,
        len: envc,
    };
    let result = match name {
        b"vm-share" => bridge::run(args, environ),
        b"vi" => vi::run(args),
        b"fetch" | b"wget" => fetch::run(args, environ),
        b"apt" => guest::apt(args, environ),
        b"vm-doctor" | b"vm-top" => guest::doctor(name, args, environ),
        b"tty-resize" => terminal::resize(args),
        b"vm-service" => service::run(args, environ),
        b"poweroff" => service::poweroff(),
        _ => Err("unknown command"),
    };
    match result {
        Ok(status) => sys_exit(status),
        Err(error) => {
            write_str(2, name);
            write_str(2, format!(": {error}\n").as_bytes());
            sys_exit(1)
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    write_str(
        2,
        b"resolute-x86-ux: resource exhausted or internal error\n",
    );
    sys_exit(125)
}
