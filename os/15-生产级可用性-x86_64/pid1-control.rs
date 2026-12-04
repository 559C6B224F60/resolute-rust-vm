// SPDX-License-Identifier: MIT
use core::{
    ffi::CStr,
    sync::atomic::{AtomicBool, Ordering},
};
use resolute_os_rt::{
    cstr_slice, sys_kill, sys_nanosleep, sys_waitpid, wait_exit_code, write_str, write_u64,
};

use super::{addr, call, console, nr, report};

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn request_stop(_: i32) {
    STOP.store(true, Ordering::Relaxed);
}

#[unsafe(naked)]
extern "C" fn restore_signal() -> ! {
    core::arch::naked_asm!("mov rax, 15", "syscall", "ud2");
}

pub fn prepare() {
    let action = [
        request_stop as *const () as usize,
        0x04000000,
        restore_signal as *const () as usize,
        0,
    ];
    call(13, [10, action.as_ptr() as usize, 0, 8, 0, 0]);
}

pub fn stopping() -> bool {
    STOP.load(Ordering::Relaxed)
}

pub fn setting<'a>(inherited: &'a [usize], key: &[u8]) -> Option<&'a [u8]> {
    inherited
        .iter()
        .find_map(|&p| unsafe { cstr_slice(p as *const u8) }.strip_prefix(key))
}

pub fn run(inherited: &[usize], tiny: bool, pure: bool) -> Option<usize> {
    let hex = setting(inherited, b"RESOLUTE_RUN=")?;
    let mut command = [0u8; 1501];
    if !hex.len().is_multiple_of(2) || hex.len() / 2 >= command.len() {
        return Some(125);
    }
    for (i, pair) in hex.chunks_exact(2).enumerate() {
        let nibble = |b: u8| char::from(b).to_digit(16).map(|n| n as u8);
        let (Some(hi), Some(lo)) = (nibble(pair[0]), nibble(pair[1])) else {
            return Some(125);
        };
        command[i] = hi << 4 | lo;
        if command[i] == 0 {
            return Some(125);
        }
    }
    let shell = if pure {
        c"/usr/local/sbin/resolute-rescue"
    } else {
        c"/usr/local/bin/yash3"
    };
    let shell_env = if pure {
        c"SHELL=/usr/local/sbin/resolute-rescue"
    } else {
        c"SHELL=/usr/local/bin/yash3"
    };
    let (_, code) = console(
        &[addr(shell), addr(c"-c"), command.as_ptr() as usize, 0, 0],
        shell_env,
        c"PS1=resolute# ",
        inherited,
        tiny,
    );
    Some(code)
}

pub fn result(inherited: &[usize], code: usize) {
    if let Some(id) = setting(inherited, b"RESOLUTE_RUN_ID=") {
        write_str(1, b"\nRESOLUTE-RUN ");
        write_str(1, id);
        write_str(1, b" ");
        write_u64(1, code as u64);
        write_str(1, b"\n");
    }
}

fn execute(program: &CStr, args: &[usize], inherited: &[usize]) -> usize {
    let pid = call(nr::CLONE, [17, 0, 0, 0, 0, 0]);
    if pid == 0 {
        let mut env = [0; 24];
        let mut count = 0;
        for &value in inherited.iter().take(16) {
            env[count] = value;
            count += 1;
        }
        for value in super::DEFAULT_ENV {
            env[count] = addr(value);
            count += 1;
        }
        call(
            nr::EXECVE,
            [
                addr(program),
                args.as_ptr() as usize,
                env.as_ptr() as usize,
                0,
                0,
                0,
            ],
        );
        super::exit(127);
    }
    if pid < 0 {
        return 125;
    }
    let mut status = 0;
    loop {
        match sys_waitpid(pid, &mut status) {
            -4 => continue,
            n if n == pid => return wait_exit_code(status) as usize,
            _ => return 125,
        }
    }
}

pub fn services(operation: &CStr, inherited: &[usize]) {
    const SERVICE: &CStr = c"/usr/bin/vm-service";
    let status = execute(SERVICE, &[addr(SERVICE), addr(operation), 0], inherited);
    if status != 0 {
        write_str(2, b"vm-init: vm-service ");
        write_str(2, operation.to_bytes());
        write_str(2, b" exited ");
        write_u64(2, status as u64);
        write_str(2, b"\n");
    }
}

pub fn mount_data(inherited: &[usize]) -> bool {
    let disk = c"/dev/vdb";
    let fd = call(nr::OPENAT, [(-100isize) as usize, addr(disk), 0, 0, 0, 0]);
    if fd < 0 {
        return false;
    }
    let fd = fd as usize;
    call(
        nr::MKDIRAT,
        [(-100isize) as usize, addr(c"/data"), 0o755, 0, 0, 0],
    );
    let mount = || {
        call(
            nr::MOUNT,
            [addr(disk), addr(c"/data"), addr(c"ext2"), 0, 0, 0],
        )
    };
    let first = mount();
    if first == 0 {
        call(nr::CLOSE, [fd, 0, 0, 0, 0, 0]);
        return true;
    }
    if setting(inherited, b"RESOLUTE_INIT_DATA_DISK=") != Some(b"1") {
        call(nr::CLOSE, [fd, 0, 0, 0, 0, 0]);
        report(b"mount /data", first);
        return false;
    }
    let mut buffer = [0u8; 16384];
    let mut total = 0;
    let blank = loop {
        let bytes = resolute_os_rt::sys_read(fd, &mut buffer);
        if bytes == -4 {
            continue;
        }
        if bytes == 0 {
            break total != 0;
        }
        if bytes < 0 || buffer[..bytes as usize].iter().any(|&b| b != 0) {
            break false;
        }
        total += bytes;
    };
    call(nr::CLOSE, [fd, 0, 0, 0, 0, 0]);
    if !blank {
        write_str(
            2,
            b"vm-init: /dev/vdb contains data or cannot be read; format skipped\n",
        );
        return false;
    }
    const MKE2FS: &CStr = c"/usr/sbin/mke2fs";
    let args = [
        addr(MKE2FS),
        addr(c"-q"),
        addr(c"-F"),
        addr(c"-t"),
        addr(c"ext2"),
        addr(c"-b"),
        addr(c"4096"),
        addr(c"-O"),
        addr(c"none,filetype,sparse_super,large_file"),
        addr(disk),
        0,
    ];
    if execute(MKE2FS, &args, inherited) != 0 {
        write_str(2, b"vm-init: mke2fs failed for /dev/vdb\n");
        return false;
    }
    let rc = mount();
    if rc < 0 {
        report(b"mount /data", rc);
    }
    rc == 0
}

pub fn shutdown(mounted: bool, compat: bool, inherited: &[usize]) {
    if compat {
        services(c"shutdown", inherited);
    }
    // Kill(-1) excludes the calling process and PID 1. Reap adopted children
    // during the grace period so exited process groups do not exhaust it.
    if sys_kill(-1, 15) == 0 {
        for _ in 0..20 {
            if !reap() {
                break;
            }
            sys_nanosleep(0, 100_000_000);
        }
        sys_kill(-1, 9);
        for _ in 0..10 {
            if !reap() {
                break;
            }
            sys_nanosleep(0, 50_000_000);
        }
    }
    call(nr::SYNC, [0; 6]);
    if mounted {
        let rc = call(nr::UMOUNT2, [addr(c"/data"), 0, 0, 0, 0, 0]);
        if rc < 0 {
            report(b"umount /data", rc);
        }
    }
    call(nr::SYNC, [0; 6]);
}

fn reap() -> bool {
    let mut status = 0i32;
    loop {
        let pid = call(
            nr::WAIT4,
            [usize::MAX, &mut status as *mut _ as usize, 1, 0, 0, 0],
        );
        if pid <= 0 {
            return pid == 0;
        }
    }
}
