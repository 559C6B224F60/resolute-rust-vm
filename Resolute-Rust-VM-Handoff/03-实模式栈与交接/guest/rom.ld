OUTPUT_FORMAT(elf32-i386)
ENTRY(reset)
SECTIONS {
    .firmware 0x2000 : { KEEP(*(.firmware)) }
    .reset 0xfff0 : { KEEP(*(.reset)) }
    /DISCARD/ : { *(.comment .note.GNU-stack) }
    ASSERT(SIZEOF(.reset) <= 16, "reset must fit in the final 16 bytes")
}
