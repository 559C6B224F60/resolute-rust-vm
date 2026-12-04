// SPDX-License-Identifier: MIT
//! Pure-Rust `#![no_std]` ERE/BRE/Fixed-string regex engine with capture groups (`\1`..`\9`).

#[derive(Clone, Copy)]
enum Atom {
    Literal(u8),
    Any,
    Class { idx: u8, neg: bool },
    AnchorStart,
    AnchorEnd,
    WordBound,
    GroupStart(u8),
    GroupEnd(u8),
}

#[derive(Clone, Copy)]
struct Node {
    atom: Atom,
    min: u16,
    max: u16, // u16::MAX = unbounded
}

const MAX_NODES: usize = 128;
const MAX_BRANCHES: usize = 16;
const MAX_CLASSES: usize = 16;

#[derive(Clone, Copy)]
struct Branch {
    start: u16,
    len: u16,
}

pub struct Regex {
    nodes: [Node; MAX_NODES],
    branches: [Branch; MAX_BRANCHES],
    n_branches: usize,
    classes: [[u8; 32]; MAX_CLASSES],
    n_classes: usize,
    icase: bool,
    word: bool,
    fixed: bool,
    raw: [u8; 256],
    raw_len: usize,
}

#[derive(Clone, Copy)]
pub struct Match {
    pub start: usize,
    pub end: usize,
    pub groups: [(usize, usize); 10],
}

impl Match {
    const fn empty() -> Self {
        Self { start: 0, end: 0, groups: [(usize::MAX, usize::MAX); 10] }
    }
}

fn is_word_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn eq_byte(a: u8, b: u8, icase: bool) -> bool {
    if icase { a.to_ascii_lowercase() == b.to_ascii_lowercase() } else { a == b }
}

impl Regex {
    fn add_class(&mut self, bits: [u8; 32]) -> Option<u8> {
        if self.n_classes >= MAX_CLASSES {
            return None;
        }
        let idx = self.n_classes as u8;
        self.classes[self.n_classes] = bits;
        self.n_classes += 1;
        Some(idx)
    }

    pub fn compile(pat: &[u8], ere: bool, icase: bool, word: bool, fixed: bool) -> Option<Self> {
        let mut r = Self {
            nodes: [Node { atom: Atom::Any, min: 1, max: 1 }; MAX_NODES],
            branches: [Branch { start: 0, len: 0 }; MAX_BRANCHES],
            n_branches: 0,
            classes: [[0; 32]; MAX_CLASSES],
            n_classes: 0,
            icase,
            word,
            fixed,
            raw: [0; 256],
            raw_len: pat.len().min(256),
        };
        r.raw[..r.raw_len].copy_from_slice(&pat[..r.raw_len]);
        if fixed {
            return Some(r);
        }
        let mut n_nodes = 0usize;
        let mut br_start = 0usize;
        let mut i = 0usize;
        let mut next_grp = 1u8;
        let mut grp_stack = [0u8; 16];
        let mut grp_sp = 0usize;

        while i < pat.len() {
            if n_nodes + 4 >= MAX_NODES {
                return None;
            }
            let c = pat[i];
            // Alternation '|' (ERE) or '\|' (BRE)
            if (ere && c == b'|') || (!ere && c == b'\\' && pat.get(i + 1) == Some(&b'|')) {
                if r.n_branches >= MAX_BRANCHES { return None; }
                r.branches[r.n_branches] = Branch { start: br_start as u16, len: (n_nodes - br_start) as u16 };
                r.n_branches += 1;
                br_start = n_nodes;
                i += if ere { 1 } else { 2 };
                continue;
            }
            // Group open '(' (ERE) or '\(' (BRE)
            if (ere && c == b'(') || (!ere && c == b'\\' && pat.get(i + 1) == Some(&b'(')) {
                let g = next_grp;
                if next_grp < 10 { next_grp += 1; }
                if grp_sp < grp_stack.len() { grp_stack[grp_sp] = g; grp_sp += 1; }
                r.nodes[n_nodes] = Node { atom: Atom::GroupStart(g), min: 1, max: 1 };
                n_nodes += 1;
                i += if ere { 1 } else { 2 };
                continue;
            }
            // Group close ')' (ERE) or '\)' (BRE)
            if (ere && c == b')') || (!ere && c == b'\\' && pat.get(i + 1) == Some(&b')')) {
                let g = if grp_sp > 0 { grp_sp -= 1; grp_stack[grp_sp] } else { 0 };
                r.nodes[n_nodes] = Node { atom: Atom::GroupEnd(g), min: 1, max: 1 };
                n_nodes += 1;
                i += if ere { 1 } else { 2 };
                continue;
            }

            let atom = if c == b'^' && (i == 0 || pat[i - 1] == b'|') {
                i += 1;
                Atom::AnchorStart
            } else if c == b'$' && (i + 1 == pat.len() || pat[i + 1] == b'|') {
                i += 1;
                Atom::AnchorEnd
            } else if c == b'.' {
                i += 1;
                Atom::Any
            } else if c == b'[' {
                i += 1;
                let mut neg = false;
                if i < pat.len() && pat[i] == b'^' {
                    neg = true;
                    i += 1;
                }
                let mut bits = [0u8; 32];
                let set_bit = |bits: &mut [u8; 32], ch: u8| {
                    bits[(ch >> 3) as usize] |= 1 << (ch & 7);
                    if icase {
                        let lo = ch.to_ascii_lowercase();
                        let up = ch.to_ascii_uppercase();
                        bits[(lo >> 3) as usize] |= 1 << (lo & 7);
                        bits[(up >> 3) as usize] |= 1 << (up & 7);
                    }
                };
                let mut first_in_cls = true;
                while i < pat.len() && (pat[i] != b']' || first_in_cls) {
                    first_in_cls = false;
                    if pat[i..].starts_with(b"[:space:]") {
                        for &ch in b" \t\r\n\x0b\x0c" { set_bit(&mut bits, ch); }
                        i += 9;
                    } else if pat[i..].starts_with(b"[:digit:]") {
                        for ch in b'0'..=b'9' { set_bit(&mut bits, ch); }
                        i += 9;
                    } else if pat[i..].starts_with(b"[:alpha:]") {
                        for ch in b'a'..=b'z' { set_bit(&mut bits, ch); }
                        for ch in b'A'..=b'Z' { set_bit(&mut bits, ch); }
                        i += 9;
                    } else if pat[i..].starts_with(b"[:alnum:]") {
                        for ch in b'0'..=b'9' { set_bit(&mut bits, ch); }
                        for ch in b'a'..=b'z' { set_bit(&mut bits, ch); }
                        for ch in b'A'..=b'Z' { set_bit(&mut bits, ch); }
                        i += 9;
                    } else if i + 2 < pat.len() && pat[i + 1] == b'-' && pat[i + 2] != b']' {
                        let lo = pat[i];
                        let hi = pat[i + 2];
                        for ch in lo..=hi { set_bit(&mut bits, ch); }
                        i += 3;
                    } else {
                        set_bit(&mut bits, pat[i]);
                        i += 1;
                    }
                }
                if i < pat.len() && pat[i] == b']' { i += 1; } else { return None; }
                let idx = r.add_class(bits)?;
                Atom::Class { idx, neg }
            } else if c == b'\\' && i + 1 < pat.len() {
                let esc = pat[i + 1];
                i += 2;
                match esc {
                    b'b' | b'<' | b'>' => Atom::WordBound,
                    b's' => {
                        let mut bits = [0u8; 32];
                        for &ch in b" \t\r\n" { bits[(ch >> 3) as usize] |= 1 << (ch & 7); }
                        let idx = r.add_class(bits)?;
                        Atom::Class { idx, neg: false }
                    }
                    b'd' => {
                        let mut bits = [0u8; 32];
                        for ch in b'0'..=b'9' { bits[(ch >> 3) as usize] |= 1 << (ch & 7); }
                        let idx = r.add_class(bits)?;
                        Atom::Class { idx, neg: false }
                    }
                    b'w' => {
                        let mut bits = [0u8; 32];
                        for ch in b'0'..=b'9' { bits[(ch >> 3) as usize] |= 1 << (ch & 7); }
                        for ch in b'a'..=b'z' { bits[(ch >> 3) as usize] |= 1 << (ch & 7); }
                        for ch in b'A'..=b'Z' { bits[(ch >> 3) as usize] |= 1 << (ch & 7); }
                        bits[(b'_' >> 3) as usize] |= 1 << (b'_' & 7);
                        let idx = r.add_class(bits)?;
                        Atom::Class { idx, neg: false }
                    }
                    b't' => Atom::Literal(b'\t'),
                    b'n' => Atom::Literal(b'\n'),
                    _ => Atom::Literal(esc),
                }
            } else {
                i += 1;
                Atom::Literal(c)
            };

            // Quantifier
            let (mut min, mut max) = (1u16, 1u16);
            if i < pat.len() && !matches!(atom, Atom::AnchorStart | Atom::AnchorEnd | Atom::WordBound) {
                if pat[i] == b'*' {
                    min = 0; max = u16::MAX; i += 1;
                } else if (ere && pat[i] == b'+') || (!ere && pat[i..].starts_with(b"\\+")) {
                    min = 1; max = u16::MAX; i += if ere { 1 } else { 2 };
                } else if (ere && pat[i] == b'?') || (!ere && pat[i..].starts_with(b"\\?")) {
                    min = 0; max = 1; i += if ere { 1 } else { 2 };
                } else if (ere && pat[i] == b'{') || (!ere && pat[i..].starts_with(b"\\{")) {
                    let close = if ere { b"}" as &[u8] } else { b"\\}" };
                    if let Some(rel_end) = pat[i..].windows(close.len()).position(|w| w == close) {
                        let inner = &pat[i + (if ere { 1 } else { 2 })..i + rel_end];
                        if let Some((qmin, qmax)) = parse_brace_quant(inner) {
                            min = qmin; max = qmax;
                            i += rel_end + close.len();
                        }
                    }
                }
            }
            r.nodes[n_nodes] = Node { atom, min, max };
            n_nodes += 1;
        }
        if r.n_branches >= MAX_BRANCHES { return None; }
        r.branches[r.n_branches] = Branch { start: br_start as u16, len: (n_nodes - br_start) as u16 };
        r.n_branches += 1;
        Some(r)
    }

    pub fn find(&self, hay: &[u8], start_at: usize) -> Option<Match> {
        if self.fixed {
            if self.raw_len == 0 {
                let mut m = Match::empty();
                m.start = start_at.min(hay.len());
                m.end = m.start;
                return Some(m);
            }
            for pos in start_at..=hay.len().saturating_sub(self.raw_len) {
                let slice = &hay[pos..pos + self.raw_len];
                let ok = slice.iter().zip(self.raw[..self.raw_len].iter()).all(|(&a, &b)| eq_byte(a, b, self.icase));
                if ok && (!self.word || check_word_bounds(hay, pos, pos + self.raw_len)) {
                    let mut m = Match::empty();
                    m.start = pos;
                    m.end = pos + self.raw_len;
                    m.groups[0] = (m.start, m.end);
                    return Some(m);
                }
            }
            return None;
        }
        for pos in start_at..=hay.len() {
            for b in 0..self.n_branches {
                let br = self.branches[b];
                let nodes = &self.nodes[br.start as usize..(br.start + br.len) as usize];
                let mut m = Match::empty();
                m.start = pos;
                if let Some(end) = self.match_nodes(nodes, hay, pos, &mut m.groups) {
                    if !self.word || check_word_bounds(hay, pos, end) {
                        m.end = end;
                        m.groups[0] = (pos, end);
                        return Some(m);
                    }
                }
            }
        }
        None
    }

    pub fn is_match(&self, hay: &[u8]) -> bool {
        self.find(hay, 0).is_some()
    }

    fn match_nodes(&self, nodes: &[Node], hay: &[u8], pos: usize, groups: &mut [(usize, usize); 10]) -> Option<usize> {
        if nodes.is_empty() {
            return Some(pos);
        }
        let n = &nodes[0];
        let rest = &nodes[1..];
        match n.atom {
            Atom::AnchorStart => if pos == 0 { self.match_nodes(rest, hay, pos, groups) } else { None },
            Atom::AnchorEnd => if pos == hay.len() { self.match_nodes(rest, hay, pos, groups) } else { None },
            Atom::WordBound => {
                let left = pos > 0 && is_word_char(hay[pos - 1]);
                let right = pos < hay.len() && is_word_char(hay[pos]);
                if left != right { self.match_nodes(rest, hay, pos, groups) } else { None }
            }
            Atom::GroupStart(g) => {
                let prev = groups[g as usize];
                groups[g as usize].0 = pos;
                if let Some(res) = self.match_nodes(rest, hay, pos, groups) {
                    Some(res)
                } else {
                    groups[g as usize] = prev;
                    None
                }
            }
            Atom::GroupEnd(g) => {
                let prev = groups[g as usize];
                groups[g as usize].1 = pos;
                if let Some(res) = self.match_nodes(rest, hay, pos, groups) {
                    Some(res)
                } else {
                    groups[g as usize] = prev;
                    None
                }
            }
            _ => {
                let mut max_rep = 0usize;
                let mut cur = pos;
                while max_rep < n.max as usize && cur < hay.len() && self.atom_matches(&n.atom, hay[cur]) {
                    max_rep += 1;
                    cur += 1;
                }
                let min_rep = n.min as usize;
                if max_rep < min_rep {
                    return None;
                }
                for rep in (min_rep..=max_rep).rev() {
                    let saved = *groups;
                    if let Some(end) = self.match_nodes(rest, hay, pos + rep, groups) {
                        return Some(end);
                    }
                    *groups = saved;
                }
                None
            }
        }
    }

    fn atom_matches(&self, atom: &Atom, b: u8) -> bool {
        match *atom {
            Atom::Literal(c) => eq_byte(b, c, self.icase),
            Atom::Any => b != b'\n',
            Atom::Class { idx, neg } => {
                let bits = &self.classes[idx as usize];
                let has = (bits[(b >> 3) as usize] >> (b & 7)) & 1 != 0;
                if neg { !has } else { has }
            }
            _ => false,
        }
    }
}

fn check_word_bounds(hay: &[u8], start: usize, end: usize) -> bool {
    let left_ok = start == 0 || !is_word_char(hay[start - 1]);
    let right_ok = end >= hay.len() || !is_word_char(hay[end]);
    left_ok && right_ok
}

fn parse_brace_quant(s: &[u8]) -> Option<(u16, u16)> {
    let parse_u16 = |b: &[u8]| -> Option<u16> {
        if b.is_empty() { return None; }
        let mut v = 0u16;
        for &ch in b {
            if !ch.is_ascii_digit() { return None; }
            v = v.checked_mul(10)?.checked_add((ch - b'0') as u16)?;
        }
        Some(v)
    };
    if let Some(comma) = s.iter().position(|&b| b == b',') {
        let lo = parse_u16(&s[..comma])?;
        let hi = if comma + 1 == s.len() { u16::MAX } else { parse_u16(&s[comma + 1..])? };
        Some((lo, hi))
    } else {
        let v = parse_u16(s)?;
        Some((v, v))
    }
}
