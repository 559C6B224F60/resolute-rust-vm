#![no_std]

#[cfg(all(feature = "alternate-byte", feature = "com2"))]
compile_error!("choose at most one alternate probe");

#[cfg(not(any(feature = "alternate-byte", feature = "com2")))]
const SERIAL: (u16, u8) = (0x3f8, b'R');
#[cfg(feature = "alternate-byte")]
const SERIAL: (u16, u8) = (0x3f8, b'Z');
#[cfg(feature = "com2")]
const SERIAL: (u16, u8) = (0x2f8, b'Q');

unsafe extern "C" {
    fn resolute_port_out_u8(port: u16, value: u8);
}

#[unsafe(link_section = ".reset")]
#[unsafe(no_mangle)]
pub extern "C" fn reset() -> ! {
    // QEMU q35 presents DS with a zero base here. The byte proves we entered Rust.
    unsafe {
        core::ptr::without_provenance_mut::<u8>(0x500).write_volatile(b'R');
        resolute_port_out_u8(SERIAL.0, SERIAL.1);
    }
    loop {
        core::hint::spin_loop();
    }
}
