#![no_std]

unsafe extern "C" {
    fn resolute_init_stack(stack_top: u32);
    fn firmware_main() -> !;
}

#[unsafe(link_section = ".reset")]
#[unsafe(no_mangle)]
pub extern "C" fn reset() -> ! {
    // QEMU q35 resets with SS base zero. Reserve conventional RAM below 0x7000.
    unsafe {
        resolute_init_stack(0x7000);
        firmware_main()
    }
}
