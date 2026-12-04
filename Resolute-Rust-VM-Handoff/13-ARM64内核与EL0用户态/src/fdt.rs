// SPDX-License-Identifier: MIT
use crate::hal::*;

const FDT: u64 = 0x4000_0000;

fn be32(p: u64) -> u32 {
    ((rd8(p) as u32) << 24)
        | ((rd8(p + 1) as u32) << 16)
        | ((rd8(p + 2) as u32) << 8)
        | (rd8(p + 3) as u32)
}

fn eq_name(start: u64, end: u64, key: &[u8], unit_ok: bool) -> bool {
    let mut pos = start;
    for &k in key {
        if pos >= end || rd8(pos) != k {
            return false;
        }
        pos += 1;
    }
    pos < end && (rd8(pos) == 0 || (unit_ok && rd8(pos) == b'@'))
}

pub fn boot_ram_size() -> u64 {
    if be32(FDT) != 0xd00d_feed {
        return 0;
    }
    let total = be32(FDT + 4) as u64;
    let so = be32(FDT + 8) as u64;
    let names = be32(FDT + 12) as u64;
    let name_size = be32(FDT + 32) as u64;
    let struct_size = be32(FDT + 36) as u64;
    if total < 40 || total > 0x20_0000 || so + struct_size > total || names + name_size > total {
        return 0;
    }
    let limit = FDT + so + struct_size;
    let string_end = FDT + names + name_size;
    let mut p = FDT + so;
    let mut depth = 0u32;
    let mut memory = false;
    let mut ac = 2u32;
    let mut sc = 1u32;

    while p + 4 <= limit {
        let tag = be32(p);
        p += 4;
        if tag == 1 {
            if depth == 1 {
                memory = eq_name(p, limit, b"memory", true);
            }
            while p < limit && rd8(p) != 0 {
                p += 1;
            }
            p = (p + 4) & !3;
            depth += 1;
        } else if tag == 2 {
            if depth == 0 {
                return 0;
            }
            if depth == 2 {
                memory = false;
            }
            depth -= 1;
        } else if tag == 3 {
            if p + 8 > limit {
                return 0;
            }
            let size = be32(p) as u64;
            let key = be32(p + 4) as u64;
            p += 8;
            if size > limit - p || key >= name_size {
                return 0;
            }
            let field = FDT + names + key;
            if depth == 1 && size == 4 {
                if eq_name(field, string_end, b"#address-cells", false) {
                    ac = be32(p);
                } else if eq_name(field, string_end, b"#size-cells", false) {
                    sc = be32(p);
                }
            }
            if depth == 2 && memory && eq_name(field, string_end, b"reg", false) {
                if (ac == 1 || ac == 2) && (sc == 1 || sc == 2) && size as u32 >= (ac + sc) * 4 {
                    let addr = if ac == 2 {
                        ((be32(p) as u64) << 32) | (be32(p + 4) as u64)
                    } else {
                        be32(p) as u64
                    };
                    let sp = p + (ac as u64) * 4;
                    let sz = if sc == 2 {
                        ((be32(sp) as u64) << 32) | (be32(sp + 4) as u64)
                    } else {
                        be32(sp) as u64
                    };
                    if addr == FDT {
                        return sz;
                    }
                }
            }
            p = (p + size + 3) & !3;
        } else if tag == 9 {
            break;
        } else if tag != 4 {
            return 0;
        }
    }
    0
}
