// SPDX-License-Identifier: MIT
use resolute_nostd_core::MmapVec;
use resolute_os_rt::*;

use crate::{
    MmapArena, NATIVE_ARCH, parse_octal, read_file_exact, sanitize_tar_path, stanza_field,
    trim_ascii_ws, valid_pkg_name, verify_tar_checksum,
};

const STATUS: &[u8] = b"/var/lib/dpkg/status";
const STATUS_LIMIT: usize = 64 * 1024;
const STATUS_INSTALLED: &[u8] = b"install ok installed";
const STATUS_UNPACKED: &[u8] = b"install ok unpacked";
const STATUS_CONFIGURING: &[u8] = b"install ok half-configured";
const STATUS_UNPACKING: &[u8] = b"install reinstreq half-installed";
const STATUS_REMOVING: &[u8] = b"deinstall ok half-installed";
const STATUS_REMOVED: &[u8] = b"deinstall ok config-files";
const SCRIPTS: [&[u8]; 4] = [b"preinst", b"postinst", b"prerm", b"postrm"];

pub struct Lock(usize);

impl Lock {
    pub fn acquire() -> Option<Self> {
        Self::exclusive(b"/var/lib/dpkg/lock").or_else(|| {
            write_str(2, b"dpkg: another package transaction holds the database lock\n");
            None
        })
    }

    pub fn exclusive(path: &[u8]) -> Option<Self> {
        let fd = sys_open(path, O_RDWR | O_CREAT | O_CLOEXEC, 0o644);
        let lock = Self(fd.try_into().ok()?);
        (sys_flock_exclusive(lock.0) == 0).then_some(lock)
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = sys_close(self.0);
    }
}

pub struct Database {
    arena: MmapArena,
    len: usize,
}

impl Database {
    pub fn load() -> Option<Self> {
        let mut arena = MmapArena::new(STATUS_LIMIT)?;
        let len = match read_file_exact(STATUS, arena.slice_mut()) {
            Ok(len) => len,
            Err(-2) => 0,
            Err(_) => {
                write_str(2, b"dpkg: failed reading status database\n");
                return None;
            }
        };
        Some(Self { arena, len })
    }

    pub fn entries(&self) -> impl Iterator<Item = &[u8]> {
        let mut remaining = self.arena.as_slice(self.len);
        core::iter::from_fn(move || loop {
            if remaining.is_empty() {
                return None;
            }
            let stanza = if let Some(end) = remaining.windows(2).position(|w| w == b"\n\n") {
                let (current, rest) = remaining.split_at(end);
                remaining = &rest[2..];
                current
            } else {
                core::mem::take(&mut remaining)
            };
            let stanza = trim_ascii_ws(stanza);
            if !stanza.is_empty() {
                return Some(stanza);
            }
        })
    }

    pub fn find(&self, package: &[u8]) -> Option<&[u8]> {
        self.entries().find(|entry| stanza_field(entry, b"Package") == Some(package))
    }

    pub fn save(&self, package: &[u8], change: Option<(&[u8], &[u8], &[u8])>) -> Option<()> {
        let mut out = MmapVec::empty();
        let mut append = |value: &[u8]| -> Option<()> {
            (out.len() + value.len() <= STATUS_LIMIT && out.extend_from_slice(value)).then_some(())
        };
        for stanza in self.entries() {
            if stanza_field(stanza, b"Package") != Some(package) {
                append(stanza)?;
                append(b"\n\n")?;
            }
        }
        if let Some((stanza, status, config_version)) = change {
            append(b"Status: ")?;
            append(status)?;
            append(b"\n")?;
            if !config_version.is_empty() {
                append(b"Config-Version: ")?;
                append(config_version)?;
                append(b"\n")?;
            }
            for line in stanza.split(|&byte| byte == b'\n') {
                let field = line.split(|&byte| byte == b':').next()?;
                if !field.eq_ignore_ascii_case(b"Status") && !field.eq_ignore_ascii_case(b"Config-Version") {
                    append(line)?;
                    append(b"\n")?;
                }
            }
        }
        write_atomic(STATUS, out.as_slice(), 0o644)?;
        (sys_sync() == 0).then_some(())
    }
}

pub struct InfoPath {
    buf: [u8; 128],
    len: usize,
}

impl InfoPath {
    pub fn new(package: &[u8], suffix: &[u8]) -> Option<Self> {
        let mut buf = [0; 128];
        let prefix = b"/var/lib/dpkg/info/";
        let len = prefix.len() + package.len() + 1 + suffix.len();
        if len >= buf.len() || !valid_pkg_name(package) {
            return None;
        }
        buf[..prefix.len()].copy_from_slice(prefix);
        let end = prefix.len() + package.len();
        buf[prefix.len()..end].copy_from_slice(package);
        buf[end] = b'.';
        buf[end + 1..len].copy_from_slice(suffix);
        Some(Self { buf, len })
    }

    pub fn path(&self) -> &[u8] {
        &self.buf[..self.len]
    }
}

pub fn write_atomic(path: &[u8], bytes: &[u8], mode: usize) -> Option<()> {
    let mut temp = [0; 144];
    let tail = b".new";
    temp.get_mut(..path.len())?.copy_from_slice(path);
    temp.get_mut(path.len()..path.len() + tail.len())?.copy_from_slice(tail);
    let temp = &temp[..path.len() + tail.len()];
    if !matches!(sys_unlink(temp, false), 0 | -2) {
        return None;
    }
    let fd = usize::try_from(sys_open(temp, O_WRONLY | O_CREAT | O_EXCL, mode)).ok()?;
    let success = write_all(fd, bytes) >= 0 && sys_fsync(fd) == 0;
    let _ = sys_close(fd);
    if !success || sys_rename(temp, path) < 0 {
        let _ = sys_unlink(temp, false);
        return None;
    }
    Some(())
}

pub struct Control<'a> {
    pub stanza: &'a [u8],
    scripts: [Option<&'a [u8]>; 4],
    triggers: Option<&'a [u8]>,
}

impl<'a> Control<'a> {
    pub fn parse(archive: &'a [u8]) -> Option<Self> {
        let mut control = Self { stanza: b"", scripts: [None; 4], triggers: None };
        let mut cursor = 0;
        while let Some(header) = archive.get(cursor..cursor + 512) {
            if header.iter().all(|&byte| byte == 0) {
                return (!control.stanza.is_empty()).then_some(control);
            }
            if !verify_tar_checksum(header) {
                return None;
            }
            let size = parse_octal(&header[124..136])?;
            let data = cursor + 512;
            let body = archive.get(data..data.checked_add(size)?)?;
            let raw_name = header[..100].split(|&byte| byte == 0).next()?;
            let mut normalized = [0; 128];
            let name = sanitize_tar_path(raw_name, &mut normalized)?;
            if name == b"control" {
                if !control.stanza.is_empty() || body.len() > 4096 || !matches!(header[156], 0 | b'0') {
                    return None;
                }
                control.stanza = trim_ascii_ws(body);
            } else if let Some(index) = SCRIPTS.iter().position(|&script| script == name) {
                if control.scripts[index].is_some() || !matches!(header[156], 0 | b'0') {
                    return None;
                }
                Script::parse(body)?;
                control.scripts[index] = Some(body);
            } else if name == b"triggers" {
                if control.triggers.is_some() || !matches!(header[156], 0 | b'0')
                    || !crate::triggers::valid_config(body)
                {
                    write_str(2, b"dpkg: only named no-await triggers are supported\n");
                    return None;
                }
                control.triggers = Some(body);
            }
            cursor = data.checked_add(size.checked_add(511)? & !511)?;
        }
        None
    }

    pub fn run_preinst(&self, lock: &Lock, package: Package, args: &[&[u8]]) -> Option<()> {
        let Some(script) = self.scripts[0] else { return Some(()) };
        let path = InfoPath::new(package.name, b"preinst.incoming")?;
        write_atomic(path.path(), script, 0o755)?;
        let result = package.run_at(lock, b"preinst", &path, Script::parse(script)?, args);
        let _ = sys_unlink(path.path(), false);
        result
    }

    pub fn save_scripts(&self, package: Package) -> Option<()> {
        for (&name, script) in SCRIPTS.iter().zip(self.scripts) {
            let path = InfoPath::new(package.name, name)?;
            if let Some(script) = script {
                write_atomic(path.path(), script, 0o755)?;
            } else if !matches!(sys_unlink(path.path(), false), 0 | -2) {
                return None;
            }
        }
        let path = InfoPath::new(package.name, b"triggers")?;
        if let Some(config) = self.triggers {
            write_atomic(path.path(), config, 0o644)?;
        } else if !matches!(sys_unlink(path.path(), false), 0 | -2) {
            return None;
        }
        Some(())
    }
}

struct Script {
    errexit: bool,
}

impl Script {
    fn parse(data: &[u8]) -> Option<Self> {
        let first = data.split(|&byte| byte == b'\n').next()?;
        let mut shebang = trim_ascii_ws(first.strip_prefix(b"#!")?)
            .split(|byte| byte.is_ascii_whitespace()).filter(|arg| !arg.is_empty());
        if !matches!(shebang.next(), Some(b"/bin/sh" | b"/usr/bin/sh")) || data.len() > 32 * 1024 {
            write_str(2, b"dpkg: maintainer script requires /bin/sh and at most 32 KiB\n");
            return None;
        }
        let errexit = match shebang.next() {
            None => false,
            Some(b"-e") if shebang.next().is_none() => true,
            _ => {
                write_str(2, b"dpkg: unsupported maintainer script interpreter arguments\n");
                return None;
            }
        };
        Some(Self { errexit })
    }
}

#[derive(Clone, Copy)]
pub struct Package<'a> {
    pub name: &'a [u8],
    pub version: &'a [u8],
    arch: &'a [u8],
}

impl<'a> Package<'a> {
    pub fn parse(stanza: &'a [u8]) -> Option<Self> {
        let name = stanza_field(stanza, b"Package")?;
        let version = stanza_field(stanza, b"Version")?;
        let arch = stanza_field(stanza, b"Architecture")?;
        (valid_pkg_name(name) && !version.is_empty() && (arch == b"all" || arch == NATIVE_ARCH))
            .then_some(Self { name, version, arch })
    }

    pub fn run(self, lock: &Lock, script: &[u8], args: &[&[u8]]) -> Option<()> {
        let path = InfoPath::new(self.name, script)?;
        let mut stat = Stat::default();
        match sys_stat(path.path(), &mut stat, true) {
            -2 => return Some(()),
            0 if stat.st_mode & S_IFMT == S_IFREG => {}
            _ => return None,
        }
        let mut header = [0; 128];
        let n = read_file_into(path.path(), &mut header).ok()?;
        if stat.st_size > 32 * 1024 || n == header.len() && !header.contains(&b'\n') {
            return None;
        }
        self.run_at(lock, script, &path, Script::parse(&header[..n])?, args)
    }

    fn run_at(self, lock: &Lock, name: &[u8], path: &InfoPath, script: Script, args: &[&[u8]]) -> Option<()> {
        let sh = b"/bin/sh\0";
        let mut argv = [0; 8];
        argv[0] = sh.as_ptr() as usize;
        let mut cursor = 1;
        if script.errexit {
            argv[cursor] = b"-e\0".as_ptr() as usize;
            cursor += 1;
        }
        argv[cursor] = path.buf.as_ptr() as usize;
        cursor += 1;
        let mut argument_storage = [[0; 256]; 4];
        if args.len() > argument_storage.len() {
            return None;
        }
        for (&arg, buf) in args.iter().zip(&mut argument_storage) {
            argv[cursor] = cstr_buf(arg, buf)? as usize;
            cursor += 1;
        }
        let mut env = [0; 6];
        env[0] = b"PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin\0".as_ptr() as usize;
        env[1] = b"HOME=/root\0".as_ptr() as usize;
        let mut variables = [[0; 128]; 3];
        let settings: [(&[u8], &[u8]); 3] = [
            (b"DPKG_MAINTSCRIPT_PACKAGE=", self.name),
            (b"DPKG_MAINTSCRIPT_ARCH=", self.arch),
            (b"DPKG_MAINTSCRIPT_NAME=", name),
        ];
        for (index, ((key, val), buf)) in settings.into_iter().zip(&mut variables).enumerate() {
            buf.get_mut(..key.len())?.copy_from_slice(key);
            buf.get_mut(key.len()..key.len() + val.len())?.copy_from_slice(val);
            env[index + 2] = buf.as_ptr() as usize;
        }
        let pid = sys_fork();
        if pid == 0 {
            let _ = sys_close(lock.0);
            if sys_chdir(b"/") == 0 {
                let _ = sys_execve(sh.as_ptr(), argv.as_ptr(), env.as_ptr());
            }
            sys_exit(126);
        }
        let mut status = 0;
        if pid < 0 || sys_waitpid(pid, &mut status) != pid || wait_exit_code(status) != 0 {
            write_str(2, b"dpkg: maintainer script failed: ");
            write_str(2, self.name);
            write_str(2, b".");
            write_str(2, name);
            write_str(2, b"\n");
            return None;
        }
        Some(())
    }
}

pub fn unpack_start(
    lock: &Lock, control: &Control<'_>, package: Package, db: &Database,
) -> Option<()> {
    let config_version = match db.find(package.name) {
        Some(old) if stanza_field(old, b"Status") == Some(STATUS_INSTALLED) => {
            let previous = Package::parse(old)?;
            previous.run(lock, b"prerm", &[b"upgrade", package.version])?;
            control.run_preinst(lock, package, &[b"upgrade", previous.version, package.version])?;
            previous.version
        }
        Some(old) => {
            let configured = stanza_field(old, b"Config-Version").unwrap_or(b"");
            if configured.is_empty() {
                control.run_preinst(lock, package, &[b"install"])?;
            } else {
                control.run_preinst(lock, package, &[b"upgrade", configured, package.version])?;
            }
            configured
        }
        None => {
            control.run_preinst(lock, package, &[b"install"])?;
            b""
        }
    };
    db.save(package.name, Some((control.stanza, STATUS_UNPACKING, config_version)))
}

pub fn unpack_finish(package: &[u8]) -> Option<()> {
    let db = Database::load()?;
    let stanza = db.find(package)?;
    let configured = stanza_field(stanza, b"Config-Version").unwrap_or(b"");
    db.save(package, Some((stanza, STATUS_UNPACKED, configured)))
}

pub fn configure(lock: &Lock, package: &[u8]) -> Option<()> {
    let db = Database::load()?;
    let stanza = db.find(package)?;
    match stanza_field(stanza, b"Status") {
        Some(STATUS_INSTALLED) => return Some(()),
        Some(STATUS_UNPACKED | STATUS_CONFIGURING) => {}
        _ => return None,
    }
    let meta = Package::parse(stanza)?;
    let configured = stanza_field(stanza, b"Config-Version").unwrap_or(b"");
    db.save(package, Some((stanza, STATUS_CONFIGURING, configured)))?;
    write_str(1, b"Setting up ");
    write_str(1, package);
    write_str(1, b" (");
    write_str(1, meta.version);
    write_str(1, b") ...\n");
    meta.run(lock, b"postinst", &[b"configure", configured])?;
    db.save(package, Some((stanza, STATUS_INSTALLED, b"")))
}

pub fn configure_all(lock: &Lock) -> Option<()> {
    let db = Database::load()?;
    let mut failed = false;
    for stanza in db.entries() {
        match stanza_field(stanza, b"Status") {
            Some(STATUS_UNPACKED | STATUS_CONFIGURING) => {
                let name = stanza_field(stanza, b"Package")?;
                failed |= configure(lock, name).is_none();
            }
            Some(STATUS_UNPACKING) => failed = true,
            _ => {}
        }
    }
    (!failed).then_some(())
}

pub fn is_remnant(stanza: &[u8]) -> bool {
    matches!(stanza_field(stanza, b"Status"), Some(STATUS_REMOVED | b"purge ok config-files"))
}

pub fn start_removal(lock: &Lock, db: &Database, stanza: &[u8], package: Package) -> Option<()> {
    let state = stanza_field(stanza, b"Status");
    if state == Some(STATUS_UNPACKING) {
        write_str(2, b"dpkg: reinstall the half-installed package before removing it\n");
        return None;
    }
    if state != Some(STATUS_REMOVING) {
        package.run(lock, b"prerm", &[b"remove"])?;
        db.save(package.name, Some((stanza, STATUS_REMOVING, b"")))?;
    }
    Some(())
}

pub fn finish_removal(lock: &Lock, db: &Database, stanza: &[u8], package: Package, removed: bool, purge: bool) -> Option<()> {
    if removed {
        package.run(lock, b"postrm", &[b"remove"])?;
        crate::triggers::activate(package.name)?;
        db.save(package.name, Some((stanza, STATUS_REMOVED, b"")))?;
    }
    if purge {
        package.run(lock, b"postrm", &[b"purge"])?;
        db.save(package.name, None)?;
        for name in SCRIPTS.into_iter().chain([b"list".as_slice(), b"triggers".as_slice()]) {
            let path = InfoPath::new(package.name, name)?;
            let _ = sys_unlink(path.path(), false);
        }
        let _ = sys_sync();
    }
    Some(())
}

pub fn audit() -> Option<()> {
    let db = Database::load()?;
    for stanza in db.entries() {
        let status = stanza_field(stanza, b"Status")?.split(|&byte| byte == b' ').last()?;
        if !matches!(status, b"installed" | b"not-installed" | b"config-files") {
            write_str(1, b"Package ");
            write_str(1, stanza_field(stanza, b"Package")?);
            write_str(1, b" is not fully configured.\n");
        }
    }
    Some(())
}
