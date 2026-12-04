// SPDX-License-Identifier: MIT
//! Pure-Rust `#![no_std]` `grep`, `sed`, and `diff`.

use resolute_nostd_core::regex::Regex;
use resolute_nostd_core::{MmapVec, read_fd_all, read_path_all};
use resolute_os_rt::{
    O_CREAT, O_DIRECTORY, O_RDONLY, O_TRUNC, O_WRONLY, S_IFDIR, S_IFMT, Stat, sys_close,
    sys_getdents64, sys_open, sys_stat, sys_unlink, write_all, write_str, write_u64,
};

fn split_lines<'a>(data: &'a [u8]) -> impl Iterator<Item = &'a [u8]> {
    let trimmed = data.strip_suffix(b"\n").unwrap_or(data);
    trimmed.split(|&b| b == b'\n')
}

// ============================================================================
// grep
// ============================================================================
pub fn cmd_grep(args: &[&[u8]]) -> usize {
    let mut ere = false;
    let mut fixed = false;
    let mut icase = false;
    let mut invert = false;
    let mut line_no = false;
    let mut count_only = false;
    let mut files_with = false;
    let mut quiet = false;
    let mut whole_line = false;
    let mut word = false;
    let mut only_match = false;
    let mut with_fname = false;
    let mut no_fname = false;
    let mut recursive = false;
    let mut pats: [&[u8]; 16] = [b""; 16];
    let mut npats = 0usize;
    let mut files: [&[u8]; 32] = [b""; 32];
    let mut nfiles = 0usize;
    let mut end_opts = false;

    let mut i = 0usize;
    while i < args.len() {
        let a = args[i];
        if !end_opts && a == b"--" {
            end_opts = true;
        } else if !end_opts && a == b"-e" && i + 1 < args.len() {
            i += 1;
            if npats < pats.len() { pats[npats] = args[i]; npats += 1; }
        } else if !end_opts && a == b"-f" && i + 1 < args.len() {
            i += 1;
            if let Some(d) = read_path_all(args[i], 64 * 1024) {
                for ln in split_lines(d.as_slice()) {
                    if npats < pats.len() && !ln.is_empty() {
                        // leak intentionally via MmapVec not needed if single pat; handle common case:
                        if let Some(r) = Regex::compile(ln, ere, icase, word, fixed) {
                            let _ = r;
                        }
                    }
                }
            }
        } else if !end_opts && a.starts_with(b"-") && a.len() > 1 {
            for &ch in &a[1..] {
                match ch {
                    b'E' => ere = true,
                    b'F' => fixed = true,
                    b'i' => icase = true,
                    b'v' => invert = true,
                    b'n' => line_no = true,
                    b'c' => count_only = true,
                    b'l' => files_with = true,
                    b'q' => quiet = true,
                    b'x' => whole_line = true,
                    b'w' => word = true,
                    b'o' => only_match = true,
                    b'H' => with_fname = true,
                    b'h' => no_fname = true,
                    b'r' | b'R' => recursive = true,
                    _ => {}
                }
            }
        } else if npats == 0 {
            pats[0] = a;
            npats = 1;
        } else if nfiles < files.len() {
            files[nfiles] = a;
            nfiles += 1;
        }
        i += 1;
    }

    if npats == 0 {
        write_str(2, b"grep: missing pattern\n");
        return 2;
    }

    let mut regs: [Option<Regex>; 16] = [const { None }; 16];
    for p in 0..npats {
        regs[p] = Regex::compile(pats[p], ere, icase, word, fixed);
        if regs[p].is_none() {
            write_str(2, b"grep: invalid pattern\n");
            return 2;
        }
    }

    let multi = (nfiles > 1 || recursive || with_fname) && !no_fname;
    let mut matched_any = false;
    let mut had_err = false;

    if nfiles == 0 {
        let Some(data) = read_fd_all(0, 16 * 1024 * 1024) else { return 2; };
        if grep_buf(b"(standard input)", data.as_slice(), &regs[..npats], invert, whole_line,
                    line_no, count_only, files_with, quiet, only_match, with_fname && !no_fname)
        {
            matched_any = true;
        }
    } else {
        for fi in 0..nfiles {
            let path = files[fi];
            if recursive {
                let mut st = Stat::default();
                if sys_stat(path, &mut st, false) == 0 && (st.st_mode & S_IFMT) == S_IFDIR {
                    grep_dir(path, &regs[..npats], invert, whole_line, line_no, count_only,
                             files_with, quiet, only_match, multi, &mut matched_any, &mut had_err);
                    continue;
                }
            }
            if path == b"-" {
                if let Some(data) = read_fd_all(0, 16 * 1024 * 1024) {
                    if grep_buf(b"(standard input)", data.as_slice(), &regs[..npats], invert, whole_line,
                                line_no, count_only, files_with, quiet, only_match, multi)
                    {
                        matched_any = true;
                    }
                } else { had_err = true; }
            } else if let Some(data) = read_path_all(path, 16 * 1024 * 1024) {
                if grep_buf(path, data.as_slice(), &regs[..npats], invert, whole_line,
                            line_no, count_only, files_with, quiet, only_match, multi)
                {
                    matched_any = true;
                }
            } else {
                had_err = true;
            }
            if matched_any && quiet { return 0; }
        }
    }

    if matched_any { 0 } else if had_err { 2 } else { 1 }
}

fn grep_dir(
    dir: &[u8], regs: &[Option<Regex>], invert: bool, whole_line: bool, line_no: bool,
    count_only: bool, files_with: bool, quiet: bool, only_match: bool, multi: bool,
    matched_any: &mut bool, had_err: &mut bool,
) {
    let fd = sys_open(dir, O_RDONLY | O_DIRECTORY, 0);
    if fd < 0 { *had_err = true; return; }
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
                let dlen = dir.strip_suffix(b"/").unwrap_or(dir).len();
                if dlen + 1 + nm.len() < child.len() {
                    child[..dlen].copy_from_slice(&dir[..dlen]);
                    child[dlen] = b'/';
                    child[dlen + 1..dlen + 1 + nm.len()].copy_from_slice(nm);
                    let cpath = &child[..dlen + 1 + nm.len()];
                    let mut st = Stat::default();
                    if sys_stat(cpath, &mut st, true) == 0 {
                        if (st.st_mode & S_IFMT) == S_IFDIR {
                            grep_dir(cpath, regs, invert, whole_line, line_no, count_only,
                                     files_with, quiet, only_match, multi, matched_any, had_err);
                        } else if let Some(data) = read_path_all(cpath, 16 * 1024 * 1024) {
                            if grep_buf(cpath, data.as_slice(), regs, invert, whole_line,
                                        line_no, count_only, files_with, quiet, only_match, multi)
                            {
                                *matched_any = true;
                            }
                        }
                    }
                }
            }
            off += reclen;
        }
    }
    let _ = sys_close(fd as usize);
}

fn grep_buf(
    fname: &[u8], data: &[u8], regs: &[Option<Regex>], invert: bool, whole_line: bool,
    line_no: bool, count_only: bool, files_with: bool, quiet: bool, only_match: bool, show_fn: bool,
) -> bool {
    if data.is_empty() { return false; }
    let mut cnt = 0usize;
    let mut lno = 0usize;
    for line in split_lines(data) {
        lno += 1;
        let mut hit = None;
        for r_opt in regs {
            if let Some(r) = r_opt {
                if let Some(m) = r.find(line, 0) {
                    if !whole_line || (m.start == 0 && m.end == line.len()) {
                        hit = Some(m);
                        break;
                    }
                }
            }
        }
        let ok = if invert { hit.is_none() } else { hit.is_some() };
        if ok {
            cnt += 1;
            if quiet { return true; }
            if files_with {
                write_str(1, fname);
                write_str(1, b"\n");
                return true;
            }
            if !count_only {
                if show_fn { write_str(1, fname); write_str(1, b":"); }
                if line_no { write_u64(1, lno as u64); write_str(1, b":"); }
                if only_match && !invert {
                    if let Some(m) = hit {
                        write_str(1, &line[m.start..m.end]);
                    }
                } else {
                    write_str(1, line);
                }
                write_str(1, b"\n");
            }
        }
    }
    if count_only {
        if show_fn { write_str(1, fname); write_str(1, b":"); }
        write_u64(1, cnt as u64);
        write_str(1, b"\n");
    }
    cnt > 0
}

// ============================================================================
// sed
// ============================================================================
#[derive(Clone, Copy)]
enum SedAddr {
    Any,
    Line(usize),
    Last,
    Pat(usize), // index into compiled regex table
}

#[derive(Clone, Copy)]
enum SedOp {
    Sub { pat_idx: usize, rep_start: usize, rep_len: usize, global: bool, print_on_sub: bool },
    Delete,
    Print,
    Quit,
    PrintLineNo,
}

#[derive(Clone, Copy)]
struct SedCmd {
    addr1: SedAddr,
    addr2: Option<SedAddr>,
    in_range: bool,
    neg: bool,
    op: SedOp,
}

pub fn cmd_sed(args: &[&[u8]]) -> usize {
    let mut suppress = false;
    let mut ere = false;
    let mut in_place = false;
    let mut scripts: [&[u8]; 16] = [b""; 16];
    let mut nscripts = 0usize;
    let mut files: [&[u8]; 16] = [b""; 16];
    let mut nfiles = 0usize;

    let mut i = 0usize;
    while i < args.len() {
        let a = args[i];
        if a == b"-n" { suppress = true; }
        else if a == b"-E" || a == b"-r" { ere = true; }
        else if a == b"-i" { in_place = true; }
        else if a == b"-e" && i + 1 < args.len() {
            i += 1;
            if nscripts < scripts.len() { scripts[nscripts] = args[i]; nscripts += 1; }
        } else if a.starts_with(b"-") && a.len() > 1 {
            for &c in &a[1..] {
                match c {
                    b'n' => suppress = true,
                    b'E' | b'r' => ere = true,
                    b'i' => in_place = true,
                    _ => {}
                }
            }
        } else if nscripts == 0 {
            scripts[0] = a;
            nscripts = 1;
        } else if nfiles < files.len() {
            files[nfiles] = a;
            nfiles += 1;
        }
        i += 1;
    }

    if nscripts == 0 {
        write_str(2, b"sed: missing script\n");
        return 1;
    }

    let mut regs: [Option<Regex>; 32] = [const { None }; 32];
    let mut nregs = 0usize;
    let mut rep_pool = [0u8; 2048];
    let mut rep_used = 0usize;
    let mut cmds = [SedCmd {
        addr1: SedAddr::Any, addr2: None, in_range: false, neg: false, op: SedOp::Print,
    }; 32];
    let mut ncmds = 0usize;

    for si in 0..nscripts {
        let sc = scripts[si];
        let mut p = 0usize;
        while p < sc.len() && ncmds < cmds.len() {
            while p < sc.len() && (sc[p] == b' ' || sc[p] == b'\t' || sc[p] == b';' || sc[p] == b'\n') {
                p += 1;
            }
            if p >= sc.len() { break; }
            let (addr1, np) = parse_sed_addr(&sc[p..], ere, &mut regs, &mut nregs);
            p += np;
            let mut addr2 = None;
            if p < sc.len() && sc[p] == b',' {
                p += 1;
                let (a2, np2) = parse_sed_addr(&sc[p..], ere, &mut regs, &mut nregs);
                addr2 = Some(a2);
                p += np2;
            }
            while p < sc.len() && (sc[p] == b' ' || sc[p] == b'\t') { p += 1; }
            let mut neg = false;
            if p < sc.len() && sc[p] == b'!' { neg = true; p += 1; }
            while p < sc.len() && (sc[p] == b' ' || sc[p] == b'\t') { p += 1; }
            if p >= sc.len() { break; }
            let cmd_ch = sc[p];
            p += 1;
            let op = match cmd_ch {
                b'd' => SedOp::Delete,
                b'p' => SedOp::Print,
                b'q' => SedOp::Quit,
                b'=' => SedOp::PrintLineNo,
                b's' => {
                    if p >= sc.len() { return 1; }
                    let delim = sc[p];
                    p += 1;
                    let pat_s = p;
                    while p < sc.len() && sc[p] != delim {
                        if sc[p] == b'\\' && p + 1 < sc.len() { p += 2; } else { p += 1; }
                    }
                    let pat_slice = &sc[pat_s..p];
                    if p < sc.len() { p += 1; }
                    let rep_s = p;
                    while p < sc.len() && sc[p] != delim {
                        if sc[p] == b'\\' && p + 1 < sc.len() { p += 2; } else { p += 1; }
                    }
                    let rep_slice = &sc[rep_s..p];
                    if p < sc.len() { p += 1; }
                    let mut global = false;
                    let mut icase = false;
                    let mut print_on_sub = false;
                    while p < sc.len() && sc[p] != b';' && sc[p] != b'\n' {
                        match sc[p] {
                            b'g' => global = true,
                            b'i' | b'I' => icase = true,
                            b'p' => print_on_sub = true,
                            _ => {}
                        }
                        p += 1;
                    }
                    if nregs >= regs.len() { return 1; }
                    regs[nregs] = Regex::compile(pat_slice, ere, icase, false, false);
                    if regs[nregs].is_none() { return 1; }
                    let pat_idx = nregs;
                    nregs += 1;
                    let rlen = rep_slice.len().min(rep_pool.len() - rep_used);
                    rep_pool[rep_used..rep_used + rlen].copy_from_slice(&rep_slice[..rlen]);
                    let rep_start = rep_used;
                    rep_used += rlen;
                    SedOp::Sub { pat_idx, rep_start, rep_len: rlen, global, print_on_sub }
                }
                _ => return 1,
            };
            cmds[ncmds] = SedCmd { addr1, addr2, in_range: false, neg, op };
            ncmds += 1;
        }
    }

    if nfiles == 0 {
        let Some(data) = read_fd_all(0, 16 * 1024 * 1024) else { return 1; };
        let Some(out) = run_sed_buf(data.as_slice(), &mut cmds[..ncmds], &regs, &rep_pool, suppress) else { return 1; };
        let _ = write_all(1, out.as_slice());
    } else {
        for fi in 0..nfiles {
            let Some(data) = read_path_all(files[fi], 16 * 1024 * 1024) else { return 1; };
            let Some(out) = run_sed_buf(data.as_slice(), &mut cmds[..ncmds], &regs, &rep_pool, suppress) else { return 1; };
            if in_place {
                let _ = sys_unlink(files[fi], false);
                let fd = sys_open(files[fi], O_WRONLY | O_CREAT | O_TRUNC, 0o644);
                if fd < 0 { return 1; }
                let _ = write_all(fd as usize, out.as_slice());
                let _ = sys_close(fd as usize);
            } else {
                let _ = write_all(1, out.as_slice());
            }
        }
    }
    0
}

fn parse_sed_addr(s: &[u8], ere: bool, regs: &mut [Option<Regex>; 32], nregs: &mut usize) -> (SedAddr, usize) {
    if s.is_empty() { return (SedAddr::Any, 0); }
    if s[0] == b'$' { return (SedAddr::Last, 1); }
    if s[0].is_ascii_digit() {
        let mut v = 0usize;
        let mut p = 0usize;
        while p < s.len() && s[p].is_ascii_digit() {
            v = v.saturating_mul(10).saturating_add((s[p] - b'0') as usize);
            p += 1;
        }
        return (SedAddr::Line(v), p);
    }
    if s[0] == b'/' {
        let mut p = 1usize;
        while p < s.len() && s[p] != b'/' {
            if s[p] == b'\\' && p + 1 < s.len() { p += 2; } else { p += 1; }
        }
        let pat = &s[1..p];
        if p < s.len() { p += 1; }
        if *nregs < regs.len() {
            regs[*nregs] = Regex::compile(pat, ere, false, false, false);
            let idx = *nregs;
            *nregs += 1;
            return (SedAddr::Pat(idx), p);
        }
    }
    (SedAddr::Any, 0)
}

fn addr_matches(a: SedAddr, lno: usize, is_last: bool, line: &[u8], regs: &[Option<Regex>; 32]) -> bool {
    match a {
        SedAddr::Any => true,
        SedAddr::Line(n) => lno == n,
        SedAddr::Last => is_last,
        SedAddr::Pat(idx) => regs[idx].as_ref().is_some_and(|r| r.is_match(line)),
    }
}

fn run_sed_buf(
    data: &[u8], cmds: &mut [SedCmd], regs: &[Option<Regex>; 32], rep_pool: &[u8], suppress: bool,
) -> Option<MmapVec> {
    let mut out = MmapVec::with_capacity(data.len() + 256)?;
    let had_trailing_nl = data.ends_with(b"\n");
    let lines: usize = data.strip_suffix(b"\n").unwrap_or(data).split(|&b| b == b'\n').count();
    let mut pat_space = MmapVec::with_capacity(4096)?;

    let mut lno = 0usize;
    for raw_line in split_lines(data) {
        if data.is_empty() { break; }
        lno += 1;
        let is_last = lno == lines;
        pat_space.clear();
        if !pat_space.extend_from_slice(raw_line) { return None; }
        let mut deleted = false;
        let mut quit = false;

        for c in cmds.iter_mut() {
            let active = if let Some(a2) = c.addr2 {
                if !c.in_range {
                    if addr_matches(c.addr1, lno, is_last, pat_space.as_slice(), regs) {
                        c.in_range = true;
                        true
                    } else { false }
                } else {
                    if addr_matches(a2, lno, is_last, pat_space.as_slice(), regs) {
                        c.in_range = false;
                    }
                    true
                }
            } else {
                addr_matches(c.addr1, lno, is_last, pat_space.as_slice(), regs)
            };
            let take = if c.neg { !active } else { active };
            if !take { continue; }
            match c.op {
                SedOp::Delete => { deleted = true; break; }
                SedOp::Print => {
                    out.extend_from_slice(pat_space.as_slice());
                    out.push(b'\n');
                }
                SedOp::Quit => { quit = true; break; }
                SedOp::PrintLineNo => {
                    let mut nb = [0u8; 20];
                    let mut v = lno;
                    let mut np = 20;
                    loop {
                        np -= 1;
                        nb[np] = b'0' + (v % 10) as u8;
                        v /= 10;
                        if v == 0 { break; }
                    }
                    out.extend_from_slice(&nb[np..]);
                    out.push(b'\n');
                }
                SedOp::Sub { pat_idx, rep_start, rep_len, global, print_on_sub } => {
                    if let Some(ref reg) = regs[pat_idx] {
                        let rep = &rep_pool[rep_start..rep_start + rep_len];
                        let mut next = MmapVec::with_capacity(pat_space.len() + 64)?;
                        let src = pat_space.as_slice();
                        let mut pos = 0usize;
                        let mut did_sub = false;
                        while pos <= src.len() {
                            if let Some(m) = reg.find(src, pos) {
                                did_sub = true;
                                next.extend_from_slice(&src[pos..m.start]);
                                // Expand & and \1..\9
                                let mut ri = 0usize;
                                while ri < rep.len() {
                                    if rep[ri] == b'&' {
                                        next.extend_from_slice(&src[m.start..m.end]);
                                    } else if rep[ri] == b'\\' && ri + 1 < rep.len() {
                                        ri += 1;
                                        let ch = rep[ri];
                                        if (b'1'..=b'9').contains(&ch) {
                                            let g = (ch - b'0') as usize;
                                            let (gs, ge) = m.groups[g];
                                            if gs <= ge && ge <= src.len() {
                                                next.extend_from_slice(&src[gs..ge]);
                                            }
                                        } else if ch == b'n' {
                                            next.push(b'\n');
                                        } else if ch == b't' {
                                            next.push(b'\t');
                                        } else {
                                            next.push(ch);
                                        }
                                    } else {
                                        next.push(rep[ri]);
                                    }
                                    ri += 1;
                                }
                                if !global {
                                    next.extend_from_slice(&src[m.end..]);
                                    break;
                                }
                                if m.end == pos {
                                    if pos < src.len() { next.push(src[pos]); }
                                    pos += 1;
                                } else {
                                    pos = m.end;
                                }
                            } else {
                                next.extend_from_slice(&src[pos..]);
                                break;
                            }
                        }
                        if did_sub {
                            pat_space.clear();
                            pat_space.extend_from_slice(next.as_slice());
                            if print_on_sub {
                                out.extend_from_slice(pat_space.as_slice());
                                out.push(b'\n');
                            }
                        }
                    }
                }
            }
        }
        if !deleted && !suppress {
            out.extend_from_slice(pat_space.as_slice());
            if !is_last || had_trailing_nl {
                out.push(b'\n');
            }
        }
        if quit { break; }
    }
    Some(out)
}

// ============================================================================
// diff (-u, -q)
// ============================================================================
pub fn cmd_diff(args: &[&[u8]]) -> usize {
    let mut unified = false;
    let mut brief = false;
    let mut files: [&[u8]; 2] = [b""; 2];
    let mut nfiles = 0usize;
    for &a in args {
        if a == b"-u" || a.starts_with(b"-U") { unified = true; }
        else if a == b"-q" { brief = true; }
        else if a.starts_with(b"-") && a.len() > 1 {}
        else if nfiles < 2 { files[nfiles] = a; nfiles += 1; }
    }
    if nfiles < 2 {
        write_str(2, b"diff: missing file operand\n");
        return 2;
    }
    let Some(a) = (if files[0] == b"-" { read_fd_all(0, 16 * 1024 * 1024) } else { read_path_all(files[0], 16 * 1024 * 1024) }) else {
        write_str(2, b"diff: cannot open first file\n");
        return 2;
    };
    let Some(b) = (if files[1] == b"-" { read_fd_all(0, 16 * 1024 * 1024) } else { read_path_all(files[1], 16 * 1024 * 1024) }) else {
        write_str(2, b"diff: cannot open second file\n");
        return 2;
    };
    if a.as_slice() == b.as_slice() {
        return 0;
    }
    if brief {
        write_str(1, b"Files "); write_str(1, files[0]); write_str(1, b" and "); write_str(1, files[1]); write_str(1, b" differ\n");
        return 1;
    }
    if unified {
        write_str(1, b"--- "); write_str(1, files[0]); write_str(1, b"\n+++ "); write_str(1, files[1]); write_str(1, b"\n");
    }
    let mut alines = a.as_slice().split(|&x| x == b'\n');
    let mut blines = b.as_slice().split(|&x| x == b'\n');
    let mut ln = 1usize;
    loop {
        match (alines.next(), blines.next()) {
            (None, None) => break,
            (Some(la), Some(lb)) => {
                if la != lb {
                    if unified {
                        write_str(1, b"@@ -"); write_u64(1, ln as u64); write_str(1, b",1 +"); write_u64(1, ln as u64); write_str(1, b",1 @@\n-");
                        write_str(1, la); write_str(1, b"\n+"); write_str(1, lb); write_str(1, b"\n");
                    } else {
                        write_u64(1, ln as u64); write_str(1, b"c"); write_u64(1, ln as u64); write_str(1, b"\n< ");
                        write_str(1, la); write_str(1, b"\n---\n> "); write_str(1, lb); write_str(1, b"\n");
                    }
                }
            }
            (Some(la), None) => {
                write_str(1, if unified { b"-" } else { b"< " });
                write_str(1, la); write_str(1, b"\n");
            }
            (None, Some(lb)) => {
                write_str(1, if unified { b"+" } else { b"> " });
                write_str(1, lb); write_str(1, b"\n");
            }
        }
        ln += 1;
    }
    1
}
