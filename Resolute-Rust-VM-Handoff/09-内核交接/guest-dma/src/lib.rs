// SPDX-License-Identifier: MIT
#![no_std]

#[allow(dead_code)]
#[path = "../../../07-64位长模式/layout.rs"]
mod layout;
use layout::{DMA_DESCRIPTOR, DMA_SCRATCH};

unsafe extern "C" {
    fn resolute_fwcfg_dma_kick();
    fn resolute_dma_success();
    fn resolute_dma_failure();
    fn resolute_dma_idle();
}

#[inline(always)]
unsafe fn read(address: u32) -> u32 {
    unsafe { core::ptr::without_provenance::<u32>(address as usize).read_volatile() }
}

#[inline(always)]
unsafe fn write(address: u32, value: u32) {
    unsafe { core::ptr::without_provenance_mut::<u32>(address as usize).write_volatile(value) }
}

#[unsafe(link_section = ".dma")]
#[unsafe(no_mangle)]
pub extern "C" fn probe_dma() -> ! {
    // The negative test requests key 1 (the revision bitmap) but
    // retains the same required signature.
    const KEY: u32 = if cfg!(feature = "wrong-key") { 1 } else { 0 };
    unsafe {
        // fw_cfg key 0 identifies the four-byte signature. The address and
        // fields owned by DMA use network byte order.
        write(DMA_SCRATCH, 0);
        write(DMA_DESCRIPTOR, ((KEY << 16) | 0x0a).to_be()); // SELECT | READ.
        write(DMA_DESCRIPTOR + 4, 4_u32.to_be());
        write(DMA_DESCRIPTOR + 8, 0);
        write(DMA_DESCRIPTOR + 12, DMA_SCRATCH.to_be());
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
        resolute_fwcfg_dma_kick();

        let mut complete = false;
        for _ in 0..100_000 {
            let control = u32::from_be(read(DMA_DESCRIPTOR));
            if control == 0 {
                complete = true;
                break;
            }
            if control & 1 != 0 {
                break;
            }
        }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
        let checkpoint = core::ptr::without_provenance_mut::<u8>(0x50c);
        if complete && read(DMA_SCRATCH) == u32::from_le_bytes(*b"QEMU") {
            checkpoint.write_volatile(b'D');
            resolute_dma_success();
        } else {
            checkpoint.write_volatile(b'E');
            resolute_dma_failure();
        }
        loop {
            resolute_dma_idle();
        }
    }
}
