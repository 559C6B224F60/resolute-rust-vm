// SPDX-License-Identifier: MIT
// Read-only, fixed-length POSIX ustar names. The root archive lives in ROM.
const CWD_LEN: u32 = 0x4040_1800;
const CWD: u32 = CWD_LEN + 4;
const LOOKUP: u32 = 0x4040_1900;
const PATH_LIMIT: u32 = 160;
const INVALID: u32 = 0xffff_ffff;
const ROOT_NODE: u32 = 1;

fn equal_bytes(a: u32, b: u32, length: u32) -> bool {
    let mut i = 0;
    while i < length {
        if rd8(a + i) != rd8(b + i) { return false; }
        i += 1;
    }
    true
}

fn copy_path(from: u32, to: u32, len: u32) {
    let mut i = 0;
    while i < len { wr8(to + i, rd8(from + i)); i += 1; }
}

// Paths in the lookup buffers are relative to the root and contain no trailing slash.
fn resolve_path(arg: u32, len: u32) -> Result<u32, u32> {
    let mut used = 0;
    if len == 0 || rd8(arg) != 47 {
        used = rd32(CWD_LEN);
        if used > PATH_LIMIT { return Err(FS_LONG); }
        copy_path(CWD, LOOKUP, used);
    }
    let mut i = 0;
    while i < len {
        while i < len && rd8(arg + i) == 47 { i += 1; }
        let start = i;
        while i < len && rd8(arg + i) != 47 { i += 1; }
        let size = i - start;
        if size == 0 || (size == 1 && rd8(arg + start) == 46) { continue; }
        if size == 2 && rd8(arg + start) == 46 && rd8(arg + start + 1) == 46 {
            while used != 0 && rd8(LOOKUP + used - 1) != 47 { used -= 1; }
            if used != 0 { used -= 1; }
            continue;
        }
        let separator = if used == 0 { 0 } else { 1 };
        if used + separator + size > PATH_LIMIT { return Err(FS_LONG); }
        if separator != 0 { wr8(LOOKUP + used, 47); used += 1; }
        copy_path(arg + start, LOOKUP + used, size);
        used += size;
        // A slash requires a real directory, even when the next component is "..".
        if i < len {
            let component = scan_directory(used, false);
            if component == INVALID { return Err(FS_BAD); }
            if component == 0 { return Err(FS_MISSING); }
            if rd8(component + 156) != 53 { return Err(FS_FILE); }
        }
    }
    Ok(used)
}

fn octal(address: u32, size: u32) -> u32 {
    let mut value: u32 = 0;
    let mut digits = false;
    let mut ended = false;
    let mut i = 0;
    while i < size {
        let ch = rd8(address + i);
        if ch == 0 || ch == 32 {
            if digits { ended = true; }
        } else {
            if ended || ch < 48 || ch > 55 || value > (u32::MAX >> 3) { return INVALID; }
            value = (value << 3) + ch - 48;
            digits = true;
        }
        i += 1;
    }
    if digits { value } else { INVALID }
}

fn member_name_length(header: u32) -> u32 {
    let mut n = 0;
    while n < 100 && rd8(header + n) != 0 { n += 1; }
    if n != 0 && rd8(header + n - 1) == 47 { n -= 1; }
    n
}

fn next_header(header: u32, end: u32) -> u32 {
    if end - header < 512 || rd8(header + 345) != 0 { return INVALID; }
    if !equal_bytes(header + 257, TAR_MAGIC, 6) { return INVALID; }
    let mut sum = 0;
    let mut i = 0;
    while i < 512 {
        sum += if (148..156).contains(&i) { 32 } else { rd8(header + i) };
        i += 1;
    }
    let size = octal(header + 124, 12);
    let remaining = end - header - 512;
    if sum != octal(header + 148, 8) || size > remaining { return INVALID; }
    let padded = (size + 511) & !511;
    if padded > remaining { return INVALID; }
    header + 512 + padded
}

// In listing mode, print only immediate children. Entries and file contents are read from the archive.
fn scan_directory(path_len: u32, listing: bool) -> u32 {
    if path_len == 0 && !listing { return ROOT_NODE; }
    let end = ROOT_ARCHIVE + ROOT_ARCHIVE_SIZE;
    let mut header = ROOT_ARCHIVE;
    while end - header >= 512 {
        if rd8(header) == 0 { return 0; }
        let next = next_header(header, end);
        if next == INVALID { return INVALID; }
        let n = member_name_length(header);
        let ty = rd8(header + 156);
        if n > 0 && (ty == 48 || ty == 53) && n >= path_len && equal_bytes(header, LOOKUP, path_len) {
            if n == path_len && !listing { return header; }
            if listing && n > path_len && (path_len == 0 || rd8(header + path_len) == 47) {
                let start = if path_len == 0 { 0 } else { path_len + 1 };
                let mut i = start;
                while i < n && rd8(header + i) != 47 { i += 1; }
                if i == n {
                    i = start;
                    while i < n { put_byte(rd8(header + i)); i += 1; }
                    if ty == 53 { put_byte(47); }
                    say(NEWLINE);
                }
            }
        }
        header = next;
    }
    INVALID
}

fn filesystem_command(word: u32, arg: u32, len: u32) -> bool {
    if word == len && same_word(word, PWD_CMD) {
        put_byte(47); print_bytes(CWD, rd32(CWD_LEN)); return true;
    }
    let cd = same_word(word, CD_CMD);
    let ls = same_word(word, LS_CMD);
    let cat = same_word(word, CAT_CMD);
    if !cd && !ls && !cat { return false; }
    let mut start = arg;
    while start < len && rd8(LINE + start) == 32 { start += 1; }
    if cd && start == len { wr32(CWD_LEN, 0); return true; }
    if cat && start == len { say(FS_MISSING); return true; }
    let n = match resolve_path(LINE + start, len - start) {
        Ok(n) => n,
        Err(message) => { say(message); return true; }
    };
    let entry = scan_directory(n, false);
    if entry == INVALID { say(FS_BAD); return true; }
    if entry == 0 { say(FS_MISSING); return true; }
    let directory = entry == ROOT_NODE || rd8(entry + 156) == 53;
    if cd {
        if directory { copy_path(LOOKUP, CWD, n); wr32(CWD_LEN, n); } else { say(FS_FILE); }
    } else if ls {
        if directory { if scan_directory(n, true) == INVALID { say(FS_BAD); } }
        else { print_bytes(LINE + start, len - start); }
    } else if directory { say(FS_DIR); }
    else {
        let size = octal(entry + 124, 12);
        let mut i = 0;
        while i < size {
            let ch = rd8(entry + 512 + i);
            if ch == 10 { put_byte(13); }
            put_byte(ch); i += 1;
        }
    }
    true
}
