// SPDX-License-Identifier: MIT
use core::cmp::Ordering;

pub struct Version<'a> {
    pub epoch: u32,
    pub upstream: &'a [u8],
    pub revision: &'a [u8],
}

impl<'a> Version<'a> {
    pub fn parse(s: &'a [u8]) -> Option<Self> {
        let (epoch, rest) = match s.iter().position(|&c| c == b':') {
            Some(i) => {
                let digits = &s[..i];
                if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
                    return None;
                }
                let n = digits.iter().try_fold(0u32, |v, &c| {
                    v.checked_mul(10)?.checked_add((c - b'0') as u32)
                })?;
                if n > i32::MAX as u32 {
                    return None;
                }
                (n, &s[i + 1..])
            }
            None => (0, s),
        };
        let (upstream, revision) = match rest.iter().rposition(|&c| c == b'-') {
            Some(i) if i + 1 < rest.len() => (&rest[..i], &rest[i + 1..]),
            Some(_) => return None,
            None => (rest, &b"0"[..]),
        };
        if !upstream.first()?.is_ascii_digit() {
            return None;
        }
        let common = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'+' | b'~');
        if !upstream
            .iter()
            .all(|&c| common(c) || matches!(c, b'-' | b':'))
            || !revision.iter().all(|&c| common(c))
        {
            return None;
        }
        Some(Self {
            epoch,
            upstream,
            revision,
        })
    }

    pub fn compare(&self, other: &Self) -> Ordering {
        self.epoch
            .cmp(&other.epoch)
            .then_with(|| part(self.upstream, other.upstream))
            .then_with(|| part(self.revision, other.revision))
    }
}

fn rank(c: Option<&u8>) -> i16 {
    match c.copied() {
        Some(b'~') => -1,
        None => 0,
        Some(c) if c.is_ascii_digit() => 0,
        Some(c) if c.is_ascii_alphabetic() => c as i16,
        Some(c) => 256 + c as i16,
    }
}

fn part(mut a: &[u8], mut b: &[u8]) -> Ordering {
    while !a.is_empty() || !b.is_empty() {
        while a.first().is_some_and(|c| !c.is_ascii_digit())
            || b.first().is_some_and(|c| !c.is_ascii_digit())
        {
            let order = rank(a.first()).cmp(&rank(b.first()));
            if order != Ordering::Equal {
                return order;
            }
            a = &a[1..];
            b = &b[1..];
        }
        let number = |s: &[u8]| s.iter().take_while(|c| c.is_ascii_digit()).count();
        let (num_a, rest_a) = a.split_at(number(a));
        let (num_b, rest_b) = b.split_at(number(b));
        fn significant(s: &[u8]) -> &[u8] {
            &s[s.iter().take_while(|&&c| c == b'0').count()..]
        }
        let (x, y) = (significant(num_a), significant(num_b));
        let order = x.len().cmp(&y.len()).then_with(|| x.cmp(y));
        if order != Ordering::Equal {
            return order;
        }
        a = rest_a;
        b = rest_b;
    }
    Ordering::Equal
}

pub fn cmp_str(a: &[u8], b: &[u8]) -> Option<Ordering> {
    Some(Version::parse(a)?.compare(&Version::parse(b)?))
}
