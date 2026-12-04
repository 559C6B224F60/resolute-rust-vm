#![no_std]

#[allow(dead_code)]
#[path = "../../../layout.rs"]
mod layout;

unsafe extern "C" {
    fn resolute_begin_paging(selector: u16, stack: u32, entry: u32) -> !;
}

#[unsafe(link_section = ".protected")]
#[unsafe(no_mangle)]
pub extern "C" fn protected_main() -> ! {
    // The lowerer installs SS:ESP before any ordinary Rust function runs.
    unsafe { resolute_begin_paging(layout::DATA_SELECTOR, layout::ESP32, layout::PAGING_ENTRY) }
}
