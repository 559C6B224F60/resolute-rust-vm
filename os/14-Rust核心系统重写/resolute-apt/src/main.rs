// SPDX-License-Identifier: MIT
#![no_std]
#![no_main]

use core::panic::PanicInfo;
mod packages;
mod repository;
mod transport;

use resolute_nostd_core::hash::{Sha256, eq_hex};
use resolute_os_rt::{
    basename, cstr_slice, parse_stack, sys_execve, sys_exit, sys_fork, sys_mkdir,
    sys_waitpid, wait_exit_code, write_str,
};

use packages::{cmd_clean, cmd_install, cmd_policy, cmd_remove, cmd_search, cmd_show, cmd_upgrade};
use repository::{Staged, cmd_update};
use transport::fetch;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    sys_exit(100);
}

#[cfg(target_arch = "x86_64")]
#[unsafe(naked)]
#[unsafe(link_section = ".text.entry")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn _start() -> ! {
    core::arch::naked_asm!(
        "mov rdi, rsp",
        "and rsp, -16",
        "call {main}",
        "ud2",
        main = sym entry_main,
    );
}

#[cfg(target_arch = "aarch64")]
#[unsafe(naked)]
#[unsafe(link_section = ".text.entry")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn _start() -> ! {
    core::arch::naked_asm!(
        "mov x0, sp",
        "and sp, x0, #-16",
        "bl {main}",
        "brk #0",
        main = sym entry_main,
    );
}

extern "C" fn entry_main(sp: *const usize) -> ! {
    let (argv, argc, envp, _) = parse_stack(sp);
    sys_exit(entry(argc, argv, envp));
}

#[cfg(target_arch = "x86_64")]
const NATIVE_ARCH: &[u8] = b"amd64";
#[cfg(target_arch = "aarch64")]
const NATIVE_ARCH: &[u8] = b"arm64";

fn trim_ws(s: &[u8]) -> &[u8] {
    let mut a = 0;
    let mut b = s.len();
    while a < b && (s[a] == b' ' || s[a] == b'\t' || s[a] == b'\r' || s[a] == b'\n') { a += 1; }
    while b > a && (s[b - 1] == b' ' || s[b - 1] == b'\t' || s[b - 1] == b'\r' || s[b - 1] == b'\n') { b -= 1; }
    &s[a..b]
}

fn ensure_dir_p(path: &[u8]) {
    let mut buf = [0u8; 256];
    let n = path.len().min(255);
    buf[..n].copy_from_slice(&path[..n]);
    for i in 1..n {
        if buf[i] == b'/' {
            let _ = sys_mkdir(&buf[..i], 0o755);
        }
    }
    let _ = sys_mkdir(&buf[..n], 0o755);
}

fn run_dpkg(args: &[&[u8]], envp: *const usize) -> i32 {
    if args.is_empty() || args.len() > 16 || args.iter().any(|a| a.len() >= 256) {
        return 2;
    }
    let pid = sys_fork();
    if pid == 0 {
        let mut cbufs = [[0u8; 256]; 16];
        let mut ptrs = [0usize; 17];
        for (idx, &a) in args.iter().enumerate() {
            if idx >= 16 { break; }
            let n = a.len().min(255);
            cbufs[idx][..n].copy_from_slice(&a[..n]);
            cbufs[idx][n] = 0;
            ptrs[idx] = cbufs[idx].as_ptr() as usize;
        }
        let _ = sys_execve(cbufs[0].as_ptr(), ptrs.as_ptr(), envp);
        sys_exit(127);
    }
    if pid < 0 { return 1; }
    let mut st = 0i32;
    loop {
        match sys_waitpid(pid, &mut st) {
            -4 => continue,
            code if code < 0 => return 1,
            _ => return wait_exit_code(st),
        }
    }
}

fn cmd_helper(args: &[&[u8]]) -> usize {
    // apt-helper [-o ...] download-file <url> <dest> [SHA256:<hex>]
    let mut i = 0usize;
    let mut pos: [&[u8]; 4] = [b""; 4];
    let mut npos = 0usize;
    while i < args.len() {
        if args[i] == b"-o" && i + 1 < args.len() {
            i += 2;
            continue;
        }
        if args[i].starts_with(b"-") {
            i += 1;
            continue;
        }
        if npos < pos.len() {
            pos[npos] = args[i];
            npos += 1;
        }
        i += 1;
    }
    if npos < 3 || pos[0] != b"download-file" {
        write_str(2, b"E: Invalid apt-helper arguments\n");
        return 100;
    }
    download_to(pos[1], pos[2], (npos >= 4).then_some(pos[3]))
}

fn download_to(url: &[u8], dest: &[u8], hash: Option<&[u8]>) -> usize {
    let Some(staged) = Staged::new(dest, 0o644) else {
        write_str(2, b"E: Failed writing destination file\n");
        return 100;
    };
    let mut sha = Sha256::new();
    if fetch(url, 256 * 1024 * 1024, |data| {
        sha.update(data);
        staged.fd.write(data)
    }).is_none() {
        write_str(2, b"E: Failed to fetch ");
        write_str(2, url);
        write_str(2, b"\n");
        return 100;
    }
    if hash.is_some_and(|hash| !hash.strip_prefix(b"SHA256:").is_some_and(|hex| eq_hex(&sha.finalize(), hex))) {
        write_str(2, b"E: Hash Sum mismatch\n");
        return 100;
    }
    if staged.commit(dest).is_none() {
        write_str(2, b"E: Failed writing destination file\n");
        return 100;
    }
    0
}

fn entry(argc: usize, argv: *const usize, envp: *const usize) -> usize {
    let prog = basename(unsafe { cstr_slice(*argv as *const u8) });
    let mut args_buf: [&[u8]; 64] = [b""; 64];
    let mut n = 0usize;
    for i in 1..argc {
        if n < args_buf.len() {
            args_buf[n] = unsafe { cstr_slice(*argv.add(i) as *const u8) };
            n += 1;
        }
    }
    let args = &args_buf[..n];
    if prog.ends_with(b"apt-helper") {
        return cmd_helper(args);
    }
    if prog == b"fetch" {
        return match args {
            [url, dest] => download_to(url, dest, None),
            [url, dest, hash] => download_to(url, dest, Some(hash)),
            _ => {
                write_str(2, b"usage: fetch URL OUTPUT [SHA256:HEX]\n");
                2
            }
        };
    }

    let mut sourcelist: &[u8] = b"/etc/apt/sources.list";
    let mut sourceparts: &[u8] = b"/etc/apt/sources.list.d";
    let mut simulate = false;
    let mut names_only = false;
    let mut purge = false;
    let mut pos: [&[u8]; 32] = [b""; 32];
    let mut npos = 0usize;
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i];
        if a == b"-o" && i + 1 < args.len() {
            i += 1;
            if let Some(sl) = args[i].strip_prefix(b"Dir::Etc::sourcelist=") {
                sourcelist = sl;
            } else if let Some(parts) = args[i].strip_prefix(b"Dir::Etc::sourceparts=") {
                sourceparts = parts;
            }
        } else if a == b"-s" || a == b"--simulate" {
            simulate = true;
        } else if a == b"-n" || a == b"--names-only" {
            names_only = true;
        } else if a == b"--purge" {
            purge = true;
        } else if a == b"-y" || a == b"--yes" || a == b"-q" || a == b"--quiet" {
            // accepted
        } else if a.starts_with(b"-") {
            // skip unknown option
        } else if npos < pos.len() {
            pos[npos] = a;
            npos += 1;
        }
        i += 1;
    }

    if npos == 0 {
        write_str(1, b"resolute-apt 1.0.0 (zero-libc pure Rust)\n");
        return 0;
    }

    let operands = &pos[1..npos];
    match pos[0] {
        b"policy" if !operands.is_empty() => {
            return operands.iter().fold(0, |status, name| status.max(cmd_policy(name)));
        }
        b"search" => return cmd_search(operands, names_only),
        b"show" => return cmd_show(operands),
        _ => {}
    }
    if prog.ends_with(b"apt-cache") {
        write_str(2, b"E: Unsupported apt-cache command\n");
        return 100;
    }

    match pos[0] {
        b"update" => cmd_update(sourcelist, sourceparts),
        b"install" => cmd_install(operands, simulate, envp),
        b"upgrade" if operands.is_empty() => cmd_upgrade(simulate, envp),
        b"clean" if operands.is_empty() => cmd_clean(simulate),
        b"remove" | b"purge" => cmd_remove(operands, false, purge || pos[0] == b"purge", simulate, envp),
        b"autoremove" => cmd_remove(operands, true, purge, simulate, envp),
        _ => {
            write_str(2, b"E: Unsupported apt-get command\n");
            100
        }
    }
}
