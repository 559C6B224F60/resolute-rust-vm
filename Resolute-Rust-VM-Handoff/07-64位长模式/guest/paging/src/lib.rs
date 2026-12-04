#![no_std]

#[allow(dead_code)]
#[path = "../../../layout.rs"]
mod layout;
use layout::*;

const PRESENT: u64 = 1;
const WRITE: u64 = 2;
const LARGE_PAGE: u64 = 1 << 7;
const TABLE_ENTRIES: u32 = 512;
const PAGE_SIZE: u32 = 4096;
const ROM_FIRST_ENTRY: u32 = TABLE_ENTRIES - 16;

unsafe extern "C" {
    fn resolute_paging_ready(entry: u32) -> !;
}

#[inline(always)]
unsafe fn store<T>(address: u32, value: T) {
    // These fixed addresses are aligned firmware-owned physical RAM.
    unsafe { core::ptr::without_provenance_mut::<T>(address as usize).write_volatile(value) };
}

#[inline(always)]
unsafe fn build_tables() {
    unsafe {
        for index in 0..TABLE_ENTRIES {
            let offset = index * 8;
            store(PML4 + offset, 0u64);
            store(PDPT + offset, 0u64);
            store(LOW_PD + offset, 0u64);
            store(ROM_PD + offset, 0u64);
            store(ROM_PT + offset, 0u64);
        }

        let branch = PRESENT | WRITE;
        store(PML4, u64::from(PDPT) | branch);
        store(PDPT, u64::from(LOW_PD) | branch);
        store(PDPT + 3 * 8, u64::from(ROM_PD) | branch);
        store(LOW_PD, LARGE_PAGE | branch);
        store(ROM_PD + 511 * 8, u64::from(ROM_PT) | branch);
        for index in 0..16 {
            let address = ROM_BASE + index * PAGE_SIZE;
            store(ROM_PT + (ROM_FIRST_ENTRY + index) * 8, u64::from(address) | PRESENT);
        }
    }
}

#[unsafe(link_section = ".paging")]
#[unsafe(no_mangle)]
pub extern "C" fn prepare_tables() -> ! {
    unsafe {
        store(CHECKPOINT32 as u32, b'P');
        // A separate GDT preserves the M04 descriptors during construction.
        store(GDT, 0u64);
        store(GDT + 8, CODE32_DESC);
        store(GDT + 16, DATA_DESC);
        store(GDT + 24, CODE64_DESC);
        store(GDTR, GDT_LIMIT);
        store(GDTR + 2, GDT as u16);
        store(GDTR + 4, (GDT >> 16) as u16);
        build_tables();
        resolute_paging_ready(SWITCH_ENTRY)
    }
}
