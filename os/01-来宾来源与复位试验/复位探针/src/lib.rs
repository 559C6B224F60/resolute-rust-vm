#![no_std]

#[unsafe(link_section = ".reset")]
#[unsafe(no_mangle)]
pub extern "C" fn reset() -> ! {
    // At reset, DS has base zero. This RAM write is an observable checkpoint.
    // It does not access the 16550 port at the numerically identical address.
    unsafe {
        core::ptr::without_provenance_mut::<u8>(0x500).write_volatile(b'R');
        core::ptr::without_provenance_mut::<u8>(0x3f8).write_volatile(b'X');
    }
    loop {}
}
