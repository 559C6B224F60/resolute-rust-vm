#![no_std]

unsafe extern "C" {
    fn resolute_init_stack(stack_top: u32);
    fn firmware_main() -> !;
}

#[unsafe(link_section = ".reset")]
#[unsafe(no_mangle)]
pub extern "C" fn reset() -> ! {
    // The ARM board backend reserves a 28 KiB stack window below the initial SP.
    unsafe {
        resolute_init_stack(0x7000);
        firmware_main()
    }
}
