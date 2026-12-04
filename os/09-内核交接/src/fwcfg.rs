// SPDX-License-Identifier: MIT

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FwFile {
    pub selector: u16,
    pub length: u32,
}

impl FwFile {
    /// Builds a fw_cfg SELECT+READ descriptor for an already validated RAM range.
    /// The caller owns the transfer and must wait for completion before use.
    pub fn dma_read(self, destination: u32, count: u32) -> Result<[u8; 16], &'static str> {
        if !(0x20..0x4000).contains(&self.selector) || count == 0 || count > self.length
            || destination.checked_add(count).is_none()
        {
            return Err("invalid fw_cfg DMA range");
        }
        let mut descriptor = [0; 16];
        let control = (u32::from(self.selector) << 16) | 0x0a;
        descriptor[..4].copy_from_slice(&control.to_be_bytes());
        descriptor[4..8].copy_from_slice(&count.to_be_bytes());
        descriptor[8..].copy_from_slice(&u64::from(destination).to_be_bytes());
        Ok(descriptor)
    }
}

pub struct FwFiles {
    pub kernel: FwFile,
    pub e820: FwFile,
    pub tables: Option<FwFile>,
    pub rsdp: Option<FwFile>,
    pub table_loader: Option<FwFile>,
}

pub fn files(directory: &[u8]) -> Result<FwFiles, &'static str> {
    let bytes = directory.get(..4).ok_or("truncated fw_cfg directory")?;
    let count = u32::from_be_bytes(bytes.try_into().map_err(|_| "invalid fw_cfg directory")?) as usize;
    if count.checked_mul(64).and_then(|size| size.checked_add(4)) != Some(directory.len()) {
        return Err("invalid fw_cfg directory length");
    }
    let mut kernel = None;
    let mut e820 = None;
    let mut tables = None;
    let mut rsdp = None;
    let mut table_loader = None;
    for entry in directory[4..].chunks_exact(64) {
        let name_end = entry[8..].iter().position(|&byte| byte == 0).ok_or("unterminated fw_cfg file name")?;
        let slot = match &entry[8..8 + name_end] {
            b"opt/resolute/kernel" => &mut kernel,
            b"etc/e820" => &mut e820,
            b"etc/acpi/tables" => &mut tables,
            b"etc/acpi/rsdp" => &mut rsdp,
            b"etc/table-loader" => &mut table_loader,
            _ => continue,
        };
        let length = u32::from_be_bytes(entry[..4].try_into().map_err(|_| "invalid fw_cfg size")?);
        let selector = u16::from_be_bytes([entry[4], entry[5]]);
        if !(0x20..0x4000).contains(&selector) || length == 0 || entry[6..8] != [0, 0] {
            return Err("invalid fw_cfg file descriptor");
        }
        if slot.replace(FwFile { selector, length }).is_some() {
            return Err("ambiguous fw_cfg file name");
        }
    }
    let kernel = kernel.ok_or("fw_cfg kernel file not found")?;
    let e820 = e820.ok_or("fw_cfg memory map not found")?;
    let all = [Some(kernel), Some(e820), tables, rsdp, table_loader];
    for (index, file) in all.into_iter().enumerate() {
        if let Some(file) = file
            && all[..index].iter().flatten().any(|other| other.selector == file.selector)
        {
            return Err("fw_cfg files share a selector");
        }
    }
    Ok(FwFiles { kernel, e820, tables, rsdp, table_loader })
}
