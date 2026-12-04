/* Positive control for the virtual UART. This file is outside the Rust ROM. */
.code16
.section .reset,"ax",@progbits
    movb $0x52, 0x500
    movw $0x3f8, %dx
    movb $0x58, %al
    outb %al, %dx
1:  jmp 1b
