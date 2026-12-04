OUTPUT_FORMAT(elf64-x86-64)
ENTRY(long_main)
SECTIONS {
    .long 0xffff4000 : AT(0x4000) { KEEP(*(.long)) }
    /DISCARD/ : { *(.comment .note.GNU-stack .eh_frame .eh_frame_hdr) }
    ASSERT(long_main == 0xffff4000, "long mode entry moved")
    ASSERT(SIZEOF(.long) <= 0x1000, "long code exceeds its mapped slot")
}
