// SPDX-License-Identifier: MIT
use crate::hal::*;

pub const PAGE_SIZE: usize = 4096;
pub const USER_BASE: u64 = 0x0040_0000;
pub const USER_END: u64 = 0x00C0_0000;
pub const USER_PAGES: usize = ((USER_END - USER_BASE) as usize) / PAGE_SIZE;
const TABLE_PAGES: usize = 512;
const USER_TABLES: usize = USER_PAGES / TABLE_PAGES;
pub const MAX_PHYS_USER_PAGES: usize = 3072; // up to 12 MiB user RAM (16 MiB total)

const DESC_BLOCK: u64 = 0b01;
const DESC_TABLE: u64 = 0b11;
const DESC_PAGE: u64 = 0b11;
const ATTR_IDX_DEVICE: u64 = 0 << 2;
const ATTR_IDX_NORMAL: u64 = 1 << 2;
const AP_EL1_RW: u64 = 0b00 << 6;
const AP_EL1_RO: u64 = 0b10 << 6;
const AP_EL0_RW: u64 = 0b01 << 6;
const AP_EL0_RO: u64 = 0b11 << 6;
const SH_INNER: u64 = 0b11 << 8;
const AF: u64 = 1 << 10;
const PXN: u64 = 1 << 53;
const UXN: u64 = 1 << 54;

pub const USER_PTE_RW: u64 = DESC_PAGE | ATTR_IDX_NORMAL | AP_EL0_RW | SH_INNER | AF | PXN | UXN;
pub const USER_PTE_RX: u64 = DESC_PAGE | ATTR_IDX_NORMAL | AP_EL0_RO | SH_INNER | AF | PXN;
pub const USER_PTE_RWX: u64 = DESC_PAGE | ATTR_IDX_NORMAL | AP_EL0_RW | SH_INNER | AF | PXN;
pub const USER_PTE_RO: u64 = DESC_PAGE | ATTR_IDX_NORMAL | AP_EL0_RO | SH_INNER | AF | PXN | UXN;

pub fn sync_user_code(pages: &[u64; USER_PAGES]) {
    for &pte in pages {
        if pte & (1 | UXN) == 1 {
            sync_executable_page(pte & 0x0000_ffff_ffff_f000, PAGE_SIZE);
        }
    }
}

#[repr(C, align(4096))]
struct PageTable([u64; 512]);

static mut L1: PageTable = PageTable([0; 512]);
static mut L2_LOW: PageTable = PageTable([0; 512]);
static mut L2_RAM: PageTable = PageTable([0; 512]);
static mut L3_USER: [PageTable; USER_TABLES] = [const { PageTable([0; TABLE_PAGES]) }; USER_TABLES];

static mut FRAME_BITMAP: [u64; 48] = [0; 48];
static mut TOTAL_USER_FRAMES: usize = 0;

pub fn init(ram_size: u64) {
    let user_ram = ram_size.saturating_sub(0x40_0000);
    let frames = ((user_ram as usize) / PAGE_SIZE).min(MAX_PHYS_USER_PAGES);
    unsafe {
        TOTAL_USER_FRAMES = frames;
        for w in (&raw mut FRAME_BITMAP).as_mut().unwrap().iter_mut() {
            *w = 0;
        }
        // 0x0000_0000..0x001F_FFFF: ROM (Normal, EL1 RO exec, UXN)
        L2_LOW.0[0] = DESC_BLOCK | ATTR_IDX_NORMAL | AP_EL1_RO | SH_INNER | AF | UXN;
        // User address space spans four contiguous 2 MiB translation tables.
        let first_user_block = USER_BASE as usize / (TABLE_PAGES * PAGE_SIZE);
        let user_tables = (&raw const L3_USER).cast::<PageTable>();
        for index in 0..USER_TABLES {
            L2_LOW.0[first_user_block + index] = user_tables.add(index) as u64 | DESC_TABLE;
        }

        // 0x0800_0000..0x0C00_0000: Device MMIO (GIC, PL011, VirtIO)
        for idx in 0x40usize..0x60usize {
            let paddr = (idx as u64) * 0x20_0000;
            L2_LOW.0[idx] = paddr | DESC_BLOCK | ATTR_IDX_DEVICE | AP_EL1_RW | AF | PXN | UXN;
        }

        // 0x4000_0000..ram_end: RAM (Normal, EL1 RW, non-exec)
        let blocks = ((ram_size + 0x1F_FFFF) / 0x20_0000).min(512) as usize;
        for idx in 0..blocks {
            let paddr = 0x4000_0000u64 + (idx as u64) * 0x20_0000;
            L2_RAM.0[idx] = paddr | DESC_BLOCK | ATTR_IDX_NORMAL | AP_EL1_RW | SH_INNER | AF | PXN | UXN;
        }

        L1.0[0] = (&raw const L2_LOW as u64) | DESC_TABLE;
        L1.0[1] = (&raw const L2_RAM as u64) | DESC_TABLE;

        // Attr0 = Device-nGnRnE (0x00), Attr1 = Normal WBWA (0xff)
        write_mair_el1(0x0000_0000_0000_ff00);
        // 39-bit VA (T0SZ=25), 4K TG0, IRGN0/ORGN0 WBWA, ISH, EPD1=1, IPS=40bit
        write_tcr_el1(0x0000_0002_0080_3519);
        write_ttbr0_el1(&raw const L1 as u64);
        dsb_sy();
        isb();
        tlbi_vmalle1();

        core::arch::asm!("msr cpacr_el1, {}", "isb", in(reg) 3u64 << 20, options(nostack));
        let sctlr = read_sctlr_el1();
        write_sctlr_el1(sctlr | (1 << 0) | (1 << 2) | (1 << 12));
        dsb_sy();
        isb();
    }
}

pub fn free_frames_count() -> usize {
    unsafe {
        let mut used = 0usize;
        for i in 0..TOTAL_USER_FRAMES {
            if (FRAME_BITMAP[i / 64] >> (i % 64)) & 1 != 0 {
                used += 1;
            }
        }
        TOTAL_USER_FRAMES.saturating_sub(used)
    }
}

pub fn alloc_user_frame() -> Option<u64> {
    unsafe {
        for i in 0..TOTAL_USER_FRAMES {
            let w = i / 64;
            let b = i % 64;
            if (FRAME_BITMAP[w] >> b) & 1 == 0 {
                FRAME_BITMAP[w] |= 1u64 << b;
                let paddr = 0x4040_0000u64 + (i as u64) * (PAGE_SIZE as u64);
                core::ptr::write_bytes(paddr as *mut u8, 0, PAGE_SIZE);
                return Some(paddr);
            }
        }
    }
    None
}

pub fn free_user_frame(paddr: u64) {
    if paddr < 0x4040_0000 {
        return;
    }
    let idx = ((paddr - 0x4040_0000) / (PAGE_SIZE as u64)) as usize;
    unsafe {
        if idx < TOTAL_USER_FRAMES {
            FRAME_BITMAP[idx / 64] &= !(1u64 << (idx % 64));
        }
    }
}

pub fn activate_user_pages(pages: &[u64; USER_PAGES]) {
    unsafe {
        let tables = (&raw mut L3_USER).cast::<PageTable>();
        for (index, entries) in pages.chunks_exact(TABLE_PAGES).enumerate() {
            let table = &mut *tables.add(index);
            table.0.copy_from_slice(entries);
        }
    }
    tlbi_vmalle1();
}
