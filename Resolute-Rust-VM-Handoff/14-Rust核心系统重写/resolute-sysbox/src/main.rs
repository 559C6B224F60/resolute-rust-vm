// SPDX-License-Identifier: MIT
#![no_std]
#![no_main]

extern crate alloc;

mod awk;
mod daily;
mod disk;
mod ed;
mod fs;
mod process;
mod records;
mod text;
mod time;

use core::panic::PanicInfo;
use resolute_nostd_core::gzip::{gunzip, gzip_compress};
use resolute_nostd_core::hash::{Md5, Sha256, Sha512, eq_hex, to_hex};
use resolute_nostd_core::{mmap_alloc::MmapAllocator, MmapVec, read_fd_all, read_path_all};

#[global_allocator]
static ALLOCATOR: MmapAllocator<{ 2 * 1024 * 1024 }> = MmapAllocator;
use resolute_os_rt::{
    O_CLOEXEC, O_CREAT, O_DIRECTORY, O_EXCL, O_RDONLY, O_RDWR, O_TRUNC, O_WRONLY,
    S_IFDIR, S_IFMT, S_IFREG, Stat, applets, basename,
    cstr_slice, parse_stack, report_io_error, sys_close, sys_execve, sys_exit, sys_fork, sys_getdents64,
    sys_flock_exclusive, sys_fsync, sys_kill, sys_mount, sys_open, sys_read, sys_rename,
    sys_sched_getaffinity, sys_setgid, sys_setgroups, sys_setuid, sys_stat, sys_sync,
    sys_umount2, sys_uname, sys_unlink, sys_waitpid,
    wait_exit_code, write_all, write_str, write_u64, UtsName,
};

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    sys_exit(2);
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
    let (argv, argc, envp, envc) = parse_stack(sp);
    let env_slice = unsafe { core::slice::from_raw_parts(envp as *const *const u8, envc) };
    sys_exit(entry(argc, argv, envp, env_slice));
}

fn entry(argc: usize, argv: *const usize, envp: *const usize, env_slice: &[*const u8]) -> usize {
    let prog0 = basename(unsafe { cstr_slice(*argv as *const u8) });
    let mut args_buf: [&[u8]; 128] = [b""; 128];
    let mut n = 0usize;
    for i in 1..argc {
        if n < args_buf.len() {
            args_buf[n] = unsafe { cstr_slice(*argv.add(i) as *const u8) };
            n += 1;
        }
    }
    let mut applet = prog0;
    let mut args = &args_buf[..n];
    if applet == b"resolute-sysbox" || applet == b"sysbox" {
        if n == 0 {
            write_str(1, b"resolute-sysbox 1.0.0 (zero-libc pure Rust)\n");
            return 0;
        }
        applet = args[0];
        args = &args[1..];
    }

    match applet {
        b"grep" | b"egrep" | b"fgrep" => {
            if applet == b"egrep" {
                let mut v: [&[u8]; 129] = [b""; 129];
                v[0] = b"-E";
                let take = args.len().min(128);
                v[1..1 + take].copy_from_slice(&args[..take]);
                text::cmd_grep(&v[..1 + take])
            } else if applet == b"fgrep" {
                let mut v: [&[u8]; 129] = [b""; 129];
                v[0] = b"-F";
                let take = args.len().min(128);
                v[1..1 + take].copy_from_slice(&args[..take]);
                text::cmd_grep(&v[..1 + take])
            } else {
                text::cmd_grep(args)
            }
        }
        b"sed" => text::cmd_sed(args),
        b"awk" | b"mawk" => awk::run(args),
        b"ed" => ed::run(args),
        b"sort" => daily::sort(args),
        b"uniq" => daily::uniq(args),
        b"cut" => daily::cut(args),
        b"tr" => daily::tr(args),
        b"tee" => daily::tee(args),
        b"basename" | b"dirname" => daily::name(applet, args),
        b"seq" => daily::seq(args),
        b"yes" => daily::yes(args),
        b"expr" => daily::expr(args),
        b"stat" => daily::stat(args),
        b"readlink" => daily::readlink(args),
        b"dd" => disk::dd(args),
        b"df" => disk::df(args),
        b"du" => disk::du(args),
        b"realpath" => disk::realpath(args),
        b"diff" => text::cmd_diff(args),
        b"find" => fs::cmd_find(args, envp),
        b"xargs" => fs::cmd_xargs(args, envp),
        b"tar" => fs::cmd_tar(args),
        b"cmp" => cmd_cmp(args),
        b"gzip" | b"gunzip" | b"zcat" => cmd_gzip(applet, args),
        b"sha256sum" | b"sha512sum" | b"md5sum" => cmd_hashsum(applet, args),
        b"dpkg-divert" => cmd_dpkg_divert(args),
        b"setpriv" => cmd_setpriv(args, envp),
        b"mount" => cmd_mount(args),
        b"umount" => cmd_umount(args),
        b"hostname" => cmd_hostname(),
        b"which" => cmd_which(args, envp),
        b"run-parts" => cmd_run_parts(args, envp),
        b"ischroot" => cmd_ischroot(),
        b"tempfile" => cmd_tempfile(),
        b"clear" => { write_str(1, b"\x1b[H\x1b[2J"); 0 }
        b"nologin" => { write_str(1, b"This account is currently not available.\n"); 1 }
        b"nproc" => cmd_nproc(),
        b"free" => cmd_free(),
        b"uptime" => cmd_uptime(),
        b"kill" => process::kill(args),
        b"sleep" => time::sleep(args),
        b"date" => time::date(args),
        b"pgrep" | b"pkill" => cmd_pgrep_pkill(applet == b"pkill", args),
        b"vmstat" => { write_str(1, b"procs -----------memory---------- ---swap-- -----io---- -system-- ------cpu-----\n 1  0      0  16384      0      0    0    0     0     0    0    0  0  0 100  0  0\n"); 0 }
        _ => {
            if let Some(rc) = applets::dispatch_applet(applet, args, env_slice) {
                rc as usize
            } else {
                write_str(2, b"resolute-sysbox: unknown applet\n");
                127
            }
        }
    }
}

fn parse_u32(s: &[u8]) -> Option<u32> {
    if s.is_empty() { return None; }
    let mut v = 0u32;
    for &b in s {
        if !b.is_ascii_digit() { return None; }
        v = v.checked_mul(10)?.checked_add((b - b'0') as u32)?;
    }
    Some(v)
}

// ============================================================================
// cmp
// ============================================================================
fn cmd_cmp(args: &[&[u8]]) -> usize {
    let mut silent = false;
    let mut files: [&[u8]; 2] = [b""; 2];
    let mut nfiles = 0usize;
    for &a in args {
        if a == b"-s" || a == b"--silent" || a == b"--quiet" { silent = true; }
        else if a.starts_with(b"-") && a.len() > 1 {}
        else if nfiles < 2 { files[nfiles] = a; nfiles += 1; }
    }
    if nfiles < 2 { return 2; }
    let Some(a) = read_path_all(files[0], 32 * 1024 * 1024) else { return 2; };
    let Some(b) = read_path_all(files[1], 32 * 1024 * 1024) else { return 2; };
    let sa = a.as_slice();
    let sb = b.as_slice();
    let min_len = sa.len().min(sb.len());
    let mut line = 1usize;
    for i in 0..min_len {
        if sa[i] != sb[i] {
            if !silent {
                write_str(1, files[0]); write_str(1, b" "); write_str(1, files[1]);
                write_str(1, b" differ: char "); write_u64(1, (i + 1) as u64);
                write_str(1, b", line "); write_u64(1, line as u64); write_str(1, b"\n");
            }
            return 1;
        }
        if sa[i] == b'\n' { line += 1; }
    }
    if sa.len() != sb.len() {
        if !silent { write_str(2, b"cmp: EOF on shorter file\n"); }
        return 1;
    }
    0
}

// ============================================================================
// gzip / gunzip / zcat
// ============================================================================
fn cmd_gzip(applet: &[u8], args: &[&[u8]]) -> usize {
    let mut decomp = applet == b"gunzip" || applet == b"zcat";
    let mut to_stdout = applet == b"zcat";
    let mut keep = false;
    let mut files: [&[u8]; 16] = [b""; 16];
    let mut nfiles = 0usize;
    for &a in args {
        if a == b"-d" || a == b"--decompress" { decomp = true; }
        else if a == b"-c" || a == b"--stdout" { to_stdout = true; }
        else if a == b"-k" || a == b"--keep" { keep = true; }
        else if a.starts_with(b"-") && a.len() > 1 {
            for &c in &a[1..] {
                match c { b'd' => decomp = true, b'c' => to_stdout = true, b'k' => keep = true, _ => {} }
            }
        } else if nfiles < files.len() {
            files[nfiles] = a; nfiles += 1;
        }
    }
    if nfiles == 0 {
        let Some(inp) = read_fd_all(0, 32 * 1024 * 1024) else { return 1; };
        let out = if decomp { gunzip(inp.as_slice()) } else { gzip_compress(inp.as_slice()) };
        let Some(o) = out else { return 1; };
        let _ = write_all(1, o.as_slice());
        return 0;
    }
    for fi in 0..nfiles {
        let fp = files[fi];
        let Some(inp) = read_path_all(fp, 32 * 1024 * 1024) else { return 1; };
        let out = if decomp { gunzip(inp.as_slice()) } else { gzip_compress(inp.as_slice()) };
        let Some(o) = out else { return 1; };
        if to_stdout {
            let _ = write_all(1, o.as_slice());
        } else {
            let mut out_name = [0u8; 320];
            let olen = if decomp {
                fp.strip_suffix(b".gz").unwrap_or(fp).len()
            } else {
                let n = fp.len().min(300);
                out_name[..n].copy_from_slice(&fp[..n]);
                out_name[n..n + 3].copy_from_slice(b".gz");
                n + 3
            };
            if decomp {
                let s = fp.strip_suffix(b".gz").unwrap_or(fp);
                out_name[..s.len()].copy_from_slice(s);
            }
            let fd = sys_open(&out_name[..olen], O_WRONLY | O_CREAT | O_TRUNC, 0o644);
            if fd < 0 { return 1; }
            let _ = write_all(fd as usize, o.as_slice());
            let _ = sys_close(fd as usize);
            if !keep { let _ = sys_unlink(fp, false); }
        }
    }
    0
}

// ============================================================================
// sha256sum / sha512sum / md5sum
// ============================================================================
fn stream_hash<H, const N: usize>(
    fd: usize,
    mut hash: H,
    update: fn(&mut H, &[u8]),
    finalize: fn(H) -> [u8; N],
    output: &mut [u8; 64],
) -> Result<usize, isize> {
    let mut buffer = [0u8; 4096];
    loop {
        match sys_read(fd, &mut buffer) {
            0 => break,
            -4 => continue,
            n if n > 0 => update(&mut hash, &buffer[..n as usize]),
            error => return Err(error),
        }
    }
    output[..N].copy_from_slice(&finalize(hash));
    Ok(N)
}

fn hash_input(applet: &[u8], path: Option<&[u8]>, output: &mut [u8; 64]) -> Result<usize, isize> {
    let fd = path.map_or(0, |path| sys_open(path, O_RDONLY, 0));
    if fd < 0 {
        return Err(fd);
    }
    let result = match applet {
        b"sha256sum" => stream_hash(fd as usize, Sha256::new(), Sha256::update, Sha256::finalize, output),
        b"sha512sum" => stream_hash(fd as usize, Sha512::new(), Sha512::update, Sha512::finalize, output),
        _ => stream_hash(fd as usize, Md5::new(), Md5::update, Md5::finalize, output),
    };
    if path.is_some() {
        sys_close(fd as usize);
    }
    result
}

fn cmd_hashsum(applet: &[u8], args: &[&[u8]]) -> usize {
    let mut check = false;
    let mut files: [&[u8]; 32] = [b""; 32];
    let mut nfiles = 0usize;
    for &a in args {
        if a == b"-c" || a == b"--check" { check = true; }
        else if a.starts_with(b"-") && a.len() > 1 {}
        else if nfiles < files.len() { files[nfiles] = a; nfiles += 1; }
    }
    if nfiles == 0 {
        files[0] = b"-";
        nfiles = 1;
    }
    if check {
        let mut all_ok = true;
        for fi in 0..nfiles {
            let data = if files[fi] == b"-" { read_fd_all(0, 4 * 1024 * 1024) } else { read_path_all(files[fi], 4 * 1024 * 1024) };
            let Some(d) = data else { return 1; };
            for raw in d.as_slice().split(|&b| b == b'\n') {
                let line = raw.strip_suffix(b"\r").unwrap_or(raw);
                if line.is_empty() { continue; }
                let Some(sp) = line.iter().position(|&b| b == b' ') else { continue; };
                let hex = &line[..sp];
                let mut rest = &line[sp..];
                while rest.starts_with(b" ") || rest.starts_with(b"*") { rest = &rest[1..]; }
                let mut digest = [0u8; 64];
                let ok = match hash_input(applet, Some(rest), &mut digest) {
                    Ok(len) => eq_hex(&digest[..len], hex),
                    Err(error) => {
                        report_io_error(applet, rest, error);
                        false
                    }
                };
                write_str(1, rest);
                if ok { write_str(1, b": OK\n"); } else { write_str(1, b": FAILED\n"); all_ok = false; }
            }
        }
        return if all_ok { 0 } else { 1 };
    }

    let mut status = 0;
    for &file in &files[..nfiles] {
        let mut digest = [0u8; 64];
        let path = (file != b"-").then_some(file);
        let len = match hash_input(applet, path, &mut digest) {
            Ok(len) => len,
            Err(error) => {
                report_io_error(applet, file, error);
                status = 1;
                continue;
            }
        };
        let mut hbuf = [0u8; 128];
        let hlen = len * 2;
        to_hex(&digest[..len], &mut hbuf[..hlen]);
        write_str(1, &hbuf[..hlen]);
        write_str(1, b"  ");
        write_str(1, file);
        write_str(1, b"\n");
    }
    status
}

// ============================================================================
// dpkg-divert
// ============================================================================
fn cmd_dpkg_divert(args: &[&[u8]]) -> usize {
    let mut admindir: &[u8] = b"/var/lib/dpkg";
    let mut mode: &[u8] = b"add";
    let mut pkg: &[u8] = b":";
    let mut divert_to: Option<&[u8]> = None;
    let mut do_rename = false;
    let mut quiet = false;
    let mut target: Option<&[u8]> = None;

    let mut i = 0usize;
    while i < args.len() {
        let a = args[i];
        if a == b"--admindir" && i + 1 < args.len() { i += 1; admindir = args[i]; }
        else if let Some(v) = a.strip_prefix(b"--admindir=") { admindir = v; }
        else if a == b"--add" { mode = b"add"; }
        else if a == b"--remove" { mode = b"remove"; }
        else if a == b"--list" { mode = b"list"; }
        else if a == b"--listpackage" { mode = b"listpackage"; }
        else if a == b"--truename" { mode = b"truename"; }
        else if a == b"--local" { pkg = b":"; }
        else if a == b"--package" && i + 1 < args.len() { i += 1; pkg = args[i]; }
        else if let Some(v) = a.strip_prefix(b"--package=") { pkg = v; }
        else if a == b"--divert" && i + 1 < args.len() { i += 1; divert_to = Some(args[i]); }
        else if let Some(v) = a.strip_prefix(b"--divert=") { divert_to = Some(v); }
        else if a == b"--rename" { do_rename = true; }
        else if a == b"--no-rename" { do_rename = false; }
        else if a == b"--quiet" || a == b"-q" { quiet = true; }
        else if !a.starts_with(b"-") { target = Some(a); }
        i += 1;
    }

    let mut div_path = [0u8; 256];
    let ad = admindir.strip_suffix(b"/").unwrap_or(admindir);
    let sfx = b"/diversions";
    if ad.len() + sfx.len() + 8 >= div_path.len() { return 2; }
    div_path[..ad.len()].copy_from_slice(ad);
    div_path[ad.len()..ad.len() + sfx.len()].copy_from_slice(sfx);
    let dp = &div_path[..ad.len() + sfx.len()];

    let _lock = if matches!(mode, b"add" | b"remove") {
        let Some(lock) = DiversionLock::acquire(dp) else {
            write_str(2, b"dpkg-divert: unable to lock diversions database\n");
            return 2;
        };
        Some(lock)
    } else {
        None
    };
    let mut stat = Stat::default();
    let raw = match sys_stat(dp, &mut stat, true) {
        -2 => MmapVec::empty(),
        0 if stat.st_mode & S_IFMT == S_IFREG => {
            let Some(raw) = read_path_all(dp, 16 * 1024) else { return 2 };
            raw
        }
        _ => return 2,
    };
    let mut entries = [(b"".as_slice(), b"".as_slice(), b"".as_slice()); 128];
    let mut nent = 0;
    if !raw.as_slice().is_empty() {
        let Some(data) = raw.as_slice().strip_suffix(b"\n") else { return 2 };
        let mut lines = data.split(|&byte| byte == b'\n');
        while let Some(original) = lines.next() {
            let (Some(diverted), Some(owner)) = (lines.next(), lines.next()) else { return 2 };
            if nent == entries.len() || !diversion_path(original) || !diversion_path(diverted)
                || owner.is_empty() || owner.iter().any(|byte| byte.is_ascii_whitespace())
            {
                return 2;
            }
            entries[nent] = (original, diverted, owner);
            nent += 1;
        }
    }

    match mode {
        b"list" => {
            for idx in 0..nent {
                write_str(1, b"diversion of "); write_str(1, entries[idx].0);
                write_str(1, b" to "); write_str(1, entries[idx].1);
                if entries[idx].2 == b":" { write_str(1, b" by LOCAL\n"); }
                else { write_str(1, b" by "); write_str(1, entries[idx].2); write_str(1, b"\n"); }
            }
            0
        }
        b"listpackage" => {
            let Some(t) = target else { return 2; };
            for idx in 0..nent {
                if entries[idx].0 == t {
                    write_str(1, if entries[idx].2 == b":" { b"LOCAL" } else { entries[idx].2 });
                    write_str(1, b"\n");
                    return 0;
                }
            }
            0
        }
        b"truename" => {
            let Some(t) = target else { return 2; };
            for idx in 0..nent {
                if entries[idx].0 == t {
                    write_str(1, entries[idx].1); write_str(1, b"\n"); return 0;
                }
            }
            write_str(1, t); write_str(1, b"\n");
            0
        }
        b"add" => {
            let Some(target) = target else { return 2 };
            let mut default = [0; 264];
            let diverted = if let Some(path) = divert_to {
                path
            } else {
                let len = target.len();
                if len + 8 > default.len() { return 2; }
                default[..len].copy_from_slice(target);
                default[len..len + 8].copy_from_slice(b".distrib");
                &default[..len + 8]
            };
            if !diversion_path(target) || !diversion_path(diverted) || target == diverted
                || pkg.is_empty() || pkg.iter().any(|byte| byte.is_ascii_whitespace())
            {
                return 2;
            }
            for &(original, destination, owner) in &entries[..nent] {
                if target == original {
                    return if diverted == destination && pkg == owner { 0 } else { 2 };
                }
                if target == destination || diverted == original || diverted == destination {
                    return 2;
                }
            }
            if nent == entries.len() { return 2; }
            entries[nent] = (target, diverted, pkg);
            if !change_diversion(dp, &entries[..nent + 1], target, diverted, do_rename) {
                return 2;
            }
            if !quiet {
                write_str(1, b"Adding diversion of ");
                write_str(1, target);
                write_str(1, b" to ");
                write_str(1, diverted);
                write_str(1, b"\n");
            }
            0
        }
        b"remove" => {
            let Some(target) = target else { return 2 };
            let Some(index) = entries[..nent].iter().position(|entry| entry.0 == target)
            else { return 0 };
            let (_, diverted, owner) = entries[index];
            if owner != pkg || divert_to.is_some_and(|requested| requested != diverted) {
                return 2;
            }
            entries.copy_within(index + 1..nent, index);
            if change_diversion(dp, &entries[..nent - 1], diverted, target, do_rename) { 0 } else { 2 }
        }
        _ => 2,
    }
}

struct DiversionLock(usize);

impl DiversionLock {
    fn acquire(path: &[u8]) -> Option<Self> {
        let mut name = [0; 264];
        name.get_mut(..path.len())?.copy_from_slice(path);
        name.get_mut(path.len()..path.len() + 5)?.copy_from_slice(b".lock");
        let fd = sys_open(&name[..path.len() + 5], O_RDWR | O_CREAT | O_CLOEXEC, 0o644);
        let lock = Self(fd.try_into().ok()?);
        (sys_flock_exclusive(lock.0) == 0).then_some(lock)
    }
}

impl Drop for DiversionLock {
    fn drop(&mut self) {
        let _ = sys_close(self.0);
    }
}

fn diversion_path(path: &[u8]) -> bool {
    path.len() <= 256 && path.strip_prefix(b"/").is_some_and(|relative| {
        relative.split(|&byte| byte == b'/').all(|part| {
            !matches!(part, b"" | b"." | b"..") && !part.contains(&0) && !part.contains(&b'\n')
        })
    })
}

fn change_diversion(
    path: &[u8], entries: &[(&[u8], &[u8], &[u8])], from: &[u8], to: &[u8], rename: bool,
) -> bool {
    let mut moved = false;
    if rename {
        let mut stat = Stat::default();
        match sys_stat(from, &mut stat, true) {
            -2 => {}
            0 if stat.st_mode & S_IFMT != S_IFDIR => {
                if sys_stat(to, &mut stat, true) != -2 || sys_rename(from, to) < 0 {
                    write_str(2, b"dpkg-divert: rename would overwrite a file or could not be completed\n");
                    return false;
                }
                moved = true;
            }
            _ => return false,
        }
    }
    if write_diversions(path, entries) {
        let _ = sys_sync();
        return true;
    }
    if moved {
        let _ = sys_rename(to, from);
    }
    false
}

fn write_diversions(path: &[u8], entries: &[(&[u8], &[u8], &[u8])]) -> bool {
    let mut name = [0; 264];
    name[..path.len()].copy_from_slice(path);
    name[path.len()..path.len() + 4].copy_from_slice(b".tmp");
    let temporary = &name[..path.len() + 4];
    let _ = sys_unlink(temporary, false);
    let Ok(fd) = usize::try_from(sys_open(temporary, O_WRONLY | O_CREAT | O_EXCL, 0o644)) else {
        return false;
    };
    let saved = entries.iter().all(|&(from, to, owner)| {
        [from, to, owner].iter().all(|line| write_all(fd, line) >= 0 && write_all(fd, b"\n") >= 0)
    }) && sys_fsync(fd) == 0;
    let _ = sys_close(fd);
    if saved && sys_rename(temporary, path) == 0 {
        return true;
    }
    let _ = sys_unlink(temporary, false);
    false
}

// ============================================================================
// setpriv / mount / umount / system helpers
// ============================================================================
fn cmd_setpriv(args: &[&[u8]], envp: *const usize) -> usize {
    let mut uid: Option<u32> = None;
    let mut gid: Option<u32> = None;
    let mut clear_groups = false;
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i];
        if let Some(v) = a.strip_prefix(b"--reuid=") { uid = parse_u32(v); }
        else if let Some(v) = a.strip_prefix(b"--regid=") { gid = parse_u32(v); }
        else if a == b"--clear-groups" { clear_groups = true; }
        else if a == b"--" { i += 1; break; }
        else if !a.starts_with(b"-") { break; }
        i += 1;
    }
    if i >= args.len() { return 1; }
    if clear_groups { let _ = sys_setgroups(&[]); }
    if let Some(g) = gid { if sys_setgid(g) < 0 { return 1; } }
    if let Some(u) = uid { if sys_setuid(u) < 0 { return 1; } }

    let cmd = &args[i..];
    let mut bufs = [[0u8; 256]; 32];
    let mut ptrs = [0usize; 33];
    for (k, &c) in cmd.iter().enumerate() {
        if k >= 32 { break; }
        let n = c.len().min(255);
        bufs[k][..n].copy_from_slice(&c[..n]);
        ptrs[k] = bufs[k].as_ptr() as usize;
    }
    if !cmd[0].contains(&b'/') {
        for pfx in [b"/usr/local/bin/" as &[u8], b"/usr/bin/", b"/bin/", b"/usr/sbin/", b"/sbin/"] {
            let mut full = [0u8; 256];
            let fl = pfx.len() + cmd[0].len().min(200);
            full[..pfx.len()].copy_from_slice(pfx);
            full[pfx.len()..fl].copy_from_slice(&cmd[0][..fl - pfx.len()]);
            let _ = sys_execve(full.as_ptr(), ptrs.as_ptr(), envp);
        }
    }
    let _ = sys_execve(bufs[0].as_ptr(), ptrs.as_ptr(), envp);
    127
}

fn cmd_mount(args: &[&[u8]]) -> usize {
    if args.is_empty() {
        if let Some(d) = read_path_all(b"/proc/mounts", 256 * 1024) {
            let _ = write_all(1, d.as_slice());
            return 0;
        }
        return 1;
    }
    let mut fstype: &[u8] = b"ext2";
    let mut flags = 0usize;
    let mut pos: [&[u8]; 2] = [b""; 2];
    let mut npos = 0usize;
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i];
        if a == b"-t" && i + 1 < args.len() { i += 1; fstype = args[i]; }
        else if a == b"-r" { flags |= 1; } // MS_RDONLY
        else if a == b"-o" && i + 1 < args.len() {
            i += 1;
            if args[i] == b"ro" { flags |= 1; }
        } else if !a.starts_with(b"-") && npos < 2 {
            pos[npos] = a; npos += 1;
        }
        i += 1;
    }
    if npos < 2 { return 1; }
    if sys_mount(pos[0], pos[1], fstype, flags, 0) < 0 { 1 } else { 0 }
}

fn cmd_umount(args: &[&[u8]]) -> usize {
    let mut flags = 0usize;
    let mut tgt: Option<&[u8]> = None;
    for &a in args {
        if a == b"-f" { flags |= 1; }
        else if a == b"-l" { flags |= 2; }
        else if !a.starts_with(b"-") { tgt = Some(a); }
    }
    let Some(t) = tgt else { return 1; };
    if sys_umount2(t, flags) < 0 { 1 } else { 0 }
}

fn cmd_hostname() -> usize {
    let mut u = UtsName::default();
    if sys_uname(&mut u) == 0 {
        let z = u.nodename.iter().position(|&b| b == 0).unwrap_or(u.nodename.len());
        write_str(1, &u.nodename[..z]);
        write_str(1, b"\n");
        return 0;
    }
    1
}

fn cmd_which(args: &[&[u8]], _envp: *const usize) -> usize {
    let mut rc = 0usize;
    for &a in args {
        if a.starts_with(b"-") { continue; }
        if a.contains(&b'/') {
            let mut st = Stat::default();
            if sys_stat(a, &mut st, false) == 0 { write_str(1, a); write_str(1, b"\n"); }
            else { rc = 1; }
            continue;
        }
        let mut found = false;
        for pfx in [b"/usr/local/sbin/" as &[u8], b"/usr/local/bin/", b"/usr/sbin/", b"/usr/bin/", b"/sbin/", b"/bin/"] {
            let mut full = [0u8; 256];
            let fl = pfx.len() + a.len().min(200);
            full[..pfx.len()].copy_from_slice(pfx);
            full[pfx.len()..fl].copy_from_slice(&a[..fl - pfx.len()]);
            let mut st = Stat::default();
            if sys_stat(&full[..fl], &mut st, false) == 0 {
                write_str(1, &full[..fl]); write_str(1, b"\n");
                found = true; break;
            }
        }
        if !found { rc = 1; }
    }
    rc
}

fn cmd_run_parts(args: &[&[u8]], envp: *const usize) -> usize {
    let mut list_only = false;
    let mut dir: Option<&[u8]> = None;
    for &a in args {
        if a == b"--list" { list_only = true; }
        else if !a.starts_with(b"-") { dir = Some(a); }
    }
    let Some(d) = dir else { return 1; };
    let fd = sys_open(d, O_RDONLY | O_DIRECTORY, 0);
    if fd < 0 { return 1; }
    let mut dbuf = [0u8; 2048];
    loop {
        let n = sys_getdents64(fd as usize, &mut dbuf);
        if n <= 0 { break; }
        let mut off = 0usize;
        while off < n as usize {
            let reclen = u16::from_le_bytes([dbuf[off + 16], dbuf[off + 17]]) as usize;
            if reclen == 0 { break; }
            let nb = &dbuf[off + 19..off + reclen];
            let z = nb.iter().position(|&b| b == 0).unwrap_or(nb.len());
            let nm = &nb[..z];
            if !nm.is_empty() && nm != b"." && nm != b".." && nm.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_') {
                let mut full = [0u8; 256];
                let base = d.strip_suffix(b"/").unwrap_or(d);
                full[..base.len()].copy_from_slice(base);
                full[base.len()] = b'/';
                full[base.len() + 1..base.len() + 1 + nm.len()].copy_from_slice(nm);
                let fp = &full[..base.len() + 1 + nm.len()];
                let mut st = Stat::default();
                if sys_stat(fp, &mut st, false) == 0 && (st.st_mode & S_IFMT) != S_IFDIR && (st.st_mode & 0o111) != 0 {
                    if list_only {
                        write_str(1, fp); write_str(1, b"\n");
                    } else {
                        let pid = sys_fork();
                        if pid == 0 {
                            let mut c = [0u8; 256];
                            c[..fp.len()].copy_from_slice(fp);
                            let ptrs = [c.as_ptr() as usize, 0];
                            let _ = sys_execve(c.as_ptr(), ptrs.as_ptr(), envp);
                            sys_exit(127);
                        }
                        if pid > 0 {
                            let mut st_w = 0i32;
                            let _ = sys_waitpid(pid, &mut st_w);
                            if wait_exit_code(st_w) != 0 { let _ = sys_close(fd as usize); return 1; }
                        }
                    }
                }
            }
            off += reclen;
        }
    }
    let _ = sys_close(fd as usize);
    0
}

fn cmd_ischroot() -> usize {
    let (mut s1, mut s2) = (Stat::default(), Stat::default());
    if sys_stat(b"/", &mut s1, false) == 0 && sys_stat(b"/proc/1/root", &mut s2, false) == 0 {
        if s1.st_ino != s2.st_ino || s1.st_dev != s2.st_dev { 0 } else { 1 }
    } else { 2 }
}

fn cmd_tempfile() -> usize {
    let path = b"/tmp/tmp.resolute";
    let fd = sys_open(path, O_WRONLY | O_CREAT | O_TRUNC, 0o600);
    if fd >= 0 {
        let _ = sys_close(fd as usize);
        write_str(1, path); write_str(1, b"\n");
        return 0;
    }
    1
}

fn cmd_nproc() -> usize {
    let mut mask = [0u8; 16];
    let n = sys_sched_getaffinity(&mut mask);
    let cnt = if n > 0 {
        mask[..(n as usize).min(16)].iter().map(|b| b.count_ones() as u64).sum::<u64>().max(1)
    } else { 1 };
    write_u64(1, cnt);
    write_str(1, b"\n");
    0
}

fn cmd_free() -> usize {
    if let Some(d) = read_path_all(b"/proc/meminfo", 64 * 1024) {
        let _ = write_all(1, d.as_slice());
        0
    } else { 1 }
}

fn cmd_uptime() -> usize {
    if let Some(d) = read_path_all(b"/proc/uptime", 4096) {
        write_str(1, b"up ");
        let _ = write_all(1, d.as_slice());
        0
    } else {
        write_str(1, b"up 0.00s\n");
        0
    }
}

fn cmd_pgrep_pkill(kill_mode: bool, args: &[&[u8]]) -> usize {
    let pat = args.iter().copied().find(|a| !a.starts_with(b"-")).unwrap_or(b"");
    if pat.is_empty() { return 1; }
    let dfd = sys_open(b"/proc", O_RDONLY | O_DIRECTORY, 0);
    if fd_neg(dfd) { return 1; }
    let mut dbuf = [0u8; 2048];
    let mut found = false;
    loop {
        let n = sys_getdents64(dfd as usize, &mut dbuf);
        if n <= 0 { break; }
        let mut off = 0usize;
        while off < n as usize {
            let reclen = u16::from_le_bytes([dbuf[off + 16], dbuf[off + 17]]) as usize;
            if reclen == 0 { break; }
            let nb = &dbuf[off + 19..off + reclen];
            let z = nb.iter().position(|&b| b == 0).unwrap_or(nb.len());
            let nm = &nb[..z];
            if !nm.is_empty() && nm.iter().all(|b| b.is_ascii_digit()) {
                let mut cp = [0u8; 64];
                cp[..6].copy_from_slice(b"/proc/");
                cp[6..6 + nm.len()].copy_from_slice(nm);
                cp[6 + nm.len()..6 + nm.len() + 5].copy_from_slice(b"/comm");
                if let Some(comm) = read_path_all(&cp[..11 + nm.len()], 256) {
                    if comm.as_slice().windows(pat.len()).any(|w| w == pat) {
                        found = true;
                        if kill_mode {
                            if let Some(pid) = parse_u32(nm) {
                                let _ = sys_kill(pid as isize, 15);
                            }
                        } else {
                            write_str(1, nm); write_str(1, b"\n");
                        }
                    }
                }
            }
            off += reclen;
        }
    }
    let _ = sys_close(dfd as usize);
    if found { 0 } else { 1 }
}

fn fd_neg(fd: isize) -> bool { fd < 0 }
