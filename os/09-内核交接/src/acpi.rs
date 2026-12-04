// SPDX-License-Identifier: MIT
//! Restricted QEMU ACPI linker/loader for the two firmware files used on q35.

pub const TABLES_ADDRESS: u32 = crate::boot::ACPI_MEMORY_BASE;
pub const RSDP_ADDRESS: u32 = crate::boot::BIOS_EBDA;
pub const TABLES_LIMIT: u32 = RSDP_ADDRESS - TABLES_ADDRESS;
pub const RSDP_LIMIT: u32 = 1024;
pub const SCRIPT_LIMIT: u32 = 4096;
const RECORD_SIZE: usize = 128;
const NAME_SIZE: usize = 56;

struct Image<'a> {
    data: &'a mut [u8],
    base: u32,
    zone: u8,
    allocated: bool,
}

fn name(field: &[u8]) -> Result<usize, &'static str> {
    let end = field.iter().position(|&b| b == 0).ok_or("unterminated ACPI file name")?;
    match &field[..end] {
        b"etc/acpi/tables" => Ok(0),
        b"etc/acpi/rsdp" => Ok(1),
        _ => Err("unexpected ACPI file"),
    }
}

fn word(bytes: &[u8]) -> usize {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize
}

fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |sum, &b| sum.wrapping_add(b))
}

pub fn link(script: &[u8], tables: &mut [u8], rsdp: &mut [u8]) -> Result<(), &'static str> {
    if script.is_empty() || script.len() > SCRIPT_LIMIT as usize || script.len() % RECORD_SIZE != 0
        || !(36..=TABLES_LIMIT as usize).contains(&tables.len())
        || !(20..=RSDP_LIMIT as usize).contains(&rsdp.len())
    {
        return Err("invalid ACPI image lengths");
    }
    let mut images = [
        Image { data: tables, base: TABLES_ADDRESS, zone: 1, allocated: false },
        // q35 requests FSEG for the RSDP. The BIOS ISA window is ROM, so the
        // only supported alternative is its standard discovery site in EBDA.
        Image { data: rsdp, base: RSDP_ADDRESS, zone: 2, allocated: false },
    ];
    let mut padding = false;
    for record in script.chunks_exact(RECORD_SIZE) {
        let command = word(record);
        if command == 0 {
            if record.iter().any(|&b| b != 0) { return Err("invalid ACPI padding"); }
            padding = true;
            continue;
        }
        if padding { return Err("ACPI command after padding"); }
        let dst = name(&record[4..4 + NAME_SIZE])?;
        match command {
            1 => {
                let target = &mut images[dst];
                let align = word(&record[60..64]) as u32;
                if target.allocated || !align.is_power_of_two() || target.base % align != 0
                    || target.zone != record[64]
                {
                    return Err("unsupported ACPI allocation");
                }
                target.allocated = true;
            }
            2 => {
                let src = name(&record[60..60 + NAME_SIZE])?;
                if !images[src].allocated || !images[dst].allocated { return Err("ACPI file not allocated"); }
                let base = images[src].base;
                let source_len = images[src].data.len() as u32;
                let offset = word(&record[116..120]);
                let width = record[120] as usize;
                if !matches!(width, 4 | 8) { return Err("unsupported ACPI pointer width"); }
                let field = images[dst].data.get_mut(offset..offset.checked_add(width).ok_or("ACPI pointer overflow")?)
                    .ok_or("ACPI pointer outside destination")?;
                let relative = word(field) as u32;
                if relative >= source_len || field[4..].iter().any(|&b| b != 0) {
                    return Err("ACPI pointer outside source");
                }
                let fixed = base.checked_add(relative).ok_or("ACPI address overflow")?;
                field.copy_from_slice(&u64::from(fixed).to_le_bytes()[..width]);
            }
            3 => {
                let target = &mut images[dst];
                if !target.allocated { return Err("ACPI file not allocated"); }
                let offset = word(&record[60..64]);
                let start = word(&record[64..68]);
                let end = start.checked_add(word(&record[68..72])).ok_or("ACPI checksum overflow")?;
                if !(start..end).contains(&offset) { return Err("ACPI checksum byte outside range"); }
                let data = target.data.get_mut(start..end).ok_or("ACPI checksum outside image")?;
                data[offset - start] = 0;
                data[offset - start] = 0u8.wrapping_sub(checksum(data));
            }
            _ => return Err("unsupported ACPI linker command"),
        }
    }
    if images.iter().any(|image| !image.allocated) { return Err("missing ACPI allocation"); }

    // The fixed q35 board provides ACPI 1.0 RSDT. Verify its signature and
    // checksums before making the BIOS discovery pointer visible.
    if rsdp.len() != 20 || &rsdp[..8] != b"RSD PTR " || rsdp[15] != 0 || checksum(rsdp) != 0 {
        return Err("invalid q35 RSDP");
    }
    let address = word(&rsdp[16..20]) as u32;
    let offset = address.checked_sub(TABLES_ADDRESS).ok_or("RSDT outside ACPI tables")? as usize;
    let rsdt = tables.get(offset..).filter(|data| data.len() >= 36).ok_or("short RSDT")?;
    let length = word(&rsdt[4..8]);
    if &rsdt[..4] != b"RSDT" || length < 36 || length > rsdt.len()
        || (length - 36) % 4 != 0 || checksum(&rsdt[..length]) != 0
    {
        return Err("invalid q35 RSDT");
    }
    let mut required = 0;
    for address in rsdt[36..length].chunks_exact(4) {
        let offset = word(address).checked_sub(TABLES_ADDRESS as usize).ok_or("ACPI table outside image")?;
        let table = tables.get(offset..).filter(|data| data.len() >= 36).ok_or("short ACPI table")?;
        let size = word(&table[4..8]);
        if size < 36 || size > table.len() || checksum(&table[..size]) != 0 {
            return Err("invalid ACPI child table");
        }
        required |= match &table[..4] {
            b"APIC" => 1,
            b"FACP" => 2,
            b"MCFG" => 4,
            _ => 0,
        };
    }
    if required != 7 { return Err("q35 ACPI tables are incomplete"); }
    Ok(())
}
