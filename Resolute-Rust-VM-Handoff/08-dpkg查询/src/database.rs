// SPDX-License-Identifier: MIT
use std::{
    fs,
    io,
    os::unix::ffi::OsStrExt,
    path::Path,
};

pub struct Package<'a> {
    pub name: &'a [u8],
    pub architecture: &'a [u8],
    pub version: &'a [u8],
    pub multiarch_same: bool,
    pub present: bool,
}

pub fn read(admin: &Path) -> Result<Vec<u8>, String> {
    // This prototype is run against stopped, independent snapshots.
    match fs::read_dir(admin.join("updates")) {
        Ok(entries) => {
            for entry in entries {
                let name = entry.map_err(|error| error.to_string())?.file_name();
                let bytes = name.as_bytes();
                if !bytes.is_empty() && bytes.iter().all(u8::is_ascii_digit) {
                    return Err("pending dpkg status updates require the distribution backend".into());
                }
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => (),
        Err(error) => return Err(error.to_string()),
    }

    let path = admin.join("status");
    match fs::read(&path) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

pub fn parse(mut bytes: &[u8]) -> Result<Vec<Package<'_>>, &'static str> {
    if bytes.contains(&0) {
        return Err("NUL in the status database");
    }
    let mut packages = Vec::new();
    while !bytes.is_empty() {
        let paragraph = match bytes.windows(2).position(|pair| pair == b"\n\n") {
            Some(end) => {
                let paragraph = &bytes[..end];
                bytes = &bytes[end + 2..];
                paragraph
            }
            None => std::mem::take(&mut bytes),
        };
        let first = paragraph.iter().take_while(|&&byte| byte == b'\n').count();
        let paragraph = paragraph[first..].strip_suffix(b"\n").unwrap_or(&paragraph[first..]);
        if !paragraph.is_empty() {
            packages.push(parse_package(paragraph)?);
        }
    }
    packages.sort_unstable_by_key(|package| (package.name, package.architecture));
    if packages.windows(2).any(|pair| {
        (pair[0].name, pair[0].architecture) == (pair[1].name, pair[1].architecture)
    }) {
        return Err("duplicate package and architecture in status");
    }
    Ok(packages)
}

fn parse_package(paragraph: &[u8]) -> Result<Package<'_>, &'static str> {
    let mut name = None;
    let mut status = None;
    let mut architecture = None;
    let mut version = None;
    let mut multiarch = None;
    let mut description = false;
    let mut maintainer = false;
    let mut previous = None::<&[u8]>;
    let mut seen = Vec::<&[u8]>::new();

    for line in paragraph.split(|&byte| byte == b'\n') {
        if matches!(line.first(), Some(b' ' | b'\t')) {
            let key = previous.ok_or("status stanza starts with a continuation")?;
            if [b"Package".as_slice(), b"Status", b"Architecture", b"Version", b"Multi-Arch"]
                .iter().any(|field| key.eq_ignore_ascii_case(field))
            {
                return Err("multiline package identifier, status or version");
            }
            continue;
        }
        let colon = line.iter().position(|&byte| byte == b':').ok_or("invalid status field")?;
        let key = &line[..colon];
        if key.is_empty() || !key.iter().all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
            || seen.iter().any(|field| key.eq_ignore_ascii_case(field))
        {
            return Err("invalid or duplicate status field name");
        }
        seen.push(key);
        previous = Some(key);
        let value = line[colon + 1..].trim_ascii();
        if key.eq_ignore_ascii_case(b"Package") {
            name = Some(value);
        } else if key.eq_ignore_ascii_case(b"Status") {
            status = Some(value);
        } else if key.eq_ignore_ascii_case(b"Architecture") {
            architecture = Some(value);
        } else if key.eq_ignore_ascii_case(b"Version") {
            version = Some(value);
        } else if key.eq_ignore_ascii_case(b"Multi-Arch") {
            multiarch = Some(value);
        } else if key.eq_ignore_ascii_case(b"Description") {
            description = true;
        } else if key.eq_ignore_ascii_case(b"Maintainer") {
            maintainer = true;
        }
    }

    let name = name.ok_or("missing Package field")?;
    if !valid_name(name) {
        return Err("invalid Package field");
    }
    let mut status_words = status.ok_or("missing Status field")?
        .split(u8::is_ascii_whitespace).filter(|word| !word.is_empty());
    let wanted = status_words.next();
    match (wanted, status_words.next()) {
        (Some(b"unknown" | b"install" | b"hold" | b"deinstall" | b"purge"),
            Some(b"ok" | b"reinstreq")) => (),
        _ => return Err("unsupported desired state or error status"),
    }
    let present = match status_words.next() {
        Some(b"not-installed") => false,
        Some(b"config-files" | b"half-installed" | b"unpacked" | b"half-configured" | b"installed") => true,
        _ => return Err("unsupported package state"),
    };
    if status_words.next().is_some() {
        return Err("invalid Status field");
    }
    let architecture = architecture.unwrap_or_default();
    if (!architecture.is_empty() && !valid_architecture(architecture))
        || (present && architecture.is_empty())
    {
        return Err("invalid or missing Architecture field");
    }
    let multiarch_same = match multiarch {
        None | Some(b"no" | b"foreign" | b"allowed") => false,
        Some(b"same") if !architecture.is_empty() && architecture != b"all" => true,
        _ => return Err("unsupported Multi-Arch value"),
    };
    if present && (!description || !maintainer) {
        return Err("status snapshot requires dpkg field-warning handling");
    }
    let version = match (version, present, wanted) {
        (Some(value), true, _) | (Some(value), false, Some(b"install" | b"hold")) => {
            normalize_version(value)?
        }
        (None, true, _) => return Err("missing Version field"),
        _ => b"",
    };
    Ok(Package { name, architecture, version, multiarch_same, present })
}

fn normalize_version(value: &[u8]) -> Result<&[u8], &'static str> {
    let (version, upstream) = match value.iter().position(|&byte| byte == b':') {
        Some(index) => {
            let digits = &value[..index];
            let epoch: u32 = std::str::from_utf8(digits).ok()
                .filter(|_| !digits.is_empty() && digits.iter().all(u8::is_ascii_digit))
                .and_then(|text| text.parse().ok()).ok_or("invalid Version epoch")?;
            let prefix = digits.iter().take_while(|&&byte| byte == b'0').count();
            let upstream = &value[index + 1..];
            (if epoch == 0 { upstream } else { &value[prefix..] }, upstream)
        }
        None => (value, value),
    };
    if !upstream.first().is_some_and(u8::is_ascii_digit) || upstream.ends_with(b"-")
        || !upstream.iter().all(|byte| byte.is_ascii_alphanumeric() || b".+~:-".contains(byte))
    {
        return Err("unsupported Version field");
    }
    if let Some(last_dash) = upstream.iter().rposition(|&byte| byte == b'-') {
        if upstream[last_dash + 1..].contains(&b':') {
            return Err("unsupported Version revision");
        }
    }
    Ok(version)
}

pub fn valid_name(name: &[u8]) -> bool {
    name.len() >= 2 && name.first().is_some_and(u8::is_ascii_alphanumeric)
        && name.iter().all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(byte))
}

pub fn valid_architecture(architecture: &[u8]) -> bool {
    !architecture.is_empty()
        && architecture.first().is_some_and(u8::is_ascii_alphanumeric)
        && architecture.iter().all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
}
