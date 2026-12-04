#![no_std]

#[allow(dead_code)]
#[path = "../../../layout.rs"]
mod layout;

unsafe extern "C" {
    fn resolute_report_long();
    fn resolute_idle();
}

#[unsafe(link_section = ".long")]
#[unsafe(no_mangle)]
pub extern "C" fn long_main() -> ! {
    unsafe {
        core::ptr::without_provenance_mut::<u8>(layout::CHECKPOINT64).write_volatile(layout::LONG_MARKER);
        resolute_report_long();
    }
    loop {
        unsafe { resolute_idle() };
    }
}
