// SPDX-License-Identifier: MIT
// One synchronous request at a time. Modern virtio-mmio, split ring, identity DMA.
const VIO: u32 = 0x0a00_0000;
const DESC: u32 = 0x4041_0000;
const AVAIL: u32 = 0x4041_1000;
const USED: u32 = 0x4041_2000;
const REQUEST: u32 = 0x4041_3000;
const STATUS_BYTE: u32 = 0x4041_3010;
const DATA: u32 = 0x4041_4000;
const NOTE_MAGIC: u32 = 0x4554_4f4e;
const BAD_SLOT: u32 = 3;

fn mount_disk() -> u32 {
    let mut base = VIO;
    while base < VIO + 32 * 0x200 {
        if rd32(base) == 0x7472_6976 && rd32(base + 4) == 2 && rd32(base + 8) == 2 {
            return open_disk(base);
        }
        base = base + 0x200;
    }
    return 0;
}

fn fail_device(base: u32) {
    wr32(base + 0x70, rd32(base + 0x70) | 128);
}

fn open_disk(base: u32) -> u32 {
    wr32(base + 0x70, 0);
    let mut waits = 0;
    while rd32(base + 0x70) != 0 {
        if waits == 1000000 { return 0; }
        waits = waits + 1;
    }
    wr32(base + 0x70, 1);
    wr32(base + 0x70, 3);
    wr32(base + 0x14, 0);
    let low = rd32(base + 0x10);
    wr32(base + 0x14, 1);
    let high = rd32(base + 0x10);
    if low & 32 != 0 || low & 512 == 0 || high & 1 == 0 { fail_device(base); return 0; }
    wr32(base + 0x24, 0);
    wr32(base + 0x20, 512);
    wr32(base + 0x24, 1);
    wr32(base + 0x20, 1);
    wr32(base + 0x70, 11);
    if rd32(base + 0x70) != 11 { fail_device(base); return 0; }
    let generation = rd32(base + 0xfc);
    let sectors = rd32(base + 0x100);
    let capacity_hi = rd32(base + 0x104);
    if generation != rd32(base + 0xfc) || sectors != 8 || capacity_hi != 0 {
        fail_device(base);
        return 0;
    }
    wr32(base + 0x30, 0);
    if rd32(base + 0x44) != 0 || rd32(base + 0x34) < 8 { fail_device(base); return 0; }
    wr16(AVAIL, 1);
    wr16(AVAIL + 2, 0);
    wr16(USED, 0);
    wr16(USED + 2, 0);
    wr32(base + 0x38, 8);
    wr32(base + 0x80, DESC);
    wr32(base + 0x84, 0);
    wr32(base + 0x90, AVAIL);
    wr32(base + 0x94, 0);
    wr32(base + 0xa0, USED);
    wr32(base + 0xa4, 0);
    dma_fence();
    wr32(base + 0x44, 1);
    wr32(base + 0x70, 15);
    if !transfer(base, 0, 0) { fail_device(base); return 0; }
    // Exact 16-byte format signature. Unknown media has only been read.
    if rd32(DATA) != 0x544c_5352 || rd32(DATA + 4) != 0x364d_5241 ||
       rd32(DATA + 8) != 0x544f_4e34 || rd32(DATA + 12) != 0x0031_7645 {
        fail_device(base);
        return 0;
    }
    return base;
}

fn descriptor(slot: u32, address: u32, size: u32, flags: u32, next: u32) {
    let p = DESC + 16 * slot;
    wr32(p, address);
    wr32(p + 4, 0);
    wr32(p + 8, size);
    wr16(p + 12, flags);
    wr16(p + 14, next);
}

fn transfer(base: u32, op: u32, sector: u32) -> bool {
    if base == 0 || rd32(base + 0x70) != 15 { return false; }
    let old = rd16(AVAIL + 2);
    if rd16(USED + 2) != old { fail_device(base); return false; }
    wr32(REQUEST, op);
    wr32(REQUEST + 4, 0);
    wr32(REQUEST + 8, sector);
    wr32(REQUEST + 12, 0);
    wr8(STATUS_BYTE, 255);
    let mut needed = 1;
    if op == 4 {
        descriptor(0, REQUEST, 16, 1, 2);
    } else {
        descriptor(0, REQUEST, 16, 1, 1);
        let mut flags = 1;
        if op == 0 { flags = 3; needed = 513; }
        descriptor(1, DATA, 512, flags, 2);
    }
    descriptor(2, STATUS_BYTE, 1, 2, 0);
    let slot = old & 7;
    wr16(AVAIL + 4 + 2 * slot, 0);
    dma_fence();
    let next = (old + 1) & 65535;
    wr16(AVAIL + 2, next);
    dma_fence();
    wr32(base + 0x50, 0);
    let mut waits = 0;
    while rd16(USED + 2) == old {
        if waits == 5000000 { fail_device(base); return false; }
        waits = waits + 1;
    }
    dma_fence();
    if rd16(USED + 2) != next || rd32(USED + 4 + 8 * slot) != 0 {
        fail_device(base);
        return false;
    }
    let interrupts = rd32(base + 0x60);
    if interrupts != 0 { wr32(base + 0x64, interrupts); }
    return rd8(STATUS_BYTE) == 0 && rd32(USED + 8 + 8 * slot) == needed;
}

fn crc_byte(state: u32, byte: u32) -> u32 {
    let mut sum = state ^ byte;
    let mut i = 0;
    while i < 8 {
        let bit = sum & 1;
        sum = sum >> 1;
        if bit != 0 { sum = sum ^ 0xedb8_8320; }
        i = i + 1;
    }
    return sum;
}

fn checksum(count: u32) -> u32 {
    let mut sum = 0xffff_ffff;
    let mut i = 4;
    while i < 12 { sum = crc_byte(sum, rd8(DATA + i)); i = i + 1; }
    i = 0;
    while i < count { sum = crc_byte(sum, rd8(DATA + 16 + i)); i = i + 1; }
    return sum ^ 0xffff_ffff;
}

fn valid_note() -> bool {
    let count = rd32(DATA + 8);
    return rd32(DATA) == NOTE_MAGIC && count <= MAX_LINE && checksum(count) == rd32(DATA + 12);
}

fn newest(disk: u32) -> u32 {
    if !transfer(disk, 0, 1) { return BAD_SLOT; }
    let first = valid_note();
    let sequence = rd32(DATA + 4);
    if !transfer(disk, 0, 2) { return BAD_SLOT; }
    if valid_note() {
        let delta = rd32(DATA + 4).wrapping_sub(sequence);
        if !first || (delta != 0 && delta < 0x8000_0000) { return 2; }
    }
    if first { return 1; }
    return 0;
}

fn save_note(disk: u32, address: u32, count: u32) -> bool {
    let previous = newest(disk);
    if previous == BAD_SLOT || count > MAX_LINE { return false; }
    let mut sequence = 1;
    let mut target = 1;
    if previous != 0 {
        if !transfer(disk, 0, previous) || !valid_note() { return false; }
        sequence = rd32(DATA + 4).wrapping_add(1);
        target = 3 - previous;
    }
    let mut i = 0;
    while i < 512 { wr32(DATA + i, 0); i = i + 4; }
    wr32(DATA, NOTE_MAGIC);
    wr32(DATA + 4, sequence);
    wr32(DATA + 8, count);
    i = 0;
    while i < count { wr8(DATA + 16 + i, rd8(address + i)); i = i + 1; }
    wr32(DATA + 12, checksum(count));
    return transfer(disk, 1, target) && transfer(disk, 4, 0);
}

fn load_note(disk: u32) {
    let active = newest(disk);
    if active == 0 { say(EMPTY_TEXT); }
    else if active == BAD_SLOT || !transfer(disk, 0, active) || !valid_note() { say(IO_TEXT); }
    else { print_bytes(DATA + 16, rd32(DATA + 8)); }
}
