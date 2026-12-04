// SPDX-License-Identifier: MIT
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Cursor, Read, Seek, SeekFrom, Take},
    os::fd::AsRawFd,
    path::Path,
};

#[derive(Clone, Copy, Debug)]
pub enum Codec {
    Tar,
    Gzip,
    Xz,
    Zstd,
}

pub struct TarEntry {
    pub path: String,
    pub kind: u8,
    pub mode: u32,
    pub linkname: String,
    pub size: u64,
}

const PAGE: u64 = 4096;
const CACHE_WINDOW: u64 = 512 * 1024;
const UBUNTU_ZSTD_WINDOW: u64 = 8 * 1024 * 1024;

pub fn discard_cache(file: &File, offset: u64, length: u64) {
    // An advisory request can be unsupported, including on non-ext2 roots.
    unsafe {
        libc::posix_fadvise(
            file.as_raw_fd(),
            offset as libc::off_t,
            length as libc::off_t,
            libc::POSIX_FADV_DONTNEED,
        );
    }
}

struct MemberReader {
    input: Take<File>,
    pos: u64,
    released: u64,
}

impl Read for MemberReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let len = self.input.read(buf)?;
        self.pos += len as u64;
        let clean = self.pos / PAGE * PAGE;
        if clean - self.released >= CACHE_WINDOW {
            discard_cache(self.input.get_ref(), self.released, clean - self.released);
            self.released = clean;
        }
        Ok(len)
    }
}

impl Drop for MemberReader {
    fn drop(&mut self) {
        discard_cache(self.input.get_ref(), self.released, 0);
    }
}

pub fn write_member(reader: &mut dyn Read, file: &mut File, size: u64) -> io::Result<()> {
    use io::Write;
    let mut buf = [0; 16 * 1024];
    let mut released = 0;
    let mut pos = 0;
    while pos < size {
        let len = (size - pos).min(buf.len() as u64) as usize;
        reader.read_exact(&mut buf[..len])?;
        file.write_all(&buf[..len])?;
        pos += len as u64;
        let clean = pos / PAGE * PAGE;
        if clean - released >= CACHE_WINDOW {
            file.sync_data()?;
            discard_cache(file, released, clean - released);
            released = clean;
        }
    }
    file.sync_all()?;
    discard_cache(file, released, 0);
    Ok(())
}

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

fn codec(name: &str, base: &str) -> Option<Codec> {
    match name.strip_prefix(base)? {
        "" => Some(Codec::Tar),
        ".xz" => Some(Codec::Xz),
        ".zst" => Some(Codec::Zstd),
        ".gz" => Some(Codec::Gzip),
        _ => None,
    }
}

pub fn mem_budget_kb() -> u32 {
    fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| {
            s.lines().find_map(|l| {
                l.strip_prefix("MemAvailable:")?
                    .split_whitespace()
                    .next()?
                    .parse::<u32>()
                    .ok()
            })
        })
        .map_or(16 * 1024, |n| (n / 2).clamp(2048, 64 * 1024))
}

pub fn locate_member(file: &mut File, target: &str) -> io::Result<(Codec, u64, u64)> {
    let length = file.metadata()?.len();
    file.seek(SeekFrom::Start(0))?;
    let mut magic = [0; 8];
    file.read_exact(&mut magic)?;
    if &magic != b"!<arch>\n" {
        return Err(invalid("not a Debian 2.0 archive (missing ar magic)"));
    }
    let mut offset = 8u64;
    let mut control_seen = false;
    while offset < length {
        let mut header = [0; 60];
        file.read_exact(&mut header)?;
        if &header[58..] != b"`\n" {
            return Err(invalid("invalid ar header"));
        }
        let name = std::str::from_utf8(&header[..16])
            .unwrap_or("")
            .trim_end()
            .trim_end_matches('/');
        let size: u64 = std::str::from_utf8(&header[48..58])
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .ok_or_else(|| invalid("invalid ar member size"))?;
        let start = offset + 60;
        if size > length.saturating_sub(start) {
            return Err(invalid("truncated ar member"));
        }
        if offset == 8 {
            if name != "debian-binary" || size != 4 {
                return Err(invalid("missing debian-binary 2.0 header"));
            }
            let mut version = [0; 4];
            file.read_exact(&mut version)?;
            if &version != b"2.0\n" {
                return Err(invalid("unsupported deb format version"));
            }
        } else if !name.starts_with('_') {
            if control_seen {
                if target == "data.tar" {
                    if let Some(c) = codec(name, "data.tar") {
                        return Ok((c, start, size));
                    }
                }
                return Err(invalid("unexpected archive member after control.tar"));
            }
            let c = codec(name, "control.tar")
                .ok_or_else(|| invalid("missing control.tar member"))?;
            if target == "control.tar" {
                return Ok((c, start, size));
            }
            control_seen = true;
        }
        offset = start + size + size % 2;
        file.seek(SeekFrom::Start(offset))?;
    }
    Err(invalid("missing requested tar member"))
}

pub fn stream_member<F>(path: &Path, target: &str, mut on_tar: F) -> io::Result<()>
where
    F: FnMut(&mut dyn Read) -> io::Result<()>,
{
    let mut file = File::open(path)?;
    discard_cache(&file, 0, 0);
    let (c, start, size) = locate_member(&mut file, target)?;
    if target == "data.tar" && std::env::var_os("RESOLUTE_DEB_TRACE").as_deref() == Some(std::ffi::OsStr::new("1")) {
        eprintln!("resolute-deb-stream: data.tar ({c:?})");
    }
    file.seek(SeekFrom::Start(start))?;
    let mut src = BufReader::new(MemberReader {
        input: file.take(size),
        pos: start,
        released: start / PAGE * PAGE,
    });
    let mut consume = |reader: &mut dyn Read| {
        on_tar(reader)?;
        // Finish the codec even when the tar end marker arrives before its trailer.
        io::copy(reader, &mut io::sink())?;
        Ok::<(), io::Error>(())
    };
    let kb = mem_budget_kb();
    match c {
        Codec::Tar => consume(&mut src)?,
        Codec::Gzip => {
            let mut dec = flate2::read::MultiGzDecoder::new(&mut src);
            consume(&mut dec)?;
        }
        Codec::Xz => {
            let mut dec = lzma_rust2::XzReader::new_mem_limit(&mut src, true, kb);
            consume(&mut dec)?;
        }
        Codec::Zstd => {
            // Ubuntu's streaming encoder declares 8 MiB even for sub-MiB output.
            // The decoder grows its history with decoded data, rather than reserving
            // the declared window up front when opening a new frame.
            let budget = (u64::from(kb) * 1024).max(UBUNTU_ZSTD_WINDOW);
            if src.fill_buf()?.is_empty() {
                return Err(invalid("empty zstd member"));
            }
            let mut magic = [0; 4];
            src.read_exact(&mut magic)?;
            while (0x184d2a50..=0x184d2a5f).contains(&u32::from_le_bytes(magic)) {
                let mut fsz = [0; 4];
                src.read_exact(&mut fsz)?;
                let skip = u64::from(u32::from_le_bytes(fsz));
                if io::copy(&mut (&mut src).take(skip), &mut io::sink())? != skip {
                    return Err(invalid("truncated skippable zstd frame"));
                }
                if src.fill_buf()?.is_empty() {
                    return Ok(());
                }
                src.read_exact(&mut magic)?;
            }
            let frame = Cursor::new(magic).chain(&mut src);
            let mut dec = ruzstd::decoding::StreamingDecoder::new_with_max_window_size(frame, budget)
                .map_err(io::Error::other)?;
            consume(&mut dec)?;
            if dec.decoder.get_checksum_from_data().is_some_and(|expected| {
                dec.decoder.get_calculated_checksum() != Some(expected)
            }) {
                return Err(invalid("zstd content checksum mismatch"));
            }
            if !src.fill_buf()?.is_empty() {
                return Err(invalid("unexpected data after zstd frame"));
            }
        }
    }
    Ok(())
}

fn octal(bytes: &[u8]) -> Option<u64> {
    let s = std::str::from_utf8(bytes).ok()?.trim_matches([' ', '\0']);
    if s.is_empty() {
        return Some(0);
    }
    u64::from_str_radix(s, 8).ok()
}

pub fn sanitize_rel_path(raw: &str) -> io::Result<String> {
    let mut s = raw.trim_start_matches('/');
    while let Some(rest) = s.strip_prefix("./") {
        s = rest;
    }
    s = s.trim_end_matches('/');
    if s == "." {
        return Ok(String::new());
    }
    if s.contains('\0') {
        return Err(invalid("NUL byte in tar path"));
    }
    let mut parts = Vec::new();
    for seg in s.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(invalid("path traversal '..' in tar entry"));
        }
        parts.push(seg);
    }
    Ok(parts.join("/"))
}

fn parse_pax_fields(data: &[u8]) -> (Option<String>, Option<String>) {
    let (mut path, mut linkpath) = (None, None);
    let mut rest = data;
    while !rest.is_empty() {
        let Some(sp) = rest.iter().position(|&b| b == b' ') else {
            break;
        };
        let len: usize = std::str::from_utf8(&rest[..sp])
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if len <= sp + 1 || len > rest.len() {
            break;
        }
        let rec = &rest[sp + 1..len];
        let rec = rec.strip_suffix(b"\n").unwrap_or(rec);
        if let Some(v) = rec.strip_prefix(b"path=") {
            if let Ok(s) = std::str::from_utf8(v) {
                path = Some(s.to_string());
            }
        } else if let Some(v) = rec.strip_prefix(b"linkpath=") {
            if let Ok(s) = std::str::from_utf8(v) {
                linkpath = Some(s.to_string());
            }
        }
        rest = &rest[len..];
    }
    (path, linkpath)
}

pub fn visit_tar_entries<F>(reader: &mut dyn Read, mut visitor: F) -> io::Result<()>
where
    F: FnMut(TarEntry, &mut dyn Read) -> io::Result<()>,
{
    let mut gnu_longname: Option<String> = None;
    let mut gnu_longlink: Option<String> = None;
    let mut pax_path: Option<String> = None;
    let mut pax_link: Option<String> = None;

    loop {
        let mut hdr = [0u8; 512];
        reader.read_exact(&mut hdr)?;
        if hdr.iter().all(|&b| b == 0) {
            break;
        }
        let stored_sum = octal(&hdr[148..156])
            .ok_or_else(|| invalid("invalid tar header checksum"))?;
        let calc_sum: u64 = hdr
            .iter()
            .enumerate()
            .map(|(i, &b)| if (148..156).contains(&i) { 32u64 } else { u64::from(b) })
            .sum();
        if stored_sum != calc_sum {
            return Err(invalid("tar checksum mismatch"));
        }

        let size = octal(&hdr[124..136]).ok_or_else(|| invalid("invalid tar entry size"))?;
        let mut data = (&mut *reader).take(size);
        let kind = if hdr[156] == 0 { b'0' } else { hdr[156] };
        match kind {
            b'L' | b'K' | b'x' => {
                if size > 64 * 1024 {
                    return Err(invalid("tar extended header exceeds 64 KiB"));
                }
                let mut bytes = Vec::new();
                data.read_to_end(&mut bytes)?;
                match kind {
                    b'L' | b'K' => {
                        let name = bytes.split(|&b| b == 0).next().unwrap_or(&[]);
                        let name = Some(String::from_utf8_lossy(name).into_owned());
                        if kind == b'L' {
                            gnu_longname = name;
                        } else {
                            gnu_longlink = name;
                        }
                    }
                    _ => {
                        let (path, link) = parse_pax_fields(&bytes);
                        pax_path = path.or(pax_path);
                        pax_link = link.or(pax_link);
                    }
                }
            }
            b'g' => {}
            _ => {
                let mode = octal(&hdr[100..108]).unwrap_or(0o644) as u32;
                let raw_name = if let Some(path) = pax_path.take().or(gnu_longname.take()) {
                    path
                } else {
                    let name = std::str::from_utf8(hdr[..100].split(|&b| b == 0).next().unwrap_or(&[]))
                        .map_err(|_| invalid("non-UTF8 tar name"))?;
                    let prefix = std::str::from_utf8(hdr[345..500].split(|&b| b == 0).next().unwrap_or(&[]))
                        .unwrap_or("");
                    if prefix.is_empty() { name.to_string() } else { format!("{prefix}/{name}") }
                };
                let linkname = pax_link.take().or(gnu_longlink.take()).unwrap_or_else(|| {
                    std::str::from_utf8(hdr[157..257].split(|&b| b == 0).next().unwrap_or(&[]))
                        .unwrap_or("")
                        .to_string()
                });
                let path = sanitize_rel_path(&raw_name)?;
                if kind == b'1' {
                    sanitize_rel_path(&linkname)?;
                }
                visitor(TarEntry { path, kind, mode, linkname, size }, &mut data)?;
            }
        }
        io::copy(&mut data, &mut io::sink())?;
        if data.limit() != 0 {
            return Err(invalid("truncated tar entry"));
        }
        let pad = (512 - size % 512) % 512;
        reader.read_exact(&mut [0; 512][..pad as usize])?;
    }
    Ok(())
}
