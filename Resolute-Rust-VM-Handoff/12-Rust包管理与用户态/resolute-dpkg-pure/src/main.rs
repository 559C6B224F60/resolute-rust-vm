// SPDX-License-Identifier: MIT
#![no_std]
#![no_main]

mod decompress;
mod diversions;
mod extract;
mod transaction;
mod triggers;

use core::arch::global_asm;
use core::cmp::Ordering;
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

#[cfg(target_arch = "x86_64")]
const NATIVE_ARCH: &[u8] = b"amd64";
#[cfg(target_arch = "aarch64")]
const NATIVE_ARCH: &[u8] = b"arm64";

struct MmapArena {
    ptr: *mut u8,
    len: usize,
}

impl MmapArena {
    fn new(len: usize) -> Option<Self> {
        let addr = sys_mmap_anon(len);
        if addr < 0 {
            return None;
        }
        Some(Self { ptr: addr as *mut u8, len })
    }
    fn as_slice(&self, len: usize) -> &[u8] {
        unsafe { core::slice::from_raw_parts(self.ptr, len) }
    }
    fn slice_mut(&mut self) -> &mut [u8] {
        unsafe { core::slice::from_raw_parts_mut(self.ptr, self.len) }
    }
}

impl Drop for MmapArena {
    fn drop(&mut self) {
        let _ = sys_munmap(self.ptr as usize, self.len);
    }
}

fn parse_dec(s: &[u8]) -> Option<usize> {
    let t = trim_ascii_ws(s);
    if t.is_empty() { return None; }
    let mut v = 0usize;
    for &b in t {
        if !b.is_ascii_digit() { return None; }
        v = v.checked_mul(10)?.checked_add((b - b'0') as usize)?;
    }
    Some(v)
}

fn parse_octal(s: &[u8]) -> Option<usize> {
    let mut start = 0;
    let mut end = s.len();
    while start < end && matches!(s[start], b' ' | 0) { start += 1; }
    while end > start && matches!(s[end - 1], b' ' | 0) { end -= 1; }
    if start == end { return Some(0); }
    let mut v = 0usize;
    for &b in &s[start..end] {
        if !(b'0'..=b'7').contains(&b) { return None; }
        v = v.checked_mul(8)?.checked_add((b - b'0') as usize)?;
    }
    Some(v)
}

fn trim_ascii_ws(mut s: &[u8]) -> &[u8] {
    while let Some(&b) = s.first() {
        if b.is_ascii_whitespace() { s = &s[1..]; } else { break; }
    }
    while let Some(&b) = s.last() {
        if b.is_ascii_whitespace() { s = &s[..s.len() - 1]; } else { break; }
    }
    s
}

fn stanza_field<'a>(stanza: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
    for line in stanza.split(|&b| b == b'\n') {
        if line.first().is_some_and(|b| *b == b' ' || *b == b'\t') {
            continue;
        }
        if let Some(colon) = line.iter().position(|&b| b == b':') {
            let k = &line[..colon];
            if k.eq_ignore_ascii_case(key) {
                return Some(trim_ascii_ws(&line[colon + 1..]));
            }
        }
    }
    None
}

fn rank(c: Option<&u8>) -> i16 {
    match c.copied() {
        Some(b'~') => -1,
        None => 0,
        Some(c) if c.is_ascii_digit() => 0,
        Some(c) if c.is_ascii_alphabetic() => c as i16,
        Some(c) => 256 + c as i16,
    }
}

fn cmp_ver(mut a: &[u8], mut b: &[u8]) -> Ordering {
    while !a.is_empty() || !b.is_empty() {
        while a.first().is_some_and(|c| !c.is_ascii_digit())
            || b.first().is_some_and(|c| !c.is_ascii_digit())
        {
            let o = rank(a.first()).cmp(&rank(b.first()));
            if o != Ordering::Equal { return o; }
            a = &a[1..];
            b = &b[1..];
        }
        let na = a.iter().take_while(|c| c.is_ascii_digit()).count();
        let nb = b.iter().take_while(|c| c.is_ascii_digit()).count();
        let (xa, ra) = a.split_at(na);
        let (xb, rb) = b.split_at(nb);
        let sa = &xa[xa.iter().take_while(|&&c| c == b'0').count()..];
        let sb = &xb[xb.iter().take_while(|&&c| c == b'0').count()..];
        let o = sa.len().cmp(&sb.len()).then_with(|| sa.cmp(sb));
        if o != Ordering::Equal { return o; }
        a = ra;
        b = rb;
    }
    Ordering::Equal
}

fn split_stanzas<'a>(buf: &'a [u8], out: &mut [&'a [u8]; 128]) -> usize {
    let mut n = 0usize;
    let mut start = 0usize;
    let mut i = 0usize;
    while i < buf.len() && n < out.len() {
        if i + 1 < buf.len() && buf[i] == b'\n' && buf[i + 1] == b'\n' {
            let s = trim_ascii_ws(&buf[start..i]);
            if !s.is_empty() {
                out[n] = s;
                n += 1;
            }
            i += 2;
            while i < buf.len() && buf[i] == b'\n' { i += 1; }
            start = i;
        } else {
            i += 1;
        }
    }
    if start < buf.len() && n < out.len() {
        let s = trim_ascii_ws(&buf[start..]);
        if !s.is_empty() {
            out[n] = s;
            n += 1;
        }
    }
    n
}

fn cmd_query(args: &[&[u8]]) -> i32 {
    let mut mode = b'W';
    let mut targets: [&[u8]; 16] = [b""; 16];
    let mut nt = 0usize;
    for &a in args {
        match a {
            b"-W" | b"--show" | b"-l" | b"--list" => mode = b'W',
            b"-s" | b"--status" => mode = b's',
            b"-L" | b"--listfiles" => mode = b'L',
            _ if !a.starts_with(b"-") && nt < targets.len() => {
                targets[nt] = a;
                nt += 1;
            }
            _ => {}
        }
    }
    if mode == b'L' {
        let mut rc = 0;
        let mut lbuf = [0u8; 8192];
        for &pkg in &targets[..nt] {
            let mut pbuf = [0u8; 128];
            if !valid_pkg_name(pkg) { rc = 1; continue; }
            let pfx = b"/var/lib/dpkg/info/";
            let sfx = b".list";
            if pfx.len() + pkg.len() + sfx.len() >= pbuf.len() { rc = 1; continue; }
            pbuf[..pfx.len()].copy_from_slice(pfx);
            pbuf[pfx.len()..pfx.len() + pkg.len()].copy_from_slice(pkg);
            pbuf[pfx.len() + pkg.len()..pfx.len() + pkg.len() + sfx.len()].copy_from_slice(sfx);
            let plen = pfx.len() + pkg.len() + sfx.len();
            if let Ok(n) = read_file_into(&pbuf[..plen], &mut lbuf) {
                write_str(1, &lbuf[..n]);
            } else {
                write_str(2, b"dpkg-query: package not installed: ");
                write_str(2, pkg);
                write_str(2, b"\n");
                rc = 1;
            }
        }
        return rc;
    }

    let mut arena = match MmapArena::new(64 * 1024) {
        Some(a) => a,
        None => return 2,
    };
    let n = read_file_into(b"/var/lib/dpkg/status", arena.slice_mut()).unwrap_or(0);
    let data = &arena.slice_mut()[..n];
    let mut stanzas: [&[u8]; 128] = [b""; 128];
    let count = split_stanzas(data, &mut stanzas);
    let mut missing = false;

    if nt == 0 {
        for &st in &stanzas[..count] {
            let name = stanza_field(st, b"Package").unwrap_or(b"");
            let ver = stanza_field(st, b"Version").unwrap_or(b"");
            let status = stanza_field(st, b"Status").unwrap_or(b"");
            if !status.ends_with(b"not-installed") {
                if mode == b's' {
                    write_str(1, st);
                    write_str(1, b"\n\n");
                } else {
                    write_str(1, name);
                    write_str(1, b"\t");
                    write_str(1, ver);
                    write_str(1, b"\n");
                }
            }
        }
    } else {
        for &want in &targets[..nt] {
            let mut found = false;
            for &st in &stanzas[..count] {
                if stanza_field(st, b"Package") == Some(want) {
                    found = true;
                    if mode == b's' {
                        write_str(1, st);
                        write_str(1, b"\n");
                    } else {
                        write_str(1, want);
                        write_str(1, b"\t");
                        write_str(1, stanza_field(st, b"Version").unwrap_or(b""));
                        write_str(1, b"\n");
                    }
                }
            }
            if !found {
                missing = true;
                write_str(2, b"dpkg-query: no packages found matching ");
                write_str(2, want);
                write_str(2, b"\n");
            }
        }
    }
    if missing { 1 } else { 0 }
}

fn sanitize_tar_path<'a>(raw: &'a [u8], out: &'a mut [u8]) -> Option<&'a [u8]> {
    let mut s = raw;
    while let Some(r) = s.strip_prefix(b"/") { s = r; }
    while let Some(r) = s.strip_prefix(b"./") { s = r; }
    while let Some(r) = s.strip_suffix(b"/") { s = r; }
    if s.is_empty() || s == b"." { return Some(b""); }
    if s.contains(&0) { return None; }
    let mut pos = 0usize;
    for comp in s.split(|&b| b == b'/') {
        if comp.is_empty() || comp == b"." { continue; }
        if comp == b".." { return None; }
        if pos > 0 {
            if pos >= out.len() { return None; }
            out[pos] = b'/';
            pos += 1;
        }
        if pos + comp.len() > out.len() { return None; }
        out[pos..pos + comp.len()].copy_from_slice(comp);
        pos += comp.len();
    }
    Some(&out[..pos])
}

fn valid_pkg_name(pkg: &[u8]) -> bool {
    if pkg.len() < 2 || pkg.len() > 80 || !pkg[0].is_ascii_alphanumeric() {
        return false;
    }
    if pkg.windows(2).any(|w| w == b"..") {
        return false;
    }
    pkg.iter().all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.'))
}

fn verify_tar_checksum(h: &[u8]) -> bool {
    let Some(stored) = parse_octal(&h[148..156]) else {
        return false;
    };
    let mut sum = 0usize;
    for (i, &b) in h.iter().enumerate() {
        sum += if (148..156).contains(&i) { 32 } else { b as usize };
    }
    stored == sum
}

fn validate_symlink_target(abs_path: &[u8], link: &[u8]) -> bool {
    if link.is_empty() || link.contains(&0) {
        return false;
    }
    if link.starts_with(b"/") {
        return true;
    }
    let mut depth: isize = abs_path
        .split(|&b| b == b'/')
        .filter(|s| !s.is_empty() && *s != b".")
        .count()
        .saturating_sub(1) as isize;
    for comp in link.split(|&b| b == b'/') {
        if comp.is_empty() || comp == b"." {
            continue;
        }
        if comp == b".." {
            depth -= 1;
            if depth < 0 {
                return false;
            }
        } else {
            depth += 1;
        }
    }
    true
}

fn read_file_exact(path: &[u8], buf: &mut [u8]) -> Result<usize, isize> {
    let fd = sys_open(path, O_RDONLY, 0);
    if fd < 0 {
        return Err(fd);
    }
    let mut used = 0usize;
    while used < buf.len() {
        let n = sys_read(fd as usize, &mut buf[used..]);
        if n == -4 { continue; }
        if n < 0 { let _ = sys_close(fd as usize); return Err(n); }
        if n == 0 {
            let _ = sys_close(fd as usize);
            return Ok(used);
        }
        used += n as usize;
    }
    let mut extra = [0u8; 1];
    let n = loop {
        let result = sys_read(fd as usize, &mut extra);
        if result != -4 { break result; }
    };
    let _ = sys_close(fd as usize);
    match n {
        0 => Ok(used),
        n if n < 0 => Err(n),
        _ => Err(-27), // EFBIG
    }
}

fn ensure_parent_dirs(abs_path: &[u8]) -> bool {
    for i in 1..abs_path.len() {
        if abs_path[i] == b'/' {
            let dir = &abs_path[..i];
            let mut st = Stat::default();
            if sys_stat(dir, &mut st, true) == 0 {
                if (st.st_mode & S_IFMT) != S_IFDIR {
                    return false; // Refuse symlink or non-dir parent
                }
            } else {
                let rc = sys_mkdir(dir, 0o755);
                if rc < 0 && rc != -17 {
                    return false;
                }
            }
        }
    }
    true
}

fn install_deb(lock: &transaction::Lock, path: &[u8], configure: bool) -> Option<()> {
    let mut archive = decompress::Archive::open(path)?;
    let (control, data) = archive.members()?;
    let mut arena = MmapArena::new(64 * 1024)?;
    let tar = arena.slice_mut();
    let mut tar_len = 0;
    archive.stream(&control, tar.len(), |chunk| {
        tar.get_mut(tar_len..tar_len + chunk.len())?.copy_from_slice(chunk);
        tar_len += chunk.len();
        Some(())
    })?;
    let control = transaction::Control::parse(&tar[..tar_len])?;
    let meta = transaction::Package::parse(control.stanza)?;
    if !matches!(sys_mkdir(b"/var/lib/dpkg/info", 0o755), 0 | -17) {
        return None;
    }
    let db = transaction::Database::load()?;
    transaction::unpack_start(lock, &control, meta, &db)?;
    drop(db);
    control.save_scripts(meta)?;
    let list_path = transaction::InfoPath::new(meta.name, b"list")?;
    let mut name = [0; 80];
    let package = &mut name[..meta.name.len()];
    package.copy_from_slice(meta.name);

    write_str(1, b"Unpacking ");
    write_str(1, package);
    write_str(1, b" (");
    write_str(1, meta.version);
    write_str(1, b") ...\n");
    drop(arena);

    let mut list_arena = MmapArena::new(16 * 1024)?;
    let list = list_arena.slice_mut();
    let diversions = diversions::Diversions::load().or_else(|| {
        write_str(2, b"dpkg: invalid or unreadable diversions database\n");
        None
    })?;
    let len = extract::extract(&mut archive, &data, list, &diversions, package).or_else(|| {
        write_str(2, b"dpkg: failed to extract data.tar\n");
        None
    })?;
    drop(archive);
    remove_obsolete(list_path.path(), &list[..len], &diversions, package)?;
    transaction::write_atomic(list_path.path(), &list[..len], 0o644)?;
    drop(list_arena);

    transaction::unpack_finish(package)?;
    triggers::activate(package)?;
    if configure { transaction::configure(lock, package)?; }
    Some(())
}

fn remove_obsolete(
    list_path: &[u8], keep: &[u8], diversions: &diversions::Diversions, package: &[u8],
) -> Option<()> {
    let mut arena = MmapArena::new(16 * 1024)?;
    let list = arena.slice_mut();
    let len = match read_file_exact(list_path, list) {
        Ok(len) => len,
        Err(-2) => return Some(()),
        Err(_) => return None,
    };
    for path in list[..len].rsplit(|&byte| byte == b'\n') {
        if path.is_empty() || path == b"/." || keep.split(|&byte| byte == b'\n').any(|p| p == path) {
            continue;
        }
        let mut normalized = [0; 256];
        let absolute = path.strip_prefix(b"/")?;
        if sanitize_tar_path(absolute, &mut normalized)? != absolute || absolute.is_empty() {
            return None;
        }
        let path = diversions.resolve(path, package);
        let mut stat = Stat::default();
        for (index, &byte) in path.iter().enumerate().skip(1) {
            if byte == b'/' {
                match sys_stat(&path[..index], &mut stat, true) {
                    -2 => break,
                    0 if stat.st_mode & S_IFMT == S_IFDIR => {}
                    _ => return None,
                }
            }
        }
        match sys_stat(path, &mut stat, true) {
            -2 => {}
            0 if stat.st_mode & S_IFMT == S_IFDIR => {
                if !matches!(sys_unlink(path, true), 0 | -2 | -39) { return None; }
            }
            0 => {
                if !matches!(sys_unlink(path, false), 0 | -2) { return None; }
            }
            _ => return None,
        }
    }
    Some(())
}

fn remove_pkg(lock: &transaction::Lock, package: &[u8], purge: bool) -> Option<()> {
    if !valid_pkg_name(package) { return None; }
    let db = transaction::Database::load()?;
    let Some(stanza) = db.find(package) else { return Some(()) };
    let meta = transaction::Package::parse(stanza)?;
    let remove = !transaction::is_remnant(stanza);
    if remove {
        transaction::start_removal(lock, &db, stanza, meta)?;
        let list = transaction::InfoPath::new(package, b"list")?;
        let diversions = diversions::Diversions::load()?;
        remove_obsolete(list.path(), b"", &diversions, package)?;
    }
    transaction::finish_removal(lock, &db, stanza, meta, remove, purge)?;
    write_str(1, if purge { b"Purging " } else { b"Removing " });
    write_str(1, package);
    write_str(1, b" ...\n");
    Some(())
}

fn transacted(process_pending: bool, operation: impl FnOnce(&transaction::Lock) -> Option<()>) -> i32 {
    let run = |lock: &transaction::Lock| {
        operation(lock)?;
        if process_pending {
            triggers::process(lock)?;
        }
        Some(())
    };
    if transaction::Lock::acquire().as_ref().and_then(run).is_some() {
        0
    } else {
        write_str(2, b"dpkg: package transaction failed\n");
        2
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn entry_main(stack: *const usize) -> ! {
    let (argv_ptr, argc, _, _) = parse_stack(stack);
    let mut args: [&[u8]; 32] = [b""; 32];
    let n = argc.min(32);
    for i in 0..n {
        let p = unsafe { *argv_ptr.add(i) } as *const u8;
        if !p.is_null() {
            args[i] = unsafe { cstr_slice(p) };
        }
    }
    let cmd = if n > 0 { basename(args[0]) } else { b"dpkg" };
    let rc = if cmd == b"dpkg-trigger" {
        triggers::command(&args[1..n])
    } else if cmd == b"dpkg-query" {
        cmd_query(&args[1..n])
    } else {
        match &args[1..n] {
            [b"--print-architecture"] => {
                write_str(1, NATIVE_ARCH);
                write_str(1, b"\n");
                0
            }
            [b"--audit"] | [b"-C"] => if transaction::audit().is_some() { 0 } else { 2 },
            [b"--compare-versions", a, op, b] => {
                let ord = cmp_ver(a, b);
                let ok = match *op {
                    b"lt" | b"<<" => ord.is_lt(),
                    b"le" | b"<=" => ord.is_le(),
                    b"eq" | b"=" => ord.is_eq(),
                    b"ne" | b"!=" => ord.is_ne(),
                    b"ge" | b">=" => ord.is_ge(),
                    b"gt" | b">>" => ord.is_gt(),
                    _ => false,
                };
                if ok { 0 } else { 1 }
            }
            [b"-i" | b"--install", deb] => transacted(true, |lock| install_deb(lock, deb, true)),
            [b"--unpack", deb] => transacted(false, |lock| install_deb(lock, deb, false)),
            [b"--configure", b"-a" | b"--pending"] => transacted(true, transaction::configure_all),
            [b"--configure", pkg] => transacted(true, |lock| transaction::configure(lock, pkg)),
            [b"--triggers-only", b"-a" | b"--pending"] => transacted(true, |_| Some(())),
            [b"-r" | b"--remove", pkg] => transacted(true, |lock| remove_pkg(lock, pkg, false)),
            [b"-P" | b"--purge", pkg] => transacted(true, |lock| remove_pkg(lock, pkg, true)),
            [b"-W", ..] | [b"-s", ..] | [b"-L", ..] | [b"-l", ..] => cmd_query(&args[1..n]),
            _ => {
                write_str(2, b"resolute-dpkg-pure v0.9 (no_std): use -i, --unpack, --configure, -r, -P, -l, -W, -s, -L, --audit, --print-architecture, --compare-versions\n");
                2
            }
        }
    };
    sys_exit(rc as usize)
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    write_str(2, b"resolute-dpkg-pure: panic\n");
    sys_exit(125)
}
