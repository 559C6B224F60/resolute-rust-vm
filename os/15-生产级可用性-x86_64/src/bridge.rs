// SPDX-License-Identifier: MIT
use crate::guest::*;
use alloc::{format, vec::Vec};
use resolute_nostd_core::read_fd_all;
use resolute_os_rt::*;

struct Bridge<'a> {
    port: u16,
    token: &'a str,
}

struct Response {
    socket: Fd,
    code: u16,
    length: u64,
    digest: Vec<u8>,
    executable: bool,
}

impl Bridge<'_> {
    fn request(
        &self,
        method: &str,
        resource: &str,
        path: &[u8],
        body: Option<(&Fd, u64, &[u8], bool)>,
    ) -> Result<Response> {
        validate_relative(path)?;
        let s = Fd::new(sys_socket(2, 1 | O_CLOEXEC, 0))?;
        let [hi, lo] = self.port.to_be_bytes();
        let address = [2, 0, hi, lo, 10, 0, 2, 2, 0, 0, 0, 0, 0, 0, 0, 0];
        let timeval = [30i64, 0];
        let timeout = unsafe { core::slice::from_raw_parts(timeval.as_ptr().cast(), 16) };
        sys_setsockopt(s.0, 1, 20, timeout);
        sys_setsockopt(s.0, 1, 21, timeout);
        if sys_connect(s.0, &address) < 0 {
            return Err("cannot connect to host file bridge");
        }
        let encoded = hex(path);
        let mut header = format!(
            "{method} /{resource}/{} HTTP/1.0\r\nHost: 10.0.2.2\r\nAuthorization: Bearer {}\r\n",
            core::str::from_utf8(&encoded).unwrap(),
            self.token
        );
        if let Some((_, bytes, digest, executable)) = body {
            header += &format!(
                "Content-Length: {bytes}\r\nX-SHA256: {}\r\nX-Executable: {}\r\n",
                core::str::from_utf8(digest).unwrap(),
                usize::from(executable)
            );
        }
        header += "\r\n";
        s.write(header.as_bytes())?;
        if let Some((file, len, _, _)) = body {
            copy(file, Some(len), |chunk| s.write(chunk))?;
        }
        read_response(s)
    }

    fn list(&self, path: &[u8]) -> Result<Vec<(bool, Vec<u8>)>> {
        let response = self.request("GET", "list", path, None)?;
        if response.code != 200 || response.length >= 1024 * 1024 {
            return Err("cannot list host directory");
        }
        let raw = read_fd_all(response.socket.0, 1024 * 1024).ok_or("cannot read host listing")?;
        if raw.len() as u64 != response.length {
            return Err("truncated host listing");
        }
        raw.as_slice()
            .split(|&b| b == b'\n')
            .filter(|s| !s.is_empty())
            .map(|line| {
                let dir = match line.get(..2) {
                    Some(b"d ") => true,
                    Some(b"f ") => false,
                    _ => return Err("invalid directory entry"),
                };
                let name = unhex(&line[2..]).ok_or("invalid directory name")?;
                if name.is_empty() || name.contains(&b'/') {
                    return Err("invalid directory name");
                }
                validate_relative(&name)?;
                Ok((dir, name))
            })
            .collect()
    }

    fn pull(&self, source: &[u8], destination: &[u8], depth: usize) -> Result<()> {
        if depth > 64 {
            return Err("directory tree is more than 64 levels deep");
        }
        if !source.is_empty() {
            let response = self.request("GET", "file", source, None)?;
            if response.code == 200 {
                let file = TempFile::adjacent(destination)?;
                let actual = copy(&response.socket, Some(response.length), |chunk| {
                    file.fd.write(chunk)
                })?;
                if actual != response.digest {
                    return Err("host file SHA-256 mismatch");
                }
                let mode = if response.executable { 0o755 } else { 0o644 };
                return file.commit(destination, mode);
            }
        }
        make_directory(destination)?;
        for (_, name) in self.list(source)? {
            self.pull(&join(source, &name), &join(destination, &name), depth + 1)?;
        }
        Ok(())
    }

    fn push(&self, source: &[u8], destination: &[u8], depth: usize) -> Result<()> {
        if depth > 64 {
            return Err("directory tree is more than 64 levels deep");
        }
        let file = Fd::open(source, O_RDONLY | O_NOFOLLOW | O_NONBLOCK, 0)?;
        let info = file.stat()?;
        match info.st_mode & S_IFMT {
            S_IFDIR => {
                if !destination.is_empty()
                    && self.request("PUT", "directory", destination, None)?.code != 200
                {
                    return Err("cannot create host directory");
                }
                let mut buffer = [0u8; 4096];
                loop {
                    let bytes = sys_getdents64(file.0, &mut buffer);
                    if bytes < 0 {
                        return Err("cannot read guest directory");
                    }
                    if bytes == 0 {
                        break;
                    }
                    let mut offset = 0;
                    while offset + 19 < bytes as usize {
                        let entry = &buffer[offset..bytes as usize];
                        let len = u16::from_ne_bytes([entry[16], entry[17]]) as usize;
                        if len < 20 || len > entry.len() {
                            return Err("invalid guest directory entry");
                        }
                        let name = entry[19..len].split(|&b| b == 0).next().unwrap_or_default();
                        if !matches!(name, b"." | b".." | b"") {
                            self.push(&join(source, name), &join(destination, name), depth + 1)?;
                        }
                        offset += len;
                    }
                }
            }
            S_IFREG => {
                let len = u64::try_from(info.st_size).map_err(|_| "invalid guest file size")?;
                let digest = copy(&file, Some(len), |_| Ok(()))?;
                if sys_lseek(file.0, 0, 0) != 0 {
                    return Err("cannot rewind guest file");
                }
                let response = self.request(
                    "PUT",
                    "file",
                    destination,
                    Some((&file, len, &digest, info.st_mode & 0o111 != 0)),
                )?;
                if response.code != 200 || response.digest != digest {
                    return Err("host rejected upload or checksum");
                }
            }
            _ => return Err("expected guest file or directory"),
        }
        Ok(())
    }
}

fn read_response(socket: Fd) -> Result<Response> {
    let mut raw = Vec::new();
    let mut byte = [0];
    while !raw.ends_with(b"\r\n\r\n") {
        if raw.len() >= 8192 || socket.read(&mut byte)? != 1 {
            return Err("invalid host HTTP response");
        }
        raw.push(byte[0]);
    }
    let raw = core::str::from_utf8(&raw).map_err(|_| "invalid host HTTP response")?;
    let mut lines = raw.split("\r\n");
    let code = lines
        .next()
        .and_then(|s| s.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .ok_or("invalid host status")?;
    let mut length = None;
    let mut digest = Vec::new();
    let mut executable = false;
    for (key, value) in lines.filter_map(|line| line.split_once(':')) {
        if key.eq_ignore_ascii_case("Content-Length") {
            length = value.trim().parse().ok();
        } else if key.eq_ignore_ascii_case("X-SHA256") {
            digest = value.trim().as_bytes().to_vec();
        } else if key.eq_ignore_ascii_case("X-Executable") {
            executable = value.trim() == "1";
        }
    }
    Ok(Response {
        socket,
        code,
        length: length.ok_or("missing response length")?,
        digest,
        executable,
    })
}

fn join(base: &[u8], name: &[u8]) -> Vec<u8> {
    if base.is_empty() {
        return name.to_vec();
    }
    [base, b"/", name].concat()
}

fn make_directory(path: &[u8]) -> Result<()> {
    if sys_mkdir(path, 0o755) == 0 {
        return Ok(());
    }
    Fd::open(path, O_RDONLY | O_DIRECTORY | O_NOFOLLOW, 0).map(|_| ())
}

fn validate_relative(path: &[u8]) -> Result<()> {
    if !path.is_empty()
        && (path.len() > 4095
            || path
                .split(|&b| b == b'/')
                .any(|part| matches!(part, b"" | b"." | b"..") || part.contains(&0)))
    {
        return Err("host paths must be relative and contain no . or .. components");
    }
    Ok(())
}

pub fn run(args: &[&[u8]], env: Env) -> Result<usize> {
    let port = env
        .get(b"RESOLUTE_SHARE_PORT")
        .and_then(|s| core::str::from_utf8(s).ok())
        .and_then(|s| s.parse().ok())
        .ok_or("start the VM with VM_SHARE=directory")?;
    let token = env
        .get(b"RESOLUTE_SHARE_TOKEN")
        .and_then(|s| core::str::from_utf8(s).ok())
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("missing bridge credentials")?;
    let bridge = Bridge { port, token };
    match args {
        [b"ls", path @ ..] if path.len() <= 1 => {
            for (directory, name) in bridge.list(path.first().copied().unwrap_or(b""))? {
                write_str(1, &name);
                if directory {
                    write_str(1, b"/");
                }
                write_str(1, b"\n");
            }
        }
        [b"pull", source, destination] => bridge.pull(source, destination, 0)?,
        [b"push", source, destination] => bridge.push(source, destination, 0)?,
        [b"sync", destination] => bridge.pull(b"", destination, 0)?,
        _ => {
            return Err(
                "usage: vm-share ls [path] | pull HOST GUEST | push GUEST HOST | sync GUEST",
            );
        }
    }
    Ok(0)
}
