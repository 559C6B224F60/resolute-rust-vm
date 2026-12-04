// SPDX-License-Identifier: MIT
use crate::deb::{self, sanitize_rel_path};
use crate::version;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::unix::fs as unix_fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

#[cfg(target_arch = "x86_64")]
pub const NATIVE_ARCH: &str = "amd64";
#[cfg(target_arch = "aarch64")]
pub const NATIVE_ARCH: &str = "arm64";

struct LockGuard {
    _file: File,
}

impl LockGuard {
    fn acquire(admindir: &Path) -> Result<Self, String> {
        fs::create_dir_all(admindir).map_err(|e| e.to_string())?;
        let path = admindir.join("lock");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|e| format!("unable to open dpkg lock ({}): {e}", path.display()))?;
        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),
            Err(std::fs::TryLockError::Error(e))
                if e.kind() == io::ErrorKind::Unsupported || e.raw_os_error() == Some(38) =>
            {
                Ok(Self { _file: file })
            }
            Err(e) => Err(format!("unable to lock dpkg status database ({}): {e}", path.display())),
        }
    }
}

#[derive(Clone)]
pub struct Stanza {
    pub fields: Vec<(String, String)>,
}

impl Stanza {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let mut fields: Vec<(String, String)> = Vec::new();
        for line in raw.lines() {
            if line.starts_with(' ') || line.starts_with('\t') {
                let Some((_, val)) = fields.last_mut() else {
                    return Err("stanza starts with continuation".into());
                };
                val.push('\n');
                val.push_str(line);
                continue;
            }
            let Some((k, v)) = line.split_once(':') else {
                return Err(format!("invalid control line: {line}"));
            };
            let key = k.trim().to_string();
            let val = v.trim_start().to_string();
            fields.push((key, val));
        }
        if fields.is_empty() {
            return Err("empty stanza".into());
        }
        Ok(Self { fields })
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    pub fn set(&mut self, key: &str, value: &str) {
        if let Some((_, v)) = self
            .fields
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
        {
            *v = value.to_string();
        } else {
            self.fields.push((key.to_string(), value.to_string()));
        }
    }

    pub fn name(&self) -> &str {
        self.get("Package").unwrap_or("")
    }

    pub fn arch(&self) -> &str {
        self.get("Architecture").unwrap_or("")
    }

    pub fn status(&self) -> (&str, &str, &str) {
        let s = self.get("Status").unwrap_or("");
        let mut w = s.split_whitespace();
        (
            w.next().unwrap_or(""),
            w.next().unwrap_or(""),
            w.next().unwrap_or(""),
        )
    }

    pub fn is_installed(&self) -> bool {
        matches!(self.status().2, "installed")
    }

    pub fn is_present(&self) -> bool {
        !matches!(self.status().2, "" | "not-installed")
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        for (k, v) in &self.fields {
            out.push_str(k);
            out.push_str(": ");
            out.push_str(v);
            out.push('\n');
        }
        out
    }
}

pub struct StatusDb {
    pub stanzas: Vec<Stanza>,
}

impl StatusDb {
    pub fn load(admindir: &Path) -> Result<Self, String> {
        let updates = admindir.join("updates");
        if let Ok(rd) = fs::read_dir(&updates) {
            for ent in rd.flatten() {
                if let Some(s) = ent.file_name().to_str() {
                    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(format!("unmerged journal in {}: {s}", updates.display()));
                    }
                }
            }
        }
        let status_path = admindir.join("status");
        let raw = match fs::read_to_string(&status_path) {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("cannot read {}: {e}", status_path.display())),
        };
        let mut stanzas = Vec::new();
        for block in raw.split("\n\n") {
            let trimmed = block.trim_matches('\n');
            if !trimmed.is_empty() {
                stanzas.push(Stanza::parse(trimmed)?);
            }
        }
        Ok(Self { stanzas })
    }

    pub fn find_idx(&self, name: &str, arch: Option<&str>) -> Option<usize> {
        self.stanzas.iter().position(|s| {
            s.name() == name && arch.is_none_or(|a| s.arch() == a || a.is_empty())
        })
    }

    pub fn upsert(&mut self, stanza: Stanza) {
        let name = stanza.name().to_string();
        let arch = stanza.arch().to_string();
        if let Some(idx) = self.stanzas.iter().position(|s| {
            s.name() == name && (s.arch() == arch || s.arch().is_empty())
        }) {
            self.stanzas[idx] = stanza;
        } else {
            self.stanzas.push(stanza);
        }
    }

    pub fn save_atomic(&self, admindir: &Path) -> Result<(), String> {
        fs::create_dir_all(admindir).map_err(|e| e.to_string())?;
        let status_path = admindir.join("status");
        let new_path = admindir.join("status-new");
        let old_path = admindir.join("status-old");

        let mut content = String::new();
        for (i, s) in self.stanzas.iter().enumerate() {
            if i > 0 {
                content.push('\n');
            }
            content.push_str(&s.serialize());
        }

        {
            let mut f = File::create(&new_path).map_err(|e| e.to_string())?;
            f.write_all(content.as_bytes()).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
        }
        if status_path.exists() {
            let _ = fs::copy(&status_path, &old_path);
            if let Ok(f) = File::open(&old_path) {
                let _ = f.sync_all();
            }
        }
        fs::rename(&new_path, &status_path).map_err(|e| e.to_string())?;
        if let Ok(dir) = File::open(admindir) {
            let _ = dir.sync_all();
        }
        Ok(())
    }
}

struct Diversion {
    to: String,
    by: String,
}

fn load_diversions(admindir: &Path) -> BTreeMap<String, Diversion> {
    let mut map = BTreeMap::new();
    let Ok(raw) = fs::read_to_string(admindir.join("diversions")) else {
        return map;
    };
    let lines: Vec<&str> = raw.lines().collect();
    for chunk in lines.chunks_exact(3) {
        map.insert(
            chunk[0].to_string(),
            Diversion {
                to: chunk[1].to_string(),
                by: chunk[2].to_string(),
            },
        );
    }
    map
}

fn resolve_diverted(abs_slash: &str, pkg: &str, divs: &BTreeMap<String, Diversion>) -> String {
    if let Some(d) = divs.get(abs_slash) {
        if d.by != pkg {
            return d.to.clone();
        }
    }
    abs_slash.to_string()
}

fn info_prefix(admindir: &Path, pkg: &str, arch: &str, suffix: &str) -> PathBuf {
    let multi = admindir.join("info").join(format!("{pkg}:{arch}.{suffix}"));
    if multi.exists() {
        return multi;
    }
    admindir.join("info").join(format!("{pkg}.{suffix}"))
}

fn run_maint_script(
    root: &Path,
    admindir: &Path,
    pkg: &str,
    arch: &str,
    script: &str,
    args: &[&str],
) -> Result<(), String> {
    if root != Path::new("/") {
        return Ok(());
    }
    let path = info_prefix(admindir, pkg, arch, script);
    if !path.is_file() {
        return Ok(());
    }
    let status = Command::new(&path)
        .args(args)
        .env("DPKG_MAINTSCRIPT_PACKAGE", pkg)
        .env("DPKG_MAINTSCRIPT_ARCH", arch)
        .env("DPKG_MAINTSCRIPT_NAME", script)
        .status()
        .or_else(|_| {
            Command::new("/bin/sh")
                .arg(&path)
                .args(args)
                .env("DPKG_MAINTSCRIPT_PACKAGE", pkg)
                .env("DPKG_MAINTSCRIPT_ARCH", arch)
                .env("DPKG_MAINTSCRIPT_NAME", script)
                .status()
        })
        .map_err(|e| format!("failed to run {script} for {pkg}: {e}"))?;
    if !status.success() {
        return Err(format!(
            "subprocess {script} script for {pkg} returned error exit status {}",
            status.code().unwrap_or(1)
        ));
    }
    Ok(())
}

fn dependency_atom(value: &str) -> (&str, Option<&str>) {
    let (name, constraint) = match value.trim().split_once('(') {
        Some((name, rest)) => (name.trim(), Some(rest.trim_end_matches(')').trim())),
        None => (value.trim(), None),
    };
    (name.split(':').next().unwrap_or(name), constraint)
}

fn matches_dependency(package: &Stanza, dependency: &str) -> bool {
    let (name, constraint) = dependency_atom(dependency);
    if package.name() == name {
        return constraint.is_none_or(|want| check_ver_constraint(package.get("Version").unwrap_or(""), want));
    }
    package.get("Provides").is_some_and(|provides| {
        provides.split(',').any(|provided| {
            let (alias, version) = dependency_atom(provided);
            alias == name && constraint.is_none_or(|want| {
                version.and_then(|v| v.strip_prefix('=')).is_some_and(|v| check_ver_constraint(v.trim(), want))
            })
        })
    })
}

fn check_depends_satisfied(depends_str: &str, db: &StatusDb, allow_unpacked: bool) -> Result<(), String> {
    for group in depends_str.split(',').map(str::trim).filter(|group| !group.is_empty()) {
        if !group.split('|').any(|alt| db.stanzas.iter().any(|st| {
            (st.is_installed() || allow_unpacked && st.status().2 == "unpacked")
                && matches_dependency(st, alt)
        })) {
            return Err(format!("dependency problems: {group} is not satisfied"));
        }
    }
    Ok(())
}

fn check_ver_constraint(installed: &str, constraint: &str) -> bool {
    let mut parts = constraint.split_whitespace();
    let Some(op) = parts.next() else {
        return true;
    };
    let Some(req) = parts.next() else {
        return true;
    };
    let Some(ord) = version::cmp_str(installed.as_bytes(), req.as_bytes()) else {
        return false;
    };
    match op {
        "<<" | "<" => ord.is_lt(),
        "<=" => ord.is_le(),
        "=" => ord.is_eq(),
        ">=" => ord.is_ge(),
        ">>" | ">" => ord.is_gt(),
        _ => false,
    }
}

pub fn audit(admindir: &Path) -> Result<(), String> {
    let db = StatusDb::load(admindir)?;
    for s in &db.stanzas {
        let (want, eflag, state) = s.status();
        if eflag == "reinstreq" {
            println!("Package {} ({}) requires reinstallation.", s.name(), s.arch());
        } else if !matches!(state, "installed" | "not-installed" | "config-files" | "") {
            println!(
                "Package {} is in state {state} (desired: {want}).",
                s.name()
            );
        }
    }
    Ok(())
}

fn validate_pkg_name(pkg: &str) -> Result<(), String> {
    let b = pkg.as_bytes();
    if b.len() < 2
        || b.len() > 96
        || !b[0].is_ascii_alphanumeric()
        || pkg.contains("..")
        || !b
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.'))
    {
        return Err(format!("invalid Debian package name: {pkg:?}"));
    }
    Ok(())
}

fn validate_symlink_target(abs_link_path: &str, target: &str) -> io::Result<()> {
    if target.is_empty() || target.contains('\0') {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid symlink target"));
    }
    if target.starts_with('/') {
        return Ok(());
    }
    let mut depth: isize = abs_link_path
        .trim_start_matches('/')
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .count()
        .saturating_sub(1) as isize;
    for comp in target.split('/') {
        if comp.is_empty() || comp == "." {
            continue;
        }
        if comp == ".." {
            depth -= 1;
            if depth < 0 {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "symlink target escapes root via '..'",
                ));
            }
        } else {
            depth += 1;
        }
    }
    Ok(())
}

fn resolve_confined(root: &Path, abs_slash: &str, create_parents: bool) -> io::Result<PathBuf> {
    if abs_slash.contains('\0') {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "NUL in path"));
    }
    let mut parts: Vec<String> = abs_slash
        .trim_start_matches('/')
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .map(|s| s.to_string())
        .collect();
    if parts.iter().any(|s| s == "..") {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "path traversal '..'"));
    }
    if parts.is_empty() {
        return Ok(root.to_path_buf());
    }
    let leaf = parts.pop().unwrap();
    let mut resolved: Vec<String> = Vec::new();
    let mut hops = 0usize;
    let mut idx = 0usize;
    while idx < parts.len() {
        let seg = &parts[idx];
        if seg == ".." {
            resolved.pop().ok_or_else(|| {
                io::Error::new(io::ErrorKind::PermissionDenied, "symlink parent escapes root")
            })?;
            idx += 1;
            continue;
        }
        if seg.is_empty() || seg == "." {
            idx += 1;
            continue;
        }
        resolved.push(seg.clone());
        let mut cur = root.to_path_buf();
        for r in &resolved {
            cur.push(r);
        }
        match cur.symlink_metadata() {
            Ok(meta) if meta.file_type().is_symlink() => {
                hops += 1;
                if hops > 16 {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "symlink loop under root"));
                }
                let target = fs::read_link(&cur)?;
                let tstr = target.to_string_lossy();
                if tstr.contains('\0') {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "NUL in symlink"));
                }
                resolved.pop();
                if tstr.starts_with('/') {
                    resolved.clear();
                }
                let mut rest: Vec<String> = tstr
                    .trim_start_matches('/')
                    .split('/')
                    .filter(|s| !s.is_empty() && *s != ".")
                    .map(|s| s.to_string())
                    .collect();
                rest.extend(parts.drain(idx + 1..));
                parts.truncate(idx);
                parts.extend(rest);
                continue;
            }
            Ok(meta) if !meta.is_dir() => {
                return Err(io::Error::new(io::ErrorKind::NotADirectory, "parent is not a directory"));
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if !create_parents {
                    return Err(e);
                }
                fs::create_dir(&cur)?;
            }
            Err(e) => return Err(e),
        }
        idx += 1;
    }
    let mut final_path = root.to_path_buf();
    for r in &resolved {
        final_path.push(r);
    }
    final_path.push(leaf);
    Ok(final_path)
}

fn write_atomic_file(path: &Path, data: &[u8], mode: Option<u32>) -> Result<(), String> {
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    {
        let mut f = File::create(&tmp).map_err(|e| e.to_string())?;
        f.write_all(data).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    if let Some(m) = mode {
        fs::set_permissions(&tmp, fs::Permissions::from_mode(m & 0o7777))
            .map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn unpack_deb(root: &Path, admindir: &Path, deb_path: &Path) -> Result<(String, String), String> {
    let _lock = LockGuard::acquire(admindir)?;
    let mut control_files: BTreeMap<String, (u32, Vec<u8>)> = BTreeMap::new();
    let mut control_total = 0u64;
    deb::stream_member(deb_path, "control.tar", |r| {
        deb::visit_tar_entries(r, |ent, reader| {
            if !ent.path.is_empty() && (ent.kind == b'0' || ent.kind == 0) {
                control_total = control_total.saturating_add(ent.size);
                if control_total > 8 * 1024 * 1024 {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "control.tar exceeds 8 MiB limit"));
                }
                let mut data = Vec::new();
                reader.read_to_end(&mut data)?;
                control_files.insert(ent.path, (ent.mode, data));
            }
            Ok(())
        })
    })
    .map_err(|e| format!("failed to read control.tar from {}: {e}", deb_path.display()))?;

    let control_bytes = control_files
        .get("control")
        .ok_or_else(|| "missing control file in deb".to_string())?;
    let control_text = std::str::from_utf8(&control_bytes.1)
        .map_err(|_| "control file is not UTF-8".to_string())?;
    let mut ctrl = Stanza::parse(control_text.trim_matches('\n'))?;
    let pkg = ctrl.name().to_string();
    let ver = ctrl.get("Version").unwrap_or("").to_string();
    let arch = ctrl.arch().to_string();
    if pkg.is_empty() || ver.is_empty() || arch.is_empty() {
        return Err("deb control missing Package, Version or Architecture".into());
    }
    validate_pkg_name(&pkg)?;
    if arch != "all" && arch != NATIVE_ARCH {
        return Err(format!("package architecture ({arch}) does not match system ({NATIVE_ARCH})"));
    }

    let mut db = StatusDb::load(admindir)?;
    if let Some(pre_dep) = ctrl.get("Pre-Depends") {
        check_depends_satisfied(pre_dep, &db, false)?;
    }

    let prev = db.find_idx(&pkg, Some(&arch)).map(|i| db.stanzas[i].clone());
    let old_ver = prev
        .as_ref()
        .filter(|s| s.is_present())
        .and_then(|s| s.get("Version"))
        .map(|v| v.to_string());

    let conffiles_set: BTreeSet<String> = control_files
        .get("conffiles")
        .map(|(_, d)| {
            String::from_utf8_lossy(d)
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default();

    // Stage control scripts temporarily under info/
    let info_dir = admindir.join("info");
    fs::create_dir_all(&info_dir).map_err(|e| e.to_string())?;
    if let Some((_, preinst_data)) = control_files.get("preinst") {
        let tmp_pre = info_dir.join(format!("{pkg}.preinst.tmp"));
        fs::write(&tmp_pre, preinst_data).map_err(|e| e.to_string())?;
        fs::set_permissions(&tmp_pre, fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
        if root == Path::new("/") {
            let mut args = Vec::new();
            if let Some(ref ov) = old_ver {
                args.push("upgrade");
                args.push(ov.as_str());
            } else {
                args.push("install");
            }
            let status = Command::new(&tmp_pre)
                .args(&args)
                .env("DPKG_MAINTSCRIPT_PACKAGE", &pkg)
                .env("DPKG_MAINTSCRIPT_ARCH", &arch)
                .env("DPKG_MAINTSCRIPT_NAME", "preinst")
                .status()
                .map_err(|e| format!("preinst execution failed: {e}"))?;
            if !status.success() {
                let _ = fs::remove_file(&tmp_pre);
                return Err("preinst script failed".into());
            }
        }
        let _ = fs::remove_file(&tmp_pre);
    }

    let old_list_raw = prev.as_ref().and_then(|old_st| {
        let old_list = info_prefix(admindir, &pkg, old_st.arch(), "list");
        fs::read_to_string(old_list).ok()
    });

    let mut journal_ctrl = ctrl.clone();
    journal_ctrl.set("Status", "install reinstreq half-installed");
    db.upsert(journal_ctrl);
    db.save_atomic(admindir)?;

    let divs = load_diversions(admindir);
    let mut file_list: Vec<String> = vec!["/.".to_string()];

    deb::stream_member(deb_path, "data.tar", |r| {
        deb::visit_tar_entries(r, |ent, reader| {
            if ent.path.is_empty() {
                return Ok(());
            }
            let raw_abs = format!("/{}", ent.path);
            file_list.push(raw_abs.clone());
            let target_abs = resolve_diverted(&raw_abs, &pkg, &divs);
            let dst = resolve_confined(root, &target_abs, true)?;

            match ent.kind {
                b'5' => {
                    if let Ok(meta) = dst.symlink_metadata() {
                        if !meta.is_dir() && !meta.file_type().is_symlink() {
                            return Err(io::Error::new(io::ErrorKind::AlreadyExists, "non-directory collides with dir"));
                        }
                    } else {
                        fs::create_dir(&dst)?;
                        let _ = fs::set_permissions(&dst, fs::Permissions::from_mode(ent.mode & 0o7777));
                    }
                }
                b'0' | 0 => {
                    let dst = if conffiles_set.contains(&raw_abs) && dst.symlink_metadata().is_ok() {
                        PathBuf::from(format!("{}.dpkg-dist", dst.display()))
                    } else {
                        dst
                    };
                    let tmp = PathBuf::from(format!("{}.dpkg-new", dst.display()));
                    let _ = fs::remove_file(&tmp);
                    let result = (|| {
                        let mut file = File::create_new(&tmp)?;
                        file.set_permissions(fs::Permissions::from_mode(ent.mode & 0o7777))?;
                        deb::write_member(reader, &mut file, ent.size)?;
                        fs::rename(&tmp, &dst)
                    })();
                    if result.is_err() {
                        let _ = fs::remove_file(&tmp);
                    }
                    result?;
                }
                b'2' => {
                    validate_symlink_target(&target_abs, &ent.linkname)?;
                    let tmp = PathBuf::from(format!("{}.dpkg-new", dst.display()));
                    let _ = fs::remove_file(&tmp);
                    unix_fs::symlink(&ent.linkname, &tmp)?;
                    fs::rename(&tmp, &dst)?;
                }
                b'1' => {
                    let link_rel = sanitize_rel_path(&ent.linkname)?;
                    let link_abs = resolve_diverted(&format!("/{link_rel}"), &pkg, &divs);
                    let src_hard = resolve_confined(root, &link_abs, false)?;
                    let tmp = PathBuf::from(format!("{}.dpkg-new", dst.display()));
                    let _ = fs::remove_file(&tmp);
                    fs::hard_link(&src_hard, &tmp)?;
                    fs::rename(&tmp, &dst)?;
                }
                _ => {}
            }
            Ok(())
        })
    })
    .map_err(|e| format!("failed to unpack data.tar from {}: {e}", deb_path.display()))?;

    // Write info/<pkg>.* metadata atomically
    let list_path = info_dir.join(format!("{pkg}.list"));
    let mut list_data = String::new();
    for p in &file_list {
        list_data.push_str(p);
        list_data.push('\n');
    }
    write_atomic_file(&list_path, list_data.as_bytes(), Some(0o644))?;
    for (name, (mode, data)) in &control_files {
        if name == "control" {
            continue;
        }
        let meta_path = info_dir.join(format!("{pkg}.{name}"));
        write_atomic_file(&meta_path, data, Some(*mode))?;
    }

    // Remove stale files from old version not in new file_list
    let new_set: BTreeSet<&str> = file_list.iter().map(|s| s.as_str()).collect();
    if let Some(old_raw) = old_list_raw {
        for line in old_raw.lines().rev() {
            if !new_set.contains(line) && line != "/." {
                if let Ok(p) = resolve_confined(root, line, false) {
                    if p.symlink_metadata().is_ok_and(|m| m.is_file() || m.file_type().is_symlink()) {
                        let _ = fs::remove_file(&p);
                    }
                }
            }
        }
    }

    ctrl.set("Status", "install ok unpacked");
    db.upsert(ctrl);
    db.save_atomic(admindir)?;
    println!("Unpacking {pkg} ({ver}) ...");
    Ok((pkg, arch))
}

pub fn configure_pkg(root: &Path, admindir: &Path, pkg_spec: &str) -> Result<(), String> {
    let _lock = LockGuard::acquire(admindir)?;
    let (name, arch_opt) = match pkg_spec.split_once(':') {
        Some((n, a)) => (n, Some(a)),
        None => (pkg_spec, None),
    };
    validate_pkg_name(name)?;
    let mut db = StatusDb::load(admindir)?;
    let idx = db
        .find_idx(name, arch_opt)
        .ok_or_else(|| format!("package {pkg_spec} is not unpacked"))?;
    let st = db.stanzas[idx].clone();
    let (_, _, state) = st.status();
    if state == "installed" {
        return Ok(());
    }
    if state != "unpacked" && state != "half-configured" {
        return Err(format!("package {name} is in state {state}, cannot configure"));
    }
    if let Some(deps) = st.get("Depends") {
        check_depends_satisfied(deps, &db, false)?;
    }
    let ver = st.get("Version").unwrap_or("").to_string();
    let arch = st.arch().to_string();
    println!("Setting up {name} ({ver}) ...");
    run_maint_script(root, admindir, name, &arch, "postinst", &["configure", ""])?;

    db.stanzas[idx].set("Status", "install ok installed");
    db.save_atomic(admindir)?;
    Ok(())
}

pub fn configure_all(root: &Path, admindir: &Path) -> Result<(), String> {
    let pending: Vec<String> = {
        let _lock = LockGuard::acquire(admindir)?;
        let db = StatusDb::load(admindir)?;
        db.stanzas
            .iter()
            .filter(|s| matches!(s.status().2, "unpacked" | "half-configured"))
            .map(|s| {
                let n = s.name();
                let a = s.arch();
                if a.is_empty() || a == "all" { n.to_string() } else { format!("{n}:{a}") }
            })
            .collect()
    };
    for spec in pending {
        configure_pkg(root, admindir, &spec)?;
    }
    Ok(())
}

fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 { msg.push(0); }
    msg.extend_from_slice(&bit_len.to_le_bytes());
    let mut st = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476];
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([chunk[i*4], chunk[i*4+1], chunk[i*4+2], chunk[i*4+3]]);
        }
        let [mut a, mut b, mut c, mut d] = st;
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let tmp = d; d = c; c = b;
            b = b.wrapping_add(a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]).rotate_left(S[i]));
            a = tmp;
        }
        st[0] = st[0].wrapping_add(a); st[1] = st[1].wrapping_add(b);
        st[2] = st[2].wrapping_add(c); st[3] = st[3].wrapping_add(d);
    }
    let mut out = String::with_capacity(32);
    for w in st {
        for b in w.to_le_bytes() {
            out.push_str(&format!("{b:02x}"));
        }
    }
    out
}

pub fn verify_pkgs(root: &Path, admindir: &Path, targets: &[String]) -> Result<bool, String> {
    let db = StatusDb::load(admindir)?;
    let divs = load_diversions(admindir);
    let mut ok = true;
    let list: Vec<&Stanza> = if targets.is_empty() {
        db.stanzas.iter().filter(|s| s.is_installed()).collect()
    } else {
        targets
            .iter()
            .filter_map(|t| {
                let (n, a) = match t.split_once(':') { Some((x, y)) => (x, Some(y)), None => (t.as_str(), None) };
                db.find_idx(n, a).map(|i| &db.stanzas[i])
            })
            .collect()
    };
    for st in list {
        let name = st.name();
        let arch = st.arch();
        let md5_path = info_prefix(admindir, name, arch, "md5sums");
        let Ok(raw) = fs::read_to_string(&md5_path) else { continue; };
        for line in raw.lines() {
            let Some((want_hex, rel)) = line.split_once("  ") else { continue; };
            let abs = format!("/{}", rel.trim_start_matches('/'));
            let tgt = resolve_diverted(&abs, name, &divs);
            let Ok(fs_path) = resolve_confined(root, &tgt, false) else {
                println!("missing     {abs}");
                ok = false;
                continue;
            };
            match fs::read(&fs_path) {
                Ok(bytes) => {
                    if md5_hex(&bytes) != want_hex {
                        println!("??5??????   {abs}");
                        ok = false;
                    }
                }
                Err(_) => {
                    println!("missing     {abs}");
                    ok = false;
                }
            }
        }
    }
    Ok(ok)
}

pub fn remove_or_purge(root: &Path, admindir: &Path, pkg_spec: &str, purge: bool) -> Result<(), String> {
    let _lock = LockGuard::acquire(admindir)?;
    let (name, arch_opt) = match pkg_spec.split_once(':') {
        Some((n, a)) => (n, Some(a)),
        None => (pkg_spec, None),
    };
    validate_pkg_name(name)?;
    let mut db = StatusDb::load(admindir)?;
    let idx = db
        .find_idx(name, arch_opt)
        .ok_or_else(|| format!("package {pkg_spec} is not installed"))?;
    let st = db.stanzas[idx].clone();
    if !st.is_present() {
        return Err(format!("package {pkg_spec} is not installed"));
    }
    let arch = st.arch().to_string();
    let ver = st.get("Version").unwrap_or("").to_string();

    // Only reject removals that invalidate a dependency satisfied by this package.
    for other in &db.stanzas {
        if other.name() == name || !other.is_installed() {
            continue;
        }
        for field in ["Pre-Depends", "Depends"] {
            for group in other.get(field).unwrap_or("").split(',') {
                let affected = group.split('|').any(|alt| matches_dependency(&st, alt));
                let still_satisfied = group.split('|').any(|alt| {
                    db.stanzas.iter().enumerate().any(|(index, pkg)| {
                        index != idx && pkg.is_installed() && matches_dependency(pkg, alt)
                    })
                });
                if affected && !still_satisfied {
                    return Err(format!("dependency problems: {} requires {group}", other.name()));
                }
            }
        }
    }

    let action = if purge { "Purging configuration files for" } else { "Removing" };
    println!("{action} {name} ({ver}) ...");

    if st.status().2 != "config-files" {
        run_maint_script(root, admindir, name, &arch, "prerm", &["remove"])?;
    }

    let info_dir = admindir.join("info");
    let list_file = info_prefix(admindir, name, &arch, "list");
    let conffiles_file = info_prefix(admindir, name, &arch, "conffiles");
    let conffiles: BTreeSet<String> = fs::read_to_string(&conffiles_file)
        .map(|s| s.lines().map(|l| l.trim().to_string()).collect())
        .unwrap_or_default();

    // Collect paths owned by other packages so shared directories are preserved
    let mut other_paths = BTreeSet::new();
    if let Ok(rd) = fs::read_dir(&info_dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            if p == list_file {
                continue;
            }
            if p.extension().is_some_and(|e| e == "list") {
                if let Ok(txt) = fs::read_to_string(&p) {
                    for line in txt.lines() {
                        other_paths.insert(line.to_string());
                    }
                }
            }
        }
    }

    let divs = load_diversions(admindir);
    if let Ok(raw_list) = fs::read_to_string(&list_file) {
        let mut paths: Vec<&str> = raw_list.lines().filter(|l| !l.is_empty() && *l != "/.").collect();
        paths.reverse();
        for p in paths {
            if !purge && conffiles.contains(p) {
                continue;
            }
            let diverted_by_me = divs.get(p).is_some_and(|d| d.by == name);
            if other_paths.contains(p) && !diverted_by_me {
                continue;
            }
            let target_abs = resolve_diverted(p, name, &divs);
            if let Ok(fs_path) = resolve_confined(root, &target_abs, false) {
                if let Ok(meta) = fs_path.symlink_metadata() {
                    if meta.file_type().is_dir() {
                        let _ = fs::remove_dir(&fs_path);
                    } else {
                        let _ = fs::remove_file(&fs_path);
                    }
                }
            }
        }
    }

    if purge {
        for cf in &conffiles {
            if let Ok(p) = resolve_confined(root, cf, false) {
                let _ = fs::remove_file(&p);
                let _ = fs::remove_file(format!("{}.dpkg-dist", p.display()));
            }
        }
    }

    if st.status().2 != "config-files" {
        run_maint_script(root, admindir, name, &arch, "postrm", &["remove"])?;
    }
    if purge {
        run_maint_script(root, admindir, name, &arch, "postrm", &["purge"])?;
        if let Ok(rd) = fs::read_dir(&info_dir) {
            let pfx1 = format!("{name}.");
            let pfx2 = format!("{name}:{arch}.");
            for ent in rd.flatten() {
                if let Some(fname) = ent.file_name().to_str() {
                    if fname.starts_with(&pfx1) || fname.starts_with(&pfx2) {
                        let _ = fs::remove_file(ent.path());
                    }
                }
            }
        }
        db.stanzas.remove(idx);
    } else if !conffiles.is_empty() {
        db.stanzas[idx].set("Status", "deinstall ok config-files");
    } else {
        if let Ok(rd) = fs::read_dir(&info_dir) {
            let pfx1 = format!("{name}.");
            let pfx2 = format!("{name}:{arch}.");
            for ent in rd.flatten() {
                if let Some(fname) = ent.file_name().to_str() {
                    if fname.starts_with(&pfx1) || fname.starts_with(&pfx2) {
                        let _ = fs::remove_file(ent.path());
                    }
                }
            }
        }
        db.stanzas.remove(idx);
    }

    db.save_atomic(admindir)?;
    Ok(())
}
