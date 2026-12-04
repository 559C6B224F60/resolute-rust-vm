// SPDX-License-Identifier: MIT
#![no_std]

use core::arch::asm;
use core::ptr;

pub const AT_FDCWD: isize = -100;
pub const AT_REMOVEDIR: usize = 0x200;
pub const AT_SYMLINK_NOFOLLOW: usize = 0x100;

pub const O_RDONLY: usize = 0;
pub const O_WRONLY: usize = 1;
pub const O_RDWR: usize = 2;
pub const O_CREAT: usize = 0o100;
pub const O_EXCL: usize = 0o200;
pub const O_TRUNC: usize = 0o1000;
pub const O_APPEND: usize = 0o2000;
pub const O_DIRECTORY: usize = 0o200000;
pub const O_CLOEXEC: usize = 0o2000000;

pub const SEEK_SET: usize = 0;
pub const SEEK_CUR: usize = 1;
pub const SEEK_END: usize = 2;

pub const PROT_READ: usize = 1;
pub const PROT_WRITE: usize = 2;
pub const MAP_PRIVATE: usize = 0x02;
pub const MAP_ANONYMOUS: usize = 0x20;

pub const SIGCHLD: usize = 17;

pub const S_IFMT: u32 = 0o170000;
pub const S_IFDIR: u32 = 0o040000;
pub const S_IFREG: u32 = 0o100000;
pub const S_IFLNK: u32 = 0o120000;

#[cfg(target_arch = "x86_64")]
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Stat {
    pub st_dev: u64,
    pub st_ino: u64,
    pub st_nlink: u64,
    pub st_mode: u32,
    pub st_uid: u32,
    pub st_gid: u32,
    pub __pad0: u32,
    pub st_rdev: u64,
    pub st_size: i64,
    pub st_blksize: i64,
    pub st_blocks: i64,
    pub st_atime: i64,
    pub st_atime_nsec: i64,
    pub st_mtime: i64,
    pub st_mtime_nsec: i64,
    pub st_ctime: i64,
    pub st_ctime_nsec: i64,
    pub __unused: [i64; 3],
}

#[cfg(target_arch = "aarch64")]
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Stat {
    pub st_dev: u64,
    pub st_ino: u64,
    pub st_mode: u32,
    pub st_nlink: u32,
    pub st_uid: u32,
    pub st_gid: u32,
    pub st_rdev: u64,
    pub __pad1: u64,
    pub st_size: i64,
    pub st_blksize: i32,
    pub __pad2: i32,
    pub st_blocks: i64,
    pub st_atime: i64,
    pub st_atime_nsec: i64,
    pub st_mtime: i64,
    pub st_mtime_nsec: i64,
    pub st_ctime: i64,
    pub st_ctime_nsec: i64,
    pub __unused: [i32; 2],
}

#[repr(C)]
#[derive(Default)]
pub struct FsStat {
    pub kind: i64,
    pub block_size: i64,
    pub blocks: u64,
    pub blocks_free: u64,
    pub blocks_available: u64,
    pub files: u64,
    pub files_free: u64,
    pub fsid: [i32; 2],
    pub name_limit: i64,
    pub fragment_size: i64,
    pub flags: i64,
    pub spare: [i64; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct UtsName {
    pub sysname: [u8; 65],
    pub nodename: [u8; 65],
    pub release: [u8; 65],
    pub version: [u8; 65],
    pub machine: [u8; 65],
    pub domainname: [u8; 65],
}

impl Default for UtsName {
    fn default() -> Self {
        Self {
            sysname: [0; 65],
            nodename: [0; 65],
            release: [0; 65],
            version: [0; 65],
            machine: [0; 65],
            domainname: [0; 65],
        }
    }
}

#[cfg(target_arch = "x86_64")]
pub mod nr {
    pub const READ: usize = 0;
    pub const WRITE: usize = 1;
    pub const CLOSE: usize = 3;
    pub const FSTAT: usize = 5;
    pub const STATFS: usize = 137;
    pub const LSEEK: usize = 8;
    pub const MMAP: usize = 9;
    pub const MUNMAP: usize = 11;
    pub const IOCTL: usize = 16;
    pub const NANOSLEEP: usize = 35;
    pub const GETPID: usize = 39;
    pub const SOCKET: usize = 41;
    pub const CONNECT: usize = 42;
    pub const SETSOCKOPT: usize = 54;
    pub const CLONE: usize = 56;
    pub const EXECVE: usize = 59;
    pub const EXIT: usize = 60;
    pub const WAIT4: usize = 61;
    pub const FLOCK: usize = 73;
    pub const UNAME: usize = 63;
    pub const FSYNC: usize = 74;
    pub const FDATASYNC: usize = 75;
    pub const FADVISE64: usize = 221;
    pub const GETRANDOM: usize = 318;
    pub const FTRUNCATE: usize = 77;
    pub const GETCWD: usize = 79;
    pub const CHDIR: usize = 80;
    pub const UMASK: usize = 95;
    pub const GETUID: usize = 102;
    pub const GETGID: usize = 104;
    pub const SETUID: usize = 105;
    pub const SETGID: usize = 106;
    pub const GETEUID: usize = 107;
    pub const GETEGID: usize = 108;
    pub const GETPPID: usize = 110;
    pub const SETSID: usize = 112;
    pub const SETGROUPS: usize = 116;
    pub const KILL: usize = 62;
    pub const SYNC: usize = 162;
    pub const MOUNT: usize = 165;
    pub const UMOUNT2: usize = 166;
    pub const REBOOT: usize = 169;
    pub const SCHED_GETAFFINITY: usize = 204;
    pub const GETDENTS64: usize = 217;
    pub const CLOCK_GETTIME: usize = 228;
    pub const EXIT_GROUP: usize = 231;
    pub const OPENAT: usize = 257;
    pub const MKDIRAT: usize = 258;
    pub const NEWFSTATAT: usize = 262;
    pub const UNLINKAT: usize = 263;
    pub const RENAMEAT: usize = 264;
    pub const SYMLINKAT: usize = 266;
    pub const READLINKAT: usize = 267;
    pub const FCHMODAT: usize = 268;
    pub const UTIMENSAT: usize = 280;
    pub const DUP3: usize = 292;
    pub const PIPE2: usize = 293;
}

#[cfg(target_arch = "aarch64")]
pub mod nr {
    pub const GETCWD: usize = 17;
    pub const DUP3: usize = 24;
    pub const IOCTL: usize = 29;
    pub const MKDIRAT: usize = 34;
    pub const UNLINKAT: usize = 35;
    pub const SYMLINKAT: usize = 36;
    pub const UMOUNT2: usize = 39;
    pub const MOUNT: usize = 40;
    pub const FTRUNCATE: usize = 46;
    pub const CHDIR: usize = 49;
    pub const FCHMODAT: usize = 53;
    pub const OPENAT: usize = 56;
    pub const CLOSE: usize = 57;
    pub const PIPE2: usize = 59;
    pub const GETDENTS64: usize = 61;
    pub const LSEEK: usize = 62;
    pub const READ: usize = 63;
    pub const WRITE: usize = 64;
    pub const READLINKAT: usize = 78;
    pub const NEWFSTATAT: usize = 79;
    pub const FSTAT: usize = 80;
    pub const STATFS: usize = 43;
    pub const SYNC: usize = 81;
    pub const FSYNC: usize = 82;
    pub const FLOCK: usize = 32;
    pub const FDATASYNC: usize = 83;
    pub const FADVISE64: usize = 223;
    pub const GETRANDOM: usize = 278;
    pub const UTIMENSAT: usize = 88;
    pub const EXIT: usize = 93;
    pub const EXIT_GROUP: usize = 94;
    pub const NANOSLEEP: usize = 101;
    pub const CLOCK_GETTIME: usize = 113;
    pub const SCHED_GETAFFINITY: usize = 123;
    pub const KILL: usize = 129;
    pub const REBOOT: usize = 142;
    pub const SETGID: usize = 144;
    pub const SETUID: usize = 146;
    pub const SETSID: usize = 157;
    pub const SETGROUPS: usize = 159;
    pub const UNAME: usize = 160;
    pub const UMASK: usize = 166;
    pub const GETPID: usize = 172;
    pub const GETPPID: usize = 173;
    pub const GETUID: usize = 174;
    pub const GETEUID: usize = 175;
    pub const GETGID: usize = 176;
    pub const GETEGID: usize = 177;
    pub const SOCKET: usize = 198;
    pub const CONNECT: usize = 203;
    pub const SETSOCKOPT: usize = 208;
    pub const MUNMAP: usize = 215;
    pub const CLONE: usize = 220;
    pub const EXECVE: usize = 221;
    pub const MMAP: usize = 222;
    pub const WAIT4: usize = 260;
    pub const RENAMEAT: usize = 276;
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
pub unsafe fn syscall6(n: usize, a0: usize, a1: usize, a2: usize, a3: usize, a4: usize, a5: usize) -> isize {
    let ret: isize;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") n => ret,
            in("rdi") a0,
            in("rsi") a1,
            in("rdx") a2,
            in("r10") a3,
            in("r8") a4,
            in("r9") a5,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack)
        );
    }
    ret
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub unsafe fn syscall6(n: usize, a0: usize, a1: usize, a2: usize, a3: usize, a4: usize, a5: usize) -> isize {
    let ret: isize;
    unsafe {
        asm!(
            "svc #0",
            in("x8") n,
            inlateout("x0") a0 => ret,
            in("x1") a1,
            in("x2") a2,
            in("x3") a3,
            in("x4") a4,
            in("x5") a5,
            options(nostack)
        );
    }
    ret
}

#[inline(always)]
pub fn sys_getrandom(buf: &mut [u8]) -> isize {
    unsafe { syscall6(nr::GETRANDOM, buf.as_mut_ptr() as usize, buf.len(), 0, 0, 0, 0) }
}

pub fn sys_read(fd: usize, buf: &mut [u8]) -> isize {
    unsafe { syscall6(nr::READ, fd, buf.as_mut_ptr() as usize, buf.len(), 0, 0, 0) }
}

#[inline(always)]
pub fn sys_write(fd: usize, buf: &[u8]) -> isize {
    unsafe { syscall6(nr::WRITE, fd, buf.as_ptr() as usize, buf.len(), 0, 0, 0) }
}

pub fn write_all(fd: usize, mut data: &[u8]) -> isize {
    while !data.is_empty() {
        let n = sys_write(fd, data);
        if n == -4 {
            continue;
        }
        if n <= 0 {
            return if n < 0 { n } else { -5 };
        }
        data = &data[n as usize..];
    }
    0
}

pub fn write_str(fd: usize, s: &[u8]) {
    let _ = write_all(fd, s);
}

pub fn write_u64(fd: usize, mut n: u64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    write_str(fd, &buf[i..]);
}

pub fn write_i64(fd: usize, n: i64) {
    if n < 0 {
        write_str(fd, b"-");
        write_u64(fd, n.unsigned_abs());
    } else {
        write_u64(fd, n as u64);
    }
}

pub fn report_io_error(command: &[u8], path: &[u8], error: isize) {
    write_str(2, command);
    write_str(2, b": ");
    write_str(2, path);
    write_str(2, b": ");
    let message: &[u8] = match error {
        -1 => b"Operation not permitted",
        -2 => b"No such file or directory",
        -5 => b"Input/output error",
        -13 => b"Permission denied",
        -20 => b"Not a directory",
        -21 => b"Is a directory",
        -27 => b"File too large",
        -28 => b"No space left on device",
        -30 => b"Read-only file system",
        -32 => b"Broken pipe",
        -36 => b"File name too long",
        _ => {
            write_str(2, b"errno ");
            write_u64(2, error.unsigned_abs() as u64);
            b""
        }
    };
    write_str(2, message);
    write_str(2, b"\n");
}

pub fn cstr_buf<'a>(s: &[u8], buf: &'a mut [u8]) -> Option<*const u8> {
    if s.len() + 1 > buf.len() || s.contains(&0) {
        return None;
    }
    buf[..s.len()].copy_from_slice(s);
    buf[s.len()] = 0;
    Some(buf.as_ptr())
}

pub fn sys_open(path: &[u8], flags: usize, mode: usize) -> isize {
    let mut buf = [0u8; 512];
    let Some(p) = cstr_buf(path, &mut buf) else {
        return -36; // ENAMETOOLONG
    };
    unsafe { syscall6(nr::OPENAT, AT_FDCWD as usize, p as usize, flags, mode, 0, 0) }
}

pub fn sys_close(fd: usize) -> isize {
    unsafe { syscall6(nr::CLOSE, fd, 0, 0, 0, 0, 0) }
}

pub fn sys_lseek(fd: usize, offset: isize, whence: usize) -> isize {
    unsafe { syscall6(nr::LSEEK, fd, offset as usize, whence, 0, 0, 0) }
}

pub fn sys_fdatasync(fd: usize) -> isize {
    unsafe { syscall6(nr::FDATASYNC, fd, 0, 0, 0, 0, 0) }
}

pub fn sys_fadvise_dontneed(fd: usize, offset: usize, len: usize) -> isize {
    const POSIX_FADV_DONTNEED: usize = 4;
    unsafe { syscall6(nr::FADVISE64, fd, offset, len, POSIX_FADV_DONTNEED, 0, 0) }
}

pub fn sys_fsync(fd: usize) -> isize {
    unsafe { syscall6(nr::FSYNC, fd, 0, 0, 0, 0, 0) }
}

pub fn sys_flock_exclusive(fd: usize) -> isize {
    const LOCK_EX_NONBLOCKING: usize = 2 | 4;
    unsafe { syscall6(nr::FLOCK, fd, LOCK_EX_NONBLOCKING, 0, 0, 0, 0) }
}

pub fn sys_sync() -> isize {
    unsafe { syscall6(nr::SYNC, 0, 0, 0, 0, 0, 0) }
}

pub fn sys_stat(path: &[u8], out: &mut Stat, nofollow: bool) -> isize {
    let mut buf = [0u8; 512];
    let Some(p) = cstr_buf(path, &mut buf) else {
        return -36;
    };
    let flags = if nofollow { AT_SYMLINK_NOFOLLOW } else { 0 };
    unsafe { syscall6(nr::NEWFSTATAT, AT_FDCWD as usize, p as usize, out as *mut Stat as usize, flags, 0, 0) }
}

pub fn sys_statfs(path: &[u8], out: &mut FsStat) -> isize {
    let mut buffer = [0u8; 4096];
    let Some(path) = cstr_buf(path, &mut buffer) else { return -36 };
    unsafe { syscall6(nr::STATFS, path as usize, out as *mut FsStat as usize, 0, 0, 0, 0) }
}

pub fn sys_fstat(fd: usize, out: &mut Stat) -> isize {
    unsafe { syscall6(nr::FSTAT, fd, out as *mut Stat as usize, 0, 0, 0, 0) }
}

pub fn sys_mkdir(path: &[u8], mode: usize) -> isize {
    let mut buf = [0u8; 512];
    let Some(p) = cstr_buf(path, &mut buf) else {
        return -36;
    };
    unsafe { syscall6(nr::MKDIRAT, AT_FDCWD as usize, p as usize, mode, 0, 0, 0) }
}

pub fn sys_unlink(path: &[u8], dir: bool) -> isize {
    let mut buf = [0u8; 512];
    let Some(p) = cstr_buf(path, &mut buf) else {
        return -36;
    };
    let flags = if dir { AT_REMOVEDIR } else { 0 };
    unsafe { syscall6(nr::UNLINKAT, AT_FDCWD as usize, p as usize, flags, 0, 0, 0) }
}

pub fn sys_rename(old: &[u8], new: &[u8]) -> isize {
    let mut b1 = [0u8; 512];
    let mut b2 = [0u8; 512];
    let (Some(p1), Some(p2)) = (cstr_buf(old, &mut b1), cstr_buf(new, &mut b2)) else {
        return -36;
    };
    unsafe { syscall6(nr::RENAMEAT, AT_FDCWD as usize, p1 as usize, AT_FDCWD as usize, p2 as usize, 0, 0) }
}

pub fn sys_symlink(target: &[u8], linkpath: &[u8]) -> isize {
    let mut b1 = [0u8; 512];
    let mut b2 = [0u8; 512];
    let (Some(p1), Some(p2)) = (cstr_buf(target, &mut b1), cstr_buf(linkpath, &mut b2)) else {
        return -36;
    };
    unsafe { syscall6(nr::SYMLINKAT, p1 as usize, AT_FDCWD as usize, p2 as usize, 0, 0, 0) }
}

pub fn sys_chmod(path: &[u8], mode: usize) -> isize {
    let mut buf = [0u8; 512];
    let Some(p) = cstr_buf(path, &mut buf) else {
        return -36;
    };
    unsafe { syscall6(nr::FCHMODAT, AT_FDCWD as usize, p as usize, mode, 0, 0, 0) }
}

pub fn sys_getcwd(buf: &mut [u8]) -> isize {
    unsafe { syscall6(nr::GETCWD, buf.as_mut_ptr() as usize, buf.len(), 0, 0, 0, 0) }
}

pub fn sys_chdir(path: &[u8]) -> isize {
    let mut buf = [0u8; 512];
    let Some(p) = cstr_buf(path, &mut buf) else {
        return -36;
    };
    unsafe { syscall6(nr::CHDIR, p as usize, 0, 0, 0, 0, 0) }
}

pub fn sys_getdents64(fd: usize, buf: &mut [u8]) -> isize {
    unsafe { syscall6(nr::GETDENTS64, fd, buf.as_mut_ptr() as usize, buf.len(), 0, 0, 0) }
}

pub fn sys_pipe2(fds: &mut [i32; 2], flags: usize) -> isize {
    unsafe { syscall6(nr::PIPE2, fds.as_mut_ptr() as usize, flags, 0, 0, 0, 0) }
}

pub fn sys_dup2(oldfd: usize, newfd: usize) -> isize {
    if oldfd == newfd {
        return newfd as isize;
    }
    unsafe { syscall6(nr::DUP3, oldfd, newfd, 0, 0, 0, 0) }
}

pub fn sys_fork() -> isize {
    unsafe { syscall6(nr::CLONE, SIGCHLD, 0, 0, 0, 0, 0) }
}

pub fn sys_waitpid(pid: isize, status: &mut i32) -> isize {
    loop {
        let rc = unsafe { syscall6(nr::WAIT4, pid as usize, status as *mut i32 as usize, 0, 0, 0, 0) };
        if rc != -4 {
            return rc;
        }
    }
}

pub fn sys_execve(path: *const u8, argv: *const usize, envp: *const usize) -> isize {
    unsafe { syscall6(nr::EXECVE, path as usize, argv as usize, envp as usize, 0, 0, 0) }
}

pub fn sys_mmap_anon(len: usize) -> isize {
    unsafe {
        syscall6(
            nr::MMAP,
            0,
            len,
            PROT_READ | PROT_WRITE,
            MAP_PRIVATE | MAP_ANONYMOUS,
            usize::MAX,
            0,
        )
    }
}

pub fn sys_munmap(addr: usize, len: usize) -> isize {
    unsafe { syscall6(nr::MUNMAP, addr, len, 0, 0, 0, 0) }
}

pub fn sys_uname(out: &mut UtsName) -> isize {
    unsafe { syscall6(nr::UNAME, out as *mut UtsName as usize, 0, 0, 0, 0, 0) }
}

pub fn sys_getpid() -> isize {
    unsafe { syscall6(nr::GETPID, 0, 0, 0, 0, 0, 0) }
}

pub fn sys_getuid() -> isize {
    unsafe { syscall6(nr::GETUID, 0, 0, 0, 0, 0, 0) }
}

pub fn sys_geteuid() -> isize {
    unsafe { syscall6(nr::GETEUID, 0, 0, 0, 0, 0, 0) }
}

pub fn sys_getgid() -> isize {
    unsafe { syscall6(nr::GETGID, 0, 0, 0, 0, 0, 0) }
}

pub fn sys_getegid() -> isize {
    unsafe { syscall6(nr::GETEGID, 0, 0, 0, 0, 0, 0) }
}

pub fn sys_setuid(uid: u32) -> isize {
    unsafe { syscall6(nr::SETUID, uid as usize, 0, 0, 0, 0, 0) }
}

pub fn sys_setgid(gid: u32) -> isize {
    unsafe { syscall6(nr::SETGID, gid as usize, 0, 0, 0, 0, 0) }
}

pub fn sys_setgroups(groups: &[u32]) -> isize {
    unsafe { syscall6(nr::SETGROUPS, groups.len(), groups.as_ptr() as usize, 0, 0, 0, 0) }
}

pub fn sys_umask(mask: usize) -> isize {
    unsafe { syscall6(nr::UMASK, mask, 0, 0, 0, 0, 0) }
}

pub fn sys_ftruncate(fd: usize, len: usize) -> isize {
    unsafe { syscall6(nr::FTRUNCATE, fd, len, 0, 0, 0, 0) }
}

pub fn sys_readlink(path: &[u8], out: &mut [u8]) -> isize {
    let mut buf = [0u8; 512];
    let Some(p) = cstr_buf(path, &mut buf) else {
        return -36;
    };
    unsafe { syscall6(nr::READLINKAT, AT_FDCWD as usize, p as usize, out.as_mut_ptr() as usize, out.len(), 0, 0) }
}

pub fn sys_mount(src: &[u8], tgt: &[u8], fstype: &[u8], flags: usize, data: usize) -> isize {
    let (mut b1, mut b2, mut b3) = ([0u8; 256], [0u8; 256], [0u8; 64]);
    let (Some(p1), Some(p2), Some(p3)) = (cstr_buf(src, &mut b1), cstr_buf(tgt, &mut b2), cstr_buf(fstype, &mut b3)) else {
        return -36;
    };
    unsafe { syscall6(nr::MOUNT, p1 as usize, p2 as usize, p3 as usize, flags, data, 0) }
}

pub fn sys_umount2(tgt: &[u8], flags: usize) -> isize {
    let mut buf = [0u8; 256];
    let Some(p) = cstr_buf(tgt, &mut buf) else {
        return -36;
    };
    unsafe { syscall6(nr::UMOUNT2, p as usize, flags, 0, 0, 0, 0) }
}

pub fn sys_kill(pid: isize, sig: usize) -> isize {
    unsafe { syscall6(nr::KILL, pid as usize, sig, 0, 0, 0, 0) }
}

pub fn sys_nanosleep(secs: u64, nsecs: u64) -> isize {
    let ts: [u64; 2] = [secs, nsecs];
    unsafe { syscall6(nr::NANOSLEEP, ts.as_ptr() as usize, 0, 0, 0, 0, 0) }
}

pub fn sys_clock_gettime(clk_id: usize, secs: &mut i64, nsecs: &mut i64) -> isize {
    let mut ts: [i64; 2] = [0, 0];
    let rc = unsafe { syscall6(nr::CLOCK_GETTIME, clk_id, ts.as_mut_ptr() as usize, 0, 0, 0, 0) };
    if rc == 0 {
        *secs = ts[0];
        *nsecs = ts[1];
    }
    rc
}

pub fn sys_utimensat_now(path: &[u8]) -> isize {
    let mut buf = [0u8; 512];
    let Some(p) = cstr_buf(path, &mut buf) else {
        return -36;
    };
    unsafe { syscall6(nr::UTIMENSAT, AT_FDCWD as usize, p as usize, 0, 0, 0, 0) }
}

pub fn sys_sched_getaffinity(mask: &mut [u8]) -> isize {
    unsafe { syscall6(nr::SCHED_GETAFFINITY, 0, mask.len(), mask.as_mut_ptr() as usize, 0, 0, 0) }
}

pub fn sys_socket(domain: usize, sock_type: usize, proto: usize) -> isize {
    unsafe { syscall6(nr::SOCKET, domain, sock_type, proto, 0, 0, 0) }
}

pub fn sys_connect(fd: usize, addr: &[u8]) -> isize {
    unsafe { syscall6(nr::CONNECT, fd, addr.as_ptr() as usize, addr.len(), 0, 0, 0) }
}

pub fn sys_setsockopt(fd: usize, level: usize, optname: usize, optval: &[u8]) -> isize {
    unsafe { syscall6(nr::SETSOCKOPT, fd, level, optname, optval.as_ptr() as usize, optval.len(), 0) }
}

pub fn sys_reboot_poweroff() -> isize {
    sys_sync();
    unsafe { syscall6(nr::REBOOT, 0xfee1dead, 672274793, 0x4321fedc, 0, 0, 0) }
}

pub fn sys_exit(code: usize) -> ! {
    unsafe { syscall6(nr::EXIT_GROUP, code, 0, 0, 0, 0, 0) };
    loop {
        core::hint::spin_loop();
    }
}

pub fn cstr_len(p: *const u8) -> usize {
    let mut n = 0;
    unsafe {
        while *p.add(n) != 0 {
            n += 1;
        }
    }
    n
}

pub unsafe fn cstr_slice<'a>(p: *const u8) -> &'a [u8] {
    let len = cstr_len(p);
    unsafe { core::slice::from_raw_parts(p, len) }
}

pub fn parse_stack(stack: *const usize) -> (*const usize, usize, *const usize, usize) {
    unsafe {
        let argc = *stack;
        let argv = stack.add(1);
        let envp = argv.add(argc + 1);
        let mut envc = 0;
        while *envp.add(envc) != 0 {
            envc += 1;
        }
        (argv, argc, envp, envc)
    }
}

pub fn read_file_into(path: &[u8], buf: &mut [u8]) -> Result<usize, isize> {
    let fd = sys_open(path, O_RDONLY, 0);
    if fd < 0 {
        return Err(fd);
    }
    let mut used = 0;
    while used < buf.len() {
        let n = sys_read(fd as usize, &mut buf[used..]);
        if n == -4 {
            continue;
        }
        if n < 0 {
            let _ = sys_close(fd as usize);
            return Err(n);
        }
        if n == 0 {
            break;
        }
        used += n as usize;
    }
    let _ = sys_close(fd as usize);
    Ok(used)
}

pub fn write_file_all(path: &[u8], data: &[u8], mode: usize) -> isize {
    let fd = sys_open(path, O_WRONLY | O_CREAT | O_TRUNC, mode);
    if fd < 0 {
        return fd;
    }
    let rc = write_all(fd as usize, data);
    let _ = sys_close(fd as usize);
    rc
}

pub fn basename(path: &[u8]) -> &[u8] {
    match path.iter().rposition(|&b| b == b'/') {
        Some(pos) => &path[pos + 1..],
        None => path,
    }
}

pub fn wait_exit_code(status: i32) -> i32 {
    if (status & 0x7f) == 0 {
        (status >> 8) & 0xff
    } else {
        128 + (status & 0x7f)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn memset(dst: *mut core::ffi::c_void, val: i32, n: usize) -> *mut core::ffi::c_void {
    let d = dst.cast::<u8>();
    for i in 0..n {
        unsafe { ptr::write_volatile(d.add(i), val as u8) };
    }
    dst
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcpy(dst: *mut core::ffi::c_void, src: *const core::ffi::c_void, n: usize) -> *mut core::ffi::c_void {
    let d = dst.cast::<u8>();
    let s = src.cast::<u8>();
    for i in 0..n {
        unsafe { ptr::write_volatile(d.add(i), ptr::read_volatile(s.add(i))) };
    }
    dst
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn memmove(dst: *mut core::ffi::c_void, src: *const core::ffi::c_void, n: usize) -> *mut core::ffi::c_void {
    let d = dst.cast::<u8>();
    let s = src.cast::<u8>();
    if (d as usize) <= (s as usize) {
        for i in 0..n {
            unsafe { ptr::write_volatile(d.add(i), ptr::read_volatile(s.add(i))) };
        }
    } else {
        for i in (0..n).rev() {
            unsafe { ptr::write_volatile(d.add(i), ptr::read_volatile(s.add(i))) };
        }
    }
    dst
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcmp(a: *const core::ffi::c_void, b: *const core::ffi::c_void, n: usize) -> i32 {
    let pa = a.cast::<u8>();
    let pb = b.cast::<u8>();
    for i in 0..n {
        let va = unsafe { ptr::read_volatile(pa.add(i)) };
        let vb = unsafe { ptr::read_volatile(pb.add(i)) };
        if va != vb {
            return (va as i32) - (vb as i32);
        }
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn bcmp(a: *const core::ffi::c_void, b: *const core::ffi::c_void, n: usize) -> i32 {
    unsafe { memcmp(a, b, n) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn strlen(s: *const core::ffi::c_char) -> usize {
    let p = s.cast::<u8>();
    let mut n = 0;
    while unsafe { ptr::read_volatile(p.add(n)) } != 0 {
        n += 1;
    }
    n
}

pub mod applets;
