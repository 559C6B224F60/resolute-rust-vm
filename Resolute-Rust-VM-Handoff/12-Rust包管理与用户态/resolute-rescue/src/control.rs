// SPDX-License-Identifier: MIT
use core::ops::Range;

pub const MAX_FUNCTION_BODY: usize = 2048;

#[derive(Clone, Copy)]
struct Definition {
    name: [u8; 32],
    name_len: usize,
    start: usize,
    end: usize,
}

pub struct Functions {
    definitions: [Option<Definition>; 8],
    arena: [u8; 4096],
    used: usize,
}

impl Functions {
    pub fn new() -> Self {
        Self { definitions: [None; 8], arena: [0; 4096], used: 0 }
    }

    pub fn define(&mut self, name: &[u8], body: &[&[u8]]) -> bool {
        let len: usize = body.iter().map(|token| 2 + token.len()).sum();
        let slot = self.definitions.iter().position(|entry| {
            entry.is_some_and(|entry| name == &entry.name[..entry.name_len])
        }).or_else(|| self.definitions.iter().position(Option::is_none));
        let Some(slot) = slot else { return false };
        if name.len() > 32 || len > MAX_FUNCTION_BODY {
            return false;
        }
        let reclaimed = self.definitions[slot].map_or(0, |entry| entry.end - entry.start);
        if len > self.arena.len() - self.used + reclaimed {
            return false;
        }
        if let Some(old) = self.definitions[slot] {
            let removed = old.end - old.start;
            self.arena.copy_within(old.end..self.used, old.start);
            self.used -= removed;
            for entry in self.definitions.iter_mut().flatten() {
                if entry.start >= old.end {
                    entry.start -= removed;
                    entry.end -= removed;
                }
            }
            self.definitions[slot] = None;
        }
        let start = self.used;
        for token in body {
            self.arena[self.used..self.used + 2].copy_from_slice(&(token.len() as u16).to_le_bytes());
            self.used += 2;
            self.arena[self.used..self.used + token.len()].copy_from_slice(token);
            self.used += token.len();
        }
        let mut stored = [0; 32];
        stored[..name.len()].copy_from_slice(name);
        self.definitions[slot] = Some(Definition {
            name: stored, name_len: name.len(), start, end: self.used,
        });
        true
    }

    pub fn body<'a>(&self, name: &[u8], storage: &'a mut [u8]) -> Option<&'a [u8]> {
        let entry = self.definitions.iter().flatten().find(|entry| name == &entry.name[..entry.name_len])?;
        let len = entry.end - entry.start;
        storage.get_mut(..len)?.copy_from_slice(&self.arena[entry.start..entry.end]);
        Some(&storage[..len])
    }
}

pub fn definition<'a>(tokens: &[&'a [u8]]) -> Option<(&'a [u8], usize)> {
    let name = tokens.first()?.strip_suffix(b"()")?;
    if tokens.get(1) != Some(&b"{".as_slice()) || name.is_empty()
        || !(name[0].is_ascii_alphabetic() || name[0] == b'_')
        || !name.iter().all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
    {
        return None;
    }
    let mut depth = 1;
    for (index, &token) in tokens.iter().enumerate().skip(2) {
        if token == b"{" {
            depth += 1;
        } else if token == b"}" {
            depth -= 1;
            if depth == 0 {
                return Some((name, index));
            }
        }
    }
    None
}

fn pattern_matches(pattern: &[u8], value: &[u8]) -> bool {
    let (mut p, mut v, mut wildcard, mut rewind) = (0, 0, None, 0);
    while v < value.len() {
        if pattern.get(p) == Some(&b'*') {
            wildcard = Some(p + 1);
            rewind = v;
            p += 1;
        } else if pattern.get(p) == Some(&b'?') || pattern.get(p) == Some(&value[v]) {
            p += 1;
            v += 1;
        } else if pattern.get(p) == Some(&0) && pattern.get(p + 1) == Some(&value[v]) {
            p += 2;
            v += 1;
        } else if let Some(after_star) = wildcard {
            rewind += 1;
            v = rewind;
            p = after_star;
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|&byte| byte == b'*')
}

pub fn case_branch(tokens: &[&[u8]], value: &[u8]) -> Option<(usize, Option<Range<usize>>)> {
    if tokens.get(2) != Some(&b"in".as_slice()) {
        return None;
    }
    let mut cursor = 3;
    let mut selected = None;
    loop {
        while tokens.get(cursor) == Some(&b";".as_slice()) {
            cursor += 1;
        }
        if *tokens.get(cursor)? == b"esac" {
            return Some((cursor, selected));
        }
        let mut matched = false;
        loop {
            let token = *tokens.get(cursor)?;
            let pattern = token.strip_prefix(b"(").unwrap_or(token);
            if let Some(pattern) = pattern.strip_suffix(b")") {
                matched |= pattern_matches(pattern, value);
                cursor += 1;
                break;
            }
            matched |= pattern_matches(pattern, value);
            if tokens.get(cursor + 1) != Some(&b"|".as_slice()) {
                return None;
            }
            cursor += 2;
        }
        let start = cursor;
        let mut nested = 0;
        loop {
            match *tokens.get(cursor)? {
                b"case" => nested += 1,
                b"esac" if nested > 0 => nested -= 1,
                b"esac" | b";;" if nested == 0 => break,
                _ => {}
            }
            cursor += 1;
        }
        if matched && selected.is_none() {
            selected = Some(start..cursor);
        }
        if tokens[cursor] == b"esac" {
            return Some((cursor, selected));
        }
        cursor += 1;
    }
}
