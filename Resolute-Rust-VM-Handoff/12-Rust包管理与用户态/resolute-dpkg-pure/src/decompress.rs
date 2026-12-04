// SPDX-License-Identifier: MIT

use resolute_nostd_core::{gzip::gunzip_stream, mmap_alloc::MmapAllocator};
use resolute_os_rt::{
    O_RDONLY, sys_close, sys_fadvise_dontneed, sys_lseek, sys_open,
    sys_read,
};

use crate::{parse_dec, trim_ascii_ws};

pub const CACHE_WINDOW: usize = 512 * 1024;
const PAGE_SIZE: usize = 4096;
const ZSTD_WINDOW: u64 = 8 * 1024 * 1024;

#[global_allocator]
static ALLOCATOR: MmapAllocator<{ 12 * 1024 * 1024 }> = MmapAllocator;

#[derive(Clone, Copy)]
enum Codec {
    Tar,
    Gzip,
    Xz,
    Zstd,
}

impl Codec {
    fn from_name(name: &[u8], base: &[u8]) -> Option<Self> {
        Some(match name.strip_prefix(base)? {
            b"" => Self::Tar,
            b".gz" => Self::Gzip,
            b".xz" => Self::Xz,
            b".zst" => Self::Zstd,
            _ => return None,
        })
    }
}

pub struct Member {
    codec: Codec,
    start: usize,
    size: usize,
}

pub struct Archive(usize);

impl Archive {
    pub fn open(path: &[u8]) -> Option<Self> {
        let archive = Self(sys_open(path, O_RDONLY, 0).try_into().ok()?);
        let _ = sys_fadvise_dontneed(archive.0, 0, 0);
        Some(archive)
    }

    fn seek(&self, pos: usize) -> Option<()> {
        (sys_lseek(self.0, pos.try_into().ok()?, 0) == pos as isize).then_some(())
    }

    fn read(&self, buf: &mut [u8]) -> Option<usize> {
        loop {
            let n = sys_read(self.0, buf);
            if n != -4 {
                return n.try_into().ok();
            }
        }
    }

    fn read_exact(&self, mut buf: &mut [u8]) -> Option<()> {
        while !buf.is_empty() {
            let n = self.read(buf)?;
            if n == 0 {
                return None;
            }
            buf = &mut buf[n..];
        }
        Some(())
    }

    pub fn members(&self) -> Option<(Member, Member)> {
        let length = usize::try_from(sys_lseek(self.0, 0, 2)).ok()?;
        self.seek(0)?;
        let mut magic = [0; 8];
        self.read_exact(&mut magic)?;
        if &magic != b"!<arch>\n" {
            return None;
        }
        let mut off = 8;
        let mut control = None;
        while off < length {
            self.seek(off)?;
            let mut header = [0; 60];
            self.read_exact(&mut header)?;
            if &header[58..] != b"`\n" {
                return None;
            }
            let name = trim_ascii_ws(&header[..16]);
            let name = name.strip_suffix(b"/").unwrap_or(name);
            let size = parse_dec(&header[48..58])?;
            let start = off + header.len();
            let next = start.checked_add(size)?.checked_add(size % 2)?;
            if next > length {
                return None;
            }
            if off == 8 {
                let mut version = [0; 4];
                if name != b"debian-binary" || size != version.len() {
                    return None;
                }
                self.read_exact(&mut version)?;
                if &version != b"2.0\n" {
                    return None;
                }
            } else if !name.starts_with(b"_") {
                if let Some(control) = control {
                    let codec = Codec::from_name(name, b"data.tar")?;
                    return Some((control, Member { codec, start, size }));
                }
                let codec = Codec::from_name(name, b"control.tar")?;
                control = Some(Member { codec, start, size });
            }
            off = next;
        }
        None
    }

    pub fn stream(
        &mut self,
        member: &Member,
        limit: usize,
        mut emit: impl FnMut(&[u8]) -> Option<()>,
    ) -> Option<()> {
        self.seek(member.start)?;
        let mut source = MemberReader {
            archive: self,
            buf: [0; 8192],
            head: 0,
            tail: 0,
            offset: member.start,
            remaining: member.size,
            released: member.start / PAGE_SIZE * PAGE_SIZE,
        };
        match member.codec {
            Codec::Tar => copy(limit, |buf| source.read(buf), &mut emit)?,
            Codec::Gzip => {
                gunzip_stream(|buf| source.read(buf), &mut emit, limit)?;
            }
            Codec::Xz => {
                use lzma_rust2::{Read, XzReader};
                let mut decoder = XzReader::new_mem_limit(&mut source, true, 9 * 1024);
                copy(limit, |buf| decoder.read(buf).ok(), &mut emit)?;
            }
            Codec::Zstd => {
                use ruzstd::{decoding::StreamingDecoder, io::Read};
                let mut decoder =
                    StreamingDecoder::new_with_max_window_size(&mut source, ZSTD_WINDOW).ok()?;
                copy(limit, |buf| decoder.read(buf).ok(), &mut emit)?;
                if decoder.decoder.get_checksum_from_data().is_some_and(|expected| {
                    decoder.decoder.get_calculated_checksum() != Some(expected)
                }) {
                    return None;
                }
            }
        }
        (source.remaining == 0 && source.head == source.tail).then_some(())
    }
}

impl Drop for Archive {
    fn drop(&mut self) {
        let _ = sys_fadvise_dontneed(self.0, 0, 0);
        let _ = sys_close(self.0);
    }
}

struct MemberReader<'a> {
    archive: &'a mut Archive,
    buf: [u8; 8192],
    head: usize,
    tail: usize,
    offset: usize,
    remaining: usize,
    released: usize,
}

impl MemberReader<'_> {
    fn read(&mut self, out: &mut [u8]) -> Option<usize> {
        if self.head == self.tail && self.remaining != 0 && !out.is_empty() {
            let limit = self.remaining.min(self.buf.len());
            self.tail = self.archive.read(&mut self.buf[..limit])?;
            if self.tail == 0 {
                return None;
            }
            self.head = 0;
            self.remaining -= self.tail;
            self.offset += self.tail;
            let clean = self.offset / PAGE_SIZE * PAGE_SIZE;
            if clean - self.released >= CACHE_WINDOW {
                let _ = sys_fadvise_dontneed(self.archive.0, self.released, clean - self.released);
                self.released = clean;
            }
        }
        let n = out.len().min(self.tail - self.head);
        out[..n].copy_from_slice(&self.buf[self.head..self.head + n]);
        self.head += n;
        Some(n)
    }
}

impl lzma_rust2::Read for MemberReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> lzma_rust2::Result<usize> {
        self.read(buf).ok_or(lzma_rust2::Error::Eof)
    }
}

impl ruzstd::io::Read for MemberReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, ruzstd::io::Error> {
        self.read(buf).ok_or_else(|| ruzstd::io::ErrorKind::UnexpectedEof.into())
    }
}

fn copy(
    mut limit: usize,
    mut read: impl FnMut(&mut [u8]) -> Option<usize>,
    mut emit: impl FnMut(&[u8]) -> Option<()>,
) -> Option<()> {
    let mut buf = [0; 8192];
    loop {
        let n = read(&mut buf)?;
        if n == 0 {
            return Some(());
        }
        limit = limit.checked_sub(n)?;
        emit(&buf[..n])?;
    }
}
