#![no_std]

#[allow(dead_code)]
#[path = "../../../layout.rs"]
mod layout;
use layout::*;

unsafe extern "C" {
    fn resolute_enter_long(gdtr: u32, cr3: u32, entry: u32, selector: u16, stack: u32) -> !;
}

#[unsafe(link_section = ".switch")]
#[unsafe(no_mangle)]
pub extern "C" fn switch_to_long() -> ! {
    // This separate entry is a single machine block. CR0 and CR4 arrive
    // from the hardware, outside the ordinary function ABI.
    unsafe { resolute_enter_long(GDTR, PML4, LONG_ENTRY, LONG_SELECTOR, RSP64) }
}
