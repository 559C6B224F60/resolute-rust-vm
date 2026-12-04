// SPDX-License-Identifier: MIT
#![no_std]

#[cfg(feature = "kick")]
unsafe extern "C" {
    fn resolute_fwcfg_dma_kick();
}

#[cfg(feature = "kick")]
#[unsafe(no_mangle)]
pub extern "C" fn fwcfg_kick() {
    unsafe { resolute_fwcfg_dma_kick() };
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

#[cfg(feature = "enter")]
unsafe extern "C" {
    fn resolute_enter_multiboot() -> !;
}

#[cfg(feature = "enter")]
#[unsafe(no_mangle)]
pub extern "C" fn enter_kernel() -> ! {
    unsafe { resolute_enter_multiboot() }
}

#[cfg(feature = "fail")]
unsafe extern "C" {
    fn resolute_boot_fail_marker();
    fn resolute_boot_idle();
}

#[cfg(feature = "fail")]
#[unsafe(no_mangle)]
pub extern "C" fn load_failure() -> ! {
    unsafe { resolute_boot_fail_marker() };
    loop {
        unsafe { resolute_boot_idle() };
    }
}


#[cfg(feature = "pci")]
#[allow(dead_code)]
#[path = "../../../../07-64位长模式/layout.rs"]
mod layout;

#[cfg(feature = "pci")]
unsafe extern "C" {
    fn resolute_pci_read();
    fn resolute_pci_write();
}

#[cfg(feature = "pci")]
#[unsafe(no_mangle)]
pub extern "C" fn pci_access() {
    use core::{ptr, sync::atomic::{Ordering, compiler_fence}};
    unsafe {
        if ptr::without_provenance::<u32>(layout::PCI_WRITE as usize).read_volatile() == 0 {
            resolute_pci_read();
        } else {
            resolute_pci_write();
        }
    }
    compiler_fence(Ordering::SeqCst);
}
