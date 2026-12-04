// SPDX-License-Identifier: MIT
const UART: u32 = 0x0900_0000;
const GICD: u32 = 0x0800_0000;
const GICC: u32 = 0x0801_0000;
const UART_IRQ: u32 = 33;
const LINE: u32 = 0x4040_1000;
const MAX_LINE: u32 = 120;

#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.entry")]
pub extern "C" fn firmware_main() -> ! {
    uart_init();
    wr32(CWD_LEN, 0);
    say(BANNER);
    let disk = mount_disk();
    say(PROMPT);
    let mut len = 0;
    let mut overflow = false;
    let mut after_cr = false;
    loop {
        let ch = get_byte();
        if ch == 13 || ch == 10 {
            if ch == 10 && after_cr {
                after_cr = false;
                continue;
            }
            after_cr = ch == 13;
            say(NEWLINE);
            if overflow { say(LONG_TEXT); } else { command(disk, len); }
            len = 0;
            overflow = false;
            say(PROMPT);
        } else {
            after_cr = false;
            if ch == 8 || ch == 127 {
                if !overflow && len != 0 {
                    len = len - 1;
                    say(ERASE);
                }
            } else if ch >= 32 && ch < 127 {
                if !overflow && len < MAX_LINE {
                    wr8(LINE + len, ch);
                    len = len + 1;
                    put_byte(ch);
                } else { overflow = true; }
            }
        }
    }
}

fn uart_init() {
    wr32(UART + 0x30, 0);
    wr32(UART + 0x38, 0);
    wr32(UART + 0x44, 0x7ff);
    wr32(UART + 0x24, 13);
    wr32(UART + 0x28, 1);
    // Without a FIFO every received byte immediately makes the UART IRQ pending.
    wr32(UART + 0x2c, 0x60);
    // ARM virt, GICv2: the PL011 is SPI 1, interrupt ID 33 on CPU 0.
    wr8(GICD + 0x400 + UART_IRQ, 0x80);
    wr8(GICD + 0x800 + UART_IRQ, 1);
    wr32(GICD + 0x100 + 4 * (UART_IRQ / 32), 1 << (UART_IRQ % 32));
    wr32(GICC + 4, 0xff);
    wr32(GICC, 1);
    wr32(GICD, 1);
    wr32(UART + 0x38, 0x10);
    wr32(UART + 0x30, 0x301);
}

fn put_byte(ch: u32) {
    while rd32(UART + 0x18) & 0x20 != 0 {}
    wr32(UART, ch);
}

fn get_byte() -> u32 {
    loop {
        while rd32(UART + 0x18) & 0x10 != 0 {
            // IRQ exceptions stay masked. A pending RX IRQ wakes WFI, and reading DR clears the level.
            wait_for_interrupt();
        }
        let data = rd32(UART);
        if data & 0xf00 == 0 { return data & 255; }
        wr32(UART + 4, 0);
    }
}

fn say(address: u32) {
    let mut p = address;
    loop {
        let ch = rd8(p);
        if ch == 0 { return; }
        put_byte(ch);
        p = p + 1;
    }
}

fn same_word(size: u32, text: u32) -> bool {
    let mut pos = 0;
    while pos < size {
        let ch = rd8(text + pos);
        if ch == 0 || ch != rd8(LINE + pos) { return false; }
        pos = pos + 1;
    }
    return rd8(text + size) == 0;
}

fn print_bytes(address: u32, size: u32) {
    let mut i = 0;
    while i < size {
        put_byte(rd8(address + i));
        i = i + 1;
    }
    say(NEWLINE);
}

fn command(disk: u32, len: u32) {
    if len == 0 { return; }
    let mut word = 0;
    while word < len && rd8(LINE + word) != 32 { word = word + 1; }
    let mut arg = word;
    if word < len { arg = arg + 1; }
    if word == len && same_word(word, HELP_CMD) {
        say(HELP_TEXT);
    } else if word == len && same_word(word, ARCH_CMD) {
        say(ARCH_TEXT);
    } else if word == len && same_word(word, MEM_CMD) {
        show_memory();
    } else if same_word(word, ECHO_CMD) {
        print_bytes(LINE + arg, len - arg);
    } else if word == len && same_word(word, DISK_CMD) {
        if disk == 0 || rd32(disk + 0x70) != 15 { say(NO_DISK_TEXT); } else { say(READY_TEXT); }
    } else if same_word(word, SAVE_CMD) {
        if save_note(disk, LINE + arg, len - arg) { say(SAVED_TEXT); } else { say(IO_TEXT); }
    } else if word == len && same_word(word, LOAD_CMD) {
        load_note(disk);
    } else if !filesystem_command(word, arg, len) { say(UNKNOWN_TEXT); }
}
