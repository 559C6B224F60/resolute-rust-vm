ENTRY(firmware_main)
PHDRS { rom PT_LOAD FLAGS(5); }
SECTIONS {
  . = 0x1000;
  .text : { KEEP(*(.text.entry)) *(.text .text.*) } :rom
  .rodata : { *(.rodata .rodata.*) } :rom
  .data : { *(.data .data.* .got .got.*) } :rom
  .bss (NOLOAD) : { *(.bss .bss.* COMMON) } :rom
  /DISCARD/ : { *(.eh_frame* .comment .note*) }
  ASSERT(firmware_main == 0x1000, "entry moved")
  ASSERT(SIZEOF(.data) == 0 && SIZEOF(.bss) == 0, "nonempty static writable state")
  ASSERT(. <= 0x10000, "kernel overlaps flash data")
}
