#![no_std]

unsafe extern "C" {
    fn resolute_port_out_u8(port: u16, value: u8);
}

#[unsafe(link_section = ".firmware")]
#[unsafe(no_mangle)]
pub extern "C" fn firmware_main() -> ! {
    unsafe {
        core::ptr::without_provenance_mut::<u8>(0x500).write_volatile(b'S');
        resolute_port_out_u8(0x3f8, b'S');
    }
    loop {
        core::hint::spin_loop();
    }
}
