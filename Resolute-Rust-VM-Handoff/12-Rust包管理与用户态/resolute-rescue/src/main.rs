// SPDX-License-Identifier: MIT
#![no_std]
#![no_main]

mod control;
mod glob;
mod signals;

use core::arch::global_asm;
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

struct EnvTable {
    ptrs: [*const u8; 96],
    count: usize,
    arena: [u8; 4096],
    used: usize,
    positional: [*const u8; 10],
}

impl EnvTable {
    const fn new() -> Self {
        Self {
            ptrs: [core::ptr::null(); 96],
            count: 0,
            arena: [0; 4096],
            used: 0,
            positional: [core::ptr::null(); 10],
        }
    }

    fn init(&mut self, envp_ptr: *const usize, envc: usize) {
        self.count = 0;
        let limit = envc.min(self.ptrs.len() - 1);
        for i in 0..limit {
            self.ptrs[i] = unsafe { *envp_ptr.add(i) } as *const u8;
            self.count += 1;
        }
        self.ptrs[self.count] = core::ptr::null();
    }

    fn get(&self, key: &[u8]) -> Option<&[u8]> {
        if let [digit @ b'0'..=b'9'] = key {
            let arg = self.positional[(digit - b'0') as usize];
            return (!arg.is_null()).then(|| unsafe { cstr_slice(arg) });
        }
        applets::env_get(&self.ptrs[..self.count], key)
    }

    fn set_positional(&mut self, argv: *const usize, argc: usize, first: usize) {
        for (index, slot) in self.positional.iter_mut().enumerate() {
            *slot = if first + index < argc {
                unsafe { *argv.add(first + index) as *const u8 }
            } else {
                core::ptr::null()
            };
        }
    }

    fn set(&mut self, kv: &[u8]) {
        let Some(eq) = kv.iter().position(|&b| b == b'=') else {
            return;
        };
        let key = &kv[..eq];
        if self.used + kv.len() + 1 > self.arena.len() {
            return;
        }
        let start = self.used;
        self.arena[start..start + kv.len()].copy_from_slice(kv);
        self.arena[start + kv.len()] = 0;
        self.used += kv.len() + 1;
        let new_ptr = unsafe { self.arena.as_ptr().add(start) };

        for i in 0..self.count {
            let s = unsafe { cstr_slice(self.ptrs[i]) };
            if s.len() > eq && &s[..eq] == key && s[eq] == b'=' {
                self.ptrs[i] = new_ptr;
                return;
            }
        }
        if self.count + 1 < self.ptrs.len() {
            self.ptrs[self.count] = new_ptr;
            self.count += 1;
            self.ptrs[self.count] = core::ptr::null();
        }
    }

    fn as_envp(&self) -> *const usize {
        self.ptrs.as_ptr() as *const usize
    }

    fn as_slices(&self) -> &[*const u8] {
        &self.ptrs[..self.count]
    }
}

struct Shell {
    env: EnvTable,
    last_status: i32,
    should_exit: Option<i32>,
    errexit: bool,
    functions: control::Functions,
    function_depth: usize,
    returning: Option<i32>,
    exit_trap: [u8; 512],
    exit_trap_len: usize,
    signal_traps: [[u8; 512]; 2],
    signal_trap_lens: [usize; 2],
    handling_signal: bool,
}

impl Shell {
    fn new(last_status: i32) -> Self {
        Self {
            env: EnvTable::new(),
            last_status,
            should_exit: None,
            errexit: false,
            functions: control::Functions::new(),
            function_depth: 0,
            returning: None,
            exit_trap: [0; 512],
            exit_trap_len: 0,
            signal_traps: [[0; 512]; 2],
            signal_trap_lens: [0; 2],
            handling_signal: false,
        }
    }

    fn running(&self) -> bool {
        self.should_exit.is_none() && self.returning.is_none()
    }
}

struct Redir<'a> {
    stdin: Option<&'a [u8]>,
    stdout: Option<&'a [u8]>,
    append: bool,
    stderr: Option<&'a [u8]>,
    stderr_append: bool,
    stderr_to_stdout: bool,
}

fn eval_capture(cmd: &[u8], env: &EnvTable, last_status: i32, out: &mut [u8]) -> usize {
    let mut pfd = [0i32; 2];
    if sys_pipe2(&mut pfd, 0) < 0 {
        return 0;
    }
    let pid = sys_fork();
    if pid == 0 {
        let _ = sys_close(pfd[0] as usize);
        let _ = sys_dup2(pfd[1] as usize, 1);
        if pfd[1] > 2 {
            let _ = sys_close(pfd[1] as usize);
        }
        let mut sub = Shell::new(last_status);
        sub.env.ptrs = env.ptrs;
        sub.env.count = env.count;
        sub.env.arena = env.arena;
        sub.env.used = env.used;
        sub.env.positional = env.positional;
        eval_script(&mut sub, cmd);
        sys_exit(sub.last_status as usize);
    }
    let _ = sys_close(pfd[1] as usize);
    let mut used = 0usize;
    if pid > 0 {
        let mut discard = [0; 256];
        loop {
            let full = used == out.len();
            let input = if full { &mut discard[..] } else { &mut out[used..] };
            let n = sys_read(pfd[0] as usize, input);
            if n == -4 {
                continue;
            }
            if n <= 0 {
                break;
            }
            if !full {
                used += n as usize;
            }
        }
        let mut st = 0i32;
        let _ = sys_waitpid(pid, &mut st);
    }
    let _ = sys_close(pfd[0] as usize);
    while used > 0 && (out[used - 1] == b'\n' || out[used - 1] == b'\r') {
        used -= 1;
    }
    used
}

fn tokenize<'a>(line: &'a [u8], scratch: &'a mut [u8], tokens: &mut [&'a [u8]; 64], env: &EnvTable, last_status: i32, expand: bool) -> usize {
    let mut ntok = 0usize;
    let mut su = 0usize;
    let mut i = 0usize;

    while i < line.len() && ntok < tokens.len() {
        while i < line.len() && line[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= line.len() || line[i] == b'#' {
            break;
        }
        if line[i..].starts_with(b"2>&1") {
            let start = su;
            if su + 4 <= scratch.len() {
                scratch[su..su + 4].copy_from_slice(b"2>&1");
                su += 4;
                tokens[ntok] = unsafe { core::slice::from_raw_parts(scratch.as_ptr().add(start), 4) };
                ntok += 1;
            }
            i += 4;
            continue;
        }
        if line[i..].starts_with(b"2>>") || line[i..].starts_with(b"2>") {
            let len = if line[i..].starts_with(b"2>>") { 3 } else { 2 };
            let start = su;
            if su + len <= scratch.len() {
                scratch[su..su + len].copy_from_slice(&line[i..i + len]);
                su += len;
                tokens[ntok] = unsafe { core::slice::from_raw_parts(scratch.as_ptr().add(start), len) };
                ntok += 1;
            }
            i += len;
            continue;
        }
        if matches!(line[i], b';' | b'|' | b'&' | b'<' | b'>') {
            let start = su;
            if i + 1 < line.len() && ((line[i] == b'&' && line[i + 1] == b'&')
                || (line[i] == b'|' && line[i + 1] == b'|')
                || (line[i] == b'>' && line[i + 1] == b'>')
                || (line[i] == b';' && line[i + 1] == b';'))
            {
                if su + 2 <= scratch.len() {
                    scratch[su] = line[i];
                    scratch[su + 1] = line[i + 1];
                    su += 2;
                    tokens[ntok] = unsafe { core::slice::from_raw_parts(scratch.as_ptr().add(start), 2) };
                    ntok += 1;
                }
                i += 2;
                continue;
            }
            if su + 1 <= scratch.len() {
                scratch[su] = line[i];
                su += 1;
                tokens[ntok] = unsafe { core::slice::from_raw_parts(scratch.as_ptr().add(start), 1) };
                ntok += 1;
            }
            i += 1;
            continue;
        }

        let start = su;
        let mut sq = false;
        let mut dq = false;
        let mut sub_depth = 0usize;
        while i < line.len() {
            let b = line[i];
            let quoted_expansion = dq && b == b'$' && sub_depth == 0;
            if !sq && !dq && sub_depth == 0 && (b.is_ascii_whitespace() || matches!(b, b';' | b'|' | b'&' | b'<' | b'>' | b'#')) {
                break;
            }
            if !sq && b == b'$' && line.get(i + 1) == Some(&b'(') {
                sub_depth += 1;
            } else if !sq && sub_depth > 0 && b == b')' {
                sub_depth -= 1;
            }
            if b == b'\'' && !dq && sub_depth == 0 {
                sq = !sq;
                i += 1;
                continue;
            }
            if b == b'"' && !sq && sub_depth == 0 {
                dq = !dq;
                i += 1;
                continue;
            }
            if b == b'\\' && !sq && i + 1 < line.len()
                && (!dq || matches!(line[i + 1], b'$' | b'\x60' | b'"' | b'\\' | b'\n'))
            {
                i += 1;
                if matches!(line[i], b'$' | b'*' | b'?') && su + 2 <= scratch.len() {
                    scratch[su] = 0;
                    su += 1;
                }
                if su < scratch.len() {
                    scratch[su] = line[i];
                    su += 1;
                }
                i += 1;
                continue;
            }
            if b == b'$' && expand && !sq && i + 1 < line.len() {
                if line[i + 1] == b'(' {
                    let mut depth = 1usize;
                    let mut j = i + 2;
                    while j < line.len() && depth > 0 {
                        if line[j] == b'(' { depth += 1; }
                        else if line[j] == b')' { depth -= 1; }
                        j += 1;
                    }
                    if depth == 0 {
                        let inner = &line[i + 2..j - 1];
                        let mut cap = [0u8; 512];
                        let clen = eval_capture(inner, env, last_status, &mut cap);
                        let take = clen.min(scratch.len().saturating_sub(su));
                        scratch[su..su + take].copy_from_slice(&cap[..take]);
                        su += take;
                        i = j;
                        continue;
                    }
                }
                if line[i + 1] == b'?' {
                    let mut nbuf = [0u8; 12];
                    let mut v = last_status.unsigned_abs();
                    let mut p = nbuf.len();
                    loop {
                        p -= 1;
                        nbuf[p] = b'0' + (v % 10) as u8;
                        v /= 10;
                        if v == 0 {
                            break;
                        }
                    }
                    let slice = &nbuf[p..];
                    if su + slice.len() <= scratch.len() {
                        scratch[su..su + slice.len()].copy_from_slice(slice);
                        su += slice.len();
                    }
                    i += 2;
                    continue;
                }
                let kstart = i + 1;
                let mut kend = kstart;
                while kend < line.len() && (line[kend].is_ascii_alphanumeric() || line[kend] == b'_') {
                    kend += 1;
                }
                if kend > kstart {
                    if let Some(val) = env.get(&line[kstart..kend]) {
                        let take = val.len().min(scratch.len().saturating_sub(su));
                        scratch[su..su + take].copy_from_slice(&val[..take]);
                        su += take;
                    }
                    i = kend;
                    continue;
                }
            }
            let status_parameter = dq && b == b'?' && su > start && scratch[su - 1] == b'$'
                && (su == start + 1 || scratch[su - 2] != 0);
            if ((sq && b == b'$') || ((sq || dq) && matches!(b, b'*' | b'?') && !status_parameter))
                && su + 2 <= scratch.len()
            {
                scratch[su] = 0;
                su += 1;
            }
            if quoted_expansion && su + 2 <= scratch.len() {
                scratch[su] = 1;
                su += 1;
            }
            if su < scratch.len() {
                scratch[su] = b;
                su += 1;
            }
            i += 1;
        }
        tokens[ntok] = unsafe { core::slice::from_raw_parts(scratch.as_ptr().add(start), su - start) };
        ntok += 1;
    }
    ntok
}

fn parse_redirs<'a>(raw: &[&'a [u8]], argv_out: &mut [&'a [u8]; 48]) -> (usize, Redir<'a>) {
    let mut argc = 0;
    let mut redir = Redir {
        stdin: None, stdout: None, append: false,
        stderr: None, stderr_append: false, stderr_to_stdout: false,
    };
    let mut i = 0;
    while i < raw.len() {
        match raw[i] {
            b"<" if i + 1 < raw.len() => {
                redir.stdin = Some(raw[i + 1]);
                i += 2;
            }
            b">" if i + 1 < raw.len() => {
                redir.stdout = Some(raw[i + 1]);
                redir.append = false;
                i += 2;
            }
            b">>" if i + 1 < raw.len() => {
                redir.stdout = Some(raw[i + 1]);
                redir.append = true;
                i += 2;
            }
            b"2>" if i + 1 < raw.len() => {
                redir.stderr = Some(raw[i + 1]);
                redir.stderr_append = false;
                i += 2;
            }
            b"2>>" if i + 1 < raw.len() => {
                redir.stderr = Some(raw[i + 1]);
                redir.stderr_append = true;
                i += 2;
            }
            b"2>&1" => {
                redir.stderr_to_stdout = true;
                i += 1;
            }
            other => {
                if argc < argv_out.len() {
                    argv_out[argc] = other;
                    argc += 1;
                }
                i += 1;
            }
        }
    }
    (argc, redir)
}

fn apply_redirs(redir: &Redir<'_>) -> bool {
    let mut path = [0; 512];
    if let Some(in_path) = redir.stdin {
        let Some(in_path) = glob::literal(in_path, &mut path) else { return false };
        let fd = sys_open(in_path, O_RDONLY, 0);
        if fd < 0 {
            write_str(2, b"sh: cannot open input\n");
            return false;
        }
        let _ = sys_dup2(fd as usize, 0);
        if fd > 2 {
            let _ = sys_close(fd as usize);
        }
    }
    if let Some(out_path) = redir.stdout {
        let Some(out_path) = glob::literal(out_path, &mut path) else { return false };
        let flags = O_WRONLY | O_CREAT | if redir.append { O_APPEND } else { O_TRUNC };
        let fd = sys_open(out_path, flags, 0o644);
        if fd < 0 {
            write_str(2, b"sh: cannot open output\n");
            return false;
        }
        let _ = sys_dup2(fd as usize, 1);
        if fd > 2 {
            let _ = sys_close(fd as usize);
        }
    }
    if redir.stderr_to_stdout {
        let _ = sys_dup2(1, 2);
    } else if let Some(err_path) = redir.stderr {
        let Some(err_path) = glob::literal(err_path, &mut path) else { return false };
        let flags = O_WRONLY | O_CREAT | if redir.stderr_append { O_APPEND } else { O_TRUNC };
        let fd = sys_open(err_path, flags, 0o644);
        if fd < 0 {
            return false;
        }
        let _ = sys_dup2(fd as usize, 2);
        if fd > 2 {
            let _ = sys_close(fd as usize);
        }
    }
    true
}

fn exec_external(cmd: &[u8], args: &[&[u8]], env: &EnvTable) -> i32 {
    let mut arena = [0u8; 2048];
    let mut used = 0usize;
    let mut ptrs = [0usize; 50];
    if args.len() + 1 >= ptrs.len() {
        return 126;
    }

    let mut path_buf = [0u8; 512];
    let try_exec = |candidate: &[u8], argv_ptrs: &mut [usize; 50], used_len: usize, arena_ref: &[u8; 2048]| {
        let mut pbuf = [0u8; 512];
        let Some(cpath) = cstr_buf(candidate, &mut pbuf) else {
            return;
        };
        let _ = used_len;
        let _ = arena_ref;
        argv_ptrs[0] = cpath as usize;
        let _ = sys_execve(cpath, argv_ptrs.as_ptr(), env.as_envp());
    };

    for (idx, &a) in args.iter().enumerate() {
        if used + a.len() + 1 > arena.len() {
            return 126;
        }
        let start = used;
        arena[start..start + a.len()].copy_from_slice(a);
        arena[start + a.len()] = 0;
        used += a.len() + 1;
        ptrs[idx + 1] = unsafe { arena.as_ptr().add(start) } as usize;
    }
    ptrs[args.len() + 1] = 0;

    if cmd.contains(&b'/') {
        try_exec(cmd, &mut ptrs, used, &arena);
    } else {
        let path_val = env.get(b"PATH").unwrap_or(b"/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin");
        for dir in path_val.split(|&b| b == b':') {
            let dir = if dir.is_empty() { b"." } else { dir };
            if dir.len() + 1 + cmd.len() < path_buf.len() {
                path_buf[..dir.len()].copy_from_slice(dir);
                path_buf[dir.len()] = b'/';
                path_buf[dir.len() + 1..dir.len() + 1 + cmd.len()].copy_from_slice(cmd);
                try_exec(&path_buf[..dir.len() + 1 + cmd.len()], &mut ptrs, used, &arena);
            }
        }
    }
    write_str(2, b"sh: command not found: ");
    write_str(2, cmd);
    write_str(2, b"\n");
    127
}

fn run_single_in_child(args: &[&[u8]], env: &EnvTable) -> ! {
    if args.is_empty() {
        sys_exit(0);
    }
    let code = match args[0] {
        b"help" => {
            write_str(1, b"resolute-rescue v0.9 builtins: cd pwd ls cat cp mv rm mkdir ln chmod ps vm-status uname wc head tail grep echo printf test export env sync exec exit poweroff\n");
            0
        }
        _ => match applets::dispatch_applet(args[0], &args[1..], env.as_slices()) {
            Some(c) => c,
            None => exec_external(args[0], &args[1..], env),
        },
    };
    sys_exit(code as usize)
}

fn parse_exit_code(s: &[u8]) -> i32 {
    let mut v: i32 = 0;
    for &b in s {
        if !b.is_ascii_digit() {
            return 0;
        }
        v = v.wrapping_mul(10).wrapping_add((b - b'0') as i32);
    }
    v & 0xff
}

fn copy_expansion(value: &[u8], buf: &mut [u8], protect_glob: bool) -> usize {
    if !protect_glob {
        let len = value.len().min(buf.len());
        buf[..len].copy_from_slice(&value[..len]);
        return len;
    }
    let mut used = 0;
    for &byte in value {
        let glob = matches!(byte, b'*' | b'?');
        if used + 1 + usize::from(glob) > buf.len() {
            break;
        }
        if glob {
            buf[used] = 0;
            used += 1;
        }
        buf[used] = byte;
        used += 1;
    }
    used
}

fn expand_tok<'a>(
    tok: &[u8], buf: &'a mut [u8], env: &EnvTable, last_status: i32, preserve_glob: bool,
) -> &'a [u8] {
    let mut u = 0usize;
    let mut i = 0usize;
    while i < tok.len() && u < buf.len() {
        if tok[i] == 0 && i + 1 < tok.len() {
            if preserve_glob && matches!(tok[i + 1], b'*' | b'?') {
                if u + 1 == buf.len() {
                    break;
                }
                buf[u] = 0;
                u += 1;
            }
            buf[u] = tok[i + 1];
            u += 1;
            i += 2;
            continue;
        }
        let quoted = tok[i] == 1 && tok.get(i + 1) == Some(&b'$');
        i += usize::from(quoted);
        if tok[i] == b'$' && i + 1 < tok.len() {
            if tok[i + 1] == b'(' {
                let mut depth = 1usize;
                let mut j = i + 2;
                while j < tok.len() && depth > 0 {
                    if tok[j] == b'(' { depth += 1; } else if tok[j] == b')' { depth -= 1; }
                    j += 1;
                }
                if depth == 0 {
                    let mut cap = [0u8; 512];
                    let clen = eval_capture(&tok[i + 2..j - 1], env, last_status, &mut cap);
                    u += copy_expansion(&cap[..clen], &mut buf[u..], quoted && preserve_glob);
                    i = j;
                    continue;
                }
            } else if matches!(tok[i + 1], b'?' | b'$') {
                let mut nbuf = [0u8; 20];
                let mut v = if tok[i + 1] == b'$' {
                    sys_getpid().unsigned_abs() as u64
                } else {
                    u64::from(last_status.unsigned_abs())
                };
                let mut p = nbuf.len();
                loop {
                    p -= 1;
                    nbuf[p] = b'0' + (v % 10) as u8;
                    v /= 10;
                    if v == 0 { break; }
                }
                let s = &nbuf[p..];
                let take = s.len().min(buf.len() - u);
                buf[u..u + take].copy_from_slice(&s[..take]);
                u += take;
                i += 2;
                continue;
            } else {
                let ks = i + 1;
                let mut ke = ks;
                if tok[ks].is_ascii_digit() {
                    ke += 1;
                } else {
                    while ke < tok.len() && (tok[ke].is_ascii_alphanumeric() || tok[ke] == b'_') { ke += 1; }
                }
                if ke > ks {
                    if let Some(val) = env.get(&tok[ks..ke]) {
                        u += copy_expansion(val, &mut buf[u..], quoted && preserve_glob);
                    }
                    i = ke;
                    continue;
                }
            }
        }
        buf[u] = tok[i];
        u += 1;
        i += 1;
    }
    &buf[..u]
}

fn invoke_function(shell: &mut Shell, args: &[&[u8]], tested: bool) -> Option<i32> {
    let mut storage = [0; control::MAX_FUNCTION_BODY];
    let mut body = shell.functions.body(args.first()?, &mut storage)?;
    if shell.function_depth >= 8 {
        write_str(2, b"sh: function nesting limit reached\n");
        return Some(2);
    }
    let mut tokens: [&[u8]; 64] = [b""; 64];
    let mut count = 0;
    while !body.is_empty() {
        let size = u16::from_le_bytes(body.get(..2)?.try_into().ok()?) as usize;
        *tokens.get_mut(count)? = body.get(2..2 + size)?;
        body = &body[2 + size..];
        count += 1;
    }
    let previous = shell.env.positional;
    let mut argv = [0; 2048];
    let mut offset = 0;
    let mut positional = [core::ptr::null(); 10];
    positional[0] = previous[0];
    for (slot, arg) in positional[1..].iter_mut().zip(&args[1..]) {
        let len = arg.len() + 1;
        let Some(space) = argv.get_mut(offset..offset + len) else { return Some(2) };
        *slot = cstr_buf(arg, space)?;
        offset += len;
    }
    shell.env.positional = positional;
    shell.function_depth += 1;
    shell.last_status = 0;
    eval_tokens(shell, &tokens[..count], tested);
    let result = shell.returning.take().unwrap_or(shell.last_status);
    shell.function_depth -= 1;
    shell.env.positional = previous;
    Some(result)
}

fn trap(shell: &mut Shell, args: &[&[u8]]) -> i32 {
    let [action, events @ ..] = args else { return 2 };
    if events.is_empty() || action.len() > shell.exit_trap.len()
        || events.iter().any(|event| !matches!(*event, b"EXIT" | b"0" | b"INT" | b"SIGINT"
            | b"2" | b"TERM" | b"SIGTERM" | b"15"))
    {
        write_str(2, b"usage: trap COMMAND|'-' EXIT|INT|TERM ...\n");
        return 2;
    }
    for &event in events {
        let index = match event {
            b"INT" | b"SIGINT" | b"2" => 0,
            b"TERM" | b"SIGTERM" | b"15" => 1,
            _ => {
                shell.exit_trap_len = if *action == b"-" { 0 } else { action.len() };
                shell.exit_trap[..shell.exit_trap_len].copy_from_slice(&action[..shell.exit_trap_len]);
                continue;
            }
        };
        if !signals::set(signals::NUMBERS[index], action) {
            write_str(2, b"sh: signal action unavailable\n");
            return 1;
        }
        let len = if *action == b"-" { 0 } else { action.len() };
        shell.signal_traps[index][..len].copy_from_slice(&action[..len]);
        shell.signal_trap_lens[index] = len;
    }
    0
}

fn run_signal_traps(shell: &mut Shell) {
    if shell.handling_signal {
        return;
    }
    let pending = signals::take();
    shell.handling_signal = true;
    for (index, signal) in signals::NUMBERS.into_iter().enumerate() {
        let len = shell.signal_trap_lens[index];
        if pending & (1 << signal) != 0 && len != 0 && shell.running() {
            let action = shell.signal_traps[index];
            let status = shell.last_status;
            eval_script(shell, &action[..len]);
            if shell.running() {
                shell.last_status = status;
            }
        }
    }
    shell.handling_signal = false;
}

fn wait_child(shell: &mut Shell, pid: isize) -> i32 {
    let mut status = 0;
    loop {
        match sys_waitpid(pid, &mut status) {
            -4 => run_signal_traps(shell),
            result if result >= 0 => return wait_exit_code(status),
            _ => return 1,
        }
    }
}

fn exec_pipeline(shell: &mut Shell, raw_tokens: &[&[u8]], tested: bool) -> i32 {
    let mut exp_arena = [0u8; 2048];
    let mut exp_used = 0usize;
    let mut exp_toks: [&[u8]; 64] = [b""; 64];
    let mut net = 0usize;
    for &t in raw_tokens {
        if net >= exp_toks.len() { break; }
        if t.contains(&b'$') || t.contains(&0) {
            let s = expand_tok(t, &mut exp_arena[exp_used..], &shell.env, shell.last_status, true);
            let len = s.len();
            exp_toks[net] = unsafe { core::slice::from_raw_parts(exp_arena.as_ptr().add(exp_used), len) };
            exp_used += len;
        } else {
            exp_toks[net] = t;
        }
        net += 1;
    }
    let tokens = &exp_toks[..net];
    let mut stages: [&[&[u8]]; 8] = [&[]; 8];
    let mut nstages = 0usize;
    let mut start = 0usize;
    for (i, &t) in tokens.iter().enumerate() {
        if t == b"|" {
            if nstages < stages.len() {
                stages[nstages] = &tokens[start..i];
                nstages += 1;
            }
            start = i + 1;
        }
    }
    if start < tokens.len() && nstages < stages.len() {
        stages[nstages] = &tokens[start..];
        nstages += 1;
    }
    if nstages == 0 {
        return shell.last_status;
    }

    if nstages == 1 {
        let mut argv_buf: [&[u8]; 48] = [b""; 48];
        let (argc, redir) = parse_redirs(stages[0], &mut argv_buf);
        if argc == 0 {
            return 0;
        }
        let mut names = [0; glob::ARG_BYTES];
        let mut argv = [&b""[..]; 48];
        let Some(argc) = glob::expand(&argv_buf[..argc], &mut names, &mut argv) else {
            write_str(2, b"sh: too many or too long pathname matches\n");
            return 2;
        };
        let args = &argv[..argc];
        match args[0] {
            b"cd" => {
                let target = args.get(1).copied().or_else(|| shell.env.get(b"HOME")).unwrap_or(b"/");
                if sys_chdir(target) < 0 {
                    write_str(2, b"cd: failed\n");
                    return 1;
                }
                return 0;
            }
            b"export" => {
                for &kv in &args[1..] {
                    shell.env.set(kv);
                }
                return 0;
            }
            b"set" if args.len() > 1 => {
                for &option in &args[1..] {
                    match option {
                        b"-e" => shell.errexit = true,
                        b"+e" => shell.errexit = false,
                        _ => {
                            write_str(2, b"sh: unsupported set option\n");
                            return 2;
                        }
                    }
                }
                return 0;
            }
            b"exit" => {
                let code = args.get(1).map_or(shell.last_status, |s| parse_exit_code(s));
                shell.should_exit = Some(code);
                return code;
            }
            b"return" => {
                if shell.function_depth == 0 {
                    write_str(2, b"sh: return requires a shell function\n");
                    return 2;
                }
                let code = args.get(1).map_or(shell.last_status, |value| parse_exit_code(value));
                shell.returning = Some(code);
                return code;
            }
            b"trap" => {
                return trap(shell, &args[1..]);
            }
            b"poweroff" => {
                let _ = sys_reboot_poweroff();
                shell.should_exit = Some(0);
                return 0;
            }
            b"exec" if args.len() > 1 => {
                let code = exec_external(args[1], &args[2..], &shell.env);
                return code;
            }
            _ => {}
        }

        // Handle shell builtins with optional redirection via fork if redirected, or direct if unredirected
        if redir.stdin.is_none() && redir.stdout.is_none() && redir.stderr.is_none() && !redir.stderr_to_stdout {
            if let Some(status) = invoke_function(shell, args, tested) {
                return status;
            }
            if args[0] == b"help" {
                write_str(1, b"resolute-rescue v0.9 builtins: cd pwd ls cat cp mv rm mkdir ln chmod ps vm-status uname wc head tail grep echo printf test export env sync exec exit poweroff\n");
                return 0;
            }
            if let Some(c) = applets::dispatch_applet(args[0], &args[1..], shell.env.as_slices()) {
                return c;
            }
        }

        let pid = sys_fork();
        if pid == 0 {
            if !apply_redirs(&redir) {
                sys_exit(1);
            }
            if let Some(status) = invoke_function(shell, args, tested) {
                sys_exit(status as usize);
            }
            run_single_in_child(args, &shell.env);
        }
        if pid < 0 {
            write_str(2, b"sh: fork failed\n");
            return 1;
        }
        return wait_child(shell, pid);
    }

    let mut pids = [-1isize; 8];
    let mut prev_read: Option<usize> = None;
    for idx in 0..nstages {
        let last = idx + 1 == nstages;
        let mut pfd = [0i32; 2];
        if !last && sys_pipe2(&mut pfd, 0) < 0 {
            if let Some(r) = prev_read {
                let _ = sys_close(r);
            }
            for &child in &pids[..idx] {
                wait_child(shell, child);
            }
            write_str(2, b"sh: pipe failed\n");
            return 1;
        }
        let pid = sys_fork();
        if pid == 0 {
            if let Some(r) = prev_read {
                let _ = sys_dup2(r, 0);
                if r > 2 {
                    let _ = sys_close(r);
                }
            }
            if !last {
                let _ = sys_close(pfd[0] as usize);
                let _ = sys_dup2(pfd[1] as usize, 1);
                if pfd[1] > 2 {
                    let _ = sys_close(pfd[1] as usize);
                }
            }
            let mut argv_buf: [&[u8]; 48] = [b""; 48];
            let (argc, redir) = parse_redirs(stages[idx], &mut argv_buf);
            if !apply_redirs(&redir) {
                sys_exit(1);
            }
            let mut argv = [&b""[..]; 48];
            let mut names = [0; glob::ARG_BYTES];
            let Some(argc) = glob::expand(&argv_buf[..argc], &mut names, &mut argv) else {
                write_str(2, b"sh: too many or too long pathname matches\n");
                sys_exit(2);
            };
            if let Some(status) = invoke_function(shell, &argv[..argc], true) {
                sys_exit(status as usize);
            }
            run_single_in_child(&argv[..argc], &shell.env);
        }
        if let Some(r) = prev_read {
            let _ = sys_close(r);
        }
        if !last {
            let _ = sys_close(pfd[1] as usize);
            prev_read = Some(pfd[0] as usize);
        } else {
            prev_read = None;
        }
        if pid < 0 {
            if let Some(r) = prev_read {
                let _ = sys_close(r);
            }
            for &child in &pids[..idx] {
                wait_child(shell, child);
            }
            write_str(2, b"sh: fork failed\n");
            return 1;
        }
        pids[idx] = pid;
    }

    let mut last_code = 0;
    for &pid in &pids[..nstages] {
        last_code = wait_child(shell, pid);
    }
    last_code
}

fn eval_tokens(shell: &mut Shell, toks: &[&[u8]], tested: bool) {
    let mut i = 0usize;
    let mut run_next = true;

    while i < toks.len() && shell.running() {
        run_signal_traps(shell);
        if !shell.running() {
            break;
        }
        while i < toks.len() && toks[i] == b";" {
            i += 1;
        }
        if i >= toks.len() { break; }

        if let Some((name, end)) = control::definition(&toks[i..]) {
            if run_next {
                shell.last_status = if shell.functions.define(name, &toks[i + 2..i + end]) {
                    0
                } else {
                    write_str(2, b"sh: function storage exhausted\n");
                    2
                };
            }
            i += end + 1;
            run_next = true;
            continue;
        }
        if toks[i] == b"case" {
            let mut storage = [0; 512];
            if let Some(word) = toks.get(i + 1) {
                let value = expand_tok(word, &mut storage, &shell.env, shell.last_status, false);
                if let Some((end, branch)) = control::case_branch(&toks[i..], value) {
                    if run_next {
                        shell.last_status = 0;
                        if let Some(branch) = branch {
                            eval_tokens(shell, &toks[i + branch.start..i + branch.end], tested);
                        }
                    }
                    i += end + 1;
                    run_next = true;
                    continue;
                }
            }
            write_str(2, b"sh: invalid case statement\n");
            shell.last_status = 2;
            return;
        }
        if toks[i] == b"if" {
            let mut depth = 1usize;
            let mut j = i + 1;
            let mut then_pos = None;
            let mut else_pos = None;
            while j < toks.len() {
                if toks[j] == b"if" { depth += 1; }
                else if toks[j] == b"fi" {
                    depth -= 1;
                    if depth == 0 { break; }
                } else if depth == 1 && toks[j] == b"then" && then_pos.is_none() {
                    then_pos = Some(j);
                } else if depth == 1 && toks[j] == b"else" && else_pos.is_none() {
                    else_pos = Some(j);
                }
                j += 1;
            }
            if let (Some(tp), true) = (then_pos, j < toks.len()) {
                if run_next {
                    eval_tokens(shell, &toks[i + 1..tp], true);
                    if shell.last_status == 0 {
                        let body_end = else_pos.unwrap_or(j);
                        eval_tokens(shell, &toks[tp + 1..body_end], tested);
                    } else if let Some(ep) = else_pos {
                        eval_tokens(shell, &toks[ep + 1..j], tested);
                    } else {
                        shell.last_status = 0;
                    }
                }
                i = j + 1;
                run_next = true;
                continue;
            }
        } else if toks[i] == b"for" && i + 3 < toks.len() && toks[i + 2] == b"in" {
            let var = toks[i + 1];
            let mut do_pos = None;
            let mut depth = 1usize;
            let mut j = i + 3;
            while j < toks.len() {
                if toks[j] == b"for" || toks[j] == b"while" { depth += 1; }
                else if toks[j] == b"done" {
                    depth -= 1;
                    if depth == 0 { break; }
                } else if depth == 1 && toks[j] == b"do" && do_pos.is_none() {
                    do_pos = Some(j);
                }
                j += 1;
            }
            if let (Some(dp), true) = (do_pos, j < toks.len()) {
                if run_next {
                    for &item in &toks[i + 3..dp] {
                        if item == b";" { continue; }
                        let mut kv = [0u8; 256];
                        let kl = var.len().min(64);
                        let vl = item.len().min(180);
                        kv[..kl].copy_from_slice(&var[..kl]);
                        kv[kl] = b'=';
                        kv[kl + 1..kl + 1 + vl].copy_from_slice(&item[..vl]);
                        shell.env.set(&kv[..kl + 1 + vl]);
                        eval_tokens(shell, &toks[dp + 1..j], tested);
                        if !shell.running() { break; }
                    }
                }
                i = j + 1;
                run_next = true;
                continue;
            }
        } else if toks[i] == b"while" {
            let mut do_pos = None;
            let mut depth = 1usize;
            let mut j = i + 1;
            while j < toks.len() {
                if toks[j] == b"for" || toks[j] == b"while" { depth += 1; }
                else if toks[j] == b"done" {
                    depth -= 1;
                    if depth == 0 { break; }
                } else if depth == 1 && toks[j] == b"do" && do_pos.is_none() {
                    do_pos = Some(j);
                }
                j += 1;
            }
            if let (Some(dp), true) = (do_pos, j < toks.len()) {
                if run_next {
                    let mut guard = 0usize;
                    while guard < 1000 && shell.running() {
                        guard += 1;
                        eval_tokens(shell, &toks[i + 1..dp], true);
                        if shell.last_status != 0 {
                            shell.last_status = 0;
                            break;
                        }
                        eval_tokens(shell, &toks[dp + 1..j], tested);
                    }
                }
                i = j + 1;
                run_next = true;
                continue;
            }
        }

        let mut end = i;
        let mut sep: &[u8] = b"";
        while end < toks.len() {
            if matches!(toks[end], b";" | b"&&" | b"||") {
                sep = toks[end];
                break;
            }
            end += 1;
        }
        if run_next && end > i {
            shell.last_status = exec_pipeline(shell, &toks[i..end], tested || matches!(sep, b"&&" | b"||"));
            if shell.errexit && !tested && shell.last_status != 0
                && !matches!(sep, b"&&" | b"||")
            {
                shell.should_exit = Some(shell.last_status);
            }
        }
        run_next = match sep {
            b"&&" => shell.last_status == 0,
            b"||" => shell.last_status != 0,
            _ => true,
        };
        i = end + 1;
    }
}

fn eval_line(shell: &mut Shell, line: &[u8]) {
    let mut scratch = [0u8; 2048];
    let mut tokens: [&[u8]; 64] = [b""; 64];
    let ntok = tokenize(line, &mut scratch, &mut tokens, &shell.env, shell.last_status, false);
    eval_tokens(shell, &tokens[..ntok], false);
    run_signal_traps(shell);
}

fn eval_script(shell: &mut Shell, script: &[u8]) {
    let mut acc = [0u8; 1536];
    let mut alen = 0usize;
    let mut depth = 0usize;
    for raw in script.split(|&b| b == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        let trimmed = line.trim_ascii_start();
        if trimmed.is_empty() || trimmed.starts_with(b"#") {
            continue;
        }
        for tok in line.split(|&b| b.is_ascii_whitespace() || b == b';') {
            match tok {
                b"if" | b"for" | b"while" | b"case" | b"{" => depth += 1,
                b"fi" | b"done" | b"esac" | b"}" => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        if alen > 0 && alen < acc.len() {
            acc[alen] = b';';
            alen += 1;
        }
        let take = line.len().min(acc.len().saturating_sub(alen));
        acc[alen..alen + take].copy_from_slice(&line[..take]);
        alen += take;
        if depth == 0 {
            eval_line(shell, &acc[..alen]);
            alen = 0;
            if !shell.running() {
                break;
            }
        }
    }
    if alen > 0 && shell.running() {
        eval_line(shell, &acc[..alen]);
    }
}

fn finish_shell(shell: &mut Shell) -> ! {
    let code = shell.should_exit.unwrap_or(shell.last_status);
    if shell.exit_trap_len != 0 {
        let trap = shell.exit_trap;
        let len = core::mem::take(&mut shell.exit_trap_len);
        shell.should_exit = None;
        shell.returning = None;
        shell.last_status = code;
        eval_script(shell, &trap[..len]);
        sys_exit(shell.should_exit.unwrap_or(code) as usize);
    }
    sys_exit(code as usize);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn entry_main(stack: *const usize) -> ! {
    let (argv_ptr, argc, envp_ptr, envc) = parse_stack(stack);
    let mut shell = Shell::new(0);
    shell.env.init(envp_ptr, envc);

    let arg = |i: usize| -> Option<&[u8]> {
        if i < argc {
            let p = unsafe { *argv_ptr.add(i) } as *const u8;
            if !p.is_null() {
                return Some(unsafe { cstr_slice(p) });
            }
        }
        None
    };

    let mut option = 1;
    if arg(option) == Some(b"-e") {
        shell.errexit = true;
        option += 1;
    }
    if arg(option) == Some(b"-c") {
        if let Some(cmd) = arg(option + 1) {
            shell.env.set_positional(argv_ptr, argc, option + 2);
            eval_script(&mut shell, cmd);
            finish_shell(&mut shell);
        }
        sys_exit(2);
    }

    if let Some(script_path) = arg(option).filter(|a| !a.starts_with(b"-")) {
        shell.env.set_positional(argv_ptr, argc, option);
        let mut buf = [0u8; 32768];
        if let Ok(n) = read_file_into(script_path, &mut buf) {
            eval_script(&mut shell, &buf[..n]);
            finish_shell(&mut shell);
        }
        write_str(2, b"sh: cannot open script\n");
        sys_exit(127);
    }

    let interactive = arg(option) == Some(b"-i")
        || shell.env.get(b"PS1").is_some()
        || basename(arg(0).unwrap_or(b"resolute-rescue")) == b"resolute-rescue";

    if interactive {
        write_str(1, b"Resolute Rust Rescue Shell v0.9 (zero-libc pure Rust). Type help or exit.\n");
    }

    let mut line_buf = [0u8; 1024];
    'prompt: loop {
        run_signal_traps(&mut shell);
        if shell.should_exit.is_some() {
            finish_shell(&mut shell);
        }
        if interactive {
            let prompt = shell.env.get(b"PS1").unwrap_or(b"resolute-rescue# ");
            write_str(1, prompt);
        }
        let mut len = 0usize;
        let mut eof = false;
        loop {
            let mut ch = [0u8; 1];
            let n = sys_read(0, &mut ch);
            if n == -4 {
                if signals::pending() {
                    continue 'prompt;
                }
                continue;
            }
            if n <= 0 {
                eof = true;
                break;
            }
            if ch[0] == b'\n' || ch[0] == b'\r' {
                break;
            }
            if interactive && ch[0] == 3 {
                shell.last_status = 130;
                signals::interrupt();
                write_str(1, b"\n");
                continue 'prompt;
            }
            if len < line_buf.len() {
                line_buf[len] = ch[0];
                len += 1;
            }
        }
        if len > 0 {
            eval_line(&mut shell, &line_buf[..len]);
        }
        if shell.should_exit.is_some() || eof {
            finish_shell(&mut shell);
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    write_str(2, b"resolute-rescue: panic\n");
    sys_exit(125)
}
