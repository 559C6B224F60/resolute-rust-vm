ENTRY(firmware_main)
PHDRS {
  rom PT_LOAD FLAGS(5);
  bss PT_LOAD FLAGS(6);
}
SECTIONS {
  . = 0x1000;
  .text : { KEEP(*(.text.entry)) *(.text .text.*) } :rom
  .rodata : { *(.rodata .rodata.*) } :rom
  .data : { *(.data .data.* .got .got.*) } :rom
  ASSERT(firmware_main == 0x1000, "entry moved")
  ASSERT(SIZEOF(.data) == 0, "nonempty static writable data in ROM")
  ASSERT(. <= 0x40000, "kernel ROM exceeds 256 KiB")

  . = 0x40200000;
  .bss (NOLOAD) : {
    __bss_start = .;
    *(.bss .bss.* COMMON)
    . = ALIGN(8);
    __bss_end = .;
  } :bss
  ASSERT(__bss_end <= 0x40380000, "kernel BSS exceeds RAM window")
  /DISCARD/ : { *(.eh_frame* .comment .note*) }
}
