// SPDX-License-Identifier: MIT
//! Polling VirtIO RNG for the single-core QEMU virt guest.

use crate::hal::*;

const MMIO_START: u64 = 0x0a00_0000;
const DESC: u64 = 0x4038_c000; // One page after the network DMA buffers.
const AVAIL: u64 = DESC + 0x40;
const USED: u64 = DESC + 0x80;
const BUFFER: u64 = DESC + 0x100;

static mut DEVICE: u64 = 0;
static mut COMPLETED: u16 = 0;

pub fn init() {
    let Some(base) = (0..32).map(|i| MMIO_START + i * 0x200).find(|&base| {
        rd32(base) == 0x7472_6976 && rd32(base + 4) == 2 && rd32(base + 8) == 4
    }) else {
        return;
    };
    wr32(base + 0x70, 0);
    for _ in 0..10_000 {
        if rd32(base + 0x70) == 0 {
            break;
        }
        core::hint::spin_loop();
    }
    if rd32(base + 0x70) != 0 {
        return;
    }
    wr32(base + 0x70, 1);
    wr32(base + 0x70, 3);
    wr32(base + 0x14, 1);
    if rd32(base + 0x10) & 1 == 0 {
        wr32(base + 0x70, 131);
        return;
    }
    wr32(base + 0x24, 0);
    wr32(base + 0x20, 0);
    wr32(base + 0x24, 1);
    wr32(base + 0x20, 1);
    wr32(base + 0x70, 11);
    wr32(base + 0x30, 0);
    if rd32(base + 0x70) != 11 || rd32(base + 0x34) < 1 || rd32(base + 0x44) != 0 {
        wr32(base + 0x70, 139);
        return;
    }
    wr32(base + 0x38, 1);
    wr64(DESC, BUFFER);
    wr16(DESC + 12, 2); // Device writes the buffer.
    wr16(DESC + 14, 0);
    wr16(AVAIL, 1); // Suppress interrupts while polling.
    wr16(AVAIL + 2, 0);
    wr16(AVAIL + 4, 0);
    wr16(USED + 2, 0);
    for (reg, addr) in [(0x80, DESC), (0x90, AVAIL), (0xa0, USED)] {
        wr32(base + reg, addr as u32);
        wr32(base + reg + 4, (addr >> 32) as u32);
    }
    dma_fence();
    wr32(base + 0x44, 1);
    wr32(base + 0x70, 15);
    unsafe { DEVICE = base };
}

pub fn read(output: &mut [u8], nonblocking: bool) -> Result<usize, isize> {
    let base = unsafe { DEVICE };
    if base == 0 {
        return Err(-19); // ENODEV
    }
    let old = unsafe { COMPLETED };
    let queued = rd16(AVAIL + 2);
    if queued == old {
        wr32(DESC + 8, 256);
        dma_fence();
        wr16(AVAIL + 2, old.wrapping_add(1));
        dma_fence();
        wr32(base + 0x50, 0);
    }
    let started = read_cntvct_el0();
    while rd16(USED + 2) == old {
        if nonblocking || read_cntvct_el0().wrapping_sub(started) >= read_cntfrq_el0() {
            return Err(-11); // EAGAIN
        }
        core::hint::spin_loop();
    }
    dma_fence();
    unsafe { COMPLETED = old.wrapping_add(1) };
    if rd32(USED + 4) != 0 {
        return Err(-5); // EIO
    }
    let count = (rd32(USED + 8) as usize).min(output.len()).min(256);
    if count == 0 {
        return Err(-11);
    }
    for (i, byte) in output[..count].iter_mut().enumerate() {
        *byte = rd8(BUFFER + i as u64);
    }
    Ok(count)
}
