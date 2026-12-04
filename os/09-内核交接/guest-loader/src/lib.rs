// SPDX-License-Identifier: MIT
#![no_std]

use core::{ptr, slice, sync::atomic::{Ordering, compiler_fence}};

#[allow(dead_code)]
#[path = "../../src/boot.rs"]
mod boot;
#[path = "../../src/acpi.rs"]
mod acpi;
mod pci;
#[allow(dead_code)]
#[path = "../../../07-64位长模式/layout.rs"]
mod layout;

const DIRECTORY_START: usize = 0x2000;
const DIRECTORY_MAX: usize = 4 + 256 * 64;
const MAP_START: usize = 0x1000;
// Reuse the parsed directory buffer for the ACPI linker script.
const SCRIPT_START: usize = DIRECTORY_START;
const HEADER_START: usize = (layout::DMA_SCRATCH - layout::DMA_DESCRIPTOR) as usize;
const LATCH: usize = (layout::KERNEL_LATCH - layout::DMA_DESCRIPTOR) as usize;
const SCRATCH_BYTES: usize = 0x7000;
const _: () = assert!(boot::INFO_BASE == layout::MULTIBOOT_INFO);
const _: () = assert!(boot::MULTIBOOT_MAGIC == layout::MULTIBOOT_MAGIC);
const _: () = assert!(DIRECTORY_START + DIRECTORY_MAX <= SCRATCH_BYTES);

#[repr(C, align(16))]
struct Scratch([u8; SCRATCH_BYTES]);

#[unsafe(no_mangle)]
#[unsafe(link_section = ".loader_scratch")]
static mut LOADER_SCRATCH: Scratch = Scratch([0; SCRATCH_BYTES]);

#[unsafe(no_mangle)]
#[unsafe(link_section = ".multiboot_info")]
static mut MULTIBOOT_INFO: [u8; boot::INFO_BYTES] = [0; boot::INFO_BYTES];

unsafe extern "C" {
    fn fwcfg_kick();
    fn enter_kernel() -> !;
    fn load_failure() -> !;
}

unsafe fn transfer(
    scratch: *mut u8, selector: u16, length: u32, destination: u32,
) -> Result<(), &'static str> {
    if length == 0 || destination.checked_add(length).is_none() {
        return Err("invalid DMA destination");
    }
    unsafe {
        let descriptor = scratch.cast::<u32>();
        ptr::write_volatile(descriptor, ((u32::from(selector) << 16) | 0x0a).to_be());
        ptr::write_volatile(descriptor.add(1), length.to_be());
        ptr::write_volatile(descriptor.add(2), 0);
        ptr::write_volatile(descriptor.add(3), destination.to_be());
        compiler_fence(Ordering::SeqCst);
        fwcfg_kick();
        for _ in 0..100_000 {
            let status = u32::from_be(ptr::read_volatile(descriptor));
            if status == 0 {
                compiler_fence(Ordering::SeqCst);
                return Ok(());
            }
            if status & 1 != 0 {
                return Err("fw_cfg DMA error");
            }
        }
    }
    Err("fw_cfg DMA timeout")
}

fn wire_address(offset: usize) -> u32 {
    layout::DMA_DESCRIPTOR + offset as u32
}

unsafe fn load_acpi(scratch: *mut u8, files: &boot::FwFiles) -> Result<(), &'static str> {
    let (Some(tables), Some(rsdp), Some(script)): (Option<boot::FwFile>, _, _) =
        (files.tables, files.rsdp, files.table_loader) else {
        return Err("q35 ACPI files missing");
    };
    if tables.length > acpi::TABLES_LIMIT || rsdp.length > acpi::RSDP_LIMIT || script.length > acpi::SCRIPT_LIMIT {
        return Err("q35 ACPI files too large");
    }
    unsafe {
        transfer(scratch, tables.selector, tables.length, acpi::TABLES_ADDRESS)?;
        transfer(scratch, rsdp.selector, rsdp.length, acpi::RSDP_ADDRESS)?;
        transfer(scratch, script.selector, script.length, wire_address(SCRIPT_START))?;
        let script_data = slice::from_raw_parts(scratch.add(SCRIPT_START), script.length as usize);
        let tables_data = slice::from_raw_parts_mut(ptr::without_provenance_mut(acpi::TABLES_ADDRESS as usize), tables.length as usize);
        let rsdp_data = slice::from_raw_parts_mut(ptr::without_provenance_mut(acpi::RSDP_ADDRESS as usize), rsdp.length as usize);
        acpi::link(script_data, tables_data, rsdp_data)?;
    }
    Ok(())
}

unsafe fn prepare() -> Result<(), &'static str> {
    let scratch = (&raw mut LOADER_SCRATCH).cast::<u8>();
    unsafe {
        // The linker reserves this allocation in low RAM. Work with raw
        // pointers during DMA. Borrow read-only slices only after completion.
        ptr::write_bytes(scratch, 0, SCRATCH_BYTES);
        transfer(scratch, 0, 4, wire_address(HEADER_START))?;
        if ptr::read_volatile(scratch.add(HEADER_START).cast::<[u8; 4]>()) != *b"QEMU" {
            return Err("fw_cfg signature missing");
        }

        transfer(scratch, 0x19, 4, wire_address(DIRECTORY_START))?;
        let count = u32::from_be(ptr::read_volatile(scratch.add(DIRECTORY_START).cast::<u32>()));
        let count = usize::try_from(count).map_err(|_| "fw_cfg directory overflow")?;
        let size = count.checked_mul(64).and_then(|length| length.checked_add(4))
            .filter(|&length| length <= DIRECTORY_MAX).ok_or("fw_cfg directory overflow")?;
        transfer(scratch, 0x19, size as u32, wire_address(DIRECTORY_START))?;
        let entries = boot::files(slice::from_raw_parts(scratch.add(DIRECTORY_START), size))?;

        if entries.kernel.length < 32 || entries.e820.length > 4096 {
            return Err("fw_cfg kernel or E820 file length");
        }
        transfer(scratch, entries.e820.selector, entries.e820.length, wire_address(MAP_START))?;
        transfer(scratch, entries.kernel.selector, 32, wire_address(HEADER_START))?;
        let header = ptr::read_volatile(scratch.add(HEADER_START).cast::<[u8; 32]>());
        let map = slice::from_raw_parts(scratch.add(MAP_START), entries.e820.length as usize);
        let info = &mut *(&raw mut MULTIBOOT_INFO);
        let image = boot::plan(&header, entries.kernel.length, map, boot::CMDLINE, info)?;

        // QEMU constructs MCFG from the live PCIEXBAR when the ACPI blob is read.
        pci::configure()?;
        load_acpi(scratch, &entries)?;
        // The frozen kernel calibrates TSC with IRQ0 before enabling the
        // LAPIC in its own timer initialization. Supply the xAPIC boot state.
        let lapic_version = ptr::without_provenance::<u32>(0xfee0_0030).read_volatile() as u8;
        if !(0x10..0x20).contains(&lapic_version) { return Err("q35 xAPIC unavailable"); }
        let spurious = ptr::without_provenance_mut::<u32>(0xfee0_00f0);
        spurious.write_volatile(spurious.read_volatile() | 0x1ff);
        if spurious.read_volatile() & 0x1ff != 0x1ff { return Err("q35 xAPIC did not enable"); }

        // The planner checks this complete load, including BSS, against E820.
        transfer(scratch, entries.kernel.selector, entries.kernel.length, image.start)?;
        for (offset, expected) in header.into_iter().enumerate() {
            let actual = ptr::without_provenance::<u8>(image.start as usize + offset);
            if ptr::read_volatile(actual) != expected {
                return Err("loaded kernel header differs from its validated header");
            }
        }
        for address in image.file_end..image.memory_end {
            ptr::without_provenance_mut::<u8>(address as usize).write_volatile(0);
        }
        // Publish the standard EBDA pointer only after board and kernel validation.
        ptr::without_provenance_mut::<u16>(0x40e).write_volatile((acpi::RSDP_ADDRESS >> 4) as u16);
        ptr::write_volatile(scratch.add(LATCH).cast::<u32>(), image.entry);
        ptr::write_volatile((&raw mut MULTIBOOT_INFO).cast::<u8>().add(boot::INFO_BYTES - 1), b'K');
        compiler_fence(Ordering::SeqCst);
    }
    Ok(())
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".loader")]
pub extern "C" fn load_kernel() -> ! {
    unsafe {
        match prepare() {
            Ok(()) => enter_kernel(),
            Err(_) => load_failure(),
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    unsafe { load_failure() }
}
