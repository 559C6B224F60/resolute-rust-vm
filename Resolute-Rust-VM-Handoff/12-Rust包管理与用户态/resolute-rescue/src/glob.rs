// SPDX-License-Identifier: MIT
use resolute_os_rt::{O_DIRECTORY, O_RDONLY, Stat, sys_close, sys_getdents64, sys_open, sys_stat};

const MAX_PATH: usize = 511;
pub const ARG_BYTES: usize = 3072;

fn special(pattern: &[u8]) -> bool {
    let mut i = 0;
    while i < pattern.len() {
        match pattern[i] {
            0 => i += 2,
            b'*' | b'?' => return true,
            _ => i += 1,
        }
    }
    false
}

fn matches(mut pattern: &[u8], name: &[u8]) -> bool {
    let mut byte = 0;
    let mut star = None;
    while byte < name.len() {
        match pattern {
            [b'*', rest @ ..] => {
                star = Some((rest, byte));
                pattern = rest;
                continue;
            }
            [b'?', rest @ ..] => pattern = rest,
            [0, literal, rest @ ..] | [literal, rest @ ..] if *literal == name[byte] => pattern = rest,
            _ => {
                let Some((rest, previous)) = star else { return false };
                byte = previous + 1;
                star = Some((rest, byte));
                pattern = rest;
                continue;
            }
        }
        byte += 1;
    }
    pattern.iter().all(|&byte| byte == b'*')
}

pub fn literal<'a>(word: &[u8], buffer: &'a mut [u8]) -> Option<&'a [u8]> {
    let mut len = 0;
    for &byte in word.iter().filter(|&&byte| byte != 0) {
        *buffer.get_mut(len)? = byte;
        len += 1;
    }
    Some(&buffer[..len])
}

struct Args<'a, 'b> {
    output: &'b mut [&'a [u8]; 48],
    arena: &'a mut [u8],
    count: usize,
}

impl<'a> Args<'a, '_> {
    fn add(&mut self, word: &'a [u8]) -> Option<()> {
        *self.output.get_mut(self.count)? = word;
        self.count += 1;
        Some(())
    }

    fn copy_literal(&mut self, word: &[u8]) -> Option<()> {
        let len = word.iter().filter(|&&byte| byte != 0).count();
        if len > self.arena.len() || self.count == self.output.len() {
            return None;
        }
        let (buf, rest) = core::mem::take(&mut self.arena).split_at_mut(len);
        self.arena = rest;
        self.add(literal(word, buf)?)
    }
}

fn visit(
    pattern: &[u8], path: &mut [u8; MAX_PATH], prefix: usize, depth: usize, args: &mut Args<'_, '_>,
) -> Option<()> {
    let slash = pattern.iter().position(|&byte| byte == b'/');
    let end = slash.unwrap_or(pattern.len());
    let component = &pattern[..end];
    if !special(component) {
        let len = literal(component, &mut path[prefix..])?.len() + prefix;
        if slash.is_some() {
            *path.get_mut(len)? = b'/';
            return visit(&pattern[end + 1..], path, len + 1, depth, args);
        }
        if sys_stat(&path[..len], &mut Stat::default(), true) == 0 {
            args.copy_literal(&path[..len])?;
        }
        return Some(());
    }

    if depth == 8 {
        return None;
    }
    let directory = if prefix == 0 { b".".as_slice() } else { &path[..prefix] };
    let fd = sys_open(directory, O_RDONLY | O_DIRECTORY, 0);
    if fd < 0 {
        return Some(());
    }
    let result = visit_entries(fd as usize, component, slash.map(|_| &pattern[end + 1..]),
                               path, prefix, depth, args);
    sys_close(fd as usize);
    result
}

fn visit_entries(
    fd: usize, component: &[u8], tail: Option<&[u8]>, path: &mut [u8; MAX_PATH],
    prefix: usize, depth: usize, args: &mut Args<'_, '_>,
) -> Option<()> {
    let mut entries = [0u8; 1024];
    loop {
        let size = sys_getdents64(fd, &mut entries);
        if size <= 0 {
            return Some(());
        }
        let mut offset = 0;
        while offset + 19 < size as usize {
            let len = u16::from_ne_bytes([entries[offset + 16], entries[offset + 17]]) as usize;
            if len < 20 || offset + len > size as usize {
                return None;
            }
            let name = &entries[offset + 19..offset + len];
            let name = &name[..name.iter().position(|&byte| byte == 0)?];
            offset += len;
            if matches!(name, b"." | b"..") || name.starts_with(b".") && !component.starts_with(b".") {
                continue;
            }
            if !matches(component, name) {
                continue;
            }
            let len = prefix + name.len();
            path.get_mut(prefix..len)?.copy_from_slice(name);
            if let Some(tail) = tail {
                *path.get_mut(len)? = b'/';
                visit(tail, path, len + 1, depth + 1, args)?;
            } else {
                args.copy_literal(&path[..len])?;
            }
        }
    }
}

pub fn expand<'a>(words: &[&'a [u8]], arena: &'a mut [u8], output: &mut [&'a [u8]; 48]) -> Option<usize> {
    let mut args = Args { arena, output, count: 0 };
    for &word in words {
        if special(word) {
            let saved = args.count;
            visit(word, &mut [0; MAX_PATH], 0, 0, &mut args)?;
            if args.count != saved {
                args.output[saved..args.count].sort_unstable();
                continue;
            }
        }
        if word.contains(&0) {
            args.copy_literal(word)?;
        } else {
            args.add(word)?;
        }
    }
    Some(args.count)
}
