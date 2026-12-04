// SPDX-License-Identifier: MIT
//! Pure-Rust `#![no_std]` OpenPGP v4 (RFC 9580) RSA-SHA256 / RSA-SHA512 verifier.

use crate::MmapVec;
use crate::hash::{Sha256, Sha512, to_hex};

/// Minimal SHA-1 solely for RFC 9580 v4 key fingerprint (20 bytes) & KeyID (last 8 bytes).
fn sha1_v4_fpr(pkt_body: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let total = 3 + pkt_body.len();
    let mut block = [0u8; 64];
    let mut bpos = 0usize;
    let feed = |b: u8, block: &mut [u8; 64], bpos: &mut usize, h: &mut [u32; 5]| {
        block[*bpos] = b;
        *bpos += 1;
        if *bpos == 64 {
            sha1_compress(h, block);
            *bpos = 0;
        }
    };
    feed(0x99, &mut block, &mut bpos, &mut h);
    feed(((pkt_body.len() >> 8) & 0xff) as u8, &mut block, &mut bpos, &mut h);
    feed((pkt_body.len() & 0xff) as u8, &mut block, &mut bpos, &mut h);
    for &b in pkt_body {
        feed(b, &mut block, &mut bpos, &mut h);
    }
    let bit_len = (total as u64) * 8;
    feed(0x80, &mut block, &mut bpos, &mut h);
    while bpos != 56 {
        feed(0, &mut block, &mut bpos, &mut h);
    }
    for &b in &bit_len.to_be_bytes() {
        feed(b, &mut block, &mut bpos, &mut h);
    }
    let mut out = [0u8; 20];
    for i in 0..5 {
        out[i * 4..i * 4 + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

fn sha1_compress(h: &mut [u32; 5], block: &[u8; 64]) {
    let mut w = [0u32; 80];
    for i in 0..16 {
        w[i] = u32::from_be_bytes([block[i * 4], block[i * 4 + 1], block[i * 4 + 2], block[i * 4 + 3]]);
    }
    for i in 16..80 {
        w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
    }
    let [mut a, mut b, mut c, mut d, mut e] = *h;
    for i in 0..80 {
        let (f, k) = match i {
            0..=19 => ((b & c) | ((!b) & d), 0x5a827999u32),
            20..=39 => (b ^ c ^ d, 0x6ed9eba1u32),
            40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdcu32),
            _ => (b ^ c ^ d, 0xca62c1d6u32),
        };
        let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(w[i]);
        e = d;
        d = c;
        c = b.rotate_left(30);
        b = a;
        a = t;
    }
    h[0] = h[0].wrapping_add(a);
    h[1] = h[1].wrapping_add(b);
    h[2] = h[2].wrapping_add(c);
    h[3] = h[3].wrapping_add(d);
    h[4] = h[4].wrapping_add(e);
}

// ============================================================================
// BigUint (up to 4352 bits = 68 limbs of u64) for RSA-2048/3072/4096 modpow
// ============================================================================
const LIMBS: usize = 68;

#[derive(Clone, Copy)]
struct BigUint {
    d: [u64; LIMBS],
}

impl BigUint {
    const fn zero() -> Self {
        Self { d: [0; LIMBS] }
    }
    const fn one() -> Self {
        let mut d = [0; LIMBS];
        d[0] = 1;
        Self { d }
    }
    fn from_be_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > LIMBS * 8 {
            return None;
        }
        let mut r = Self::zero();
        for (i, &b) in bytes.iter().rev().enumerate() {
            r.d[i / 8] |= (b as u64) << ((i % 8) * 8);
        }
        Some(r)
    }
    fn to_be_bytes(&self, out: &mut [u8]) {
        let n = out.len();
        for i in 0..n {
            let byte_idx = n - 1 - i;
            let limb = self.d[byte_idx / 8];
            out[i] = ((limb >> ((byte_idx % 8) * 8)) & 0xff) as u8;
        }
    }
    fn bit_len(&self) -> usize {
        for i in (0..LIMBS).rev() {
            if self.d[i] != 0 {
                return i * 64 + (64 - self.d[i].leading_zeros() as usize);
            }
        }
        0
    }
    fn bit(&self, idx: usize) -> bool {
        (self.d[idx / 64] >> (idx % 64)) & 1 != 0
    }
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        for i in (0..LIMBS).rev() {
            if self.d[i] != other.d[i] {
                return self.d[i].cmp(&other.d[i]);
            }
        }
        core::cmp::Ordering::Equal
    }
    fn sub_assign(&mut self, other: &Self) {
        let mut borrow = 0u128;
        for i in 0..LIMBS {
            let a = self.d[i] as u128;
            let b = (other.d[i] as u128) + borrow;
            if a >= b {
                self.d[i] = (a - b) as u64;
                borrow = 0;
            } else {
                self.d[i] = ((1u128 << 64) + a - b) as u64;
                borrow = 1;
            }
        }
    }
    fn shl1(&mut self) {
        let mut carry = 0u64;
        for i in 0..LIMBS {
            let next = self.d[i] >> 63;
            self.d[i] = (self.d[i] << 1) | carry;
            carry = next;
        }
    }
    /// Computes (a * b) % m via bit-by-bit MSB double-and-add modulo m.
    /// Avoids wide division and keeps stack small.
    fn mul_mod(a: &Self, b: &Self, m: &Self) -> Self {
        let mut acc = Self::zero();
        let bits = b.bit_len();
        for idx in (0..bits).rev() {
            acc.shl1();
            if acc.cmp(m) != core::cmp::Ordering::Less {
                acc.sub_assign(m);
            }
            if b.bit(idx) {
                let mut carry = 0u128;
                for i in 0..LIMBS {
                    let sum = (acc.d[i] as u128) + (a.d[i] as u128) + carry;
                    acc.d[i] = sum as u64;
                    carry = sum >> 64;
                }
                if carry != 0 || acc.cmp(m) != core::cmp::Ordering::Less {
                    acc.sub_assign(m);
                }
            }
        }
        acc
    }
    fn modpow(base: &Self, exp: &Self, m: &Self) -> Self {
        let mut res = Self::one();
        let mut b = *base;
        while b.cmp(m) != core::cmp::Ordering::Less {
            b.sub_assign(m);
        }
        let bits = exp.bit_len();
        for idx in (0..bits).rev() {
            res = Self::mul_mod(&res, &res, m);
            if exp.bit(idx) {
                res = Self::mul_mod(&res, &b, m);
            }
        }
        res
    }
}

// ============================================================================
// ASCII Armor & Base64 + CRC-24
// ============================================================================
fn b64_val(c: u8) -> Option<u8> {
    match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn crc24(data: &[u8]) -> u32 {
    let mut crc = 0xb704ceu32;
    for &b in data {
        crc ^= (b as u32) << 16;
        for _ in 0..8 {
            crc <<= 1;
            if (crc & 0x100_0000) != 0 {
                crc ^= 0x1864cfb;
            }
        }
    }
    crc & 0x00ff_ffff
}

fn decode_b64(src: &[u8], out: &mut MmapVec) -> bool {
    let mut buf = [0u8; 4];
    let mut blen = 0usize;
    let mut pad = 0usize;
    for &c in src {
        if c == b' ' || c == b'\t' || c == b'\r' || c == b'\n' {
            continue;
        }
        if c == b'=' {
            buf[blen] = 0;
            blen += 1;
            pad += 1;
        } else if let Some(v) = b64_val(c) {
            if pad > 0 {
                return false;
            }
            buf[blen] = v;
            blen += 1;
        } else {
            return false;
        }
        if blen == 4 {
            let v = ((buf[0] as u32) << 18) | ((buf[1] as u32) << 12) | ((buf[2] as u32) << 6) | (buf[3] as u32);
            if !out.push(((v >> 16) & 0xff) as u8) { return false; }
            if pad < 2 && !out.push(((v >> 8) & 0xff) as u8) { return false; }
            if pad < 1 && !out.push((v & 0xff) as u8) { return false; }
            blen = 0;
            pad = 0;
        }
    }
    blen == 0
}

fn dearmor(input: &[u8], expected_header: &[u8]) -> Option<MmapVec> {
    let pos = find_subslice(input, expected_header)?;
    let after_hdr = &input[pos + expected_header.len()..];
    let nl = after_hdr.iter().position(|&b| b == b'\n')?;
    let mut body = &after_hdr[nl + 1..];
    // Skip armor headers until blank line
    loop {
        let line_end = body.iter().position(|&b| b == b'\n')?;
        let line = trim_cr(&body[..line_end]);
        body = &body[line_end + 1..];
        if line.is_empty() {
            break;
        }
    }
    let end_pos = find_subslice(body, b"-----END PGP ")?;
    let armor_body = &body[..end_pos];
    // Split optional '=CRC24' line
    let (b64_part, crc_part) = match armor_body.iter().rposition(|&b| b == b'=') {
        Some(eq_pos) if eq_pos == 0 || armor_body[eq_pos - 1] == b'\n' => {
            (&armor_body[..eq_pos], Some(&armor_body[eq_pos + 1..]))
        }
        _ => (armor_body, None),
    };
    let mut out = MmapVec::with_capacity(b64_part.len())?;
    if !decode_b64(b64_part, &mut out) {
        return None;
    }
    if let Some(c_raw) = crc_part {
        let mut c_bytes = MmapVec::with_capacity(16)?;
        if !decode_b64(c_raw, &mut c_bytes) || c_bytes.len() != 3 {
            return None;
        }
        let s = c_bytes.as_slice();
        let want = ((s[0] as u32) << 16) | ((s[1] as u32) << 8) | (s[2] as u32);
        if crc24(out.as_slice()) != want {
            return None;
        }
    }
    Some(out)
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn trim_cr(line: &[u8]) -> &[u8] {
    line.strip_suffix(b"\r").unwrap_or(line)
}

// ============================================================================
// OpenPGP Packet & Key/Signature Parsing
// ============================================================================
pub struct PublicKey {
    pub fpr: [u8; 20],
    pub fpr_hex: [u8; 40],
    pub keyid: [u8; 8],
    pub keyid_hex: [u8; 16],
    pub uid: [u8; 160],
    pub uid_len: usize,
    n: BigUint,
    n_bytes: usize,
    e: BigUint,
}

fn next_packet<'a>(data: &'a [u8], pos: &mut usize) -> Option<(u8, &'a [u8])> {
    if *pos >= data.len() {
        return None;
    }
    let tag_b = data[*pos];
    if (tag_b & 0x80) == 0 {
        return None;
    }
    *pos += 1;
    let (tag, len) = if (tag_b & 0x40) != 0 {
        // New format
        let t = tag_b & 0x3f;
        let b0 = *data.get(*pos)? as usize;
        *pos += 1;
        let l = if b0 < 192 {
            b0
        } else if b0 < 224 {
            let b1 = *data.get(*pos)? as usize;
            *pos += 1;
            ((b0 - 192) << 8) + b1 + 192
        } else if b0 == 255 {
            let s = data.get(*pos..*pos + 4)?;
            *pos += 4;
            u32::from_be_bytes([s[0], s[1], s[2], s[3]]) as usize
        } else {
            return None;
        };
        (t, l)
    } else {
        // Old format
        let t = (tag_b >> 2) & 0x0f;
        let ltype = tag_b & 0x03;
        let l = match ltype {
            0 => {
                let v = *data.get(*pos)? as usize;
                *pos += 1;
                v
            }
            1 => {
                let s = data.get(*pos..*pos + 2)?;
                *pos += 2;
                u16::from_be_bytes([s[0], s[1]]) as usize
            }
            2 => {
                let s = data.get(*pos..*pos + 4)?;
                *pos += 4;
                u32::from_be_bytes([s[0], s[1], s[2], s[3]]) as usize
            }
            _ => data.len() - *pos,
        };
        (t, l)
    };
    let end = pos.checked_add(len)?;
    if end > data.len() {
        return None;
    }
    let body = &data[*pos..end];
    *pos = end;
    Some((tag, body))
}

fn read_mpi<'a>(b: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    let hdr = b.get(*pos..*pos + 2)?;
    *pos += 2;
    let bits = u16::from_be_bytes([hdr[0], hdr[1]]) as usize;
    let bytes = bits.div_ceil(8);
    let end = pos.checked_add(bytes)?;
    let s = b.get(*pos..end)?;
    *pos = end;
    Some(s)
}

const KEY_ARMOR: &[u8] = b"-----BEGIN PGP PUBLIC KEY BLOCK-----";
const SIGNATURE_ARMOR: &[u8] = b"-----BEGIN PGP SIGNATURE-----";

pub struct Keyring<'a> {
    packets: &'a [u8],
    armor: Option<MmapVec>,
    pos: usize,
}

impl<'a> Keyring<'a> {
    pub fn parse(raw_or_armor: &'a [u8]) -> Option<Self> {
        let armor = if find_subslice(raw_or_armor, KEY_ARMOR).is_some() {
            Some(dearmor(raw_or_armor, KEY_ARMOR)?)
        } else {
            None
        };
        Some(Self { packets: raw_or_armor, armor, pos: 0 })
    }
}

impl Iterator for Keyring<'_> {
    type Item = PublicKey;

    fn next(&mut self) -> Option<Self::Item> {
        let packets = self.armor.as_ref().map_or(self.packets, MmapVec::as_slice);
        while let Some((tag, body)) = next_packet(packets, &mut self.pos) {
            // Only primary keys are accepted until we validate subkey binding signatures.
            if tag != 6 {
                continue;
            }
            let Some(mut key) = parse_rsa_key(body) else { continue };
            let mut lookahead = self.pos;
            while let Some((tag, packet)) = next_packet(packets, &mut lookahead) {
                if tag == 6 {
                    break;
                }
                if tag == 13 {
                    let take = packet.len().min(key.uid.len());
                    key.uid[..take].copy_from_slice(&packet[..take]);
                    key.uid_len = take;
                    break;
                }
            }
            return Some(key);
        }
        None
    }
}

fn parse_rsa_key(body: &[u8]) -> Option<PublicKey> {
    if body.len() < 10 || body[0] != 4 || !matches!(body[5], 1 | 3) {
        return None;
    }
    let mut pos = 6;
    let modulus = read_mpi(body, &mut pos)?;
    let exponent = read_mpi(body, &mut pos)?;
    let n = BigUint::from_be_bytes(modulus)?;
    let e = BigUint::from_be_bytes(exponent)?;
    let fpr = sha1_v4_fpr(body);
    let mut fpr_hex = [0; 40];
    to_hex(&fpr, &mut fpr_hex);
    let mut keyid = [0; 8];
    keyid.copy_from_slice(&fpr[12..20]);
    let mut keyid_hex = [0; 16];
    to_hex(&keyid, &mut keyid_hex);
    Some(PublicKey {
        fpr, fpr_hex, keyid, keyid_hex, uid: [0; 160], uid_len: 0,
        n, n_bytes: modulus.len(), e,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VerifyStatus {
    Valid,
    BadSignature,
    ParseError,
}

/// Verify a cleartext-signed OpenPGP message (e.g., APT `InRelease`) against `key`.
pub fn verify_cleartext(signed: &[u8], key: &PublicKey) -> (VerifyStatus, Option<MmapVec>) {
    let Some(hdr_pos) = find_subslice(signed, b"-----BEGIN PGP SIGNED MESSAGE-----") else {
        return (VerifyStatus::ParseError, None);
    };
    let after_hdr = &signed[hdr_pos..];
    let Some(nl1) = after_hdr.iter().position(|&b| b == b'\n') else {
        return (VerifyStatus::ParseError, None);
    };
    let mut cur = &after_hdr[nl1 + 1..];
    loop {
        let Some(le) = cur.iter().position(|&b| b == b'\n') else {
            return (VerifyStatus::ParseError, None);
        };
        let line = trim_cr(&cur[..le]);
        cur = &cur[le + 1..];
        if line.is_empty() {
            break;
        }
    }
    let Some(sig_hdr_pos) = find_subslice(cur, b"-----BEGIN PGP SIGNATURE-----") else {
        return (VerifyStatus::ParseError, None);
    };
    let msg_raw = &cur[..sig_hdr_pos];
    let sig_armored = &cur[sig_hdr_pos..];

    let Some(sig_bin) = dearmor(sig_armored, b"-----BEGIN PGP SIGNATURE-----") else {
        return (VerifyStatus::ParseError, None);
    };

    // Canonicalize cleartext per RFC 9580 (strip trailing ' '/'\t', join with CRLF, dash-unescape)
    let Some(mut canon) = MmapVec::with_capacity(msg_raw.len() + 64) else {
        return (VerifyStatus::ParseError, None);
    };
    let Some(mut plain) = MmapVec::with_capacity(msg_raw.len()) else {
        return (VerifyStatus::ParseError, None);
    };
    // Strip trailing '\n' or '\r\n' right before -----BEGIN PGP SIGNATURE-----
    let msg_trimmed = msg_raw.strip_suffix(b"\n").unwrap_or(msg_raw);
    let msg_trimmed = msg_trimmed.strip_suffix(b"\r").unwrap_or(msg_trimmed);

    let mut first = true;
    for raw_line in msg_trimmed.split(|&b| b == b'\n') {
        let line = trim_cr(raw_line);
        let unescaped = line.strip_prefix(b"- ").unwrap_or(line);
        let mut end = unescaped.len();
        while end > 0 && (unescaped[end - 1] == b' ' || unescaped[end - 1] == b'\t') {
            end -= 1;
        }
        if !first {
            if !canon.extend_from_slice(b"\r\n") || !plain.push(b'\n') {
                return (VerifyStatus::ParseError, None);
            }
        }
        first = false;
        if !canon.extend_from_slice(&unescaped[..end]) || !plain.extend_from_slice(unescaped) {
            return (VerifyStatus::ParseError, None);
        }
    }
    let _ = plain.push(b'\n');

    let st = verify_sig_packets(sig_bin.as_slice(), canon.as_slice(), key, false);
    (st, if st == VerifyStatus::Valid { Some(plain) } else { None })
}

fn canonicalize_detached_text(data: &[u8]) -> Option<MmapVec> {
    let mut canon = MmapVec::with_capacity(data.len() + 64)?;
    let trimmed = data.strip_suffix(b"\n").unwrap_or(data);
    let trimmed = trimmed.strip_suffix(b"\r").unwrap_or(trimmed);
    let mut first = true;
    for raw_line in trimmed.split(|&b| b == b'\n') {
        let line = trim_cr(raw_line);
        let mut end = line.len();
        while end > 0 && (line[end - 1] == b' ' || line[end - 1] == b'\t') {
            end -= 1;
        }
        if !first && !canon.extend_from_slice(b"\r\n") {
            return None;
        }
        first = false;
        if !canon.extend_from_slice(&line[..end]) {
            return None;
        }
    }
    Some(canon)
}

/// Verify a detached OpenPGP signature (`Release.gpg` or APT-split `apt.sig` over `Release`).
pub fn verify_detached(sig_bytes: &[u8], data: &[u8], key: &PublicKey) -> VerifyStatus {
    let owned = if find_subslice(sig_bytes, SIGNATURE_ARMOR).is_some() {
        let Some(v) = dearmor(sig_bytes, b"-----BEGIN PGP SIGNATURE-----") else {
            return VerifyStatus::ParseError;
        };
        v
    } else {
        let Some(mut v) = MmapVec::with_capacity(sig_bytes.len()) else {
            return VerifyStatus::ParseError;
        };
        if !v.extend_from_slice(sig_bytes) { return VerifyStatus::ParseError; }
        v
    };
    verify_sig_packets(owned.as_slice(), data, key, true)
}

fn verify_sig_packets(sig_pkts: &[u8], msg_raw: &[u8], key: &PublicKey, is_detached: bool) -> VerifyStatus {
    let mut pos = 0usize;
    while let Some((tag, body)) = next_packet(sig_pkts, &mut pos) {
        if tag != 2 {
            continue;
        }
        if body.len() < 10 || body[0] != 4 {
            return VerifyStatus::ParseError;
        }
        let sig_type = body[1];
        let pk_algo = body[2];
        let hash_algo = body[3];
        if (!is_detached && sig_type != 1) || (pk_algo != 1 && pk_algo != 3) || (hash_algo != 8 && hash_algo != 10) {
            return VerifyStatus::ParseError;
        }
        let hashed_len = u16::from_be_bytes([body[4], body[5]]) as usize;
        let head_end = 6 + hashed_len;
        if head_end + 2 > body.len() {
            return VerifyStatus::ParseError;
        }
        let head = &body[..head_end];
        let unhashed_len = u16::from_be_bytes([body[head_end], body[head_end + 1]]) as usize;
        let after_unhashed = head_end + 2 + unhashed_len;
        if after_unhashed + 4 > body.len() {
            return VerifyStatus::ParseError;
        }
        let hash_left16 = [body[after_unhashed], body[after_unhashed + 1]];
        let mut mpos = after_unhashed + 2;
        let Some(sig_mpi) = read_mpi(body, &mut mpos) else {
            return VerifyStatus::ParseError;
        };
        let Some(s) = BigUint::from_be_bytes(sig_mpi) else {
            return VerifyStatus::ParseError;
        };
        if s.cmp(&key.n) != core::cmp::Ordering::Less {
            return VerifyStatus::BadSignature;
        }

        // Compute OpenPGP v4 hash over message + head + 0x04 0xff be32(head.len())
        let trailer = [4u8, 0xff, ((head.len() >> 24) & 0xff) as u8, ((head.len() >> 16) & 0xff) as u8,
                       ((head.len() >> 8) & 0xff) as u8, (head.len() & 0xff) as u8];
        let canon_holder;
        let msg = if is_detached && sig_type == 0x01 {
            let Some(c) = canonicalize_detached_text(msg_raw) else {
                return VerifyStatus::ParseError;
            };
            canon_holder = c;
            canon_holder.as_slice()
        } else {
            msg_raw
        };

        let em_len = key.n_bytes;
        let digest_len = if hash_algo == 8 { 32 } else { 64 };
        if !(10 + 19 + digest_len + 1..=512).contains(&em_len) {
            return VerifyStatus::ParseError;
        }
        let m = BigUint::modpow(&s, &key.e, &key.n);
        let mut em = [0u8; 512];
        m.to_be_bytes(&mut em[..em_len]);

        // EMSA-PKCS1-v1_5 verification: 0x00 0x01 0xff... 0x00 DigestInfo Hash
        if em[0] != 0x00 || em[1] != 0x01 {
            return VerifyStatus::BadSignature;
        }
        if hash_algo == 8 {
            // SHA-256 DigestInfo (19 bytes) + 32 bytes = 51 bytes
            const DER_SHA256: [u8; 19] = [
                0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01,
                0x65, 0x03, 0x04, 0x02, 0x01, 0x05, 0x00, 0x04, 0x20,
            ];
            let ps_end = em_len - 19 - 32 - 1;
            if ps_end < 10 || em[2..ps_end].iter().any(|&b| b != 0xff) || em[ps_end] != 0x00 {
                return VerifyStatus::BadSignature;
            }
            if &em[ps_end + 1..ps_end + 20] != &DER_SHA256 {
                return VerifyStatus::BadSignature;
            }
            let mut h = Sha256::new();
            h.update(msg);
            h.update(head);
            h.update(&trailer);
            let digest = h.finalize();
            if digest[0] != hash_left16[0] || digest[1] != hash_left16[1] {
                return VerifyStatus::BadSignature;
            }
            if &em[ps_end + 20..em_len] != &digest {
                return VerifyStatus::BadSignature;
            }
            return VerifyStatus::Valid;
        } else {
            // SHA-512 DigestInfo (19 bytes) + 64 bytes = 83 bytes
            const DER_SHA512: [u8; 19] = [
                0x30, 0x51, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01,
                0x65, 0x03, 0x04, 0x02, 0x03, 0x05, 0x00, 0x04, 0x40,
            ];
            let ps_end = em_len - 19 - 64 - 1;
            if ps_end < 10 || em[2..ps_end].iter().any(|&b| b != 0xff) || em[ps_end] != 0x00 {
                return VerifyStatus::BadSignature;
            }
            if &em[ps_end + 1..ps_end + 20] != &DER_SHA512 {
                return VerifyStatus::BadSignature;
            }
            let mut h = Sha512::new();
            h.update(msg);
            h.update(head);
            h.update(&trailer);
            let digest = h.finalize();
            if digest[0] != hash_left16[0] || digest[1] != hash_left16[1] {
                return VerifyStatus::BadSignature;
            }
            if &em[ps_end + 20..em_len] != &digest {
                return VerifyStatus::BadSignature;
            }
            return VerifyStatus::Valid;
        }
    }
    VerifyStatus::ParseError
}
