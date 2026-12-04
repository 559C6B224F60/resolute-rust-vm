// SPDX-License-Identifier: MIT

#[path = "fwcfg.rs"]
mod fwcfg;
pub use fwcfg::{FwFile, FwFiles, files};

pub const MULTIBOOT_MAGIC: u32 = 0x2bad_b002;
pub const INFO_BASE: u32 = 0x18000;
pub const INFO_BYTES: usize = 4096;
pub const CMDLINE: &str =
    "earlycon loglevel=3 console=ttyS0 root=/dev/vda2 rootfstype=ext2 rw init=/usr/local/sbin/vm-init";

const ONE_MIB: u64 = 0x10_0000;
pub const ACPI_MEMORY_BASE: u32 = 0x70000;
pub const BIOS_EBDA: u32 = 0x9fc00;
const LOW_RAM_END: u64 = ACPI_MEMORY_BASE as u64;
const MAP_OFFSET: usize = 120;
const ENTRY_BYTES: usize = 24;
const BOOTLOADER: &[u8] = b"Resolute Rust VM\0";

#[derive(Debug, Eq, PartialEq)]
pub struct KernelLayout {
    pub start: u32,
    pub file_end: u32,
    pub memory_end: u32,
    pub entry: u32,
}

#[derive(Clone, Copy)]
struct Region {
    start: u64,
    end: u64,
    kind: u32,
}

fn region(raw: &[u8; 20]) -> Option<Region> {
    let start = u64::from_le_bytes(raw[..8].try_into().ok()?);
    let length = u64::from_le_bytes(raw[8..16].try_into().ok()?);
    let kind = u32::from_le_bytes(raw[16..].try_into().ok()?);
    if length == 0 || kind == 0 {
        return None;
    }
    Some(Region { start, end: start.checked_add(length)?, kind })
}

fn read_kernel(prefix: &[u8], file_length: u32) -> Result<KernelLayout, &'static str> {
    let header = prefix.get(..32).ok_or("truncated Multiboot image header")?;
    let mut words = [0; 8];
    for (word, bytes) in words.iter_mut().zip(header.chunks_exact(4)) {
        *word = u32::from_le_bytes(bytes.try_into().map_err(|_| "invalid Multiboot header")?);
    }
    let [magic, flags, checksum, header_addr, start, file_end, memory_end, entry] = words;
    if magic != 0x1bad_b002 || flags != 0x10003 || magic.wrapping_add(flags).wrapping_add(checksum) != 0 {
        return Err("unsupported Multiboot image or checksum");
    }
    if start != header_addr || u64::from(start) < ONE_MIB
        || start.checked_add(file_length) != Some(file_end)
        || file_end > memory_end || memory_end >= 0x1000_0000
        || start.checked_add(32).is_none_or(|after_header| entry < after_header || entry >= file_end)
    {
        return Err("invalid kernel load, BSS, or entry bounds");
    }
    Ok(KernelLayout { start, file_end, memory_end, entry })
}

fn regions(raw: &[u8]) -> impl Iterator<Item = Option<Region>> + '_ {
    raw.chunks_exact(20).map(|entry| region(entry.try_into().ok()?))
}

fn write_region(page: &mut [u8], offset: usize, value: Region) {
    page[offset..offset + 4].copy_from_slice(&20u32.to_le_bytes());
    page[offset + 4..offset + 12].copy_from_slice(&value.start.to_le_bytes());
    page[offset + 12..offset + 20].copy_from_slice(&(value.end - value.start).to_le_bytes());
    page[offset + 20..offset + 24].copy_from_slice(&value.kind.to_le_bytes());
}

pub fn plan(
    image_header: &[u8],
    file_length: u32,
    e820: &[u8],
    command_line: &str,
    info: &mut [u8; INFO_BYTES],
) -> Result<KernelLayout, &'static str> {
    let image = read_kernel(image_header, file_length)?;
    if e820.is_empty() || e820.len() % 20 != 0 || e820.len() / 20 > INFO_BYTES / ENTRY_BYTES {
        return Err("invalid fw_cfg E820 table length");
    }
    if command_line.as_bytes().contains(&0) {
        return Err("embedded NUL in kernel command line");
    }

    let mut low_ram = false;
    let mut kernel_ram = false;
    let mut ext_ram = 0;
    let mut high_count = 0;
    for (index, entry) in regions(e820).enumerate() {
        let entry = entry.ok_or("invalid E820 region")?;
        if regions(e820).take(index).flatten().any(|other| entry.start < other.end && other.start < entry.end) {
            return Err("overlapping fw_cfg E820 regions");
        }
        if entry.start < u64::from(BIOS_EBDA) && entry.kind != 1 {
            return Err("firmware low memory overlaps a platform reservation");
        }
        if entry.start == 0 && entry.end >= u64::from(BIOS_EBDA) && entry.kind == 1 {
            low_ram = true;
        }
        if entry.kind == 1 && entry.start <= ONE_MIB && entry.end > ONE_MIB {
            ext_ram = (entry.end - ONE_MIB) / 1024;
        }
        if entry.kind == 1 && entry.start <= u64::from(image.start) && u64::from(image.memory_end) <= entry.end {
            kernel_ram = true;
        }
        high_count += usize::from(entry.end > ONE_MIB);
    }
    if !low_ram || !kernel_ram {
        return Err("boot information or kernel does not fit in usable RAM");
    }

    let mmap_length = (4 + high_count) * ENTRY_BYTES;
    let command_at = MAP_OFFSET + mmap_length;
    let name_at = command_at.checked_add(command_line.len()).and_then(|end| end.checked_add(1))
        .ok_or("kernel command line is too long")?;
    if name_at > INFO_BYTES - BOOTLOADER.len() {
        return Err("Multiboot information exceeds its reserved page");
    }
    let mem_upper = u32::try_from(ext_ram).map_err(|_| "extended memory exceeds Multiboot field")?;

    // All inputs are validated before the caller's page is changed.
    info.fill(0);
    for (offset, value) in [
        (0, 0x245),
        (4, (LOW_RAM_END / 1024) as u32),
        (8, mem_upper),
        (16, INFO_BASE + command_at as u32),
        (44, mmap_length as u32),
        (48, INFO_BASE + MAP_OFFSET as u32),
        (64, INFO_BASE + name_at as u32),
    ] {
        info[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    let low = u64::from(INFO_BASE);
    let after_info = low + INFO_BYTES as u64;
    let ranges = [
        Region { start: 0, end: low, kind: 1 },
        Region { start: low, end: after_info, kind: 2 },
        Region { start: after_info, end: LOW_RAM_END, kind: 1 },
        Region { start: LOW_RAM_END, end: ONE_MIB, kind: 2 },
    ];
    let high = regions(e820).flatten().filter(|entry| entry.end > ONE_MIB).map(|mut entry| {
        entry.start = entry.start.max(ONE_MIB);
        entry
    });
    for (index, range) in ranges.into_iter().chain(high).enumerate() {
        write_region(info, MAP_OFFSET + index * ENTRY_BYTES, range);
    }
    info[command_at..name_at - 1].copy_from_slice(command_line.as_bytes());
    info[name_at..name_at + BOOTLOADER.len()].copy_from_slice(BOOTLOADER);
    Ok(image)
}
