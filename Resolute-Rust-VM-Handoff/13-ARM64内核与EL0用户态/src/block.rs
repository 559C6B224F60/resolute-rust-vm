// SPDX-License-Identifier: MIT
use crate::hal::*;

const VIO_BASE: u64 = 0x0a00_0000;
const DESC: u64 = 0x4038_0000;
const AVAIL: u64 = 0x4038_1000;
const USED: u64 = 0x4038_2000;
const REQUEST: u64 = 0x4038_3000;
const STATUS_BYTE: u64 = 0x4038_3010;
const DMA_BUF: u64 = 0x4038_4000; // 4096 bytes aligned

pub struct BlkDev {
    pub base: u64,
    pub sectors: u64,
}

static mut BLK: BlkDev = BlkDev { base: 0, sectors: 0 };

fn fail_device(base: u64) {
    wr32(base + 0x70, rd32(base + 0x70) | 128);
}

pub fn init() -> Option<u64> {
    let mut base = VIO_BASE;
    while base < VIO_BASE + 32 * 0x200 {
        if rd32(base) == 0x7472_6976 && rd32(base + 4) == 2 && rd32(base + 8) == 2 {
            if open_disk(base) {
                return Some(unsafe { BLK.sectors });
            }
        }
        base += 0x200;
    }
    None
}

fn open_disk(base: u64) -> bool {
    wr32(base + 0x70, 0);
    let mut waits = 0u32;
    while rd32(base + 0x70) != 0 {
        if waits == 1_000_000 {
            return false;
        }
        waits += 1;
    }
    wr32(base + 0x70, 1);
    wr32(base + 0x70, 3);
    wr32(base + 0x14, 0);
    let low = rd32(base + 0x10);
    wr32(base + 0x14, 1);
    let high = rd32(base + 0x10);
    // Require FLUSH (bit 9) and VERSION_1 (high bit 0), reject BLK_RO (low bit 5)
    if (low & 32) != 0 || (low & 512) == 0 || (high & 1) == 0 {
        fail_device(base);
        return false;
    }
    wr32(base + 0x24, 0);
    wr32(base + 0x20, 512);
    wr32(base + 0x24, 1);
    wr32(base + 0x20, 1);
    wr32(base + 0x70, 11);
    if rd32(base + 0x70) != 11 {
        fail_device(base);
        return false;
    }
    let gen0 = rd32(base + 0xfc);
    let sec_lo = rd32(base + 0x100) as u64;
    let sec_hi = rd32(base + 0x104) as u64;
    if gen0 != rd32(base + 0xfc) {
        fail_device(base);
        return false;
    }
    let sectors = sec_lo | (sec_hi << 32);
    if sectors < 64 {
        fail_device(base);
        return false;
    }
    wr32(base + 0x30, 0);
    if rd32(base + 0x44) != 0 || rd32(base + 0x34) < 8 {
        fail_device(base);
        return false;
    }
    wr16(AVAIL, 1);
    wr16(AVAIL + 2, 0);
    wr16(USED, 0);
    wr16(USED + 2, 0);
    wr32(base + 0x38, 8);
    wr32(base + 0x80, DESC as u32);
    wr32(base + 0x84, (DESC >> 32) as u32);
    wr32(base + 0x90, AVAIL as u32);
    wr32(base + 0x94, (AVAIL >> 32) as u32);
    wr32(base + 0xa0, USED as u32);
    wr32(base + 0xa4, (USED >> 32) as u32);
    dma_fence();
    wr32(base + 0x44, 1);
    wr32(base + 0x70, 15);
    unsafe {
        BLK = BlkDev { base, sectors };
    }
    true
}

fn set_desc(slot: u64, addr: u64, size: u32, flags: u16, next: u16) {
    let p = DESC + 16 * slot;
    wr64(p, addr);
    wr32(p + 8, size);
    wr16(p + 12, flags);
    wr16(p + 14, next);
}

fn do_io(op: u32, sector: u64, len: u32) -> bool {
    let base = unsafe { BLK.base };
    if base == 0 || rd32(base + 0x70) != 15 {
        return false;
    }
    let old = rd16(AVAIL + 2);
    if rd16(USED + 2) != old {
        fail_device(base);
        return false;
    }
    wr32(REQUEST, op);
    wr32(REQUEST + 4, 0);
    wr64(REQUEST + 8, sector);
    wr8(STATUS_BYTE, 255);
    let mut needed = 1u32;
    if op == 4 {
        set_desc(0, REQUEST, 16, 1, 2);
    } else {
        set_desc(0, REQUEST, 16, 1, 1);
        let mut flags = 1u16;
        if op == 0 {
            flags = 3;
            needed = len + 1;
        }
        set_desc(1, DMA_BUF, len, flags, 2);
    }
    set_desc(2, STATUS_BYTE, 1, 2, 0);
    let slot = (old & 7) as u64;
    wr16(AVAIL + 4 + 2 * slot, 0);
    dma_fence();
    let next = old.wrapping_add(1);
    wr16(AVAIL + 2, next);
    dma_fence();
    wr32(base + 0x50, 0);
    let frq = read_cntfrq_el0();
    let start_cnt = if frq != 0 { read_cntpct_el0() } else { 0 };
    let max_ticks = frq.saturating_mul(5);
    let mut waits = 0u64;
    while rd16(USED + 2) == old {
        if frq != 0 {
            if read_cntpct_el0().wrapping_sub(start_cnt) >= max_ticks {
                fail_device(base);
                return false;
            }
        } else if waits >= 500_000_000 {
            fail_device(base);
            return false;
        }
        waits += 1;
        core::hint::spin_loop();
    }
    dma_fence();
    if rd16(USED + 2) != next || rd32(USED + 4 + 8 * slot) != 0 {
        fail_device(base);
        return false;
    }
    let irq = rd32(base + 0x60);
    if irq != 0 {
        wr32(base + 0x64, irq);
    }
    rd8(STATUS_BYTE) == 0 && rd32(USED + 8 + 8 * slot) == needed
}

pub fn read_block(block_idx: u32, block_size: u32, out: &mut [u8]) -> bool {
    if block_size == 0 || block_size > 4096 || (block_size % 512) != 0 || out.len() < block_size as usize {
        return false;
    }
    let sec_per_blk = (block_size / 512) as u64;
    let lba = (block_idx as u64) * sec_per_blk;
    if !do_io(0, lba, block_size) {
        return false;
    }
    unsafe {
        core::ptr::copy_nonoverlapping(DMA_BUF as *const u8, out.as_mut_ptr(), block_size as usize);
    }
    true
}

pub fn write_block(block_idx: u32, block_size: u32, data: &[u8]) -> bool {
    if block_size == 0 || block_size > 4096 || (block_size % 512) != 0 || data.len() < block_size as usize {
        return false;
    }
    let sec_per_blk = (block_size / 512) as u64;
    let lba = (block_idx as u64) * sec_per_blk;
    unsafe {
        core::ptr::copy_nonoverlapping(data.as_ptr(), DMA_BUF as *mut u8, block_size as usize);
    }
    do_io(1, lba, block_size)
}

pub fn flush() -> bool {
    do_io(4, 0, 0)
}
