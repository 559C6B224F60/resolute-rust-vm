// SPDX-License-Identifier: MIT

use resolute_nostd_core::{
    gzip::gunzip_stream, hash::{Sha256, eq_hex, to_hex}, openpgp::{Keyring, VerifyStatus, verify_cleartext},
    read_path_all,
};
use resolute_os_rt::{
    O_DIRECTORY, O_EXCL, O_CREAT, O_RDONLY, O_RDWR, sys_fadvise_dontneed, sys_fdatasync,
    sys_fsync, sys_getdents64, sys_getpid,
    sys_lseek, sys_rename, sys_unlink, write_str,
};

use crate::{NATIVE_ARCH, ensure_dir_p, trim_ws};
use crate::transport::{Fd, fetch, fetch_small, words};

pub const LISTS: &[u8] = b"/var/lib/apt/lists/";
const ORIGIN: &[u8] = b"X-Resolute-Origin: ";
const LIMIT: usize = 256 * 1024 * 1024;

pub fn entries(path: &[u8], mut visit: impl FnMut(&[u8]) -> Option<()>) -> Option<()> {
    let fd = Fd::open(path, O_RDONLY | O_DIRECTORY, 0)?;
    let mut data = [0u8; 4096];
    loop {
        let n = sys_getdents64(fd.0, &mut data);
        if n == 0 {
            return Some(());
        }
        let mut remaining = data.get(..usize::try_from(n).ok()?)?;
        while !remaining.is_empty() {
            let reclen = u16::from_ne_bytes(remaining.get(16..18)?.try_into().ok()?) as usize;
            let entry = remaining.get(19..reclen)?;
            let name = &entry[..entry.iter().position(|&b| b == 0)?];
            visit(name)?;
            remaining = &remaining[reclen..];
        }
    }
}

pub fn concat(out: &mut [u8], parts: &[&[u8]]) -> Option<usize> {
    let mut pos = 0;
    for part in parts {
        let end = pos + part.len();
        out.get_mut(pos..end)?.copy_from_slice(part);
        pos = end;
    }
    Some(pos)
}

pub fn url(out: &mut [u8], base: &[u8], path: &[u8]) -> Option<usize> {
    concat(out, &[base.strip_suffix(b"/").unwrap_or(base), b"/", path])
}

pub fn decimal(text: &[u8]) -> Option<usize> {
    if text.is_empty() {
        return None;
    }
    text.iter().try_fold(0usize, |n, &b| {
        b.is_ascii_digit().then_some(())?;
        n.checked_mul(10)?.checked_add((b - b'0') as usize)
    })
}

// A temporary file lives in the destination directory so rename publishes it atomically.
pub struct Staged {
    path: [u8; 512],
    len: usize,
    pub fd: Fd,
}

impl Staged {
    pub fn new(dest: &[u8], mode: usize) -> Option<Self> {
        let mut path = [0; 512];
        let mut id = [0; 16];
        to_hex(&(sys_getpid() as u64).to_be_bytes(), &mut id);
        let len = concat(&mut path, &[dest, b".tmp-", &id])?;
        // A killed command may leave a temporary file after its PID gets recycled.
        let _ = sys_unlink(&path[..len], false);
        let fd = Fd::open(&path[..len], O_RDWR | O_CREAT | O_EXCL, mode)?;
        Some(Self { path, len, fd })
    }

    pub fn commit(&self, dest: &[u8]) -> Option<()> {
        if sys_fsync(self.fd.0) != 0 {
            return None;
        }
        let _ = sys_fadvise_dontneed(self.fd.0, 0, 0);
        (sys_rename(&self.path[..self.len], dest) == 0).then_some(())
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = sys_unlink(&self.path[..self.len], false);
    }
}

/// Keeps the guest's Ext2 page cache bounded while sequentially consuming files.
pub struct SequentialFile<'a> {
    fd: &'a Fd,
    pos: usize,
    released: usize,
}

impl<'a> SequentialFile<'a> {
    pub fn new(fd: &'a Fd) -> Self {
        Self { fd, pos: 0, released: 0 }
    }

    pub fn read(&mut self, buf: &mut [u8]) -> Option<usize> {
        let n = self.fd.read(buf)?;
        self.advance(n, false)?;
        Some(n)
    }

    pub fn write(&mut self, bytes: &[u8]) -> Option<()> {
        self.fd.write(bytes)?;
        self.advance(bytes.len(), true)
    }

    fn advance(&mut self, count: usize, dirty: bool) -> Option<()> {
        const PAGE: usize = 4096;
        const WINDOW: usize = 512 * 1024;
        self.pos += count;
        let ready = self.pos / PAGE * PAGE;
        if ready - self.released >= WINDOW {
            if dirty && sys_fdatasync(self.fd.0) != 0 {
                return None;
            }
            let _ = sys_fadvise_dontneed(self.fd.0, self.released, ready - self.released);
            self.released = ready;
        }
        Some(())
    }
}

impl Drop for SequentialFile<'_> {
    fn drop(&mut self) {
        let _ = sys_fadvise_dontneed(self.fd.0, self.released, 0);
    }
}

pub struct Integrity<'a> {
    pub sha: &'a [u8],
    pub size: usize,
}

#[derive(Clone, Copy)]
pub enum DownloadError {
    Transfer,
    Integrity,
}

pub fn download(uri: &[u8], target: &Fd, want: Option<Integrity<'_>>) -> Result<(), DownloadError> {
    let mut sha = Sha256::new();
    let mut target = SequentialFile::new(target);
    let mut length = 0;
    let mut excessive = false;
    fetch(uri, LIMIT, |bytes| {
        length += bytes.len();
        excessive = want.as_ref().is_some_and(|want| length > want.size);
        if excessive {
            return None;
        }
        sha.update(bytes);
        target.write(bytes)
    }).ok_or(if excessive { DownloadError::Integrity } else { DownloadError::Transfer })?;
    if let Some(want) = want {
        if length != want.size || !eq_hex(&sha.finalize(), want.sha) {
            return Err(DownloadError::Integrity);
        }
    }
    Ok(())
}

fn entry_digest<'a>(release: &'a [u8], relative: &[u8]) -> Option<Integrity<'a>> {
    let mut section = false;
    for raw in release.split(|&b| b == b'\n') {
        if !raw.starts_with(b" ") {
            section = trim_ws(raw) == b"SHA256:";
            continue;
        }
        if section {
            let mut fields = words(raw);
            let sha = fields.next()?;
            let size = fields.next()?;
            if fields.next()? == relative {
                return Some(Integrity { sha, size: decimal(size)? });
            }
        }
    }
    None
}

struct Repo<'a> {
    base: &'a [u8],
    suite: &'a [u8],
    components: &'a [u8],
    keyrings: &'a [u8],
}

fn token(s: &[u8]) -> bool {
    !s.is_empty() && s.iter().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(b))
        && s != b"." && s != b".."
}

fn index_name(out: &mut [u8], repo: &Repo<'_>, component: &[u8]) -> Option<usize> {
    let mut digest = Sha256::new();
    for part in [repo.base, repo.suite, component, NATIVE_ARCH] {
        digest.update(part);
        digest.update(&[0]);
    }
    let mut hex = [0; 64];
    to_hex(&digest.finalize(), &mut hex);
    concat(out, &[LISTS, b"resolute_", &hex, b"_Packages"])
}

fn update_index(repo: &Repo<'_>, component: &[u8], release: &[u8]) -> Option<()> {
    if !token(component) {
        return None;
    }
    let mut relative = [0; 256];
    let n = concat(&mut relative, &[component, b"/binary-", NATIVE_ARCH, b"/Packages.gz"])?;
    let (relative, gzip, want) = match entry_digest(release, &relative[..n]) {
        Some(want) => (&relative[..n], true, want),
        None => (&relative[..n - 3], false, entry_digest(release, &relative[..n - 3])?),
    };
    let uncompressed = entry_digest(
        release, relative.strip_suffix(b".gz").unwrap_or(relative),
    ).map(|want| want.size);
    let mut path = [0; 256];
    let n = index_name(&mut path, repo, component)?;
    let path = &path[..n];
    let mut suffix = [0; 512];
    let n = concat(&mut suffix, &[b"dists/", repo.suite, b"/", relative])?;
    let mut uri = [0; 1024];
    let n = url(&mut uri, repo.base, &suffix[..n])?;

    let index = Staged::new(path, 0o644)?;
    let mut list = SequentialFile::new(&index.fd);
    list.write(ORIGIN)?;
    list.write(repo.base)?;
    list.write(b"\n\n")?;
    // Download to a separate staging file. This keeps both compressed and inflated
    // data out of guest RAM and keeps old indexes live until verification finishes.
    let mut download_path = [0; 256];
    let len = concat(&mut download_path, &[path, b".wire"])?;
    let wire = Staged::new(&download_path[..len], 0o600)?;
    if let Err(err) = download(&uri[..n], &wire.fd, Some(want)) {
        let msg: &[u8] = match err {
            DownloadError::Integrity => b"E: Failed to fetch Packages  Hash Sum mismatch\n",
            DownloadError::Transfer => b"E: Failed to fetch Packages\n",
        };
        write_str(2, msg);
        return None;
    }
    if sys_lseek(wire.fd.0, 0, 0) != 0 {
        return None;
    }
    let mut stream = SequentialFile::new(&wire.fd);
    if gzip {
        let size = gunzip_stream(|buf| stream.read(buf), |buf| list.write(buf), uncompressed.unwrap_or(LIMIT))?;
        if uncompressed.is_some_and(|want| size != want) {
            return None;
        }
    } else {
        let mut buf = [0u8; 8192];
        loop {
            let count = stream.read(&mut buf)?;
            if count == 0 {
                break;
            }
            list.write(&buf[..count])?;
        }
    }
    drop(list);
    index.commit(path)
}

fn update_repo(repo: Repo<'_>) -> Option<()> {
    if !token(repo.suite) || repo.base.len() > 512 || repo.base.iter().any(|b| b.is_ascii_whitespace())
        || words(repo.components).next().is_none()
    {
        return None;
    }
    let mut suffix = [0; 512];
    let n = concat(&mut suffix, &[b"dists/", repo.suite, b"/InRelease"])?;
    let mut uri = [0; 1024];
    let n = url(&mut uri, repo.base, &suffix[..n])?;
    let signed = fetch_small(&uri[..n], 4 * 1024 * 1024).or_else(|| {
        write_str(2, b"E: Failed to fetch InRelease\n");
        None
    })?;
    let default: &[u8] = b"/etc/apt/trusted.gpg";
    let keyrings = if repo.keyrings.is_empty() { default } else { repo.keyrings };
    for keyring in words(keyrings) {
        if !keyring.starts_with(b"/") {
            return None;
        }
        let Some(bytes) = read_path_all(keyring, 2 * 1024 * 1024) else { continue };
        let Some(keys) = Keyring::parse(bytes.as_slice()) else { continue };
        for key in keys {
            let (status, plain) = verify_cleartext(signed.as_slice(), &key);
            if status == VerifyStatus::Valid {
                let plain = plain?;
                // A signed Release from a different suite cannot authorize an update.
                if !plain.as_slice().split(|&b| b == b'\n').any(|line| {
                    [b"Suite: ".as_slice(), b"Codename: "].into_iter()
                        .any(|field| line.strip_prefix(field).is_some_and(|value| trim_ws(value) == repo.suite))
                }) {
                    write_str(2, b"E: Signed Release has an unexpected suite\n");
                    return None;
                }
                write_str(1, b"[GNUPG:] GOODSIG ");
                write_str(1, &key.keyid_hex);
                write_str(1, b"\n");
                for component in words(repo.components) {
                    if update_index(&repo, component, plain.as_slice()).is_none() {
                        write_str(2, b"E: Unable to update index for ");
                        write_str(2, component);
                        write_str(2, b"\n");
                        return None;
                    }
                }
                return Some(());
            }
        }
    }
    write_str(2, b"E: The repository is not signed / BADSIG (invalid signature)\n");
    None
}

fn list_sources(input: &[u8], any: &mut bool) -> Option<()> {
    for line in input.split(|&b| b == b'\n') {
        let line = trim_ws(line.split(|&b| b == b'#').next()?);
        if !line.starts_with(b"deb ") && !line.starts_with(b"deb\t") {
            continue;
        }
        let mut rest = trim_ws(&line[3..]);
        let mut keyrings: &[u8] = b"";
        if rest.starts_with(b"[") {
            let end = rest.iter().position(|&b| b == b']')?;
            for option in words(&rest[1..end]) {
                if let Some(value) = option.strip_prefix(b"signed-by=") {
                    keyrings = value;
                } else if let Some(value) = option.strip_prefix(b"arch=") {
                    if !value.split(|&b| b == b',').any(|arch| arch == NATIVE_ARCH) {
                        rest = b"";
                        break;
                    }
                } else {
                    return None;
                }
            }
            if rest.is_empty() {
                continue;
            }
            rest = trim_ws(&rest[end + 1..]);
        }
        let mut fields = words(rest);
        let base = fields.next()?;
        let suite = fields.next()?;
        let tail = rest.get(base.len()..)?;
        let tail = trim_ws(tail);
        let components = trim_ws(tail.get(suite.len()..)?);
        update_repo(Repo { base, suite, components, keyrings })?;
        *any = true;
    }
    Some(())
}

fn deb822_source(stanza: &[&[u8]], any: &mut bool) -> Option<()> {
    let field = |key: &[u8]| stanza.iter().find_map(|line| {
        let colon = line.iter().position(|&b| b == b':')?;
        line[..colon].eq_ignore_ascii_case(key).then(|| trim_ws(&line[colon + 1..]))
    });
    let value = |key: &[u8]| field(key).unwrap_or(b"");
    if value(b"Enabled").eq_ignore_ascii_case(b"no")
        || !words(value(b"Types")).any(|word| word == b"deb")
    {
        return Some(());
    }
    let arch = value(b"Architectures");
    if !arch.is_empty() && !words(arch).any(|word| word == NATIVE_ARCH) {
        return Some(());
    }
    let keyrings = match field(b"Signed-By") {
        Some(keys) if words(keys).all(|key| key.starts_with(b"/")) && !keys.is_empty() => keys,
        Some(_) => {
            write_str(2, b"E: Signed-By must list absolute keyring paths\n");
            return None;
        }
        None => b"",
    };
    let components = value(b"Components");
    let suites = value(b"Suites");
    let bases = value(b"URIs");
    if [suites, bases, components].iter().any(|s| s.is_empty()) {
        return None;
    }
    for base in words(bases) {
        for suite in words(suites) {
            update_repo(Repo { base, suite, components, keyrings })?;
            *any = true;
        }
    }
    Some(())
}

fn deb822_sources(input: &[u8], any: &mut bool) -> Option<()> {
    let mut lines = [&b""[..]; 32];
    let mut n = 0;
    for line in input.split(|&b| b == b'\n').chain(core::iter::once(b"".as_slice())) {
        let trimmed = trim_ws(line);
        if trimmed.is_empty() {
            if n > 0 {
                deb822_source(&lines[..n], any)?;
                n = 0;
            }
        } else if !trimmed.starts_with(b"#") {
            if line.starts_with(b" ") || line.starts_with(b"\t") {
                write_str(2, b"E: Folded fields in .sources are unsupported\n");
                return None;
            }
            *lines.get_mut(n)? = trimmed;
            n += 1;
        }
    }
    Some(())
}

fn update(sourcelist: &[u8], parts: &[u8]) -> Option<()> {
    ensure_dir_p(LISTS);
    let mut any = false;
    if let Some(s) = read_path_all(sourcelist, 1024 * 1024) {
        if sourcelist.ends_with(b".sources") {
            deb822_sources(s.as_slice(), &mut any)?;
        } else {
            list_sources(s.as_slice(), &mut any)?;
        }
    } else if sourcelist != b"/etc/apt/sources.list" {
        return None;
    }
    if parts != b"-" && Fd::open(parts, O_RDONLY | O_DIRECTORY, 0).is_some() {
        entries(parts, |name| {
            if !name.ends_with(b".list") && !name.ends_with(b".sources") {
                return Some(());
            }
            if !name.iter().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(c)) {
                return Some(());
            }
            let mut path = [0; 512];
            let len = url(&mut path, parts, name)?;
            let bytes = read_path_all(&path[..len], 1024 * 1024)?;
            if name.ends_with(b".list") {
                list_sources(bytes.as_slice(), &mut any)
            } else {
                deb822_sources(bytes.as_slice(), &mut any)
            }
        })?;
    }
    if !any {
        write_str(2, b"W: No valid deb sources found\n");
    }
    write_str(1, b"Reading package lists... Done\n");
    Some(())
}

pub fn cmd_update(sourcelist: &[u8], parts: &[u8]) -> usize {
    match update(sourcelist, parts) {
        Some(()) => 0,
        None => {
            write_str(2, b"E: Unable to update package lists\n");
            100
        }
    }
}

pub fn origin(line: &[u8]) -> Option<&[u8]> {
    line.strip_prefix(ORIGIN).map(trim_ws)
}
