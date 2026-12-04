OUTPUT_FORMAT(elf32-i386)
ENTRY(reset)
SECTIONS {
    .firmware 0x2000 : { KEEP(*(.firmware)) }
    .reset 0xfff0 : { KEEP(*(.reset)) }
    .protected 0xffff3000 : AT(0x3000) { KEEP(*(.protected)) }
    .dma 0xffff3200 : AT(0x3200) { KEEP(*(.dma)) }
    /DISCARD/ : { *(.comment .note.GNU-stack .eh_frame) }
    ASSERT(reset == 0xfff0 && firmware_main == 0x2000, "reset or real mode entry moved")
    ASSERT(protected_main == 0xffff3000 && probe_dma == 0xffff3200, "protected entry moved")
    ASSERT(SIZEOF(.firmware) <= 0x1000 && SIZEOF(.reset) <= 16, "real-mode ROM overflow")
    ASSERT(SIZEOF(.protected) <= 0x200 && SIZEOF(.dma) <= 0xe00, "protected ROM overflow")
}
