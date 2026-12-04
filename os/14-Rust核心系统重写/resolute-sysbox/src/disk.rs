// SPDX-License-Identifier: MIT
use alloc::{collections::BTreeSet, vec::Vec};
use resolute_os_rt::{
    FsStat, Stat, O_CREAT, O_DIRECTORY, O_RDONLY, O_TRUNC, O_WRONLY,
    S_IFDIR, S_IFLNK, S_IFMT, report_io_error, sys_close, sys_getcwd, sys_getdents64, sys_open, sys_read,
    sys_readlink, sys_stat, sys_statfs, write_all, write_str, write_u64,
};

struct File(usize);

impl File {
    fn open(path: &[u8], flags: usize, mode: usize) -> Option<Self> {
        Self::try_open(path, flags, mode).ok()
    }

    fn try_open(path: &[u8], flags: usize, mode: usize) -> Result<Self, isize> {
        let fd = sys_open(path, flags, mode);
        usize::try_from(fd).map(Self).map_err(|_| fd)
    }
}

impl Drop for File {
    fn drop(&mut self) {
        sys_close(self.0);
    }
}

fn fail(tool: &[u8]) -> usize {
    write_str(2, tool);
    write_str(2, b": invalid arguments or filesystem operation failed\n");
    1
}

fn size(argument: &[u8]) -> Option<usize> {
    let (digits, multiplier) = match argument.last()? {
        b'K' | b'k' => (&argument[..argument.len() - 1], 1024),
        b'M' => (&argument[..argument.len() - 1], 1024 * 1024),
        b'G' => (&argument[..argument.len() - 1], 1024 * 1024 * 1024),
        _ => (argument, 1),
    };
    core::str::from_utf8(digits).ok()?.parse::<usize>().ok()?.checked_mul(multiplier)
}

pub fn dd(args: &[&[u8]]) -> usize {
    let (mut input, mut output, mut block_size, mut count) = (None, None, 512, usize::MAX);
    for &argument in args {
        let Some(eq) = argument.iter().position(|&b| b == b'=') else { return fail(b"dd") };
        let value = &argument[eq + 1..];
        match &argument[..eq] {
            b"if" => input = Some(value),
            b"of" => output = Some(value),
            b"bs" => match size(value) {
                Some(n) if n != 0 && n <= 1024 * 1024 => block_size = n,
                _ => return fail(b"dd"),
            },
            b"count" => match size(value) {
                Some(n) => count = n,
                None => return fail(b"dd"),
            },
            _ => return fail(b"dd"),
        }
    }
    let source = match input {
        Some(path) => match File::try_open(path, O_RDONLY, 0) {
            Ok(source) => Some(source),
            Err(error) => {
                report_io_error(b"dd", path, error);
                return 1;
            }
        },
        None => None,
    };
    if let (Some(from), Some(to)) = (input, output) {
        let mut src = Stat::default();
        let mut dst = Stat::default();
        if sys_stat(from, &mut src, false) == 0 && sys_stat(to, &mut dst, false) == 0
            && src.st_ino == dst.st_ino && src.st_dev == dst.st_dev
        {
            return fail(b"dd");
        }
    }
    let destination = match output {
        Some(path) => match File::try_open(path, O_WRONLY | O_CREAT | O_TRUNC, 0o666) {
            Ok(destination) => Some(destination),
            Err(error) => {
                report_io_error(b"dd", path, error);
                return 1;
            }
        },
        None => None,
    };
    let src = source.as_ref().map_or(0, |file| file.0);
    let dst = destination.as_ref().map_or(1, |file| file.0);
    let mut block = alloc::vec![0; block_size];
    let mut transferred = 0usize;
    while transferred < count {
        match sys_read(src, &mut block) {
            0 => break,
            -4 => continue,
            n if n > 0 => {
                let error = write_all(dst, &block[..n as usize]);
                if error < 0 {
                    report_io_error(b"dd", output.unwrap_or(b"standard output"), error);
                    return 1;
                }
                transferred += 1;
            }
            error => {
                report_io_error(b"dd", input.unwrap_or(b"standard input"), error);
                return 1;
            }
        }
    }
    0
}

pub fn df(args: &[&[u8]]) -> usize {
    let paths = if args.is_empty() { &[b"/".as_slice()][..] } else { args };
    write_str(1, b"Filesystem   1K-blocks   Used   Available\n");
    for &path in paths {
        let mut stat = FsStat::default();
        if sys_statfs(path, &mut stat) < 0 { return fail(b"df"); }
        let units = stat.fragment_size.max(stat.block_size).max(1) as u64;
        write_str(1, path);
        for blocks in [stat.blocks, stat.blocks.saturating_sub(stat.blocks_free), stat.blocks_available] {
            write_str(1, b"   ");
            write_u64(1, blocks.saturating_mul(units) / 1024);
        }
        write_str(1, b"\n");
    }
    0
}

fn disk_usage(path: &mut Vec<u8>, seen: &mut BTreeSet<(u64, u64)>, depth: usize) -> Option<u64> {
    let mut stat = Stat::default();
    if sys_stat(path, &mut stat, true) < 0 || depth >= 48 {
        return None;
    }
    let blocks = stat.st_blocks.max(0) as u64;
    if stat.st_mode & S_IFMT != S_IFDIR {
        return Some(if stat.st_nlink > 1 && !seen.insert((stat.st_dev, stat.st_ino)) { 0 } else { blocks });
    }
    let dir = File::open(path, O_RDONLY | O_DIRECTORY, 0)?;
    let mut total = blocks;
    let mut buf = [0u8; 1024];
    loop {
        let length = usize::try_from(sys_getdents64(dir.0, &mut buf)).ok()?;
        if length == 0 { break; }
        let mut records = &buf[..length];
        while !records.is_empty() {
            let len = u16::from_ne_bytes(records.get(16..18)?.try_into().ok()?) as usize;
            let name = records.get(19..len)?;
            let name = &name[..name.iter().position(|&b| b == 0)?];
            if !matches!(name, b"." | b"..") {
                let old_len = path.len();
                if old_len + name.len() + 1 > 4095 { return None; }
                if !path.ends_with(b"/") { path.push(b'/'); }
                path.extend_from_slice(name);
                let child = disk_usage(path, seen, depth + 1);
                path.truncate(old_len);
                total = total.checked_add(child?)?;
            }
            records = &records[len..];
        }
    }
    Some(total)
}

pub fn du(args: &[&[u8]]) -> usize {
    let paths = match args {
        [b"-s", paths @ ..] => paths,
        paths => paths,
    };
    let paths = if paths.is_empty() { &[b".".as_slice()][..] } else { paths };
    let mut seen = BTreeSet::new();
    for &path in paths {
        let Some(blocks) = disk_usage(&mut path.to_vec(), &mut seen, 0) else { return fail(b"du") };
        write_u64(1, blocks.div_ceil(2));
        write_str(1, b"\t");
        write_str(1, path);
        write_str(1, b"\n");
    }
    0
}

fn parent(path: &mut Vec<u8>) {
    let end = path.iter().rposition(|&b| b == b'/').unwrap_or(0).max(1);
    path.truncate(end);
}

fn canonical(path: &[u8]) -> Option<Vec<u8>> {
    if path.is_empty() { return None; }
    let mut resolved = if path.starts_with(b"/") {
        b"/".to_vec()
    } else {
        let mut cwd = [0u8; 4096];
        let len = usize::try_from(sys_getcwd(&mut cwd)).ok()?;
        cwd.get(..len)?.strip_suffix(b"\0")?.to_vec()
    };
    let mut pending = path.to_vec();
    let mut links = 0;
    let mut target = [0u8; 4096];
    while !pending.is_empty() {
        let end = pending.iter().position(|&b| b == b'/').unwrap_or(pending.len());
        let component = &pending[..end];
        let rest = &pending[end..];
        match component {
            b"" | b"." => {}
            b".." => parent(&mut resolved),
            _ => {
                if !resolved.ends_with(b"/") { resolved.push(b'/'); }
                resolved.extend_from_slice(component);
                if resolved.len() >= 4096 { return None; }
                let mut stat = Stat::default();
                if sys_stat(&resolved, &mut stat, true) < 0 { return None; }
                let kind = stat.st_mode & S_IFMT;
                if kind == S_IFLNK {
                    links += 1;
                    if links > 40 { return None; }
                    let len = usize::try_from(sys_readlink(&resolved, &mut target)).ok()?;
                    if len == 0 || len + rest.len() >= target.len() { return None; }
                    parent(&mut resolved);
                    if target[0] == b'/' { resolved.truncate(1); }
                    let mut next = target[..len].to_vec();
                    next.extend_from_slice(rest);
                    pending = next;
                    continue;
                }
                if !rest.is_empty() && kind != S_IFDIR { return None; }
            }
        }
        pending.drain(..end + usize::from(end < pending.len()));
    }
    Some(resolved)
}

pub fn realpath(args: &[&[u8]]) -> usize {
    if args.is_empty() { return fail(b"realpath"); }
    for path in args {
        let Some(target) = canonical(path) else { return fail(b"realpath") };
        write_str(1, &target);
        write_str(1, b"\n");
    }
    0
}
