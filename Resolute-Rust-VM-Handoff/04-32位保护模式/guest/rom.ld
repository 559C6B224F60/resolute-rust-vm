OUTPUT_FORMAT(elf32-i386)
ENTRY(reset)
SECTIONS {
    .firmware 0x2000 : { KEEP(*(.firmware)) }
    .reset 0xfff0 : { KEEP(*(.reset)) }
    .protected 0xffff3000 : AT(0x3000) { KEEP(*(.protected)) }
    /DISCARD/ : { *(.comment .note.GNU-stack) }
    ASSERT(SIZEOF(.firmware) <= 0x1000, "real-mode code overlaps protected-mode ROM bytes")
    ASSERT(SIZEOF(.protected) <= 0xcff0, "protected-mode code overlaps reset ROM bytes")
    ASSERT(SIZEOF(.reset) <= 16, "reset must fit in the final 16 bytes")
}
