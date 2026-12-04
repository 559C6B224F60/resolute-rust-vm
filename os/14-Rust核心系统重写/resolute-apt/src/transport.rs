// SPDX-License-Identifier: MIT

use core::net::Ipv4Addr;
use resolute_nostd_core::{MmapVec, input::Input, read_path_all};
use resolute_os_rt::{
    O_CLOEXEC, O_RDONLY, sys_close, sys_connect, sys_dup2, sys_execve, sys_exit,
    sys_fork, sys_getrandom, sys_open, sys_pipe2, sys_read, sys_setsockopt, sys_socket, sys_waitpid,
    wait_exit_code, write_all,
};

use crate::trim_ws;

pub struct Fd(pub usize);

impl Fd {
    pub fn open(path: &[u8], flags: usize, mode: usize) -> Option<Self> {
        Self::from_raw(sys_open(path, flags | O_CLOEXEC, mode))
    }

    fn from_raw(raw: isize) -> Option<Self> {
        (raw >= 0).then_some(Self(raw as usize))
    }

    pub fn read(&self, buf: &mut [u8]) -> Option<usize> {
        loop {
            let n = sys_read(self.0, buf);
            if n != -4 {
                return usize::try_from(n).ok();
            }
        }
    }

    pub fn write(&self, bytes: &[u8]) -> Option<()> {
        (write_all(self.0, bytes) >= 0).then_some(())
    }
}

impl Drop for Fd {
    fn drop(&mut self) {
        let _ = sys_close(self.0);
    }
}

fn socket(ip: Ipv4Addr, port: u16, kind: usize, timeout: i64) -> Option<Fd> {
    let fd = Fd::from_raw(sys_socket(2, kind, 0))?;
    let mut timeval = [0u8; 16];
    timeval[..8].copy_from_slice(&timeout.to_ne_bytes());
    for option in [20, 21] {
        let _ = sys_setsockopt(fd.0, 1, option, &timeval);
    }
    let mut addr = [0u8; 16];
    addr[..2].copy_from_slice(&2u16.to_ne_bytes());
    addr[2..4].copy_from_slice(&port.to_be_bytes());
    addr[4..8].copy_from_slice(&ip.octets());
    (sys_connect(fd.0, &addr) == 0).then_some(fd)
}

pub fn words(line: &[u8]) -> impl Iterator<Item = &[u8]> {
    line.split(|c| c.is_ascii_whitespace()).filter(|s| !s.is_empty())
}

fn ipv4(text: &[u8]) -> Option<Ipv4Addr> {
    core::str::from_utf8(text).ok()?.parse().ok()
}

fn skip_dns_name(msg: &[u8], pos: &mut usize) -> Option<()> {
    loop {
        let size = *msg.get(*pos)? as usize;
        *pos += 1;
        match size {
            0 => return Some(()),
            1..=63 => *pos += size,
            192..=255 => {
                msg.get(*pos)?;
                *pos += 1;
                return Some(());
            }
            _ => return None,
        }
    }
}

fn query_dns(server: Ipv4Addr, host: &[u8], timeout: i64) -> Option<[Option<Ipv4Addr>; 16]> {
    let mut request = [0u8; 512];
    if sys_getrandom(&mut request[..2]) != 2 {
        return None;
    }
    request[2] = 1; // Recursion desired.
    request[5] = 1; // One question.
    let mut end = 12;
    for label in host.strip_suffix(b".").unwrap_or(host).split(|&b| b == b'.') {
        if label.is_empty() || label.len() > 63 || end + label.len() >= 266
            || !label.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'-')
        {
            return None;
        }
        request[end] = label.len() as u8;
        end += 1;
        request[end..end + label.len()].copy_from_slice(label);
        end += label.len();
    }
    request[end..end + 5].copy_from_slice(&[0, 0, 1, 0, 1]); // A, IN.
    end += 5;
    let fd = socket(server, 53, 2, timeout)?;
    fd.write(&request[..end])?;
    let mut response = [0u8; 1024];
    let got = fd.read(&mut response)?;
    let msg = &response[..got];
    if msg.len() < end || msg[..2] != request[..2] || msg[2] & 0xfa != 0x80
        || msg[3] & 0x0f != 0 || msg[4..6] != [0, 1]
        || !msg[12..end].eq_ignore_ascii_case(&request[12..end])
    {
        return None;
    }
    let answers = u16::from_be_bytes([msg[6], msg[7]]);
    let mut pos = end;
    let mut addresses = [None; 16];
    let mut count = 0;
    for _ in 0..answers {
        skip_dns_name(msg, &mut pos)?;
        let header = msg.get(pos..pos + 10)?;
        let len = u16::from_be_bytes([header[8], header[9]]) as usize;
        pos += 10;
        let record = msg.get(pos..pos + len)?;
        if header[..4] == [0, 1, 0, 1] && len == 4 {
            addresses[count] = Some(Ipv4Addr::new(record[0], record[1], record[2], record[3]));
            count += 1;
            if count == addresses.len() {
                break;
            }
        }
        pos += len;
    }
    (count > 0).then_some(addresses)
}

fn connect(host: &[u8], port: u16) -> Option<Fd> {
    if let Some(ip) = ipv4(host).or_else(|| (host == b"localhost").then_some(Ipv4Addr::LOCALHOST)) {
        return socket(ip, port, 1, 15);
    }
    if let Some(hosts) = read_path_all(b"/etc/hosts", 65536) {
        for line in hosts.as_slice().split(|&b| b == b'\n') {
            let mut entries = words(line.split(|&b| b == b'#').next()?);
            let Some(ip) = entries.next().and_then(ipv4) else { continue };
            if entries.any(|name| name.eq_ignore_ascii_case(host)) {
                return socket(ip, port, 1, 15);
            }
        }
    }
    let conf = read_path_all(b"/etc/resolv.conf", 65536)?;
    for line in conf.as_slice().split(|&b| b == b'\n') {
        let mut fields = words(line);
        if fields.next() != Some(b"nameserver") {
            continue;
        }
        let Some(server) = fields.next().and_then(ipv4) else { continue };
        // The first datagram can be lost while the guest resolves the gateway's MAC.
        let Some(ips) = query_dns(server, host, 1).or_else(|| query_dns(server, host, 4)) else {
            continue;
        };
        for ip in ips.into_iter().flatten() {
            if let Some(fd) = socket(ip, port, 1, 15) {
                return Some(fd);
            }
        }
    }
    None
}

fn http_line<'a>(
    input: &mut Input<impl FnMut(&mut [u8]) -> Option<usize>>,
    out: &'a mut [u8],
) -> Option<&'a [u8]> {
    for i in 0..out.len() {
        out[i] = input.byte()?;
        if out[i] == b'\n' {
            return out[..i].strip_suffix(b"\r");
        }
    }
    None
}

fn pump(
    input: &mut Input<impl FnMut(&mut [u8]) -> Option<usize>>,
    length: Option<usize>,
    limit: &mut usize,
    mut output: impl FnMut(&[u8]) -> Option<()>,
) -> Option<()> {
    let mut remaining = length.unwrap_or(usize::MAX);
    while remaining != 0 {
        let available = input.available()?;
        if available.is_empty() {
            return length.is_none().then_some(());
        }
        let n = available.len().min(remaining);
        *limit = limit.checked_sub(n)?;
        output(&available[..n])?;
        input.consume(n);
        remaining -= n;
    }
    Some(())
}

fn number(text: &[u8], base: usize) -> Option<usize> {
    if text.is_empty() {
        return None;
    }
    text.iter().try_fold(0usize, |v, &digit| {
        let digit = (digit as char).to_digit(base as u32)? as usize;
        v.checked_mul(base)?.checked_add(digit)
    })
}

pub fn fetch(
    url: &[u8],
    mut limit: usize,
    output: impl FnMut(&[u8]) -> Option<()>,
) -> Option<()> {
    if let Some(path) = url.strip_prefix(b"file://") {
        let fd = Fd::open(path, O_RDONLY, 0)?;
        return pump(&mut Input::new(|buf: &mut [u8]| fd.read(buf)), None, &mut limit, output);
    }
    let (rest, secure) = if let Some(rest) = url.strip_prefix(b"https://") {
        (rest, true)
    } else {
        (url.strip_prefix(b"http://")?, false)
    };
    let host_end = rest.iter().position(|&b| b == b'/').unwrap_or(rest.len());
    let authority = &rest[..host_end];
    let path = rest.get(host_end..).filter(|p| !p.is_empty()).unwrap_or(b"/");
    if authority.is_empty() || url.len() > 4096 || url.iter().any(|b| !(33..=126).contains(b)) {
        return None;
    }
    let (host, port) = if let Some(colon) = authority.iter().position(|&b| b == b':') {
        (&authority[..colon], u16::try_from(number(&authority[colon + 1..], 10)?).ok()?)
    } else {
        (authority, if secure { 443 } else { 80 })
    };
    let fd = connect(host, port)?;
    if secure {
        let (stream, pid) = start_tls(fd, host, authority, path)?;
        let result = receive_http(&stream, limit, true, output);
        drop(stream);
        let mut status = 0;
        loop {
            match sys_waitpid(pid, &mut status) {
                -4 => continue,
                val if val < 0 => return None,
                _ => break,
            }
        }
        // Some servers close TCP without a TLS close_notify after a complete HTTP
        // response. The helper handles that case and HTTP checks message framing.
        return if wait_exit_code(status) == 0 { result } else { None };
    }
    for part in [b"GET ".as_slice(), path, b" HTTP/1.1\r\nHost: ", authority,
                 b"\r\nUser-Agent: Resolute-APT\r\nConnection: close\r\n\r\n"] {
        fd.write(part)?;
    }
    receive_http(&fd, limit, false, output)
}

fn start_tls(fd: Fd, host: &[u8], authority: &[u8], path: &[u8]) -> Option<(Fd, isize)> {
    const HELPER: &[u8] = b"/usr/lib/resolute/resolute-https\0";
    let mut params = [0u8; 4608];
    let mut argv = [0usize; 5];
    argv[0] = HELPER.as_ptr() as usize;
    let mut pos = 0usize;
    for (idx, part) in [host, authority, path].into_iter().enumerate() {
        let end = pos.checked_add(part.len())?;
        params.get_mut(pos..end)?.copy_from_slice(part);
        argv[idx + 1] = params[pos..].as_ptr() as usize;
        pos = end + 1;
    }
    let mut pipe = [-1; 2];
    if sys_pipe2(&mut pipe, O_CLOEXEC) < 0 {
        return None;
    }
    let read = Fd(pipe[0] as usize);
    let write = Fd(pipe[1] as usize);
    let pid = sys_fork();
    if pid == 0 {
        if sys_dup2(fd.0, 0) < 0 || sys_dup2(write.0, 1) < 0 {
            sys_exit(126);
        }
        drop(read);
        drop(write);
        drop(fd);
        let env = [0usize];
        let _ = sys_execve(HELPER.as_ptr(), argv.as_ptr(), env.as_ptr());
        resolute_os_rt::write_str(2, b"E: Unable to execute resolute-https\n");
        sys_exit(127);
    }
    (pid > 0).then_some((read, pid))
}

fn receive_http(
    fd: &Fd,
    mut limit: usize,
    require_framing: bool,
    mut output: impl FnMut(&[u8]) -> Option<()>,
) -> Option<()> {
    let mut input = Input::new(|buf: &mut [u8]| fd.read(buf));
    let mut line = [0u8; 4096];
    let mut status = words(http_line(&mut input, &mut line)?);
    if !status.next()?.starts_with(b"HTTP/1.") || status.next()? != b"200" {
        return None;
    }
    drop(status);
    let mut headers = 0usize;
    let mut content_length = None;
    let mut chunked = false;
    loop {
        let field = http_line(&mut input, &mut line)?;
        if field.is_empty() {
            break;
        }
        headers += field.len();
        if headers > 32 * 1024 {
            return None;
        }
        let colon = field.iter().position(|&b| b == b':')?;
        let name = &field[..colon];
        let value = trim_ws(&field[colon + 1..]);
        if name.eq_ignore_ascii_case(b"Content-Length") {
            let size = number(value, 10)?;
            if content_length.replace(size).is_some_and(|prev| prev != size) {
                return None;
            }
        } else if name.eq_ignore_ascii_case(b"Transfer-Encoding") {
            if chunked || !value.eq_ignore_ascii_case(b"chunked") {
                return None;
            }
            chunked = true;
        }
    }
    if !chunked {
        if require_framing && content_length.is_none() {
            return None;
        }
        return pump(&mut input, content_length, &mut limit, output);
    }
    if content_length.is_some() {
        return None;
    }
    loop {
        let size = number(http_line(&mut input, &mut line)?.split(|&b| b == b';').next()?, 16)?;
        if size == 0 {
            let mut trailers = 0;
            loop {
                let trailer = http_line(&mut input, &mut line)?;
                if trailer.is_empty() {
                    return Some(());
                }
                trailers += trailer.len();
                if trailers > 32 * 1024 {
                    return None;
                }
            }
        }
        pump(&mut input, Some(size), &mut limit, &mut output)?;
        if !http_line(&mut input, &mut line)?.is_empty() {
            return None;
        }
    }
}

pub fn fetch_small(url: &[u8], limit: usize) -> Option<MmapVec> {
    let mut buf = MmapVec::with_capacity(4096)?;
    fetch(url, limit, |data| buf.extend_from_slice(data).then_some(()))?;
    Some(buf)
}
