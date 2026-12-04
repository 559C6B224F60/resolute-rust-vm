// SPDX-License-Identifier: MIT
const FDT: u32 = 0x4000_0000;

fn be32(p: u32) -> u32 {
    return (rd8(p) << 24) | (rd8(p + 1) << 16) | (rd8(p + 2) << 8) | rd8(p + 3);
}

fn fdt_name(start: u32, end: u32, name: u32, unit_ok: bool) -> bool {
    let mut pos = start;
    let mut key = name;
    while pos < end {
        let c = rd8(pos);
        let k = rd8(key);
        if k == 0 { return c == 0 || (unit_ok && c == 64); }
        if c != k { return false; }
        key = key + 1;
        pos = pos + 1;
    }
    return false;
}

fn boot_ram_size() -> u32 {
    if be32(FDT) != 0xd00d_feed { return 0; }
    let total = be32(FDT + 4);
    let so = be32(FDT + 8);
    let names = be32(FDT + 12);
    let name_size = be32(FDT + 32);
    let struct_size = be32(FDT + 36);
    if total < 40 || total > 0x20_0000 || be32(FDT + 20) < 17 || be32(FDT + 24) > 17 { return 0; }
    if so < 40 || so > total || so & 3 != 0 || struct_size > total - so ||
       names < 40 || names > total || name_size > total - names { return 0; }
    if so < names + name_size && names < so + struct_size { return 0; }
    let limit = FDT + so + struct_size;
    let string_end = FDT + names + name_size;
    let mut p = FDT + so;
    let mut depth = 0;
    let mut root_seen = false;
    let mut memory = false;
    let mut address_cells = 2;
    let mut size_cells = 1;
    let mut result = 0;
    while p <= limit && limit - p >= 4 {
        let tag = be32(p);
        p = p + 4;
        if tag == 1 {
            if depth == 0 {
                if root_seen || p >= limit || rd8(p) != 0 { return 0; }
                root_seen = true;
            } else if depth == 1 { memory = fdt_name(p, limit, FDT_MEMORY, true); }
            while p < limit && rd8(p) != 0 { p = p + 1; }
            if p >= limit || depth == 64 { return 0; }
            p = (p + 4) & 0xffff_fffc;
            depth = depth + 1;
        } else if tag == 2 {
            if depth == 0 { return 0; }
            if depth == 2 { memory = false; }
            depth = depth - 1;
        } else if tag == 3 {
            if depth == 0 || limit - p < 8 { return 0; }
            let size = be32(p);
            let key = be32(p + 4);
            p = p + 8;
            if size > limit - p || key >= name_size { return 0; }
            let field = FDT + names + key;
            if depth == 1 && size == 4 {
                if fdt_name(field, string_end, FDT_ADDRESS_CELLS, false) { address_cells = be32(p); }
                if fdt_name(field, string_end, FDT_SIZE_CELLS, false) { size_cells = be32(p); }
            }
            if depth == 2 && memory && fdt_name(field, string_end, FDT_REG, false) {
                if address_cells < 1 || address_cells > 2 || size_cells < 1 || size_cells > 2 { return 0; }
                let stride = (address_cells + size_cells) * 4;
                let mut pos = p;
                let prop_end = p + size;
                while pos < prop_end {
                    if prop_end - pos < stride { return 0; }
                    let addr_pos = pos + (address_cells - 1) * 4;
                    let size_pos = addr_pos + size_cells * 4;
                    if (address_cells == 1 || be32(pos) == 0) && be32(addr_pos) == FDT &&
                       (size_cells == 1 || be32(addr_pos + 4) == 0) { result = be32(size_pos); }
                    pos = pos + stride;
                }
            }
            p = (p + size + 3) & 0xffff_fffc;
        } else if tag == 9 {
            if depth != 0 || !root_seen { return 0; }
            return result;
        } else if tag != 4 { return 0; }
    }
    return 0;
}

fn decimal(value: u32) {
    if value >= 10 { decimal(value / 10); }
    put_byte(48 + value % 10);
}

fn show_memory() {
    let size = boot_ram_size();
    if size == 0 { say(MEM_UNKNOWN); }
    else { say(MEM_LABEL); decimal(size >> 20); say(MEM_UNIT); }
}
