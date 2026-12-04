// SPDX-License-Identifier: MIT
//! Small terminal utilities shared by the two guest architectures.
use alloc::vec::Vec;
use core::{cmp::Ordering, str};
use resolute_nostd_core::{MmapVec, read_fd_all, read_path_all};
use resolute_os_rt::{
    O_APPEND, O_CREAT, O_TRUNC, O_WRONLY, Stat, sys_close, sys_open, sys_read, sys_readlink,
    sys_stat, write_all, write_i64, write_str, write_u64,
};

const INPUT_LIMIT: usize = 512 * 1024;
const MAX_SORT_LINES: usize = 32 * 1024;

fn input(path: &[u8]) -> Option<MmapVec> {
    if path == b"-" {
        read_fd_all(0, INPUT_LIMIT)
    } else {
        read_path_all(path, INPUT_LIMIT)
    }
}

fn lines(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    data.split_inclusive(|&b| b == b'\n').map(|line| line.strip_suffix(b"\n").unwrap_or(line))
}

fn line(text: &[u8]) {
    write_str(1, text);
    write_str(1, b"\n");
}

fn invalid(tool: &[u8]) -> usize {
    write_str(2, tool);
    write_str(2, b": invalid arguments or input unavailable\n");
    2
}

fn integer(data: &[u8]) -> Option<i64> {
    str::from_utf8(data).ok()?.parse().ok()
}

fn natural(data: &[u8]) -> Option<usize> {
    str::from_utf8(data).ok()?.parse().ok()
}

pub fn sort(mut args: &[&[u8]]) -> usize {
    let (mut reverse, mut numeric, mut unique) = (false, false, false);
    while let Some((&flag, rest)) = args.split_first() {
        if flag == b"--" {
            args = rest;
            break;
        }
        if flag == b"-" || !flag.starts_with(b"-") {
            break;
        }
        for option in &flag[1..] {
            match option {
                b'r' => reverse = true,
                b'n' => numeric = true,
                b'u' => unique = true,
                _ => return invalid(b"sort"),
            }
        }
        args = rest;
    }
    let files = if args.is_empty() { &[b"-".as_slice()][..] } else { args };
    let mut data = MmapVec::empty();
    for &name in files {
        let Some(source) = input(name) else { return invalid(b"sort") };
        let bytes = source.as_slice();
        if bytes.is_empty() {
            continue;
        }
        if data.len() + bytes.len() >= INPUT_LIMIT || !data.extend_from_slice(bytes)
            || (!bytes.ends_with(b"\n") && !data.push(b'\n'))
        {
            return invalid(b"sort");
        }
    }
    let count = lines(data.as_slice()).count();
    if count > MAX_SORT_LINES {
        return invalid(b"sort");
    }
    let mut values: Vec<_> = lines(data.as_slice()).collect();
    let numerical = |entry: &[u8]| {
        str::from_utf8(entry).ok().and_then(|entry| entry.trim_ascii().parse::<f64>().ok())
            .filter(|value| value.is_finite()).unwrap_or(0.0)
    };
    let cmp = |a: &[u8], b: &[u8]| {
        let ordering = if numeric {
            numerical(a).partial_cmp(&numerical(b)).unwrap_or(Ordering::Equal)
        } else {
            a.cmp(b)
        };
        if reverse { ordering.reverse() } else { ordering }
    };
    values.sort_unstable_by(|a, b| cmp(a, b).then_with(|| a.cmp(b)));
    for (index, value) in values.iter().enumerate() {
        if !unique || index == 0 || cmp(values[index - 1], value) != Ordering::Equal {
            line(value);
        }
    }
    0
}

pub fn uniq(mut args: &[&[u8]]) -> usize {
    let (mut counts, mut duplicates, mut singles) = (false, false, false);
    while let Some((&flag, rest)) = args.split_first() {
        match flag {
            b"-c" => counts = true,
            b"-d" => duplicates = true,
            b"-u" => singles = true,
            b"--" => {
                args = rest;
                break;
            }
            b"-" => break,
            _ if flag.starts_with(b"-") => return invalid(b"uniq"),
            _ => break,
        }
        args = rest;
    }
    if args.len() > 1 || (duplicates && singles) {
        return invalid(b"uniq");
    }
    let Some(data) = input(args.first().copied().unwrap_or(b"-")) else { return invalid(b"uniq") };
    let mut rows = lines(data.as_slice()).peekable();
    while let Some(value) = rows.next() {
        let mut count = 1;
        while rows.next_if_eq(&value).is_some() {
            count += 1;
        }
        if (duplicates && count == 1) || (singles && count > 1) {
            continue;
        }
        if counts {
            write_u64(1, count as u64);
            write_str(1, b" ");
        }
        line(value);
    }
    0
}

pub fn cut(mut args: &[&[u8]]) -> usize {
    let mut fields = false;
    let mut ranges = &b""[..];
    let mut delimiter = b'\t';
    let mut only_delimited = false;
    while let Some((&flag, tail)) = args.split_first() {
        if flag == b"--" {
            args = tail;
            break;
        }
        if flag == b"-s" {
            only_delimited = true;
            args = tail;
            continue;
        }
        if flag.len() < 2 || !flag.starts_with(b"-") {
            break;
        }
        let (value, tail) = if flag.len() > 2 {
            (&flag[2..], tail)
        } else {
            let Some((&value, tail)) = tail.split_first() else { return invalid(b"cut") };
            (value, tail)
        };
        match flag[1] {
            b'd' if value.len() == 1 => delimiter = value[0],
            b'f' if ranges.is_empty() => { fields = true; ranges = value; }
            b'b' | b'c' if ranges.is_empty() => ranges = value,
            _ => return invalid(b"cut"),
        }
        args = tail;
    }
    let mut selected = Vec::new();
    for range in ranges.split(|&b| b == b',') {
        let (start, end) = if let Some(dash) = range.iter().position(|&b| b == b'-') {
            let (first, last) = (&range[..dash], &range[dash + 1..]);
            (if first.is_empty() { Some(1) } else { natural(first) },
             if last.is_empty() { Some(usize::MAX) } else { natural(last) })
        } else {
            (natural(range), natural(range))
        };
        match (start, end) {
            (Some(first), Some(last)) if first != 0 && first <= last => selected.push(first..=last),
            _ => return invalid(b"cut"),
        }
    }
    let files = if args.is_empty() { &[b"-".as_slice()][..] } else { args };
    let wanted = |index: usize| selected.iter().any(|range| range.contains(&(index + 1)));
    for &name in files {
        let Some(data) = input(name) else { return invalid(b"cut") };
        for row in lines(data.as_slice()) {
            if !fields {
                for (index, byte) in row.iter().enumerate() {
                    if wanted(index) { write_str(1, core::slice::from_ref(byte)); }
                }
            } else if row.contains(&delimiter) {
                let mut emitted = false;
                for (index, field) in row.split(|&b| b == delimiter).enumerate() {
                    if wanted(index) {
                        if emitted { write_str(1, &[delimiter]); }
                        write_str(1, field);
                        emitted = true;
                    }
                }
            } else if only_delimited {
                continue;
            } else {
                write_str(1, row);
            }
            write_str(1, b"\n");
        }
    }
    0
}

fn characters(mut chars: &[u8]) -> Option<Vec<u8>> {
    let mut result = Vec::new();
    while let Some((&first, rest)) = chars.split_first() {
        if let [b'-', last, rest @ ..] = rest {
            if first > *last { return None; }
            result.extend(first..=*last);
            chars = rest;
        } else {
            result.push(first);
            chars = rest;
        }
        if result.len() > 1024 {
            return None;
        }
    }
    Some(result)
}

pub fn tr(args: &[&[u8]]) -> usize {
    let (delete, left, right) = match args {
        [b"-d", left] => (true, *left, b"".as_slice()),
        [left, right] => (false, *left, *right),
        _ => return invalid(b"tr"),
    };
    let (Some(left), Some(right)) = (characters(left), characters(right)) else { return invalid(b"tr") };
    if !delete && right.is_empty() {
        return invalid(b"tr");
    }
    let mut map = core::array::from_fn::<_, 256, _>(|i| Some(i as u8));
    for (index, &byte) in left.iter().enumerate() {
        map[byte as usize] = if delete { None } else { right.get(index).or_else(|| right.last()).copied() };
    }
    let (mut source, mut out) = ([0u8; 4096], [0u8; 4096]);
    loop {
        match sys_read(0, &mut source) {
            0 => return 0,
            -4 => continue,
            n if n > 0 => {
                let mut used = 0;
                for &byte in &source[..n as usize] {
                    if let Some(value) = map[byte as usize] {
                        out[used] = value;
                        used += 1;
                    }
                }
                if write_all(1, &out[..used]) < 0 { return 1; }
            }
            _ => return 1,
        }
    }
}

pub fn tee(args: &[&[u8]]) -> usize {
    let (append, files) = if let [b"-a", files @ ..] = args { (true, files) } else { (false, args) };
    let flags = O_WRONLY | O_CREAT | if append { O_APPEND } else { O_TRUNC };
    let mut descriptors = Vec::new();
    let mut failed = false;
    for path in files {
        let fd = sys_open(path, flags, 0o666);
        if fd < 0 {
            failed = true;
        } else {
            descriptors.push(fd as usize);
        }
    }
    let mut buf = [0; 4096];
    loop {
        let size = match sys_read(0, &mut buf) {
            0 => break,
            -4 => continue,
            size if size > 0 => size as usize,
            _ => { failed = true; break; }
        };
        failed |= write_all(1, &buf[..size]) < 0;
        for &fd in &descriptors {
            failed |= write_all(fd, &buf[..size]) < 0;
        }
    }
    for fd in descriptors {
        failed |= sys_close(fd) < 0;
    }
    usize::from(failed)
}

fn trim_slashes(path: &[u8]) -> &[u8] {
    let end = path.iter().rposition(|&b| b != b'/').map_or(1, |i| i + 1).min(path.len());
    &path[..end]
}

pub fn name(tool: &[u8], args: &[&[u8]]) -> usize {
    match (tool, args) {
        (b"basename", [path] | [path, _]) => {
            let trimmed = trim_slashes(path);
            let base = if trimmed == b"/" { trimmed } else { resolute_os_rt::basename(trimmed) };
            let suffix = args.get(1).copied().unwrap_or_default();
            line(if base == suffix { base } else { base.strip_suffix(suffix).unwrap_or(base) });
        }
        (b"dirname", [path]) => {
            let dir = trim_slashes(path).iter().rposition(|&b| b == b'/')
                .map_or(b".".as_slice(), |index| trim_slashes(&path[..index.max(1)]));
            line(dir);
        }
        _ => return invalid(tool),
    }
    0
}

pub fn seq(args: &[&[u8]]) -> usize {
    let (start, step, end) = match args {
        [end] => (Some(1), Some(1), integer(end)),
        [start, end] => (integer(start), Some(1), integer(end)),
        [start, step, end] => (integer(start), integer(step), integer(end)),
        _ => return invalid(b"seq"),
    };
    let (Some(mut current), Some(step @ (..=-1 | 1..)), Some(end)) = (start, step, end) else {
        return invalid(b"seq");
    };
    while if step > 0 { current <= end } else { current >= end } {
        write_i64(1, current);
        if write_all(1, b"\n") < 0 { return 1; }
        let Some(next) = current.checked_add(step) else { break };
        current = next;
    }
    0
}

pub fn yes(args: &[&[u8]]) -> usize {
    let mut msg = MmapVec::empty();
    if args.is_empty() { msg.push(b'y'); }
    for (index, word) in args.iter().enumerate() {
        if (index != 0 && !msg.push(b' ')) || !msg.extend_from_slice(word) {
            return invalid(b"yes");
        }
    }
    if !msg.push(b'\n') { return invalid(b"yes"); }
    while write_all(1, msg.as_slice()) >= 0 {}
    1
}

pub fn expr(args: &[&[u8]]) -> usize {
    let result: i64 = match args {
        [word] => {
            line(word);
            return usize::from(word.is_empty() || integer(word) == Some(0));
        }
        [b"length", word] => word.len() as i64,
        [a, operator, b] => {
            let compare = match (integer(a), integer(b)) {
                (Some(a), Some(b)) => a.cmp(&b),
                _ => a.cmp(b),
            };
            match *operator {
                b"=" => i64::from(compare == Ordering::Equal),
                b"!=" => i64::from(compare != Ordering::Equal),
                b"<" => i64::from(compare == Ordering::Less),
                b"<=" => i64::from(compare != Ordering::Greater),
                b">" => i64::from(compare == Ordering::Greater),
                b">=" => i64::from(compare != Ordering::Less),
                op => {
                    let (Some(a), Some(b)) = (integer(a), integer(b)) else { return invalid(b"expr") };
                    let result = match op {
                        b"+" => a.checked_add(b),
                        b"-" => a.checked_sub(b),
                        b"*" => a.checked_mul(b),
                        b"/" => a.checked_div(b),
                        b"%" => a.checked_rem(b),
                        _ => None,
                    };
                    let Some(value) = result else { return invalid(b"expr") };
                    value
                }
            }
        }
        _ => return invalid(b"expr"),
    };
    write_i64(1, result);
    write_str(1, b"\n");
    usize::from(result == 0)
}

pub fn stat(args: &[&[u8]]) -> usize {
    let (format, paths) = if let [b"-c", format, paths @ ..] = args {
        (*format, paths)
    } else {
        (b"%n: size=%s bytes, inode=%i".as_slice(), args)
    };
    if paths.is_empty() { return invalid(b"stat"); }
    for path in paths {
        let mut stat = Stat::default();
        if sys_stat(path, &mut stat, true) < 0 { return invalid(b"stat"); }
        let mut bytes = format.iter();
        while let Some(&byte) = bytes.next() {
            if byte != b'%' {
                write_str(1, &[byte]);
                continue;
            }
            match bytes.next() {
                Some(b'n') => write_str(1, path),
                Some(b's') => write_i64(1, stat.st_size),
                Some(b'i') => write_u64(1, stat.st_ino),
                Some(b'u') => write_u64(1, u64::from(stat.st_uid)),
                Some(b'g') => write_u64(1, u64::from(stat.st_gid)),
                Some(b'b') => write_i64(1, stat.st_blocks),
                Some(b'%') => write_str(1, b"%"),
                _ => return invalid(b"stat"),
            }
        }
        write_str(1, b"\n");
    }
    0
}

pub fn readlink(args: &[&[u8]]) -> usize {
    let [path] = args else { return invalid(b"readlink") };
    let mut target = [0u8; 4096];
    let size = sys_readlink(path, &mut target);
    if size < 0 || size as usize >= target.len() { return 1; }
    line(&target[..size as usize]);
    0
}
