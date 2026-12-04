OUTPUT_FORMAT(elf32-i386)
ENTRY(reset)
SECTIONS {
    .firmware 0x2000 : { KEEP(*(.firmware)) }
    .reset 0xfff0 : { KEEP(*(.reset)) }
    .protected 0xffff3000 : AT(0x3000) { KEEP(*(.protected)) }
    .paging 0xffff3200 : AT(0x3200) { KEEP(*(.paging)) }
    .switch 0xffff3f00 : AT(0x3f00) { KEEP(*(.switch)) }
    /DISCARD/ : { *(.comment .note.GNU-stack .eh_frame) }
    ASSERT(reset == 0xfff0, "reset entry moved")
    ASSERT(firmware_main == 0x2000, "real mode entry moved")
    ASSERT(protected_main == 0xffff3000, "protected mode entry moved")
    ASSERT(prepare_tables == 0xffff3200, "paging entry moved")
    ASSERT(switch_to_long == 0xffff3f00, "switch entry moved")
    ASSERT(SIZEOF(.firmware) <= 0x1000, "real mode overlaps protected entry")
    ASSERT(SIZEOF(.protected) <= 0x200, "protected entry overlaps paging code")
    ASSERT(SIZEOF(.paging) <= 0xd00, "paging code overlaps the mode switch")
    ASSERT(SIZEOF(.switch) <= 0x100, "mode switch overlaps long mode")
    ASSERT(SIZEOF(.reset) <= 16, "reset must fit in the final 16 bytes")
}
