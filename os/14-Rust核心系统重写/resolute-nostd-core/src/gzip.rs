// SPDX-License-Identifier: MIT
//! Pure-Rust `#![no_std]` GZIP/DEFLATE decoder and encoder (RFC 1951 / RFC 1952).

use crate::MmapVec;
use crate::hash::{crc32, crc32_update};
use crate::input::Input;

struct BitReader<'a, F> {
    input: &'a mut Input<F>,
    bits: u32,
    count: u8,
}

impl<F: FnMut(&mut [u8]) -> Option<usize>> BitReader<'_, F> {
    fn read_bits(&mut self, n: u8) -> Option<u32> {
        while self.count < n {
            self.bits |= (self.input.byte()? as u32) << self.count;
            self.count += 8;
        }
        let val = self.bits & ((1u32 << n) - 1);
        self.bits >>= n;
        self.count -= n;
        Some(val)
    }

    fn align_byte(&mut self) {
        self.count = 0;
        self.bits = 0;
    }
}

const WINDOW: usize = 32 * 1024;
const CHUNK: usize = 8192;

struct InflateOutput<W> {
    history: MmapVec,
    size: usize,
    limit: usize,
    crc: u32,
    write: W,
}

impl<W: FnMut(&[u8]) -> Option<()>> InflateOutput<W> {
    fn flush(&mut self, count: usize) -> Option<()> {
        let start = (self.size - count) % WINDOW;
        let bytes = &self.history.as_slice()[start..start + count];
        self.crc = crc32_update(self.crc, bytes);
        (self.write)(bytes)
    }

    fn push(&mut self, byte: u8) -> Option<()> {
        if self.size == self.limit {
            return None;
        }
        self.history.as_mut_slice()[self.size % WINDOW] = byte;
        self.size += 1;
        if self.size % CHUNK == 0 {
            self.flush(CHUNK)?;
        }
        Some(())
    }

    fn repeat(&mut self, distance: usize, length: usize) -> Option<()> {
        if distance == 0 || distance > self.size.min(WINDOW) {
            return None;
        }
        for _ in 0..length {
            let byte = self.history.as_slice()[(self.size - distance) % WINDOW];
            self.push(byte)?;
        }
        Some(())
    }
}

struct HuffTable {
    counts: [u16; 16],
    syms: [u16; 320],
}

impl HuffTable {
    fn build(lengths: &[u8]) -> Option<Self> {
        let mut t = Self { counts: [0; 16], syms: [0; 320] };
        for &l in lengths {
            if (l as usize) < 16 {
                t.counts[l as usize] += 1;
            }
        }
        if t.counts[0] as usize == lengths.len() {
            return Some(t);
        }
        let mut left = 1i32;
        for len in 1..16 {
            left <<= 1;
            left -= t.counts[len] as i32;
            if left < 0 {
                return None;
            }
        }
        let mut offs = [0u16; 16];
        for len in 1..15 {
            offs[len + 1] = offs[len] + t.counts[len];
        }
        for (sym, &len) in lengths.iter().enumerate() {
            if len != 0 {
                let idx = offs[len as usize] as usize;
                offs[len as usize] += 1;
                t.syms[idx] = sym as u16;
            }
        }
        Some(t)
    }

    fn decode<F: FnMut(&mut [u8]) -> Option<usize>>(&self, br: &mut BitReader<'_, F>) -> Option<u16> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0i32;
        for len in 1..16 {
            code |= br.read_bits(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return Some(self.syms[(index + (code - first)) as usize]);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        None
    }
}

fn inflate_raw(
    input: &mut Input<impl FnMut(&mut [u8]) -> Option<usize>>,
    out: &mut InflateOutput<impl FnMut(&[u8]) -> Option<()>>,
) -> Option<()> {
    let mut br = BitReader { input, bits: 0, count: 0 };
    loop {
        let bfinal = br.read_bits(1)?;
        let btype = br.read_bits(2)?;
        if btype == 0 {
            br.align_byte();
            let mut header = [0u8; 4];
            br.input.exact(&mut header)?;
            let len = u16::from_le_bytes([header[0], header[1]]);
            let inverse = u16::from_le_bytes([header[2], header[3]]);
            if !len != inverse {
                return None;
            }
            for _ in 0..len {
                out.push(br.input.byte()?)?;
            }
        } else if btype == 1 || btype == 2 {
            let (litlen_t, dist_t) = if btype == 1 {
                let mut ll = [0u8; 288];
                ll[0..144].fill(8);
                ll[144..256].fill(9);
                ll[256..280].fill(7);
                ll[280..288].fill(8);
                let dl = [5u8; 32];
                (HuffTable::build(&ll)?, HuffTable::build(&dl)?)
            } else {
                const CL_ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                let hlit = br.read_bits(5)? as usize + 257;
                let hdist = br.read_bits(5)? as usize + 1;
                let hclen = br.read_bits(4)? as usize + 4;
                if hlit > 286 || hdist > 30 {
                    return None;
                }
                let mut cl_lens = [0u8; 19];
                for i in 0..hclen {
                    cl_lens[CL_ORDER[i]] = br.read_bits(3)? as u8;
                }
                let cl_t = HuffTable::build(&cl_lens)?;
                let mut lens = [0u8; 320];
                let total = hlit + hdist;
                let mut i = 0;
                while i < total {
                    let sym = cl_t.decode(&mut br)? as usize;
                    if sym < 16 {
                        lens[i] = sym as u8;
                        i += 1;
                    } else {
                        let (rep_val, rep_cnt) = match sym {
                            16 => {
                                if i == 0 { return None; }
                                (lens[i - 1], br.read_bits(2)? as usize + 3)
                            }
                            17 => (0, br.read_bits(3)? as usize + 3),
                            _ => (0, br.read_bits(7)? as usize + 11),
                        };
                        if i + rep_cnt > total {
                            return None;
                        }
                        for _ in 0..rep_cnt {
                            lens[i] = rep_val;
                            i += 1;
                        }
                    }
                }
                (HuffTable::build(&lens[..hlit])?, HuffTable::build(&lens[hlit..total])?)
            };

            const LEN_BASE: [u16; 29] = [
                3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31,
                35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258,
            ];
            const LEN_EXT: [u8; 29] = [
                0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2,
                3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
            ];
            const DIST_BASE: [u16; 30] = [
                1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193,
                257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
            ];
            const DIST_EXT: [u8; 30] = [
                0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6,
                7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13,
            ];

            loop {
                let sym = litlen_t.decode(&mut br)? as usize;
                if sym < 256 {
                    out.push(sym as u8)?;
                } else if sym == 256 {
                    break;
                } else {
                    let lidx = sym - 257;
                    if lidx >= 29 {
                        return None;
                    }
                    let length = LEN_BASE[lidx] as usize + br.read_bits(LEN_EXT[lidx])? as usize;
                    let didx = dist_t.decode(&mut br)? as usize;
                    if didx >= 30 {
                        return None;
                    }
                    let dist = DIST_BASE[didx] as usize + br.read_bits(DIST_EXT[didx])? as usize;
                    out.repeat(dist, length)?;
                }
            }
        } else {
            return None;
        }
        if bfinal != 0 {
            break;
        }
    }
    Some(())
}

/// Stream one gzip member, checking CRC-32, ISIZE and the output bound.
pub fn gunzip_stream(
    read: impl FnMut(&mut [u8]) -> Option<usize>,
    write: impl FnMut(&[u8]) -> Option<()>,
    limit: usize,
) -> Option<usize> {
    let mut input = Input::new(read);
    let mut header = [0u8; 10];
    input.exact(&mut header)?;
    let flags = header[3];
    if header[..3] != [0x1f, 0x8b, 8] || flags & 0xe0 != 0 {
        return None;
    }
    let mut header_crc = crc32_update(!0, &header);
    let mut header_byte = || {
        let b = input.byte()?;
        header_crc = crc32_update(header_crc, &[b]);
        Some(b)
    };
    if flags & 4 != 0 {
        let len = u16::from_le_bytes([header_byte()?, header_byte()?]);
        for _ in 0..len {
            header_byte()?;
        }
    }
    for flag in [8, 16] {
        if flags & flag != 0 {
            while header_byte()? != 0 {}
        }
    }
    if flags & 2 != 0 {
        let got = u16::from_le_bytes([input.byte()?, input.byte()?]);
        if got != !header_crc as u16 {
            return None;
        }
    }
    let mut history = MmapVec::with_capacity(WINDOW)?;
    if !history.extend_from_slice(&[0; WINDOW]) {
        return None;
    }
    let mut out = InflateOutput { history, size: 0, limit, crc: !0, write };
    inflate_raw(&mut input, &mut out)?;
    let mut trailer = [0u8; 8];
    input.exact(&mut trailer)?;
    let crc = u32::from_le_bytes(trailer[..4].try_into().ok()?);
    let size = u32::from_le_bytes(trailer[4..].try_into().ok()?);
    out.flush(out.size % CHUNK)?;
    if !out.crc != crc || out.size as u32 != size || !input.available()?.is_empty() {
        return None;
    }
    Some(out.size)
}

/// Decompress an in-memory gzip member.
pub fn gunzip(mut gz: &[u8]) -> Option<MmapVec> {
    let mut out = MmapVec::with_capacity(4096)?;
    gunzip_stream(
        |buf| {
            let n = buf.len().min(gz.len());
            buf[..n].copy_from_slice(&gz[..n]);
            gz = &gz[n..];
            Some(n)
        },
        |buf| out.extend_from_slice(buf).then_some(()),
        usize::MAX,
    )?;
    Some(out)
}

/// Compress bytes to a valid `.gz` stream using RFC 1951 stored blocks (universal compatibility).
pub fn gzip_compress(data: &[u8]) -> Option<MmapVec> {
    let mut out = MmapVec::with_capacity(data.len() + 64)?;
    // GZIP 10-byte header: ID1=0x1f, ID2=0x8b, CM=8, FLG=0, MTIME=0, XFL=0, OS=3 (Unix)
    if !out.extend_from_slice(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3]) {
        return None;
    }
    if data.is_empty() {
        if !out.extend_from_slice(&[1, 0, 0, 0xff, 0xff]) {
            return None;
        }
    } else {
        let mut off = 0usize;
        while off < data.len() {
            let chunk = (data.len() - off).min(65535);
            let bfinal = if off + chunk == data.len() { 1u8 } else { 0u8 };
            let len16 = chunk as u16;
            let nlen16 = !len16;
            if !out.push(bfinal)
                || !out.extend_from_slice(&len16.to_le_bytes())
                || !out.extend_from_slice(&nlen16.to_le_bytes())
                || !out.extend_from_slice(&data[off..off + chunk])
            {
                return None;
            }
            off += chunk;
        }
    }
    let c = crc32(data);
    let sz = data.len() as u32;
    if !out.extend_from_slice(&c.to_le_bytes()) || !out.extend_from_slice(&sz.to_le_bytes()) {
        return None;
    }
    Some(out)
}
