#![no_std]

unsafe extern "C" {
    fn resolute_set_pm_data_and_stack(selector: u16, stack_top: u32);
    fn resolute_port_out_u8(port: u16, value: u8);
}

#[unsafe(link_section = ".protected")]
#[unsafe(no_mangle)]
pub extern "C" fn protected_main() -> ! {
    unsafe {
        resolute_set_pm_data_and_stack(0x10, 0x7800);
        core::ptr::without_provenance_mut::<u8>(0x504).write_volatile(b'P');
        resolute_port_out_u8(0x3f8, b'P');
    }
    loop {
        core::hint::spin_loop();
    }
}
