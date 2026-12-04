OUTPUT_FORMAT(elf32-i386)
ENTRY(reset)

SECTIONS {
    .multiboot_info 0x18000 (NOLOAD) : { KEEP(*(.multiboot_info)) }
    .loader_scratch 0x19000 (NOLOAD) : { KEEP(*(.loader_scratch)) }
    .firmware 0x2000 : { KEEP(*(.firmware)) }
    .reset 0xfff0 : { KEEP(*(.reset)) }
    .protected 0xffff3000 : AT(0x3000) { KEEP(*(.protected)) }
    .loader 0xffff3200 : AT(0x3200) {
        KEEP(*(.loader))
        *(.text .text.* .rodata .rodata.*)
    }
    /DISCARD/ : { *(.comment .note.GNU-stack .eh_frame .eh_frame_hdr) }

    ASSERT(reset == 0xfff0 && firmware_main == 0x2000, "reset or real mode entry moved")
    ASSERT(protected_main == 0xffff3000 && load_kernel == 0xffff3200, "protected entry moved")
    ASSERT(MULTIBOOT_INFO == 0x18000 && SIZEOF(.multiboot_info) == 0x1000, "wrong MB1 info page")
    ASSERT(LOADER_SCRATCH == 0x19000 && SIZEOF(.loader_scratch) == 0x7000, "wrong DMA scratch range")
    ASSERT(SIZEOF(.firmware) <= 0x1000 && SIZEOF(.reset) <= 16, "real-mode ROM overflow")
    ASSERT(SIZEOF(.protected) <= 0x200 && SIZEOF(.loader) <= 0xcdf0, "loader ROM overflow")
}
