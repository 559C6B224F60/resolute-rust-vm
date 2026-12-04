// SPDX-License-Identifier: MIT
//! Pure-Rust `#![no_std]` `find`, `xargs`, and `tar` (USTAR + gzip).

use resolute_nostd_core::gzip::{gunzip, gzip_compress};
use resolute_nostd_core::{MmapVec, read_fd_all, read_path_all};
use resolute_os_rt::{
    O_CREAT, O_DIRECTORY, O_RDONLY, O_TRUNC, O_WRONLY, S_IFDIR, S_IFLNK, S_IFMT, S_IFREG, Stat,
    basename, sys_chmod, sys_close, sys_execve, sys_exit, sys_fork, sys_getdents64, sys_mkdir,
    sys_open, sys_readlink, sys_stat, sys_symlink, sys_unlink, sys_waitpid, wait_exit_code,
    write_all, write_str,
};

pub fn glob_match(pat: &[u8], text: &[u8], icase: bool) -> bool {
    let mut pi = 0usize;
    let mut ti = 0usize;
    let mut star_pi = None;
    let mut star_ti = 0usize;
    while ti < text.len() {
        if pi < pat.len() && (pat[pi] == b'?' || eq_c(pat[pi], text[ti], icase)) {
            pi += 1;
            ti += 1;
        } else if pi < pat.len() && pat[pi] == b'*' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < pat.len() && pat[pi] == b'*' {
        pi += 1;
    }
    pi == pat.len()
}

fn eq_c(a: u8, b: u8, icase: bool) -> bool {
    if icase { a.to_ascii_lowercase() == b.to_ascii_lowercase() } else { a == b }
}

// ============================================================================
// find
// ============================================================================
struct FindOpts<'a> {
    name: Option<&'a [u8]>,
    iname: Option<&'a [u8]>,
    path_pat: Option<&'a [u8]>,
    ftype: Option<u8>,
    maxdepth: Option<usize>,
    mindepth: usize,
    empty_only: bool,
    negate: bool,
    print0: bool,
    delete: bool,
    exec_cmd: &'a [&'a [u8]],
}

pub fn cmd_find(args: &[&[u8]], envp: *const usize) -> usize {
    let mut roots: [&[u8]; 8] = [b""; 8];
    let mut nroots = 0usize;
    let mut i = 0usize;
    while i < args.len() && !args[i].starts_with(b"-") && args[i] != b"!" && args[i] != b"(" {
        if nroots < roots.len() { roots[nroots] = args[i]; nroots += 1; }
        i += 1;
    }
    if nroots == 0 {
        roots[0] = b".";
        nroots = 1;
    }

    let mut opts = FindOpts {
        name: None, iname: None, path_pat: None, ftype: None,
        maxdepth: None, mindepth: 0, empty_only: false, negate: false,
        print0: false, delete: false, exec_cmd: &[],
    };

    while i < args.len() {
        let a = args[i];
        if a == b"!" || a == b"-not" {
            opts.negate = true;
        } else if a == b"-name" && i + 1 < args.len() {
            i += 1; opts.name = Some(args[i]);
        } else if a == b"-iname" && i + 1 < args.len() {
            i += 1; opts.iname = Some(args[i]);
        } else if a == b"-path" && i + 1 < args.len() {
            i += 1; opts.path_pat = Some(args[i]);
        } else if a == b"-type" && i + 1 < args.len() {
            i += 1; opts.ftype = args[i].first().copied();
        } else if a == b"-maxdepth" && i + 1 < args.len() {
            i += 1; opts.maxdepth = parse_usize(args[i]);
        } else if a == b"-mindepth" && i + 1 < args.len() {
            i += 1; opts.mindepth = parse_usize(args[i]).unwrap_or(0);
        } else if a == b"-empty" {
            opts.empty_only = true;
        } else if a == b"-print0" {
            opts.print0 = true;
        } else if a == b"-delete" {
            opts.delete = true;
        } else if a == b"-exec" {
            let start = i + 1;
            let mut end = start;
            while end < args.len() && args[end] != b";" && args[end] != b"+" {
                end += 1;
            }
            opts.exec_cmd = &args[start..end];
            i = end;
        }
        i += 1;
    }

    for r in 0..nroots {
        find_walk(roots[r], 0, &opts, envp);
    }
    0
}

fn find_walk(path: &[u8], depth: usize, opts: &FindOpts<'_>, envp: *const usize) {
    let mut st = Stat::default();
    if sys_stat(path, &mut st, true) < 0 {
        return;
    }
    let fmt = st.st_mode & S_IFMT;
    if depth >= opts.mindepth {
        let mut ok = true;
        if let Some(np) = opts.name {
            if !glob_match(np, basename(path), false) { ok = false; }
        }
        if let Some(ip) = opts.iname {
            if !glob_match(ip, basename(path), true) { ok = false; }
        }
        if let Some(pp) = opts.path_pat {
            if !glob_match(pp, path, false) { ok = false; }
        }
        if let Some(ft) = opts.ftype {
            let want = match ft {
                b'f' => S_IFREG,
                b'd' => S_IFDIR,
                b'l' => S_IFLNK,
                _ => 0,
            };
            if fmt != want { ok = false; }
        }
        if opts.empty_only && fmt == S_IFREG && st.st_size != 0 {
            ok = false;
        }
        if opts.negate { ok = !ok; }
        if ok {
            if opts.delete {
                let _ = sys_unlink(path, fmt == S_IFDIR);
            } else if !opts.exec_cmd.is_empty() {
                exec_with_arg(opts.exec_cmd, path, envp);
            } else {
                write_str(1, path);
                write_str(1, if opts.print0 { b"\0" } else { b"\n" });
            }
        }
    }

    if fmt == S_IFDIR && opts.maxdepth.is_none_or(|m| depth < m) {
        let fd = sys_open(path, O_RDONLY | O_DIRECTORY, 0);
        if fd < 0 { return; }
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
                if nm != b"." && nm != b".." {
                    let mut child = [0u8; 512];
                    let base = path.strip_suffix(b"/").unwrap_or(path);
                    let sep = if path == b"/" { 0 } else { 1 };
                    if base.len() + sep + nm.len() < child.len() {
                        child[..base.len()].copy_from_slice(base);
                        if sep == 1 { child[base.len()] = b'/'; }
                        child[base.len() + sep..base.len() + sep + nm.len()].copy_from_slice(nm);
                        find_walk(&child[..base.len() + sep + nm.len()], depth + 1, opts, envp);
                    }
                }
                off += reclen;
            }
        }
        let _ = sys_close(fd as usize);
    }
}

fn exec_with_arg(cmd: &[&[u8]], arg: &[u8], envp: *const usize) -> i32 {
    let pid = sys_fork();
    if pid == 0 {
        let mut bufs = [[0u8; 512]; 16];
        let mut ptrs = [0usize; 17];
        for (i, &c) in cmd.iter().enumerate() {
            if i >= 15 { break; }
            let s = if c == b"{}" { arg } else { c };
            let n = s.len().min(511);
            bufs[i][..n].copy_from_slice(&s[..n]);
            bufs[i][n] = 0;
            ptrs[i] = bufs[i].as_ptr() as usize;
        }
        // Lookup in PATH if not '/'
        let prog = bufs[0];
        if !cmd[0].contains(&b'/') {
            for pfx in [b"/usr/local/bin/" as &[u8], b"/usr/bin/", b"/bin/"] {
                let mut full = [0u8; 256];
                let fl = pfx.len() + cmd[0].len().min(200);
                full[..pfx.len()].copy_from_slice(pfx);
                full[pfx.len()..fl].copy_from_slice(&cmd[0][..fl - pfx.len()]);
                full[fl] = 0;
                let _ = sys_execve(full.as_ptr(), ptrs.as_ptr(), envp);
            }
        }
        let _ = sys_execve(prog.as_ptr(), ptrs.as_ptr(), envp);
        sys_exit(127);
    }
    if pid < 0 { return 1; }
    let mut st = 0i32;
    let _ = sys_waitpid(pid, &mut st);
    wait_exit_code(st)
}

// ============================================================================
// xargs
// ============================================================================
pub fn cmd_xargs(args: &[&[u8]], envp: *const usize) -> usize {
    let mut nul = false;
    let mut max_args: Option<usize> = None;
    let mut no_empty = false;
    let mut i = 0usize;
    while i < args.len() && args[i].starts_with(b"-") {
        if args[i] == b"-0" { nul = true; }
        else if args[i] == b"-r" { no_empty = true; }
        else if args[i] == b"-n" && i + 1 < args.len() {
            i += 1; max_args = parse_usize(args[i]);
        }
        i += 1;
    }
    let cmd_base: &[&[u8]] = if i < args.len() { &args[i..] } else { &[b"echo"] };
    let Some(inp) = read_fd_all(0, 4 * 1024 * 1024) else { return 1; };
    let mut items: [&[u8]; 256] = [b""; 256];
    let mut nitems = 0usize;
    let raw = inp.as_slice();
    if nul {
        for tok in raw.split(|&b| b == 0) {
            if !tok.is_empty() && nitems < items.len() {
                items[nitems] = tok;
                nitems += 1;
            }
        }
    } else {
        for tok in raw.split(|&b| b == b' ' || b == b'\t' || b == b'\n' || b == b'\r') {
            if !tok.is_empty() && nitems < items.len() {
                items[nitems] = tok;
                nitems += 1;
            }
        }
    }
    if nitems == 0 && no_empty {
        return 0;
    }
    let step = max_args.unwrap_or(nitems.max(1));
    let mut pos = 0usize;
    let mut rc = 0usize;
    while pos < nitems || (nitems == 0 && pos == 0) {
        let end = (pos + step).min(nitems);
        let pid = sys_fork();
        if pid == 0 {
            let mut bufs = [[0u8; 256]; 64];
            let mut ptrs = [0usize; 65];
            let mut argc = 0usize;
            for &c in cmd_base {
                if argc >= 63 { break; }
                let n = c.len().min(255);
                bufs[argc][..n].copy_from_slice(&c[..n]);
                ptrs[argc] = bufs[argc].as_ptr() as usize;
                argc += 1;
            }
            for &it in &items[pos..end] {
                if argc >= 63 { break; }
                let n = it.len().min(255);
                bufs[argc][..n].copy_from_slice(&it[..n]);
                ptrs[argc] = bufs[argc].as_ptr() as usize;
                argc += 1;
            }
            if !cmd_base[0].contains(&b'/') {
                for pfx in [b"/usr/local/bin/" as &[u8], b"/usr/bin/", b"/bin/"] {
                    let mut full = [0u8; 256];
                    let fl = pfx.len() + cmd_base[0].len().min(200);
                    full[..pfx.len()].copy_from_slice(pfx);
                    full[pfx.len()..fl].copy_from_slice(&cmd_base[0][..fl - pfx.len()]);
                    let _ = sys_execve(full.as_ptr(), ptrs.as_ptr(), envp);
                }
            }
            let _ = sys_execve(bufs[0].as_ptr(), ptrs.as_ptr(), envp);
            sys_exit(127);
        }
        if pid > 0 {
            let mut st = 0i32;
            let _ = sys_waitpid(pid, &mut st);
            let ec = wait_exit_code(st);
            if ec != 0 { rc = ec as usize; }
        }
        if nitems == 0 { break; }
        pos = end;
    }
    rc
}

// ============================================================================
// tar (-c/-x/-t/-f/-C/-z/-O/-v)
// ============================================================================
pub fn cmd_tar(args: &[&[u8]]) -> usize {
    let mut mode = 0u8; // b'x', b't', b'c'
    let mut gzip_mode = false;
    let mut to_stdout = false;
    let mut verbose = false;
    let mut file: Option<&[u8]> = None;
    let mut chdir_to: Option<&[u8]> = None;
    let mut targets: [&[u8]; 32] = [b""; 32];
    let mut ntargets = 0usize;

    let mut i = 0usize;
    while i < args.len() {
        let a = args[i];
        if a == b"-f" && i + 1 < args.len() { i += 1; file = Some(args[i]); }
        else if a == b"-C" && i + 1 < args.len() { i += 1; chdir_to = Some(args[i]); }
        else if a.starts_with(b"-") && !a.starts_with(b"--") {
            let chars = &a[1..];
            let mut ci = 0usize;
            while ci < chars.len() {
                match chars[ci] {
                    b'x' | b't' | b'c' => mode = chars[ci],
                    b'z' => gzip_mode = true,
                    b'O' => to_stdout = true,
                    b'v' => verbose = true,
                    b'f' => {
                        if ci + 1 < chars.len() { file = Some(&chars[ci + 1..]); }
                        else if i + 1 < args.len() { i += 1; file = Some(args[i]); }
                        break;
                    }
                    b'C' => {
                        if ci + 1 < chars.len() { chdir_to = Some(&chars[ci + 1..]); }
                        else if i + 1 < args.len() { i += 1; chdir_to = Some(args[i]); }
                        break;
                    }
                    _ => {}
                }
                ci += 1;
            }
        } else if a == b"--numeric-owner" || a == b"--preserve-permissions" {
        } else if ntargets < targets.len() {
            targets[ntargets] = a;
            ntargets += 1;
        }
        i += 1;
    }

    if mode == 0 {
        write_str(2, b"tar: must specify one of -c, -t, -x\n");
        return 2;
    }

    if mode == b'c' {
        let Some(mut tar_buf) = MmapVec::with_capacity(64 * 1024) else { return 2; };
        for ti in 0..ntargets {
            tar_append_path(targets[ti], chdir_to, verbose, &mut tar_buf);
        }
        let zeros = [0u8; 1024];
        let _ = tar_buf.extend_from_slice(&zeros);
        let final_buf = if gzip_mode {
            let Some(gz) = gzip_compress(tar_buf.as_slice()) else { return 2; };
            gz
        } else {
            tar_buf
        };
        if let Some(fp) = file {
            let _ = sys_unlink(fp, false);
            let fd = sys_open(fp, O_WRONLY | O_CREAT | O_TRUNC, 0o644);
            if fd < 0 { return 2; }
            let _ = write_all(fd as usize, final_buf.as_slice());
            let _ = sys_close(fd as usize);
        } else {
            let _ = write_all(1, final_buf.as_slice());
        }
        return 0;
    }

    let raw = match file {
        Some(fp) if fp != b"-" => match read_path_all(fp, 64 * 1024 * 1024) {
            Some(d) => d,
            None => { write_str(2, b"tar: cannot open archive\n"); return 2; }
        },
        _ => match read_fd_all(0, 64 * 1024 * 1024) {
            Some(d) => d,
            None => { write_str(2, b"tar: cannot read stdin\n"); return 2; }
        },
    };

    let tar_data = if gzip_mode || raw.as_slice().starts_with(&[0x1f, 0x8b]) {
        match gunzip(raw.as_slice()) {
            Some(d) => d,
            None => { write_str(2, b"tar: invalid gzip stream\n"); return 2; }
        }
    } else {
        raw
    };

    let buf = tar_data.as_slice();
    let mut pos = 0usize;
    while pos + 512 <= buf.len() {
        let hdr = &buf[pos..pos + 512];
        if hdr.iter().all(|&b| b == 0) { break; }
        let name = cstr_field(&hdr[0..100]);
        let prefix = cstr_field(&hdr[345..500]);
        let mode_val = parse_octal(&hdr[100..108]);
        let sz = parse_octal(&hdr[124..136]);
        let kind = hdr[156];
        pos += 512;
        if pos + sz > buf.len() { return 2; }
        let payload = &buf[pos..pos + sz];
        pos += (sz + 511) & !511;
        if kind == b'x' || kind == b'g' { continue; }

        let mut full = [0u8; 260];
        let flen;
        if !prefix.is_empty() && prefix.len() + 1 + name.len() < 256 {
            full[..prefix.len()].copy_from_slice(prefix);
            full[prefix.len()] = b'/';
            full[prefix.len() + 1..prefix.len() + 1 + name.len()].copy_from_slice(name);
            flen = prefix.len() + 1 + name.len();
        } else {
            let n = name.len().min(256);
            full[..n].copy_from_slice(&name[..n]);
            flen = n;
        }
        let rel = full[..flen].strip_prefix(b"./").unwrap_or(&full[..flen]).strip_suffix(b"/").unwrap_or(&full[..flen]);
        if rel.is_empty() { continue; }

        if mode == b't' {
            write_str(1, rel);
            write_str(1, b"\n");
            continue;
        }
        if verbose {
            write_str(2, rel);
            write_str(2, b"\n");
        }
        if to_stdout {
            if kind == b'0' || kind == 0 {
                let _ = write_all(1, payload);
            }
            continue;
        }
        // Safe path confinement (reject '..')
        if rel.starts_with(b"/") || rel.split(|&b| b == b'/').any(|c| c == b"..") {
            continue;
        }
        let mut out_path = [0u8; 512];
        let olen = if let Some(cd) = chdir_to {
            let base = cd.strip_suffix(b"/").unwrap_or(cd);
            out_path[..base.len()].copy_from_slice(base);
            out_path[base.len()] = b'/';
            out_path[base.len() + 1..base.len() + 1 + rel.len()].copy_from_slice(rel);
            base.len() + 1 + rel.len()
        } else {
            out_path[..rel.len()].copy_from_slice(rel);
            rel.len()
        };
        let dst = &out_path[..olen];
        // Ensure parent dirs
        for idx in 1..dst.len() {
            if dst[idx] == b'/' {
                let _ = sys_mkdir(&dst[..idx], 0o755);
            }
        }
        if kind == b'5' {
            let _ = sys_mkdir(dst, mode_val & 0o777);
        } else if kind == b'2' {
            let target = cstr_field(&hdr[157..257]);
            let _ = sys_unlink(dst, false);
            let _ = sys_symlink(target, dst);
        } else {
            let _ = sys_unlink(dst, false);
            let fd = sys_open(dst, O_WRONLY | O_CREAT | O_TRUNC, mode_val & 0o777);
            if fd >= 0 {
                let _ = write_all(fd as usize, payload);
                let _ = sys_close(fd as usize);
                let _ = sys_chmod(dst, mode_val & 0o777);
            }
        }
    }
    0
}

fn tar_append_path(path: &[u8], chdir_to: Option<&[u8]>, verbose: bool, out: &mut MmapVec) {
    let mut full = [0u8; 512];
    let fs_path = if let Some(cd) = chdir_to {
        let base = cd.strip_suffix(b"/").unwrap_or(cd);
        full[..base.len()].copy_from_slice(base);
        full[base.len()] = b'/';
        full[base.len() + 1..base.len() + 1 + path.len()].copy_from_slice(path);
        &full[..base.len() + 1 + path.len()]
    } else {
        path
    };
    let mut st = Stat::default();
    if sys_stat(fs_path, &mut st, true) < 0 { return; }
    let fmt = st.st_mode & S_IFMT;
    if verbose { write_str(2, path); write_str(2, b"\n"); }

    let mut hdr = [0u8; 512];
    let nlen = path.len().min(99);
    hdr[..nlen].copy_from_slice(&path[..nlen]);
    write_octal(&mut hdr[100..108], (st.st_mode & 0o7777) as usize, 7);
    write_octal(&mut hdr[108..116], 0, 7);
    write_octal(&mut hdr[116..124], 0, 7);
    let mut link_buf = [0u8; 100];
    let file_data = if fmt == S_IFREG { read_path_all(fs_path, 32 * 1024 * 1024) } else { None };
    let sz = file_data.as_ref().map_or(0, |d| d.len());
    write_octal(&mut hdr[124..136], sz, 11);
    write_octal(&mut hdr[136..148], 0, 11);
    hdr[148..156].fill(b' ');
    hdr[156] = if fmt == S_IFDIR { b'5' } else if fmt == S_IFLNK {
        let n = sys_readlink(fs_path, &mut link_buf);
        if n > 0 { hdr[157..157 + (n as usize).min(99)].copy_from_slice(&link_buf[..(n as usize).min(99)]); }
        b'2'
    } else { b'0' };
    hdr[257..263].copy_from_slice(b"ustar\0");
    hdr[263..265].copy_from_slice(b"00");
    let csum: u32 = hdr.iter().map(|&b| b as u32).sum();
    write_octal(&mut hdr[148..156], csum as usize, 6);
    hdr[154] = 0;
    hdr[155] = b' ';
    let _ = out.extend_from_slice(&hdr);

    if let Some(ref fd) = file_data {
        let _ = out.extend_from_slice(fd.as_slice());
        let rem = (512 - (fd.len() % 512)) % 512;
        if rem > 0 {
            let pad = [0u8; 512];
            let _ = out.extend_from_slice(&pad[..rem]);
        }
    }

    if fmt == S_IFDIR {
        let dfd = sys_open(fs_path, O_RDONLY | O_DIRECTORY, 0);
        if dfd < 0 { return; }
        let mut dbuf = [0u8; 2048];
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
                if nm != b"." && nm != b".." {
                    let mut cpath = [0u8; 256];
                    let p = path.strip_suffix(b"/").unwrap_or(path);
                    if p.len() + 1 + nm.len() < 256 {
                        cpath[..p.len()].copy_from_slice(p);
                        cpath[p.len()] = b'/';
                        cpath[p.len() + 1..p.len() + 1 + nm.len()].copy_from_slice(nm);
                        tar_append_path(&cpath[..p.len() + 1 + nm.len()], chdir_to, verbose, out);
                    }
                }
                off += reclen;
            }
        }
        let _ = sys_close(dfd as usize);
    }
}

fn cstr_field(b: &[u8]) -> &[u8] {
    let end = b.iter().position(|&x| x == 0).unwrap_or(b.len());
    &b[..end]
}

fn parse_octal(b: &[u8]) -> usize {
    let mut v = 0usize;
    for &c in b {
        if c == 0 || c == b' ' { if v > 0 { break; } continue; }
        if (b'0'..=b'7').contains(&c) { v = (v << 3) | ((c - b'0') as usize); }
    }
    v
}

fn write_octal(dst: &mut [u8], mut val: usize, digits: usize) {
    dst.fill(0);
    for i in (0..digits).rev() {
        dst[i] = b'0' + (val & 7) as u8;
        val >>= 3;
    }
}

fn parse_usize(s: &[u8]) -> Option<usize> {
    if s.is_empty() { return None; }
    let mut v = 0usize;
    for &b in s {
        if !b.is_ascii_digit() { return None; }
        v = v.checked_mul(10)?.checked_add((b - b'0') as usize)?;
    }
    Some(v)
}
