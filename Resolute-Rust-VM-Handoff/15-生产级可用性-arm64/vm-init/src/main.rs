// SPDX-License-Identifier: MIT
#![no_main]
#![no_std]

use core::{
    ffi::CStr,
    slice,
};
use resolute_os_rt::{cstr_slice, nr, sys_execve, sys_fork, sys_waitpid, syscall6, write_i64, write_str};

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    ".section .text.entry,\"ax\",@progbits",
    ".global _start",
    "_start:",
    "mov rdi, rsp",
    "and rsp, -16",
    "call start",
    "ud2"
);

#[cfg(target_arch = "aarch64")]
#[unsafe(naked)]
#[unsafe(link_section = ".text.entry")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn _start() -> ! {
    core::arch::naked_asm!(
        "mov x0, sp",
        "and sp, x0, #-16",
        "bl {start}",
        "brk #0",
        start = sym start,
    )
}

fn call(n: usize, args: [usize; 6]) -> isize {
    unsafe { syscall6(n, args[0], args[1], args[2], args[3], args[4], args[5]) }
}

fn addr(s: &CStr) -> usize {
    s.as_ptr() as usize
}

fn exit(code: usize) -> ! {
    call(nr::EXIT, [code, 0, 0, 0, 0, 0]);
    loop {
        core::hint::spin_loop()
    }
}

fn line(s: &[u8]) {
    write_str(1, s);
    write_str(1, b"\n");
}

fn report(label: &[u8], errno: isize) {
    write_str(2, label);
    write_str(2, b": errno ");
    write_i64(2, errno as i64);
    write_str(2, b"\n");
}

fn file(path: &CStr, buf: &mut [u8]) -> usize {
    let fd = call(nr::OPENAT, [(-100isize) as usize, addr(path), 0, 0, 0, 0]);
    if fd < 0 {
        return 0;
    }
    let mut used = 0;
    while used < buf.len() {
        let n = call(
            nr::READ,
            [
                fd as usize,
                buf[used..].as_mut_ptr() as usize,
                buf.len() - used,
                0,
                0,
                0,
            ],
        );
        if n == -4 {
            continue;
        }
        if n <= 0 {
            break;
        }
        used += n as usize;
    }
    call(nr::CLOSE, [fd as usize, 0, 0, 0, 0, 0]);
    used
}

fn mem_total_kb() -> Option<u64> {
    let mut buf = [0; 4096];
    let n = file(c"/proc/meminfo", &mut buf);
    buf[..n].split(|&b| b == b'\n').find_map(|row| {
        let val = row
            .strip_prefix(b"MemTotal:")?
            .split(|b| b.is_ascii_whitespace())
            .find(|x| !x.is_empty())?;
        core::str::from_utf8(val).ok()?.parse::<u64>().ok()
    })
}

fn small() -> bool {
    mem_total_kb().is_some_and(|kb| kb <= 96 * 1024)
}

fn ultra_low_ram() -> bool {
    mem_total_kb().is_some_and(|kb| kb < 24 * 1024)
}

fn status(execfn: Option<&CStr>) {
    line(b"Asterinas 0.19.0 / Resolute VM v0.9");
    if let Some(path) = execfn {
        write_str(1, b"AT_EXECFN: ");
        line(path.to_bytes());
    }
    let mut buf = [0; 4096];
    for path in [c"/etc/os-release", c"/proc/meminfo"] {
        let n = file(path, &mut buf);
        for row in buf[..n].split(|&b| b == b'\n') {
            if [b"PRETTY_NAME=".as_slice(), b"MemTotal:", b"MemAvailable:"]
                .iter()
                .any(|prefix| row.starts_with(prefix))
            {
                line(row);
            }
        }
    }
}

fn setup() {
    for (kind, at) in [
        (c"proc", c"/proc"),
        (c"sysfs", c"/sys"),
        (c"devpts", c"/dev/pts"),
        (c"tmpfs", c"/run"),
    ] {
        let rc = call(nr::MKDIRAT, [(-100isize) as usize, addr(at), 0o755, 0, 0, 0]);
        if rc < 0 && rc != -17 {
            report(at.to_bytes(), rc);
        }
        let rc = call(nr::MOUNT, [addr(kind), addr(at), addr(kind), 0, 0, 0]);
        if rc < 0 && rc != -16 {
            report(at.to_bytes(), rc);
        }
    }
    let rc = call(
        nr::SYMLINKAT,
        [addr(c"pts/ptmx"), (-100isize) as usize, addr(c"/dev/ptmx"), 0, 0, 0],
    );
    if rc < 0 && rc != -17 {
        report(b"/dev/ptmx", rc);
    }
    let rc = call(
        nr::FCHMODAT,
        [(-100isize) as usize, addr(c"/dev/pts/ptmx"), 0o666, 0, 0, 0],
    );
    if rc < 0 {
        report(b"ptmx", rc);
    }
    if call(nr::CHDIR, [addr(c"/root"), 0, 0, 0, 0, 0]) < 0 {
        call(nr::CHDIR, [addr(c"/"), 0, 0, 0, 0, 0]);
    }
}

fn maintenance(action: &CStr, initialize_data: bool) {
    let program = c"/usr/local/sbin/vm-maint";
    let args = [addr(program), addr(action), 0];
    let env = [if initialize_data { addr(c"VM_INIT_DATA_DISK=1") } else { 0 }, 0];
    let pid = sys_fork();
    if pid == 0 {
        sys_execve(program.as_ptr().cast(), args.as_ptr(), env.as_ptr());
        exit(127);
    }
    if pid < 0 {
        report(b"vm-maint", pid);
        return;
    }
    let mut status = 0;
    loop {
        match sys_waitpid(pid, &mut status) {
            -4 => continue,
            err if err < 0 => report(b"vm-maint", err),
            _ if status != 0 => line(b"vm-maint reported a configuration error."),
            _ => {}
        }
        break;
    }
}

const DEFAULT_ENV: [&CStr; 6] = [
    c"HOME=/root",
    c"USER=root",
    c"LOGNAME=root",
    c"PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
    c"TERM=xterm",
    c"LANG=C.UTF-8",
];

fn launch(args: &[usize; 5], shell_env: &CStr, ps1: &CStr, inherited: &[usize], tiny: bool) -> isize {
    let cap = inherited.len() + DEFAULT_ENV.len() + 4;
    let page = call(
        nr::MMAP,
        [0, cap * size_of::<usize>(), 3, 0x22, usize::MAX, 0],
    );
    if page < 0 {
        return page;
    }
    let env = unsafe { slice::from_raw_parts_mut(page as *mut usize, cap) };
    let mut count = 0;
    for &entry in inherited {
        let bytes = unsafe { CStr::from_ptr(entry as *const _) }.to_bytes();
        let key = bytes.split(|&b| b == b'=').next().unwrap_or(bytes);
        if key == b"SHELL"
            || key == b"PS1"
            || (tiny && key == b"RESOLUTE_SMALL_VM")
            || DEFAULT_ENV
                .iter()
                .any(|v| v.to_bytes().split(|&b| b == b'=').next() == Some(key))
        {
            continue;
        }
        env[count] = entry;
        count += 1;
    }
    for s in DEFAULT_ENV.into_iter().chain([shell_env, ps1]) {
        env[count] = addr(s);
        count += 1;
    }
    if tiny {
        env[count] = addr(c"RESOLUTE_SMALL_VM=1");
    }
    call(nr::SETSID, [0; 6]);
    call(nr::IOCTL, [0, 0x540e, 0, 0, 0, 0]);
    call(
        nr::EXECVE,
        [
            args[0],
            args.as_ptr() as usize,
            env.as_ptr() as usize,
            0,
            0,
            0,
        ],
    )
}

fn console(args: &[usize; 5], shell: &CStr, ps1: &CStr, inherited: &[usize], tiny: bool) -> bool {
    let mut ends = [0i32; 2];
    let rc = call(
        nr::PIPE2,
        [ends.as_mut_ptr() as usize, 0o2000000, 0, 0, 0, 0],
    );
    if rc < 0 {
        report(b"pipe2", rc);
        return false;
    }
    let pid = call(nr::CLONE, [17, 0, 0, 0, 0, 0]);
    if pid == 0 {
        call(nr::CLOSE, [ends[0] as usize, 0, 0, 0, 0, 0]);
        let err = launch(args, shell, ps1, inherited, tiny);
        report(shell.to_bytes(), err);
        write_str(ends[1] as usize, b"!");
        exit(127);
    }
    call(nr::CLOSE, [ends[1] as usize, 0, 0, 0, 0, 0]);
    let mut failed = 0u8;
    if pid > 0 {
        loop {
            let n = call(
                nr::READ,
                [ends[0] as usize, &mut failed as *mut _ as usize, 1, 0, 0, 0],
            );
            if n != -4 {
                break;
            }
        }
    }
    call(nr::CLOSE, [ends[0] as usize, 0, 0, 0, 0, 0]);
    if pid < 0 {
        report(b"clone", pid);
        return false;
    }
    loop {
        let mut status = 0i32;
        let reaped = call(
            nr::WAIT4,
            [usize::MAX, &mut status as *mut _ as usize, 0, 0, 0, 0],
        );
        if reaped == pid {
            return failed == 0 && status & 127 == 0;
        }
        if reaped < 0 && reaped != -4 {
            report(b"wait4", reaped);
            return false;
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn start(stack: *const usize) -> ! {
    let argc = unsafe { *stack };
    let argv = unsafe { slice::from_raw_parts(stack.add(1), argc) };
    let env = unsafe { stack.add(argc + 2) };
    let mut len = 0;
    while unsafe { *env.add(len) } != 0 {
        len += 1;
    }
    let inherited = unsafe { slice::from_raw_parts(env, len) };
    let mut aux = unsafe { env.add(len + 1) };
    let mut execfn = None;
    while unsafe { *aux } != 0 {
        if unsafe { *aux } == 31 && unsafe { *aux.add(1) } != 0 {
            execfn = Some(unsafe { CStr::from_ptr(*aux.add(1) as *const _) });
        }
        aux = unsafe { aux.add(2) };
    }
    let arg = |i| {
        argv.get(i)
            .map(|&p: &usize| unsafe { cstr_slice(p as *const u8) })
    };
    if arg(1) == Some(b"--status")
        || arg(0).and_then(|v| v.rsplit(|&b| b == b'/').next()) == Some(b"vm-status")
    {
        status(execfn);
        exit(0);
    }
    if call(nr::GETPID, [0; 6]) != 1 {
        write_str(2, b"Use vm-status to inspect the VM.\n");
        exit(2);
    }
    setup();
    let initialize_data = inherited.iter().any(|&p| {
        (unsafe { cstr_slice(p as *const u8) }) == b"VM_INIT_DATA_DISK=1"
    });
    maintenance(c"boot", initialize_data);
    let tiny = small();
    let ultra_low = ultra_low_ram();
    let prefer_pure_rescue = cfg!(feature = "pure-shell") || inherited.iter().any(|&p| {
        let s = unsafe { cstr_slice(p as *const u8) }; s == b"RESOLUTE_PURE_RESCUE=1"
    });
    line(b"Ubuntu Base 26.04 | Asterinas Rust kernel | persistent root disk");
    if ultra_low || prefer_pure_rescue {
        line(b"Pure-Rust ultra-low-RAM shell (resolute-rescue). Type vm-status for memory, or exit to shut down.");
    } else {
        line(b"Rust shell (yash). Type vm-status for memory, or exit to shut down.");
    }
    let mut candidates = [
        (
            c"/usr/local/bin/yash3",
            c"SHELL=/usr/local/bin/yash3",
            [addr(c"--rcfile=/etc/resolute-shellrc"), addr(c"-i"), 0],
        ),
        (
            c"/usr/local/sbin/resolute-rescue",
            c"SHELL=/usr/local/sbin/resolute-rescue",
            [addr(c"-i"), 0, 0],
        ),
        (c"/bin/dash", c"SHELL=/bin/dash", [addr(c"-i"), 0, 0]),
        (
            c"/bin/bash",
            c"SHELL=/bin/bash",
            [addr(c"--noprofile"), addr(c"--norc"), addr(c"-i")],
        ),
    ];
    if ultra_low || prefer_pure_rescue {
        candidates.swap(0, 1);
    } else {
        // Keep /bin/dash before resolute-rescue on mixed Ubuntu compatibility disks
        // unless ultra_low or RESOLUTE_PURE_RESCUE=1 is active; pure-Rust disks
        // omit dash/bash so resolute-rescue runs automatically.
        candidates.swap(1, 2);
        candidates.swap(2, 3);
    }
    for (i, (path, shell_env, options)) in candidates.into_iter().enumerate() {
        let ps1 = if i == 0 { c"PS1=resolute# " } else { c"PS1=resolute-recovery# " };
        if i > 0 {
            write_str(2, b"Recovery console: ");
            write_str(2, path.to_bytes());
            write_str(2, b". Restore the Rust shell, then type exit.\n");
        }
        if console(
            &[addr(path), options[0], options[1], options[2], 0],
            shell_env,
            ps1,
            inherited,
            tiny,
        ) {
            break;
        }
    }
    maintenance(c"shutdown", false);
    line(b"Syncing virtual disks. Powering off.");
    call(nr::SYNC, [0; 6]);
    let rc = call(nr::REBOOT, [0xfee1dead, 672274793, 0x4321fedc, 0, 0, 0]);
    report(b"Poweroff returned", rc);
    let delay = [60i64, 0];
    loop {
        core::hint::spin_loop();
        call(nr::NANOSLEEP, [delay.as_ptr() as usize, 0, 0, 0, 0, 0]);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    write_str(2, b"vm-init: internal error\n");
    exit(125)
}
