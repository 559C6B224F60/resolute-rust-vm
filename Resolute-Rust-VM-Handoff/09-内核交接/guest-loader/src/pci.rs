// SPDX-License-Identifier: MIT
//! Initialize root-bus VirtIO devices on the pinned q35 board before Multiboot.
use crate::layout;
use core::ptr;

const HOST_ID: u32 = 0x29c0_8086;
const PCIE_BASE: u32 = 0xb000_0000;
const MMIO_BASE: u32 = 0xc000_0000;
const MMIO_END: u32 = 0xc100_0000;
const VIRTIO_VENDOR: u16 = 0x1af4;

unsafe extern "C" {
    fn pci_access();
}

fn cycle(device: u32, offset: u32, value: Option<u32>) -> u32 {
    unsafe {
        let address = ptr::without_provenance_mut::<u32>(layout::PCI_ADDRESS as usize);
        let data = ptr::without_provenance_mut::<u32>(layout::PCI_VALUE as usize);
        let operation = ptr::without_provenance_mut::<u32>(layout::PCI_WRITE as usize);
        address.write_volatile(0x8000_0000 | device << 11 | offset);
        data.write_volatile(value.unwrap_or(0));
        operation.write_volatile(u32::from(value.is_some()));
        pci_access();
        data.read_volatile()
    }
}

fn read(device: u32, offset: u32) -> u32 {
    cycle(device, offset, None)
}

fn write(device: u32, offset: u32, value: u32) {
    cycle(device, offset, Some(value));
}

fn assign(device: u32, next: &mut u32) -> Result<(), &'static str> {
    // The high half of Command/Status is W1C. Write zero there throughout.
    let command = read(device, 4) & 0xffff;
    write(device, 4, command & !7);
    let mut offset = 0x10;
    while offset < 0x28 {
        let old_low = read(device, offset);
        if old_low & 1 != 0 {
            // Supported virtio devices use the modern memory interface only.
            // Preserve optional legacy I/O BARs with I/O decoding disabled.
            offset += 4;
            continue;
        }
        let wide = match old_low & 6 {
            0 => false,
            4 if offset < 0x24 => true,
            _ => return Err("unsupported q35 memory BAR"),
        };
        let old_high = if wide { read(device, offset + 4) } else { 0 };
        write(device, offset, u32::MAX);
        if wide { write(device, offset + 4, u32::MAX); }
        let low_mask = read(device, offset) & !15;
        let high_mask = if wide { read(device, offset + 4) } else { u32::MAX };
        if wide { write(device, offset + 4, old_high); }
        write(device, offset, old_low);
        if low_mask != 0 {
            let size = (!low_mask).wrapping_add(1);
            if high_mask != u32::MAX || !size.is_power_of_two() || size > MMIO_END - MMIO_BASE {
                return Err("q35 BAR does not fit 32-bit MMIO");
            }
            let base = (*next + size - 1) & !(size - 1);
            let end = base.checked_add(size).filter(|&end| end <= MMIO_END).ok_or("q35 MMIO exhausted")?;
            if wide { write(device, offset + 4, 0); }
            write(device, offset, base | (old_low & 15));
            if read(device, offset) & !15 != base { return Err("q35 BAR did not accept allocation"); }
            *next = end;
        } else if wide {
            return Err("unsupported empty 64-bit q35 BAR");
        }
        offset += if wide { 8 } else { 4 };
    }
    write(device, 4, (command & !1) | 6);
    Ok(())
}

pub fn configure() -> Result<(), &'static str> {
    if read(0, 0) != HOST_ID || read(0, 0x60) & !1 != PCIE_BASE || read(0, 0x64) != 0 {
        return Err("unexpected q35 host bridge or PCIEXBAR");
    }
    write(0, 0x60, PCIE_BASE | 1);
    if read(0, 0x60) != PCIE_BASE | 1 {
        return Err("q35 PCIEXBAR did not enable");
    }
    let mut next = MMIO_BASE;
    for device in 1..32 {
        let id = read(device, 0);
        if id as u16 == VIRTIO_VENDOR && matches!(id >> 16, 0x1042..=0x1044) {
            if read(device, 0x0c) >> 16 & 0x7f != 0 {
                return Err("unsupported VirtIO PCI header");
            }
            assign(device, &mut next)?;
        }
    }
    Ok(())
}
