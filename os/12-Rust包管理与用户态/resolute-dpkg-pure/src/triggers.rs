// SPDX-License-Identifier: MIT
use resolute_nostd_core::MmapVec;
use resolute_os_rt::{sys_rename, sys_sync, sys_unlink, write_str};

use crate::{
    MmapArena, read_file_exact, stanza_field, trim_ascii_ws,
    transaction::{Database, InfoPath, Lock, Package, write_atomic},
};

const QUEUE: &[u8] = b"/var/lib/dpkg/resolute-triggers";
const PROCESSING: &[u8] = b"/var/lib/dpkg/resolute-triggers-processing";
const LOCK: &[u8] = b"/var/lib/dpkg/resolute-triggers-lock";
const LIMIT: usize = 8 * 1024;

fn name_ok(name: &[u8]) -> bool {
    !name.is_empty() && name.len() <= 200 && name[0].is_ascii_alphanumeric()
        && name.iter().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'_' | b'.'))
}

fn declarations(config: &[u8]) -> impl Iterator<Item = Option<(&[u8], bool)>> {
    config.split(|&byte| byte == b'\n').filter_map(|line| {
        let line = trim_ascii_ws(line.split(|&byte| byte == b'#').next()?);
        if line.is_empty() {
            return None;
        }
        let mut fields = line.split(|byte| byte.is_ascii_whitespace()).filter(|word| !word.is_empty());
        let kind = fields.next()?;
        let parsed = fields.next().filter(|name| name_ok(name) && fields.next().is_none())
            .and_then(|name| match kind {
                b"interest-noawait" => Some((name, false)),
                b"activate-noawait" => Some((name, true)),
                _ => None,
            });
        Some(parsed)
    })
}

pub fn valid_config(config: &[u8]) -> bool {
    config.len() <= LIMIT && declarations(config).all(|entry| entry.is_some())
}

fn collect_file(path: &[u8], storage: &mut MmapArena) -> Option<usize> {
    match read_file_exact(path, storage.slice_mut()) {
        Ok(len) => Some(len),
        Err(-2) => Some(0),
        Err(_) => None,
    }
}

fn enqueue(name: &[u8]) -> Option<()> {
    if !name_ok(name) {
        return None;
    }
    let _lock = Lock::exclusive(LOCK)?;
    let mut arena = MmapArena::new(LIMIT)?;
    let len = collect_file(QUEUE, &mut arena)?;
    let old = arena.as_slice(len);
    if old.split(|&byte| byte == b'\n').any(|pending| name == pending) {
        return Some(());
    }
    let mut new = MmapVec::empty();
    if len + name.len() + 1 > LIMIT || !new.extend_from_slice(old)
        || !new.extend_from_slice(name) || !new.push(b'\n')
    {
        return None;
    }
    write_atomic(QUEUE, new.as_slice(), 0o644)?;
    (sys_sync() == 0).then_some(())
}

pub fn command(args: &[&[u8]]) -> i32 {
    match args {
        [b"--check-supported"] => 0,
        [name] | [b"--no-await", name] if enqueue(name).is_some() => 0,
        _ => {
            write_str(2, b"dpkg-trigger: could not queue named trigger; use --no-await NAME\n");
            2
        }
    }
}

pub fn activate(package: &[u8]) -> Option<()> {
    let path = InfoPath::new(package, b"triggers")?;
    let mut arena = MmapArena::new(LIMIT)?;
    let len = collect_file(path.path(), &mut arena)?;
    for entry in declarations(arena.as_slice(len)) {
        let (name, activate) = entry?;
        if activate {
            enqueue(name)?;
        }
    }
    Some(())
}

// Move the durable queue into a processing file before executing callbacks.
// An interrupted callback leaves the same batch available for the next run.
fn next_batch(storage: &mut MmapArena) -> Option<usize> {
    let len = collect_file(PROCESSING, storage)?;
    if len != 0 {
        return Some(len);
    }
    let _lock = Lock::exclusive(LOCK)?;
    match sys_rename(QUEUE, PROCESSING) {
        0 => {
            if sys_sync() < 0 { return None; }
            collect_file(PROCESSING, storage)
        }
        -2 => Some(0),
        _ => None,
    }
}

pub fn process(lock: &Lock) -> Option<()> {
    let mut processing = MmapArena::new(LIMIT)?;
    for _ in 0..16 {
        let len = next_batch(&mut processing)?;
        if len == 0 {
            return Some(());
        }
        let names = processing.as_slice(len).strip_suffix(b"\n")?;
        let database = Database::load()?;
        let mut config = MmapArena::new(LIMIT)?;
        for stanza in database.entries() {
            if stanza_field(stanza, b"Status") != Some(b"install ok installed") {
                continue;
            }
            let package = Package::parse(stanza)?;
            let file = InfoPath::new(package.name, b"triggers")?;
            let len = collect_file(file.path(), &mut config)?;
            for entry in declarations(config.as_slice(len)) {
                let (name, activation) = entry?;
                if !activation && names.split(|&byte| byte == b'\n').any(|queued| queued == name) {
                    package.run(lock, b"postinst", &[b"triggered", name])?;
                }
            }
        }
        if sys_unlink(PROCESSING, false) != 0 || sys_sync() < 0 {
            return None;
        }
    }
    write_str(2, b"dpkg: trigger processing exceeded 16 batches\n");
    None
}
