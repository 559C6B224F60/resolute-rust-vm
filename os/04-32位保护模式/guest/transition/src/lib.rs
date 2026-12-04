#![no_std]

use core::ptr::without_provenance_mut;

const GDT: usize = 0x600;
const GDTR: usize = 0x620;
const CODE: u16 = 8;
const DATA: u16 = 16;
const FIRMWARE_BASE: u32 = 0xffff_0000;
const PROTECTED_ENTRY: u32 = FIRMWARE_BASE + 0x3000;

const fn flat_descriptor(access: u8) -> u64 {
    // Base zero, 20-bit limit all ones, 4 KiB granularity, 32-bit default size.
    0xffff | ((access as u64) << 40) | (0xcf << 48)
}

unsafe extern "C" {
    fn resolute_enter_protected(gdtr: u32, entry: u32, code_selector: u16) -> !;
}

#[unsafe(link_section = ".firmware")]
#[unsafe(no_mangle)]
pub extern "C" fn firmware_main() -> ! {
    let descriptors = [0, flat_descriptor(0x9a), flat_descriptor(0x92)];
    assert!(CODE as usize == 8 && DATA as usize == 16);
    unsafe {
        without_provenance_mut::<u64>(GDT).write_volatile(descriptors[0]);
        without_provenance_mut::<u64>(GDT + CODE as usize).write_volatile(descriptors[1]);
        without_provenance_mut::<u64>(GDT + DATA as usize).write_volatile(descriptors[2]);
        without_provenance_mut::<u16>(GDTR).write_volatile((descriptors.len() * 8 - 1) as u16);
        // The six-byte GDTR image is packed. Use aligned u16 writes for its base.
        without_provenance_mut::<u16>(GDTR + 2).write_volatile(GDT as u16);
        without_provenance_mut::<u16>(GDTR + 4).write_volatile(0);
        without_provenance_mut::<u8>(0x500).write_volatile(b'T');
        resolute_enter_protected(GDTR as u32, PROTECTED_ENTRY, CODE)
    }
}
