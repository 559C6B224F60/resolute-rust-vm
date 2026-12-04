// SPDX-License-Identifier: MIT
use crate::*;

pub fn env_get<'a>(envp: &'a [*const u8], key: &[u8]) -> Option<&'a [u8]> {
    for &p in envp {
        if p.is_null() {
            continue;
        }
        let s = unsafe { cstr_slice(p) };
        if let Some(rest) = s.strip_prefix(key) {
            if let Some(val) = rest.strip_prefix(b"=") {
                return Some(val);
            }
        }
    }
    None
}

fn parse_u64(s: &[u8]) -> Option<u64> {
    if s.is_empty() {
        return None;
    }
    let mut v: u64 = 0;
    for &b in s {
        if !b.is_ascii_digit() {
            return None;
        }
        v = v.checked_mul(10)?.checked_add((b - b'0') as u64)?;
    }
    Some(v)
}

fn parse_octal(s: &[u8]) -> Option<usize> {
    if s.is_empty() {
        return None;
    }
    let mut v = 0usize;
    for &b in s {
        if !(b'0'..=b'7').contains(&b) {
            return None;
        }
        v = v.checked_mul(8)?.checked_add((b - b'0') as usize)?;
    }
    Some(v)
}

pub fn dispatch_applet(name: &[u8], args: &[&[u8]], envp: &[*const u8]) -> Option<i32> {
    match name {
        b"true" | b":" => Some(0),
        b"false" => Some(1),
        b"echo" => Some(cmd_echo(args)),
        b"printf" => Some(cmd_printf(args)),
        b"pwd" => Some(cmd_pwd()),
        b"ls" => Some(cmd_ls(args)),
        b"cat" => Some(cmd_cat(args)),
        b"cp" => Some(cmd_cp(args)),
        b"mv" => Some(cmd_mv(args)),
        b"rm" => Some(cmd_rm(args)),
        b"mkdir" => Some(cmd_mkdir(args)),
        b"ln" => Some(cmd_ln(args)),
        b"chmod" => Some(cmd_chmod(args)),
        b"sync" => {
            sys_sync();
            Some(0)
        }
        b"ps" => Some(cmd_ps()),
        b"uname" => Some(cmd_uname(args)),
        b"vm-status" => Some(cmd_vm_status()),
        b"wc" => Some(cmd_wc(args)),
        b"head" => Some(cmd_head(args)),
        b"tail" => Some(cmd_tail(args)),
        b"grep" => Some(cmd_grep(args)),
        b"test" => Some(cmd_test(args, false)),
        b"[" => Some(cmd_test(args, true)),
        b"env" => Some(cmd_env(envp)),
        _ => None,
    }
}

fn cmd_echo(args: &[&[u8]]) -> i32 {
    let mut newline = true;
    let mut i = 0;
    if args.first() == Some(&b"-n".as_slice()) {
        newline = false;
        i = 1;
    }
    let mut first = true;
    while i < args.len() {
        if !first {
            write_str(1, b" ");
        }
        first = false;
        write_str(1, args[i]);
        i += 1;
    }
    if newline {
        write_str(1, b"\n");
    }
    0
}

fn write_escaped_printf(fmt: &[u8], args: &[&[u8]]) {
    let mut arg_idx = 0usize;
    let mut i = 0usize;
    while i < fmt.len() {
        if fmt[i] == b'\\' && i + 1 < fmt.len() {
            let b = match fmt[i + 1] {
                b'n' => b'\n',
                b'r' => b'\r',
                b't' => b'\t',
                b'\\' => b'\\',
                other => {
                    write_str(1, &[b'\\', other]);
                    i += 2;
                    continue;
                }
            };
            write_str(1, &[b]);
            i += 2;
        } else if fmt[i] == b'%' && i + 1 < fmt.len() {
            match fmt[i + 1] {
                b'%' => {
                    write_str(1, b"%");
                    i += 2;
                }
                b's' => {
                    if let Some(a) = args.get(arg_idx) {
                        write_str(1, a);
                    }
                    arg_idx += 1;
                    i += 2;
                }
                b'd' | b'i' | b'u' => {
                    if let Some(a) = args.get(arg_idx) {
                        if let Some(v) = parse_u64(a) {
                            write_u64(1, v);
                        } else {
                            write_str(1, b"0");
                        }
                    } else {
                        write_str(1, b"0");
                    }
                    arg_idx += 1;
                    i += 2;
                }
                other => {
                    write_str(1, &[b'%', other]);
                    i += 2;
                }
            }
        } else {
            write_str(1, &fmt[i..i + 1]);
            i += 1;
        }
    }
}

fn cmd_printf(args: &[&[u8]]) -> i32 {
    if let Some((fmt, rest)) = args.split_first() {
        write_escaped_printf(fmt, rest);
    }
    0
}

fn cmd_pwd() -> i32 {
    let mut buf = [0u8; 512];
    let rc = sys_getcwd(&mut buf);
    if rc > 0 {
        let len = (rc as usize).saturating_sub(1);
        write_str(1, &buf[..len]);
        write_str(1, b"\n");
        0
    } else {
        write_str(2, b"pwd: error\n");
        1
    }
}

fn list_dir(path: &[u8], long: bool) -> i32 {
    let mut st = Stat::default();
    if sys_stat(path, &mut st, false) < 0 {
        write_str(2, b"ls: cannot access ");
        write_str(2, path);
        write_str(2, b"\n");
        return 1;
    }
    if (st.st_mode & S_IFMT) != S_IFDIR {
        if long {
            write_u64(1, st.st_size.max(0) as u64);
            write_str(1, b"\t");
        }
        write_str(1, path);
        write_str(1, b"\n");
        return 0;
    }
    let fd = sys_open(path, O_RDONLY | O_DIRECTORY, 0);
    if fd < 0 {
        write_str(2, b"ls: cannot open ");
        write_str(2, path);
        write_str(2, b"\n");
        return 1;
    }
    let mut buf = [0u8; 2048];
    loop {
        let n = sys_getdents64(fd as usize, &mut buf);
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        let limit = n as usize;
        while off + 19 <= limit {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            if reclen < 19 || off + reclen > limit {
                break;
            }
            let dtype = buf[off + 18];
            let name_bytes = &buf[off + 19..off + reclen];
            let end = name_bytes.iter().position(|&b| b == 0).unwrap_or(name_bytes.len());
            let name = &name_bytes[..end];
            if name != b"." && name != b".." {
                if long {
                    let kind = match dtype {
                        4 => b"d ",
                        10 => b"l ",
                        _ => b"- ",
                    };
                    write_str(1, kind);
                }
                write_str(1, name);
                if dtype == 4 {
                    write_str(1, b"/");
                }
                write_str(1, b"\n");
            }
            off += reclen;
        }
    }
    let _ = sys_close(fd as usize);
    0
}

fn cmd_ls(args: &[&[u8]]) -> i32 {
    let mut long = false;
    let mut targets: [&[u8]; 32] = [b""; 32];
    let mut count = 0usize;
    for &a in args {
        if a.starts_with(b"-") && a.len() > 1 {
            if a.contains(&b'l') {
                long = true;
            }
        } else if count < targets.len() {
            targets[count] = a;
            count += 1;
        }
    }
    if count == 0 {
        return list_dir(b".", long);
    }
    let mut rc = 0;
    for &t in &targets[..count] {
        if count > 1 {
            write_str(1, t);
            write_str(1, b":\n");
        }
        if list_dir(t, long) != 0 {
            rc = 1;
        }
    }
    rc
}

fn copy_fd(in_fd: usize, out_fd: usize) -> i32 {
    let mut buf = [0u8; 4096];
    loop {
        let n = sys_read(in_fd, &mut buf);
        if n == -4 {
            continue;
        }
        if n < 0 {
            return 1;
        }
        if n == 0 {
            return 0;
        }
        if write_all(out_fd, &buf[..n as usize]) < 0 {
            return 1;
        }
    }
}

fn cmd_cat(args: &[&[u8]]) -> i32 {
    if args.is_empty() {
        return copy_fd(0, 1);
    }
    let mut rc = 0;
    for &path in args {
        if path == b"-" {
            if copy_fd(0, 1) != 0 {
                rc = 1;
            }
            continue;
        }
        let fd = sys_open(path, O_RDONLY, 0);
        if fd < 0 {
            write_str(2, b"cat: ");
            write_str(2, path);
            write_str(2, b": open failed\n");
            rc = 1;
            continue;
        }
        if copy_fd(fd as usize, 1) != 0 {
            rc = 1;
        }
        let _ = sys_close(fd as usize);
    }
    rc
}

fn cmd_cp(args: &[&[u8]]) -> i32 {
    let mut pos = 0;
    while pos < args.len() && args[pos].starts_with(b"-") {
        pos += 1;
    }
    if pos + 2 != args.len() {
        write_str(2, b"usage: cp SRC DST\n");
        return 1;
    }
    let src = args[pos];
    let dst = args[pos + 1];
    let mut st = Stat::default();
    let mode = if sys_stat(src, &mut st, false) == 0 {
        (st.st_mode as usize) & 0o777
    } else {
        0o644
    };
    let in_fd = sys_open(src, O_RDONLY, 0);
    if in_fd < 0 {
        write_str(2, b"cp: cannot open source\n");
        return 1;
    }
    let out_fd = sys_open(dst, O_WRONLY | O_CREAT | O_TRUNC, mode);
    if out_fd < 0 {
        let _ = sys_close(in_fd as usize);
        write_str(2, b"cp: cannot create destination\n");
        return 1;
    }
    let rc = copy_fd(in_fd as usize, out_fd as usize);
    let _ = sys_close(in_fd as usize);
    let _ = sys_close(out_fd as usize);
    rc
}

fn cmd_mv(args: &[&[u8]]) -> i32 {
    let mut pos = 0;
    while pos < args.len() && args[pos].starts_with(b"-") {
        pos += 1;
    }
    if pos + 2 != args.len() {
        write_str(2, b"usage: mv SRC DST\n");
        return 1;
    }
    if sys_rename(args[pos], args[pos + 1]) < 0 {
        write_str(2, b"mv: rename failed\n");
        return 1;
    }
    0
}

fn rm_recursive(path: &[u8], force: bool, recursive: bool) -> i32 {
    let mut st = Stat::default();
    if sys_stat(path, &mut st, true) < 0 {
        return if force { 0 } else { 1 };
    }
    if (st.st_mode & S_IFMT) == S_IFDIR {
        if !recursive {
            return 1;
        }
        let fd = sys_open(path, O_RDONLY | O_DIRECTORY, 0);
        if fd < 0 {
            return 1;
        }
        let mut buf = [0u8; 2048];
        let mut child_buf = [0u8; 512];
        loop {
            let n = sys_getdents64(fd as usize, &mut buf);
            if n <= 0 {
                break;
            }
            let mut off = 0usize;
            let limit = n as usize;
            while off + 19 <= limit {
                let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
                if reclen < 19 || off + reclen > limit {
                    break;
                }
                let raw = &buf[off + 19..off + reclen];
                let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
                let name = &raw[..end];
                if name != b"." && name != b".." && path.len() + 1 + name.len() < child_buf.len() {
                    child_buf[..path.len()].copy_from_slice(path);
                    child_buf[path.len()] = b'/';
                    child_buf[path.len() + 1..path.len() + 1 + name.len()].copy_from_slice(name);
                    let _ = rm_recursive(&child_buf[..path.len() + 1 + name.len()], force, true);
                }
                off += reclen;
            }
        }
        let _ = sys_close(fd as usize);
        if sys_unlink(path, true) < 0 { 1 } else { 0 }
    } else if sys_unlink(path, false) < 0 {
        if force { 0 } else { 1 }
    } else {
        0
    }
}

fn cmd_rm(args: &[&[u8]]) -> i32 {
    let mut force = false;
    let mut recursive = false;
    let mut rc = 0;
    let mut had_target = false;
    for &a in args {
        if a.starts_with(b"-") && a.len() > 1 {
            if a.contains(&b'f') {
                force = true;
            }
            if a.contains(&b'r') || a.contains(&b'R') {
                recursive = true;
            }
        } else {
            had_target = true;
            if rm_recursive(a, force, recursive) != 0 {
                write_str(2, b"rm: failed on ");
                write_str(2, a);
                write_str(2, b"\n");
                rc = 1;
            }
        }
    }
    if !had_target && !force {
        write_str(2, b"usage: rm [-rf] PATH...\n");
        return 1;
    }
    rc
}

fn mkdir_p(path: &[u8]) -> i32 {
    let mut buf = [0u8; 512];
    if path.is_empty() || path.len() >= buf.len() {
        return 1;
    }
    buf[..path.len()].copy_from_slice(path);
    for i in 1..path.len() {
        if buf[i] == b'/' {
            let rc = sys_mkdir(&buf[..i], 0o755);
            if rc < 0 && rc != -17 {
                return 1;
            }
        }
    }
    let rc = sys_mkdir(path, 0o755);
    if rc < 0 && rc != -17 { 1 } else { 0 }
}

fn cmd_mkdir(args: &[&[u8]]) -> i32 {
    let mut parents = false;
    let mut rc = 0;
    for &a in args {
        if a == b"-p" {
            parents = true;
        } else if parents {
            if mkdir_p(a) != 0 {
                rc = 1;
            }
        } else if sys_mkdir(a, 0o755) < 0 {
            write_str(2, b"mkdir: failed on ");
            write_str(2, a);
            write_str(2, b"\n");
            rc = 1;
        }
    }
    rc
}

fn cmd_ln(args: &[&[u8]]) -> i32 {
    let mut sym = false;
    let mut force = false;
    let mut paths: [&[u8]; 2] = [b""; 2];
    let mut n = 0;
    for &a in args {
        if a.starts_with(b"-") && a.len() > 1 {
            if a.contains(&b's') {
                sym = true;
            }
            if a.contains(&b'f') {
                force = true;
            }
        } else if n < 2 {
            paths[n] = a;
            n += 1;
        }
    }
    if !sym || n != 2 {
        write_str(2, b"usage: ln -s [-f] TARGET LINK\n");
        return 1;
    }
    if force {
        let _ = sys_unlink(paths[1], false);
    }
    if sys_symlink(paths[0], paths[1]) < 0 {
        write_str(2, b"ln: symlink failed\n");
        return 1;
    }
    0
}

fn cmd_chmod(args: &[&[u8]]) -> i32 {
    if args.len() < 2 {
        write_str(2, b"usage: chmod OCTAL PATH...\n");
        return 1;
    }
    let Some(mode) = parse_octal(args[0]) else {
        write_str(2, b"chmod: invalid mode\n");
        return 1;
    };
    let mut rc = 0;
    for &p in &args[1..] {
        if sys_chmod(p, mode) < 0 {
            write_str(2, b"chmod: failed on ");
            write_str(2, p);
            write_str(2, b"\n");
            rc = 1;
        }
    }
    rc
}

fn cmd_ps() -> i32 {
    let fd = sys_open(b"/proc", O_RDONLY | O_DIRECTORY, 0);
    if fd < 0 {
        write_str(2, b"ps: /proc unavailable\n");
        return 1;
    }
    write_str(1, b"PID\tCOMM\n");
    let mut buf = [0u8; 2048];
    loop {
        let n = sys_getdents64(fd as usize, &mut buf);
        if n <= 0 {
            break;
        }
        let mut off = 0usize;
        let limit = n as usize;
        while off + 19 <= limit {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            if reclen < 19 || off + reclen > limit {
                break;
            }
            let raw = &buf[off + 19..off + reclen];
            let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
            let name = &raw[..end];
            if !name.is_empty() && name.iter().all(u8::is_ascii_digit) {
                let mut pbuf = [0u8; 64];
                let prefix = b"/proc/";
                let suffix = b"/comm";
                if prefix.len() + name.len() + suffix.len() < pbuf.len() {
                    pbuf[..prefix.len()].copy_from_slice(prefix);
                    pbuf[prefix.len()..prefix.len() + name.len()].copy_from_slice(name);
                    pbuf[prefix.len() + name.len()..prefix.len() + name.len() + suffix.len()]
                        .copy_from_slice(suffix);
                    let plen = prefix.len() + name.len() + suffix.len();
                    let mut comm = [0u8; 128];
                    let cn = read_file_into(&pbuf[..plen], &mut comm).unwrap_or(0);
                    write_str(1, name);
                    write_str(1, b"\t");
                    if cn > 0 {
                        let trimmed = comm[..cn].strip_suffix(b"\n").unwrap_or(&comm[..cn]);
                        write_str(1, trimmed);
                    } else {
                        write_str(1, b"?");
                    }
                    write_str(1, b"\n");
                }
            }
            off += reclen;
        }
    }
    let _ = sys_close(fd as usize);
    0
}

fn cfield(bytes: &[u8; 65]) -> &[u8] {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    &bytes[..end]
}

fn cmd_uname(args: &[&[u8]]) -> i32 {
    let mut u = UtsName::default();
    if sys_uname(&mut u) < 0 {
        return 1;
    }
    let (mut s, mut n, mut r, mut v, mut m) = (false, false, false, false, false);
    for &a in args {
        match a {
            b"-a" => {
                s = true;
                n = true;
                r = true;
                v = true;
                m = true;
            }
            b"-s" => s = true,
            b"-n" => n = true,
            b"-r" => r = true,
            b"-v" => v = true,
            b"-m" => m = true,
            _ => {}
        }
    }
    if !(s || n || r || v || m) {
        s = true;
    }
    let mut first = true;
    for (flag, val) in [
        (s, cfield(&u.sysname)),
        (n, cfield(&u.nodename)),
        (r, cfield(&u.release)),
        (v, cfield(&u.version)),
        (m, cfield(&u.machine)),
    ] {
        if flag {
            if !first {
                write_str(1, b" ");
            }
            first = false;
            write_str(1, val);
        }
    }
    write_str(1, b"\n");
    0
}

pub fn cmd_vm_status() -> i32 {
    let mut u = UtsName::default();
    if sys_uname(&mut u) == 0 {
        write_str(1, b"Resolute Rust VM v0.9 (");
        write_str(1, cfield(&u.machine));
        write_str(1, b" / ");
        write_str(1, cfield(&u.release));
        write_str(1, b")\n");
    } else {
        write_str(1, b"Resolute Rust VM v0.9\n");
    }
    let mut buf = [0u8; 4096];
    for path in [b"/etc/os-release".as_slice(), b"/proc/meminfo".as_slice()] {
        if let Ok(n) = read_file_into(path, &mut buf) {
            for row in buf[..n].split(|&b| b == b'\n') {
                if row.starts_with(b"PRETTY_NAME=")
                    || row.starts_with(b"MemTotal:")
                    || row.starts_with(b"MemAvailable:")
                {
                    write_str(1, row);
                    write_str(1, b"\n");
                }
            }
        }
    }
    0
}

fn wc_fd(fd: usize) -> (u64, u64, u64) {
    let (mut lines, mut words, mut bytes) = (0u64, 0u64, 0u64);
    let mut in_word = false;
    let mut buf = [0u8; 2048];
    loop {
        let n = sys_read(fd, &mut buf);
        if n == -4 {
            continue;
        }
        if n <= 0 {
            break;
        }
        let chunk = &buf[..n as usize];
        bytes += chunk.len() as u64;
        for &b in chunk {
            if b == b'\n' {
                lines += 1;
            }
            if b.is_ascii_whitespace() {
                in_word = false;
            } else if !in_word {
                in_word = true;
                words += 1;
            }
        }
    }
    (lines, words, bytes)
}

fn cmd_wc(args: &[&[u8]]) -> i32 {
    let (mut want_l, mut want_w, mut want_c) = (false, false, false);
    let mut files: [&[u8]; 16] = [b""; 16];
    let mut nf = 0;
    for &a in args {
        if a.starts_with(b"-") && a.len() > 1 {
            for &ch in &a[1..] {
                match ch {
                    b'l' => want_l = true,
                    b'w' => want_w = true,
                    b'c' => want_c = true,
                    _ => {}
                }
            }
        } else if nf < files.len() {
            files[nf] = a;
            nf += 1;
        }
    }
    if !(want_l || want_w || want_c) {
        want_l = true;
        want_w = true;
        want_c = true;
    }
    let print_counts = |l: u64, w: u64, c: u64, name: Option<&[u8]>| {
        let mut first = true;
        for (flag, val) in [(want_l, l), (want_w, w), (want_c, c)] {
            if flag {
                if !first {
                    write_str(1, b" ");
                }
                first = false;
                write_u64(1, val);
            }
        }
        if let Some(n) = name {
            write_str(1, b" ");
            write_str(1, n);
        }
        write_str(1, b"\n");
    };
    if nf == 0 {
        let (l, w, c) = wc_fd(0);
        print_counts(l, w, c, None);
        return 0;
    }
    let mut rc = 0;
    for &f in &files[..nf] {
        let fd = sys_open(f, O_RDONLY, 0);
        if fd < 0 {
            rc = 1;
            continue;
        }
        let (l, w, c) = wc_fd(fd as usize);
        let _ = sys_close(fd as usize);
        print_counts(l, w, c, Some(f));
    }
    rc
}

fn parse_line_count(args: &[&[u8]]) -> (usize, usize) {
    let mut n = 10usize;
    let mut i = 0;
    if args.first() == Some(&b"-n".as_slice()) && args.len() >= 2 {
        n = parse_u64(args[1]).unwrap_or(10) as usize;
        i = 2;
    } else if let Some(rest) = args.first().and_then(|a| a.strip_prefix(b"-")) {
        if let Some(v) = parse_u64(rest) {
            n = v as usize;
            i = 1;
        }
    }
    (n, i)
}

fn cmd_head(args: &[&[u8]]) -> i32 {
    let (max_lines, start) = parse_line_count(args);
    let fd = if let Some(&p) = args.get(start) {
        let f = sys_open(p, O_RDONLY, 0);
        if f < 0 {
            return 1;
        }
        f as usize
    } else {
        0
    };
    let mut buf = [0u8; 2048];
    let mut lines = 0usize;
    'outer: loop {
        let n = sys_read(fd, &mut buf);
        if n <= 0 {
            break;
        }
        for i in 0..n as usize {
            write_str(1, &buf[i..i + 1]);
            if buf[i] == b'\n' {
                lines += 1;
                if lines >= max_lines {
                    break 'outer;
                }
            }
        }
    }
    if fd != 0 {
        let _ = sys_close(fd);
    }
    0
}

fn cmd_tail(args: &[&[u8]]) -> i32 {
    let (want_lines, start) = parse_line_count(args);
    let mut buf = [0u8; 16384];
    let used = if let Some(&p) = args.get(start) {
        match read_file_into(p, &mut buf) {
            Ok(n) => n,
            Err(_) => return 1,
        }
    } else {
        let mut u = 0;
        while u < buf.len() {
            let n = sys_read(0, &mut buf[u..]);
            if n <= 0 {
                break;
            }
            u += n as usize;
        }
        u
    };
    if want_lines == 0 || used == 0 {
        return 0;
    }
    let data = &buf[..used];
    let mut count = 0usize;
    let mut idx = data.len();
    if data.ends_with(b"\n") {
        idx -= 1;
    }
    while idx > 0 {
        idx -= 1;
        if data[idx] == b'\n' {
            count += 1;
            if count == want_lines {
                write_str(1, &data[idx + 1..]);
                return 0;
            }
        }
    }
    write_str(1, data);
    0
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn cmd_grep(args: &[&[u8]]) -> i32 {
    let mut quiet = false;
    let mut idx = 0;
    while idx < args.len() && args[idx].starts_with(b"-") {
        if args[idx].contains(&b'q') {
            quiet = true;
        }
        idx += 1;
    }
    let Some(&pattern) = args.get(idx) else {
        return 2;
    };
    let mut buf = [0u8; 32768];
    let used = if let Some(&p) = args.get(idx + 1) {
        match read_file_into(p, &mut buf) {
            Ok(n) => n,
            Err(_) => return 2,
        }
    } else {
        let mut u = 0;
        while u < buf.len() {
            let n = sys_read(0, &mut buf[u..]);
            if n <= 0 {
                break;
            }
            u += n as usize;
        }
        u
    };
    let mut matched = false;
    for line in buf[..used].split(|&b| b == b'\n') {
        if line.is_empty() && !pattern.is_empty() {
            continue;
        }
        if contains_subslice(line, pattern) {
            matched = true;
            if quiet {
                return 0;
            }
            write_str(1, line);
            write_str(1, b"\n");
        }
    }
    if matched { 0 } else { 1 }
}

fn cmd_test(mut args: &[&[u8]], bracket: bool) -> i32 {
    if bracket {
        if args.last() != Some(&b"]".as_slice()) {
            return 2;
        }
        args = &args[..args.len() - 1];
    }
    let mut negate = false;
    while let [b"!", next, rest @ ..] = args {
        if rest.len() == 1
            && matches!(*next, b"=" | b"!=" | b"-eq" | b"-ne" | b"-lt" | b"-le" | b"-gt" | b"-ge")
        {
            break;
        }
        negate = !negate;
        args = &args[1..];
    }
    let ok = match args {
        [] => false,
        [a] => !a.is_empty(),
        [b"-n", a] => !a.is_empty(),
        [b"-z", a] => a.is_empty(),
        [b"-e", p] => sys_stat(p, &mut Stat::default(), false) == 0,
        [b"-f", p] => {
            let mut st = Stat::default();
            sys_stat(p, &mut st, false) == 0 && (st.st_mode & S_IFMT) == S_IFREG
        }
        [b"-d", p] => {
            let mut st = Stat::default();
            sys_stat(p, &mut st, false) == 0 && (st.st_mode & S_IFMT) == S_IFDIR
        }
        [b"-L", p] | [b"-h", p] => {
            let mut st = Stat::default();
            sys_stat(p, &mut st, true) == 0 && (st.st_mode & S_IFMT) == S_IFLNK
        }
        [b"-s", p] => {
            let mut st = Stat::default();
            sys_stat(p, &mut st, false) == 0 && st.st_size > 0
        }
        [a, b"=", b] => a == b,
        [a, b"!=", b] => a != b,
        [a, b"-eq", b] => parse_u64(a) == parse_u64(b) && parse_u64(a).is_some(),
        [a, b"-ne", b] => parse_u64(a) != parse_u64(b),
        [a, b"-lt", b] => parse_u64(a).zip(parse_u64(b)).is_some_and(|(x, y)| x < y),
        [a, b"-le", b] => parse_u64(a).zip(parse_u64(b)).is_some_and(|(x, y)| x <= y),
        [a, b"-gt", b] => parse_u64(a).zip(parse_u64(b)).is_some_and(|(x, y)| x > y),
        [a, b"-ge", b] => parse_u64(a).zip(parse_u64(b)).is_some_and(|(x, y)| x >= y),
        _ => return 2,
    };
    if ok ^ negate { 0 } else { 1 }
}

fn cmd_env(envp: &[*const u8]) -> i32 {
    for &p in envp {
        if !p.is_null() {
            write_str(1, unsafe { cstr_slice(p) });
            write_str(1, b"\n");
        }
    }
    0
}
