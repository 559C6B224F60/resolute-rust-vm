// Shared by the firmware and the host MIR lowerer.
pub const DATA_SELECTOR: u16 = 0x10;
pub const LONG_SELECTOR: u16 = 0x18;
pub const PAGING_ENTRY: u32 = 0xffff_3200;
pub const SWITCH_ENTRY: u32 = 0xffff_3f00;
pub const LONG_ENTRY: u32 = 0xffff_4000;
pub const ESP32: u32 = 0x77fc;
pub const RSP64: u32 = 0x77f8;
pub const GDT: u32 = 0x680;
pub const GDTR: u32 = 0x6a0;
pub const PML4: u32 = 0x10000;
pub const PDPT: u32 = 0x11000;
pub const LOW_PD: u32 = 0x12000;
pub const ROM_PD: u32 = 0x13000;
pub const ROM_PT: u32 = 0x14000;
pub const ROM_BASE: u32 = 0xffff_0000;
pub const CHECKPOINT32: usize = 0x504;
pub const CHECKPOINT64: usize = 0x508;

pub const CODE32_DESC: u64 = 0x00cf_9a00_0000_ffff;
pub const DATA_DESC: u64 = 0x00cf_9200_0000_ffff;
pub const CODE64_DESC: u64 = 0x0020_9a00_0000_0000;
pub const GDT_LIMIT: u16 = 4 * 8 - 1;

pub const COM1: u16 = 0x3f8;
pub const LONG_MARKER: u8 = b'L';

pub const DMA_DESCRIPTOR: u32 = 0x19000;
pub const DMA_SCRATCH: u32 = 0x19100;
pub const DMA_PORT: u16 = 0x514;
pub const PCI_ADDRESS: u32 = 0x19210;
pub const PCI_VALUE: u32 = 0x19214;
pub const PCI_WRITE: u32 = 0x19218;
pub const KERNEL_LATCH: u32 = 0x19200;
pub const MULTIBOOT_INFO: u32 = 0x18000;
pub const MULTIBOOT_MAGIC: u32 = 0x2bad_b002;
