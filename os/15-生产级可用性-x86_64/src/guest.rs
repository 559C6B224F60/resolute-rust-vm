// SPDX-License-Identifier: MIT
use alloc::{ffi::CString, format, vec::Vec};
use core::mem::MaybeUninit;
use resolute_nostd_core::hash::Sha256;
use resolute_os_rt::*;

pub type Result<T> = core::result::Result<T, &'static str>;

pub fn syscall(n: usize, args: [usize; 6]) -> isize {
    unsafe { syscall6(n, args[0], args[1], args[2], args[3], args[4], args[5]) }
}

#[derive(Clone, Copy)]
pub struct Env {
    pub ptr: *const usize,
    pub len: usize,
}

impl Env {
    pub fn get(&self, key: &[u8]) -> Option<&[u8]> {
        (0..self.len).find_map(|i| {
            let entry = unsafe { cstr_slice(*self.ptr.add(i) as _) };
            entry.strip_prefix(key)?.strip_prefix(b"=")
        })
    }
}

pub struct Fd(pub usize);

impl Fd {
    pub fn new(fd: isize) -> Result<Self> {
        usize::try_from(fd)
            .map(Self)
            .map_err(|_| "cannot open file or socket")
    }

    pub fn open(path: &[u8], flags: usize, mode: usize) -> Result<Self> {
        Self::new(sys_open(path, flags | O_CLOEXEC, mode))
    }

    pub fn read(&self, buf: &mut [u8]) -> Result<usize> {
        loop {
            match sys_read(self.0, buf) {
                -4 => continue,
                n if n >= 0 => return Ok(n as usize),
                _ => return Err("read failed"),
            }
        }
    }

    pub fn write(&self, data: &[u8]) -> Result<()> {
        (write_all(self.0, data) == 0)
            .then_some(())
            .ok_or("write failed")
    }

    pub fn stat(&self) -> Result<Stat> {
        let mut info = MaybeUninit::<Stat>::zeroed();
        let info = unsafe { info.assume_init_mut() };
        if sys_fstat(self.0, info) < 0 {
            return Err("cannot stat open file");
        }
        Ok(unsafe { core::ptr::read(info) })
    }
}

impl Drop for Fd {
    fn drop(&mut self) {
        sys_close(self.0);
    }
}

pub const O_NOFOLLOW: usize = 0o400000;
pub const O_NONBLOCK: usize = 0o4000;

pub fn hex(bytes: &[u8]) -> Vec<u8> {
    const DIGITS: &[u8] = b"0123456789abcdef";
    let mut out = Vec::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.extend([
            DIGITS[usize::from(byte >> 4)],
            DIGITS[usize::from(byte & 15)],
        ]);
    }
    out
}

pub fn unhex(bytes: &[u8]) -> Option<Vec<u8>> {
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    bytes
        .chunks_exact(2)
        .map(|pair| {
            let digit = |b: u8| char::from(b).to_digit(16).map(|n| n as u8);
            Some(digit(pair[0])? << 4 | digit(pair[1])?)
        })
        .collect()
}

pub fn copy(
    input: &Fd,
    mut remaining: Option<u64>,
    mut write: impl FnMut(&[u8]) -> Result<()>,
) -> Result<Vec<u8>> {
    let mut sha = Sha256::new();
    let mut buf = [0; 16384];
    loop {
        let limit = remaining.map_or(buf.len(), |n| n.min(buf.len() as u64) as usize);
        if limit == 0 {
            break;
        }
        let n = input.read(&mut buf[..limit])?;
        if n == 0 {
            if remaining.is_some() {
                return Err("incomplete stream");
            }
            break;
        }
        if let Some(remaining) = &mut remaining {
            *remaining -= n as u64;
        }
        sha.update(&buf[..n]);
        write(&buf[..n])?;
    }
    Ok(hex(&sha.finalize()))
}

pub struct TempFile {
    pub fd: Fd,
    path: Vec<u8>,
}

impl TempFile {
    pub fn adjacent(target: &[u8]) -> Result<Self> {
        let mut path = Vec::new();
        if let Some(end) = target.iter().rposition(|&byte| byte == b'/') {
            path.extend_from_slice(&target[..=end]);
        }
        let mut nonce = [0; 12];
        if sys_getrandom(&mut nonce) != nonce.len() as isize {
            return Err("cannot obtain a temporary file identifier");
        }
        path.extend_from_slice(b".resolute-");
        path.extend(hex(&nonce));
        let fd = Fd::open(&path, O_CREAT | O_EXCL | O_WRONLY, 0o600)?;
        Ok(Self { fd, path })
    }

    pub fn commit(mut self, destination: &[u8], mode: usize) -> Result<()> {
        if syscall(91, [self.fd.0, mode, 0, 0, 0, 0]) < 0
            || sys_fsync(self.fd.0) < 0
            || sys_rename(&self.path, destination) < 0
        {
            return Err("cannot commit output file");
        }
        self.path.clear();
        Ok(())
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if !self.path.is_empty() {
            sys_unlink(&self.path, false);
        }
    }
}

pub fn exec(path: &[u8], args: &[&[u8]], env: Env) -> Result<usize> {
    let program = CString::new(path).map_err(|_| "invalid program path")?;
    let values: Vec<_> = core::iter::once(Ok(program.clone()))
        .chain(args.iter().map(|arg| CString::new(*arg)))
        .collect::<core::result::Result<_, _>>()
        .map_err(|_| "invalid program argument")?;
    let mut argv: Vec<_> = values.iter().map(|arg| arg.as_ptr() as usize).collect();
    argv.push(0);
    sys_execve(program.as_ptr() as _, argv.as_ptr(), env.ptr);
    Err("cannot execute helper")
}

pub fn apt(args: &[&[u8]], env: Env) -> Result<usize> {
    if matches!(args, [b"list", b"--installed"]) {
        return exec(
            b"/usr/bin/dpkg-query",
            &[
                b"-W",
                b"-f",
                b"${binary:Package} ${Version} ${Architecture}\n",
            ],
            env,
        );
    }
    let mut options = args.iter().copied();
    let mut verb = None;
    while let Some(argument) = options.next() {
        if argument == b"-o" {
            options.next();
        } else if !argument.starts_with(b"-") {
            verb = Some(argument);
            break;
        }
    }
    if crate::terminal::is_tty(2)
        && let Some(command) = verb
    {
        let phase: &[u8] = match command {
            b"update" => b"Verifying repository signatures and downloading indexes",
            b"install" | b"upgrade" => b"Resolving dependencies and staging verified packages",
            b"remove" | b"autoremove" => b"Checking installed dependencies",
            b"clean" => b"Cleaning the package archive",
            _ => b"",
        };
        if !phase.is_empty() {
            write_str(2, phase);
            write_str(2, b"\n");
        }
    }
    exec(b"/usr/local/bin/resolute-apt", args, env)
}

pub fn doctor(name: &[u8], args: &[&[u8]], env: Env) -> Result<usize> {
    if !args.is_empty() {
        return Err("usage: vm-doctor | vm-top");
    }
    for path in [
        b"/etc/os-release".as_slice(),
        b"/proc/uptime",
        b"/proc/loadavg",
        b"/proc/meminfo",
        b"/proc/mounts",
    ] {
        if let Some(data) = resolute_nostd_core::read_path_all(path, 32 * 1024) {
            write_str(
                1,
                &format!("\n{}\n", core::str::from_utf8(path).unwrap()).into_bytes(),
            );
            write_str(1, data.as_slice());
        }
    }
    if name == b"vm-top" {
        return exec(b"/usr/bin/ps", &[], env);
    }
    Ok(0)
}
