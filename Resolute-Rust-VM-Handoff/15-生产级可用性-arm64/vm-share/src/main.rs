// SPDX-License-Identifier: MIT
#![no_std]
#![no_main]

extern crate alloc;

use alloc::{format, string::String, vec::Vec};
use core::str;
use resolute_nostd_core::{hash::Sha256, input::Input, mmap_alloc::MmapAllocator};
use resolute_os_rt::{
    O_CREAT, O_DIRECTORY, O_EXCL, O_RDONLY, O_WRONLY, S_IFDIR, S_IFMT, S_IFREG, Stat,
    cstr_slice, parse_stack, sys_chmod, sys_close, sys_connect, sys_exit, sys_fsync,
    sys_getdents64, sys_lseek, sys_mkdir, sys_open, sys_read, sys_rename, sys_socket,
    sys_stat, sys_unlink, write_all, write_str,
};

#[global_allocator]
static ALLOCATOR: MmapAllocator<{ 512 * 1024 }> = MmapAllocator;
const MAX_INDEX: usize = 256 * 1024;
const MAX_PATH: usize = 200;
const CHUNK: usize = 4096;
const HEX: &[u8] = b"0123456789abcdef";

type Result<T> = core::result::Result<T, &'static str>;

#[unsafe(naked)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.entry")]
unsafe extern "C" fn _start() -> ! {
    core::arch::naked_asm!("mov x0, sp", "bl {entry}", "brk #0", entry = sym entry);
}

struct Fd(usize);

impl Fd {
    fn open(path: &[u8], flags: usize, mode: usize) -> Result<Self> {
        let fd = sys_open(path, flags, mode);
        if fd < 0 { Err("cannot open file") } else { Ok(Self(fd as usize)) }
    }

    fn read(&self, buffer: &mut [u8]) -> Result<usize> {
        loop {
            match sys_read(self.0, buffer) {
                -4 => continue,
                n if n >= 0 => return Ok(n as usize),
                _ => return Err("read failed"),
            }
        }
    }

    fn write(&self, bytes: &[u8]) -> Result<()> {
        if write_all(self.0, bytes) >= 0 { Ok(()) } else { Err("write failed") }
    }
}

impl Drop for Fd {
    fn drop(&mut self) {
        sys_close(self.0);
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut value = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        value.push(HEX[(byte >> 4) as usize] as char);
        value.push(HEX[(byte & 15) as usize] as char);
    }
    value
}

fn unhex(value: &[u8]) -> Result<Vec<u8>> {
    if !value.len().is_multiple_of(2) || value.len() > MAX_PATH * 2 {
        return Err("invalid path in bridge index");
    }
    let digit = |byte| HEX.iter().position(|&c| c == byte).ok_or("invalid hex digit");
    value.chunks_exact(2).map(|pair| Ok(((digit(pair[0])? << 4) | digit(pair[1])?) as u8)).collect()
}

fn relative(path: &[u8]) -> Result<()> {
    if path.is_empty() || path.len() > MAX_PATH || path.contains(&0)
        || path.split(|&b| b == b'/').any(|part| matches!(part, b"" | b"." | b".."))
    {
        return Err("expected a relative host path without empty, dot or parent components");
    }
    Ok(())
}

fn joined(dir: &[u8], name: &[u8]) -> Vec<u8> {
    if dir.is_empty() || dir == b"." {
        return name.to_vec();
    }
    [dir.strip_suffix(b"/").unwrap_or(dir), b"/", name].concat()
}

fn stat_path(path: &[u8]) -> Result<Option<Stat>> {
    let mut stat = Stat::default();
    match sys_stat(path, &mut stat, true) {
        0 => Ok(Some(stat)),
        -2 => Ok(None),
        _ => Err("cannot inspect guest path"),
    }
}

fn mkdir(path: &[u8], mode: usize) -> Result<()> {
    match stat_path(path)? {
        Some(stat) if stat.st_mode & S_IFMT == S_IFDIR => {}
        None if sys_mkdir(path, mode) == 0 => {}
        _ => return Err("cannot create guest directory"),
    }
    if sys_chmod(path, mode) < 0 { Err("cannot set directory permissions") } else { Ok(()) }
}

fn hash_file(fd: &Fd) -> Result<(usize, String)> {
    let mut hash = Sha256::new();
    let mut size = 0usize;
    let mut buffer = [0; CHUNK];
    loop {
        let n = fd.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        size = size.checked_add(n).ok_or("file too large")?;
        hash.update(&buffer[..n]);
    }
    if sys_lseek(fd.0, 0, 0) < 0 {
        return Err("cannot rewind input file");
    }
    Ok((size, hex(&hash.finalize())))
}

struct Response {
    size: usize,
    hash: Option<String>,
    mode: Option<usize>,
}

struct Bridge<'a> {
    port: u16,
    token: &'a str,
}

impl Bridge<'_> {
    fn open(&self, method: &str, path: &str, headers: &str) -> Result<Fd> {
        let socket = sys_socket(2, 1, 0);
        if socket < 0 {
            return Err("cannot open bridge socket");
        }
        let socket = Fd(socket as usize);
        let port = self.port.to_be_bytes();
        let addr = [2, 0, port[0], port[1], 10, 0, 2, 2, 0, 0, 0, 0, 0, 0, 0, 0];
        if sys_connect(socket.0, &addr) < 0 {
            return Err("cannot reach host bridge");
        }
        let request = format!(
            "{method} {path} HTTP/1.0\r\nHost: 10.0.2.2\r\nAuthorization: Bearer {}\r\n{headers}\r\n",
            self.token
        );
        socket.write(request.as_bytes())?;
        Ok(socket)
    }

    fn response(input: &mut Input<impl FnMut(&mut [u8]) -> Option<usize>>) -> Result<Response> {
        let mut data = [0; 512];
        let mut response = Response { size: 0, mode: None, hash: None };
        let mut content_length = false;
        for index in 0..32 {
            let mut n = 0;
            loop {
                let b = input.byte().ok_or("invalid bridge response")?;
                if b == b'\n' { break; }
                if n == data.len() { return Err("bridge header too long"); }
                data[n] = b;
                n += 1;
            }
            let line = str::from_utf8(&data[..n]).map_err(|_| "invalid bridge header")?.trim_end();
            if index == 0 {
                if line.split_ascii_whitespace().nth(1) != Some("200") {
                    return Err("host rejected the request");
                }
            } else if line.is_empty() {
                return if content_length { Ok(response) } else { Err("missing content length") };
            } else if let Some((key, value)) = line.split_once(':') {
                let value = value.trim();
                if key.eq_ignore_ascii_case("content-length") {
                    response.size = value.parse().map_err(|_| "invalid content length")?;
                    content_length = true;
                } else if key.eq_ignore_ascii_case("x-mode") {
                    response.mode = usize::from_str_radix(value, 8).ok().filter(|n| *n <= 0o777);
                } else if key.eq_ignore_ascii_case("x-sha256") {
                    response.hash = Some(String::from(value));
                }
            }
        }
        Err("too many bridge headers")
    }

    fn index(&self) -> Result<Vec<Entry>> {
        let socket = self.open("GET", "/index", "")?;
        let mut input = Input::new(|buf| socket.read(buf).ok());
        let size = Self::response(&mut input)?.size;
        if size > MAX_INDEX {
            return Err("host directory index is too large");
        }
        let mut bytes = alloc::vec![0; size];
        input.exact(&mut bytes).ok_or("short bridge index")?;
        bytes.split(|&b| b == b'\n').filter(|line| !line.is_empty()).map(Entry::parse).collect()
    }

    fn pull_file(&self, remote: &[u8], local: &[u8], preserve: bool) -> Result<()> {
        if let Some(stat) = stat_path(local)? {
            if stat.st_mode & S_IFMT != S_IFREG {
                return Err("guest destination is not a regular file");
            }
            if preserve {
                let fd = Fd::open(local, O_RDONLY, 0)?;
                let (_, hash) = hash_file(&fd)?;
                let socket = self.open("GET", &format!("/file/{}", hex(remote)), "")?;
                let mut input = Input::new(|buf| socket.read(buf).ok());
                if Self::response(&mut input)?.hash.as_deref() == Some(hash.as_str()) {
                    return Ok(());
                }
                return Err("sync conflict: host and guest file differ");
            }
        }
        let socket = self.open("GET", &format!("/file/{}", hex(remote)), "")?;
        let mut input = Input::new(|buf| socket.read(buf).ok());
        let Response { mut size, hash, mode } = Self::response(&mut input)?;
        let hash = hash.ok_or("missing bridge checksum")?;
        let mode = mode.ok_or("missing file permissions")?;
        let temporary = [local, b".vm-share-tmp"].concat();
        let fd = Fd::open(&temporary, O_CREAT | O_EXCL | O_WRONLY, 0o600)?;
        let finished = (|| {
            let mut actual = Sha256::new();
            let mut buffer = [0; CHUNK];
            while size > 0 {
                let count = size.min(buffer.len());
                let chunk = &mut buffer[..count];
                input.exact(chunk).ok_or("short file")?;
                actual.update(chunk);
                fd.write(chunk)?;
                size -= count;
            }
            if hex(&actual.finalize()) != hash {
                return Err("SHA-256 mismatch");
            }
            if sys_chmod(&temporary, mode) < 0 || sys_fsync(fd.0) < 0 || sys_rename(&temporary, local) < 0 {
                return Err("cannot commit guest file");
            }
            Ok(())
        })();
        if finished.is_err() {
            sys_unlink(&temporary, false);
        }
        finished
    }

    fn push(&self, local: &[u8], remote: &[u8], depth: usize) -> Result<()> {
        if depth > 24 {
            return Err("directory depth exceeds 24");
        }
        let stat = stat_path(local)?.ok_or("guest file does not exist")?;
        let mode = (stat.st_mode & 0o777) as usize;
        match stat.st_mode & S_IFMT {
            S_IFREG => {
                relative(remote)?;
                let file = Fd::open(local, O_RDONLY, 0)?;
                let (mut remaining, digest) = hash_file(&file)?;
                let headers = format!("Content-Length: {remaining}\r\nX-Mode: {mode:o}\r\nX-SHA256: {digest}\r\n");
                let socket = self.open("PUT", &format!("/file/{}", hex(remote)), &headers)?;
                let mut buffer = [0; CHUNK];
                while remaining != 0 {
                    let cap = buffer.len().min(remaining);
                    let n = file.read(&mut buffer[..cap])?;
                    if n == 0 {
                        return Err("guest file changed during upload");
                    }
                    socket.write(&buffer[..n])?;
                    remaining -= n;
                }
                Self::response(&mut Input::new(|buf| socket.read(buf).ok()))?;
            }
            S_IFDIR => {
                if !remote.is_empty() {
                    relative(remote)?;
                    let headers = format!("Content-Length: 0\r\nX-Mode: {mode:o}\r\n");
                    let socket = self.open("PUT", &format!("/dir/{}", hex(remote)), &headers)?;
                    Self::response(&mut Input::new(|buf| socket.read(buf).ok()))?;
                }
                let dir = Fd::open(local, O_RDONLY | O_DIRECTORY, 0)?;
                let mut buffer = [0; CHUNK];
                loop {
                    let n = sys_getdents64(dir.0, &mut buffer);
                    if n < 0 {
                        return Err("cannot list guest directory");
                    }
                    if n == 0 {
                        break;
                    }
                    let mut records = &buffer[..n as usize];
                    while records.len() >= 20 {
                        let len = u16::from_le_bytes([records[16], records[17]]) as usize;
                        if len < 20 || len > records.len() {
                            return Err("invalid guest directory entry");
                        }
                        let name = records[19..len].split(|&b| b == 0).next().unwrap_or_default();
                        if !matches!(name, b"." | b".." | b"") {
                            self.push(&joined(local, name), &joined(remote, name), depth + 1)?;
                        }
                        records = &records[len..];
                    }
                }
            }
            _ => return Err("only regular files and directories can be shared"),
        }
        Ok(())
    }
}

struct Entry {
    directory: bool,
    mode: usize,
    path: Vec<u8>,
}

impl Entry {
    fn parse(row: &[u8]) -> Result<Self> {
        let mut parts = row.splitn(3, |&b| b == b' ');
        let directory = match parts.next() {
            Some(b"d") => true,
            Some(b"f") => false,
            _ => return Err("invalid bridge index entry"),
        };
        let mode = parts.next().and_then(|p| str::from_utf8(p).ok())
            .and_then(|p| usize::from_str_radix(p, 8).ok()).filter(|n| *n <= 0o777)
            .ok_or("invalid mode in bridge index")?;
        let path = unhex(parts.next().ok_or("invalid bridge index entry")?)?;
        relative(&path)?;
        Ok(Self { directory, mode, path })
    }
}

fn pull_tree(bridge: &Bridge, remote: &[u8], local: &[u8], preserve: bool) -> Result<()> {
    let index = bridge.index()?;
    let mut found = remote.is_empty();
    if found {
        mkdir(local, 0o755)?;
    }
    // Directories arrive before their files. Use a writable staging mode
    // while copying and apply the final mode from leaves to root.
    let mut directories = Vec::new();
    for entry in index {
        let suffix = if remote.is_empty() {
            &entry.path
        } else if entry.path == remote {
            b"".as_slice()
        } else if let Some(suffix) = entry.path.strip_prefix(remote).and_then(|s| s.strip_prefix(b"/")) {
            suffix
        } else {
            continue;
        };
        found = true;
        let path = if suffix.is_empty() { local.to_vec() } else { joined(local, suffix) };
        if entry.directory {
            mkdir(&path, entry.mode | 0o700)?;
            directories.push((path, entry.mode));
        } else {
            bridge.pull_file(&entry.path, &path, preserve)?;
        }
    }
    for (path, mode) in directories.into_iter().rev() {
        if sys_chmod(&path, mode) < 0 {
            return Err("cannot restore guest directory permissions");
        }
    }
    if found { Ok(()) } else { Err("host path not found") }
}

fn basename(path: &[u8]) -> &[u8] {
    path.rsplit(|&b| b == b'/').next().unwrap_or_default()
}

fn run(args: &[&[u8]], bridge: Bridge) -> Result<()> {
    match args {
        [b"ls"] => {
            for entry in bridge.index()? {
                write_str(1, if entry.directory { b"d " } else { b"f " });
                // Print names with escaped control bytes.
                for byte in entry.path {
                    if (32..127).contains(&byte) {
                        write_str(1, &[byte]);
                    } else {
                        write_str(1, b"\\x");
                        write_str(1, hex(&[byte]).as_bytes());
                    }
                }
                write_str(1, b"\n");
            }
            Ok(())
        }
        [b"pull", remote] | [b"pull", remote, _] => {
            relative(remote)?;
            pull_tree(&bridge, remote, args.get(2).copied().unwrap_or_else(|| basename(remote)), false)
        }
        [b"push", local] | [b"push", local, _] => {
            let remote = args.get(2).copied().unwrap_or_else(|| basename(local));
            relative(remote)?;
            bridge.push(local, remote, 0)
        }
        [b"sync", local] => {
            pull_tree(&bridge, b"", local, true)?;
            bridge.push(local, b"", 0)
        }
        _ => Err("usage: vm-share ls | pull HOST [GUEST] | push GUEST [HOST] | sync GUEST_DIRECTORY"),
    }
}

extern "C" fn entry(stack: *const usize) -> ! {
    let (argv, argc, envp, envc) = parse_stack(stack);
    let argument = |i| unsafe { cstr_slice(*argv.add(i) as *const u8) };
    let mut args = [b"".as_slice(); 3];
    if !(2..=4).contains(&argc) {
        write_str(2, b"usage: vm-share ls | pull HOST [GUEST] | push GUEST [HOST] | sync GUEST_DIRECTORY\n");
        sys_exit(2);
    }
    for (i, arg) in args[..argc - 1].iter_mut().enumerate() {
        *arg = argument(i + 1);
    }
    let result = (|| {
        let var = |name: &[u8]| {
            (0..envc).find_map(|i| unsafe {
                cstr_slice(*envp.add(i) as *const u8).strip_prefix(name)
            }).and_then(|value| str::from_utf8(value).ok())
        };
        let port = var(b"RESOLUTE_SHARE_PORT=").and_then(|v| v.parse::<u16>().ok())
            .ok_or("start the VM with VM_SHARE=/host/directory")?;
        let token = var(b"RESOLUTE_SHARE_TOKEN=")
            .filter(|v| v.len() == 64 && v.bytes().all(|c| c.is_ascii_hexdigit()))
            .ok_or("invalid bridge token")?;
        run(&args[..argc - 1], Bridge { port, token })
    })();
    if let Err(error) = result {
        write_str(2, b"vm-share: ");
        write_str(2, error.as_bytes());
        write_str(2, b"\n");
        sys_exit(1);
    }
    sys_exit(0)
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    write_str(2, b"vm-share: internal error\n");
    sys_exit(1)
}
