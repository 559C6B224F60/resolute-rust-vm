// SPDX-License-Identifier: MIT
use crate::hal::*;

const UART: u64 = 0x0900_0000;
const GICD: u64 = 0x0800_0000;
const GICC: u64 = 0x0801_0000;
const UART_IRQ: u32 = 33;

pub fn uart_init() {
    wr32(UART + 0x30, 0);
    wr32(UART + 0x38, 0);
    wr32(UART + 0x44, 0x7ff);
    wr32(UART + 0x24, 1);
    wr32(UART + 0x28, 0);
    wr32(UART + 0x2c, 0x60);
    wr32(UART + 0x30, 0x301);

    wr32(GICD, 0);
    wr32(GICD + 0x104, 1 << (UART_IRQ - 32));
    wr8(GICD + 0x400 + UART_IRQ as u64, 0);
    wr32(GICD + 0x808, rd32(GICD + 0x808) & !(3 << 2));
    wr32(GICD, 1);
    wr32(GICC + 4, 0xff);
    wr32(GICC, 1);
}

pub fn put_byte(ch: u8) {
    while rd32(UART + 0x18) & (1 << 5) != 0 {}
    wr32(UART, ch as u32);
}

pub fn put_bytes(s: &[u8]) {
    for &b in s {
        if b == b'\n' {
            put_byte(b'\r');
        }
        put_byte(b);
    }
}

pub fn put_str(s: &str) {
    put_bytes(s.as_bytes());
}

pub fn put_u64(mut v: u64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    put_bytes(&buf[i..]);
}

pub fn put_hex(v: u64) {
    put_str("0x");
    let mut started = false;
    for shift in (0..64).step_by(4).rev() {
        let nibble = ((v >> shift) & 0xf) as u8;
        if nibble != 0 || started || shift == 0 {
            started = true;
            let ch = if nibble < 10 { b'0' + nibble } else { b'a' + nibble - 10 };
            put_byte(ch);
        }
    }
}

pub fn get_byte_blocking() -> u8 {
    loop {
        if rd32(UART + 0x18) & (1 << 4) == 0 {
            return (rd32(UART) & 0xff) as u8;
        }
        wr32(UART + 0x44, 0x10);
        wr32(UART + 0x38, 0x10);
        dma_fence();
        if rd32(UART + 0x18) & (1 << 4) == 0 {
            wr32(UART + 0x38, 0);
            wr32(UART + 0x44, 0x10);
            return (rd32(UART) & 0xff) as u8;
        }
        wait_for_interrupt();
        let irq = rd32(GICC + 0x0c);
        wr32(UART + 0x38, 0);
        wr32(UART + 0x44, 0x10);
        if (irq & 0x3ff) != 0x3ff {
            wr32(GICC + 0x10, irq);
        }
    }
}
