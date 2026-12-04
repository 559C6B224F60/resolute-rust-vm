// SPDX-License-Identifier: MIT

use core::cmp::Ordering;
use resolute_nostd_core::{debian_version::cmp_str, input::Input, read_path_all, regex::Regex};
use resolute_os_rt::{O_RDONLY, basename, sys_unlink, write_str, write_u64};

use crate::{NATIVE_ARCH, ensure_dir_p, run_dpkg, trim_ws};
use crate::repository::{self, DownloadError, Integrity, LISTS, SequentialFile, Staged, concat, decimal, origin, url};
use crate::transport::{Fd, words};

const ARCHIVES: &[u8] = b"/var/cache/apt/archives/";
const EXTENDED_STATES: &[u8] = b"/var/lib/apt/extended_states";
const PLAN_CAPACITY: usize = 96;

#[derive(Clone, Copy)]
struct Field<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> Field<N> {
    const EMPTY: Self = Self { bytes: [0; N], len: 0 };

    fn new(bytes: &[u8]) -> Option<Self> {
        let mut field = Self::EMPTY;
        field.bytes.get_mut(..bytes.len())?.copy_from_slice(bytes);
        field.len = bytes.len();
        Some(field)
    }

    fn get(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    fn is_empty(&self) -> bool {
        self.len == 0
    }
}

struct Record {
    name: Field<128>,
    version: Field<128>,
    filename: Field<256>,
    sha: Field<64>,
    arch: Field<32>,
    depends: Field<4096>,
    pre_depends: Field<4096>,
    description: Field<512>,
    relations: Relations,
    size: Option<usize>,
    installed: bool,
    held: bool,
    essential: bool,
}

impl Record {
    const EMPTY: Self = Self {
        name: Field::EMPTY, version: Field::EMPTY, filename: Field::EMPTY,
        sha: Field::EMPTY, arch: Field::EMPTY, depends: Field::EMPTY,
        pre_depends: Field::EMPTY, description: Field::EMPTY, relations: Relations::EMPTY,
        size: None, installed: false, held: false, essential: false,
    };

    fn field(&mut self, line: &[u8]) -> Option<()> {
        let Some(colon) = line.iter().position(|&b| b == b':') else { return Some(()) };
        let value = trim_ws(&line[colon + 1..]);
        match &line[..colon] {
            b"Package" => self.name = Field::new(value)?,
            b"Version" => self.version = Field::new(value)?,
            b"Filename" => self.filename = Field::new(value)?,
            b"SHA256" => self.sha = Field::new(value)?,
            b"Architecture" => self.arch = Field::new(value)?,
            b"Depends" => self.depends = Field::new(value)?,
            b"Pre-Depends" => self.pre_depends = Field::new(value)?,
            b"Description" => self.description = Field::new(&value[..value.len().min(512)])?,
            b"Provides" => self.relations.provides = Field::new(value)?,
            b"Conflicts" => self.relations.conflicts = Field::new(value)?,
            b"Breaks" => self.relations.breaks = Field::new(value)?,
            b"Essential" | b"Protected" => self.essential |= value.eq_ignore_ascii_case(b"yes"),
            b"Size" => self.size = decimal(value),
            b"Status" => {
                self.held = value == b"hold ok installed";
                self.installed = value == b"install ok installed" || self.held;
            }
            _ => {}
        }
        Some(())
    }

    fn native(&self) -> bool {
        self.arch.is_empty() || self.arch.get() == b"all" || self.arch.get() == NATIVE_ARCH
    }

    fn binding(&self) -> Binding<'_> {
        Binding { name: self.name.get(), version: self.version.get(), relations: &self.relations }
    }
}

fn line(
    input: &mut Input<impl FnMut(&mut [u8]) -> Option<usize>>,
    out: &mut [u8],
) -> Option<(usize, bool)> {
    let mut count = 0;
    let mut overflow = false;
    loop {
        let bytes = input.available()?;
        if bytes.is_empty() {
            return (count > 0 || overflow).then_some((count, overflow));
        }
        let newline = bytes.iter().position(|&b| b == b'\n');
        let size = newline.unwrap_or(bytes.len());
        let take = size.min(out.len() - count);
        out[count..count + take].copy_from_slice(&bytes[..take]);
        count += take;
        overflow |= take != size;
        input.consume(size + usize::from(newline.is_some()));
        if newline.is_some() {
            return Some((count, overflow));
        }
    }
}

fn read_records(file: &Fd, target: Option<&[u8]>, mut visit: impl FnMut(&[u8], Record), base: &mut Field<512>) {
    let mut file = SequentialFile::new(file);
    let mut input = Input::new(|buf: &mut [u8]| file.read(buf));
    let mut buf = [0; 8192];
    let mut record = None::<Record>;
    let mut skip = false;
    let mut first = true;
    loop {
        let next_line = line(&mut input, &mut buf);
        let (len, overflow) = next_line.unwrap_or((0, false));
        let content = buf[..len].strip_suffix(b"\r").unwrap_or(&buf[..len]);
        if first {
            first = false;
            if let Some(value) = origin(content) {
                *base = Field::new(value).unwrap_or(Field::EMPTY);
                continue;
            }
        }
        if content.is_empty() {
            if let Some(record) = record.take() {
                if !skip && valid_name(record.name.get()) && !record.version.is_empty() && record.native() {
                    visit(base.get(), record);
                }
            }
            if next_line.is_none() {
                break;
            }
            skip = false;
        } else if let Some(value) = content.strip_prefix(b"Package:") {
            let name = trim_ws(value);
            if target.is_none_or(|target| name == target) && !overflow {
                if let Some(field) = Field::new(name) {
                    record.get_or_insert(Record::EMPTY).name = field;
                } else {
                    skip = true;
                }
            } else {
                skip = true;
            }
        } else if !skip && !content.starts_with(b" ") && !content.starts_with(b"\t") {
            let required = [b"Depends:".as_slice(), b"Pre-Depends:", b"Provides:", b"Conflicts:",
                b"Breaks:", b"Filename:", b"Version:", b"SHA256:"];
            if (overflow && required.iter().any(|p| content.starts_with(p)))
                || record.get_or_insert(Record::EMPTY).field(content).is_none()
            {
                skip = true;
            }
        }
    }
}

fn valid_name(name: &[u8]) -> bool {
    name.first().is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && name.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"+.-".contains(b))
}

#[derive(Clone, Copy)]
struct Request<'a> {
    name: &'a [u8],
    relation: &'a [u8],
    version: &'a [u8],
}

impl<'a> Request<'a> {
    fn parse(value: &'a [u8]) -> Option<Self> {
        let value = trim_ws(value);
        let end = value.iter().position(|b| b.is_ascii_whitespace() || *b == b'(').unwrap_or(value.len());
        let raw = &value[..end];
        let name = if let Some(colon) = raw.iter().position(|&b| b == b':') {
            if !matches!(&raw[colon + 1..], b"any" | b"native") && &raw[colon + 1..] != NATIVE_ARCH {
                return None;
            }
            &raw[..colon]
        } else {
            raw
        };
        if !valid_name(name) {
            return None;
        }
        let tail = trim_ws(&value[end..]);
        if tail.is_empty() {
            return Some(Self { name, relation: b"", version: b"" });
        }
        let mut constraints = words(tail.strip_prefix(b"(")?.strip_suffix(b")")?);
        let relation = constraints.next()?;
        let version = constraints.next()?;
        if !matches!(relation, b"<<" | b"<=" | b"=" | b">=" | b">>") || constraints.next().is_some() {
            return None;
        }
        Some(Self { name, relation, version })
    }

    fn accepts(self, version: &[u8]) -> bool {
        match (self.relation, cmp_str(version, self.version)) {
            (b"", _) => true,
            (b"<<", Some(Ordering::Less)) | (b">>", Some(Ordering::Greater))
            | (b"=", Some(Ordering::Equal))
            | (b"<=", Some(Ordering::Less | Ordering::Equal))
            | (b">=", Some(Ordering::Greater | Ordering::Equal)) => true,
            _ => false,
        }
    }
}

#[derive(Clone, Copy)]
struct Relations {
    provides: Field<1024>,
    conflicts: Field<1024>,
    breaks: Field<1024>,
}

impl Relations {
    const EMPTY: Self = Self { provides: Field::EMPTY, conflicts: Field::EMPTY, breaks: Field::EMPTY };
}

#[derive(Clone, Copy)]
struct Binding<'a> {
    name: &'a [u8],
    version: &'a [u8],
    relations: &'a Relations,
}

impl Binding<'_> {
    fn satisfies(self, req: Request<'_>) -> bool {
        (self.name == req.name && req.accepts(self.version))
            || self.relations.provides.get().split(|&b| b == b',')
                .filter_map(Request::parse)
                .any(|provides| provides.name == req.name && (req.relation.is_empty()
                    || provides.relation == b"=" && req.accepts(provides.version)))
    }

    fn excludes(self, other: Self) -> bool {
        [self.relations.conflicts.get(), self.relations.breaks.get()].into_iter()
            .flat_map(|field| field.split(|&b| b == b','))
            .filter_map(Request::parse)
            .any(|req| other.satisfies(req))
    }

    fn conflicts_with(self, other: Self) -> bool {
        self.name != other.name && (self.excludes(other) || other.excludes(self))
    }
}

fn repository_records(target: Option<&[u8]>, mut visit: impl FnMut(&[u8], Record)) -> Option<()> {
    repository::entries(LISTS, |name| {
        if !name.ends_with(b"_Packages") {
            return Some(());
        }
        let mut path = [0; 512];
        let n = concat(&mut path, &[LISTS, name])?;
        let Some(file) = Fd::open(&path[..n], O_RDONLY, 0) else { return Some(()) };
        // Read v1.0 sidecars while old images migrate to indexes with an inline origin.
        let prev_len = concat(&mut path[n..], &[b".url"])?;
        let mut base = read_path_all(&path[..n + prev_len], 1024)
            .and_then(|v| Field::new(trim_ws(v.as_slice())))
            .unwrap_or(Field::EMPTY);
        read_records(&file, target, &mut visit, &mut base);
        Some(())
    })
}

fn best(request: Request<'_>, providers: bool, mut admissible: impl FnMut(&Record) -> bool)
    -> Option<(Record, Field<512>)>
{
    let mut selected: Option<(Record, Field<512>)> = None;
    repository_records((!providers).then_some(request.name), |base, record| {
        if record.binding().satisfies(request)
            && record.size.is_some() && record.sha.len == 64 && !record.filename.is_empty()
            && !base.is_empty()
            && selected.as_ref().is_none_or(|(prev, _)| {
                cmp_str(record.version.get(), prev.version.get()) == Some(Ordering::Greater)
            })
            && admissible(&record)
        {
            if let Some(origin) = Field::new(base) {
                selected = Some((record, origin));
            }
        }
    })?;
    selected
}

fn installed_records(target: Option<&[u8]>, mut visit: impl FnMut(Record)) -> Option<()> {
    let file = Fd::open(b"/var/lib/dpkg/status", O_RDONLY, 0)?;
    let mut ignored_origin = Field::EMPTY;
    read_records(&file, target, |_, record| {
        if record.installed {
            visit(record);
        }
    }, &mut ignored_origin);
    Some(())
}

fn installed(name: &[u8]) -> Option<Field<128>> {
    let mut version = None;
    installed_records(Some(name), |record| version = Some(record.version))?;
    version
}

pub fn cmd_policy(name: &[u8]) -> usize {
    let target = Request { name, relation: b"", version: b"" };
    let installed = installed(name);
    let candidate = best(target, false, |_| true);
    write_str(1, name);
    write_str(1, b":\n  Installed: ");
    write_str(1, installed.as_ref().map_or(b"(none)", Field::get));
    write_str(1, b"\n  Candidate: ");
    write_str(1, candidate.as_ref().map_or(b"(none)", |(record, _)| record.version.get()));
    write_str(1, b"\n");
    0
}

pub fn cmd_search(args: &[&[u8]], names_only: bool) -> usize {
    let mut patterns: [Option<Regex>; 16] = [const { None }; 16];
    if args.is_empty() || args.len() > patterns.len() {
        write_str(2, b"E: search requires between one and sixteen patterns\n");
        return 100;
    }
    for (slot, arg) in patterns.iter_mut().zip(args) {
        *slot = Regex::compile(arg, true, true, false, false);
        if slot.is_none() {
            write_str(2, b"E: Invalid search pattern\n");
            return 100;
        }
    }
    repository_records(None, |_, record| {
        if patterns[..args.len()].iter().flatten().all(|pattern| {
            pattern.is_match(record.name.get())
                || !names_only && pattern.is_match(record.description.get())
        }) {
            write_str(1, record.name.get());
            write_str(1, b" - ");
            write_str(1, record.description.get());
            write_str(1, b"\n");
        }
    }).map_or(100, |_| 0)
}

fn query(value: &[u8]) -> Option<Request<'_>> {
    if let Some(eq) = value.iter().position(|&b| b == b'=') {
        let mut request = Request::parse(&value[..eq])?;
        request.relation = b"=";
        request.version = &value[eq + 1..];
        (!request.version.is_empty()).then_some(request)
    } else {
        Request::parse(value)
    }
}

pub fn cmd_show(names: &[&[u8]]) -> usize {
    if names.is_empty() {
        return 100;
    }
    let mut status = 0;
    for &name in names {
        let candidate = query(name).and_then(|req| best(req, false, |_| true));
        let Some((record, _)) = candidate else {
            write_str(2, b"E: No package metadata for ");
            write_str(2, name);
            write_str(2, b"\n");
            status = 100;
            continue;
        };
        for (label, value) in [
            (b"Package: ".as_slice(), record.name.get()), (b"Version: ", record.version.get()),
            (b"Architecture: ", record.arch.get()), (b"Pre-Depends: ", record.pre_depends.get()),
            (b"Depends: ", record.depends.get()), (b"Provides: ", record.relations.provides.get()),
            (b"Conflicts: ", record.relations.conflicts.get()), (b"Breaks: ", record.relations.breaks.get()),
            (b"Filename: ", record.filename.get()), (b"SHA256: ", record.sha.get()),
            (b"Description: ", record.description.get()),
        ] {
            if !value.is_empty() {
                write_str(1, label);
                write_str(1, value);
                write_str(1, b"\n");
            }
        }
        if let Some(size) = record.size {
            write_str(1, b"Size: ");
            write_u64(1, size as u64);
            write_str(1, b"\n");
        }
        write_str(1, b"\n");
    }
    status
}

#[derive(Clone, Copy)]
struct Selection {
    name: Field<128>,
    version: Field<128>,
    filename: Field<256>,
    sha: Field<64>,
    base: Field<512>,
    size: usize,
    relations: Relations,
}

impl Selection {
    const EMPTY: Self = Self {
        name: Field::EMPTY, version: Field::EMPTY, filename: Field::EMPTY,
        sha: Field::EMPTY, base: Field::EMPTY, size: 0, relations: Relations::EMPTY,
    };

    fn binding(&self) -> Binding<'_> {
        Binding { name: self.name.get(), version: self.version.get(), relations: &self.relations }
    }
}

struct Ancestor<'a> {
    name: &'a [u8],
    parent: Option<&'a Ancestor<'a>>,
    depth: usize,
}

fn resolve(
    request: Request<'_>, plan: &mut [Selection], count: &mut usize, parent: Option<&Ancestor<'_>>,
) -> Option<()> {
    if let Some(choice) = plan[..*count].iter().find(|entry| entry.name.get() == request.name) {
        return choice.binding().satisfies(request).then_some(());
    }
    if plan[..*count].iter().any(|choice| choice.binding().satisfies(request))
        || installed(request.name).is_some_and(|version| request.accepts(version.get()))
    {
        return Some(());
    }
    let mut virtual_installed = false;
    installed_records(None, |pkg| {
        if pkg.name.get() != request.name
            && !plan[..*count].iter().any(|choice| choice.name.get() == pkg.name.get())
            && pkg.binding().satisfies(request)
        {
            virtual_installed = true;
        }
    });
    if virtual_installed {
        return Some(());
    }
    let depth = parent.map_or(0, |p| p.depth + 1);
    if depth >= 24 {
        return None;
    }
    let mut cursor = parent;
    while let Some(node) = cursor {
        if node.name == request.name {
            return None;
        }
        cursor = node.parent;
    }
    let admissible = |candidate: &Record| {
        if !admissible_after_dependencies(candidate, &plan[..*count]) {
            return false;
        }
        let mut compatible = true;
        installed_records(None, |other| {
            if !plan[..*count].iter().any(|chosen| chosen.name.get() == other.name.get())
                && candidate.binding().conflicts_with(other.binding())
            {
                compatible = false;
            }
        });
        compatible
    };
    let (record, base) = best(request, false, &admissible)
        .or_else(|| best(request, true, &admissible))?;
    let node = Ancestor { name: record.name.get(), parent, depth };
    for relations in [record.pre_depends.get(), record.depends.get()] {
        if relations.is_empty() {
            continue;
        }
        for group in relations.split(|&b| b == b',') {
            let checkpoint = *count;
            let satisfied = group.split(|&b| b == b'|').filter_map(Request::parse).any(|dep| {
                if resolve(dep, plan, count, Some(&node)).is_some() {
                    return true;
                }
                *count = checkpoint;
                false
            });
            if !satisfied {
                return None;
            }
        }
    }
    if !admissible_after_dependencies(&record, &plan[..*count]) {
        return None;
    }
    *plan.get_mut(*count)? = Selection {
        name: record.name, version: record.version, filename: record.filename,
        sha: record.sha, base, size: record.size?, relations: record.relations,
    };
    *count += 1;
    Some(())
}

fn admissible_after_dependencies(record: &Record, plan: &[Selection]) -> bool {
    !plan.iter().any(|choice| {
        choice.name.get() == record.name.get() || record.binding().conflicts_with(choice.binding())
    })
}

fn stage_package(choice: &Selection, dest: &mut [u8]) -> Option<usize> {
    let filename = choice.filename.get();
    if filename.starts_with(b"/") || filename.split(|&b| b == b'/').any(|part| part.is_empty() || part == b".." || part == b".")
        || filename.iter().any(|c| c.is_ascii_control() || b"?#%".contains(c))
    {
        return None;
    }
    let name = basename(filename);
    let n = concat(dest, &[ARCHIVES, name])?;
    let mut uri = [0; 1024];
    let len = url(&mut uri, choice.base.get(), filename)?;
    let staged = Staged::new(&dest[..n], 0o644)?;
    let want = Integrity { sha: choice.sha.get(), size: choice.size };
    if let Err(err) = repository::download(&uri[..len], &staged.fd, Some(want)) {
        let msg: &[u8] = match err {
            DownloadError::Integrity => b"E: Hash Sum mismatch for ",
            DownloadError::Transfer => b"E: Failed to download package ",
        };
        write_str(2, msg);
        write_str(2, choice.name.get());
        write_str(2, b"\n");
        return None;
    }
    staged.commit(&dest[..n])?;
    Some(n)
}

fn plan_install(targets: &[&[u8]], simulate: bool, envp: *const usize) -> Option<usize> {
    let mut plan = [Selection::EMPTY; PLAN_CAPACITY];
    let mut count = 0;
    let mut local = [b"".as_slice(); 32];
    let mut locals = 0;
    for &target in targets {
        if target.starts_with(b"/") || target.ends_with(b".deb") {
            *local.get_mut(locals)? = target;
            locals += 1;
            continue;
        }
        let requested = query(target)?;
        resolve(requested, &mut plan, &mut count, None).or_else(|| {
            write_str(2, b"E: Unable to resolve package or dependencies: ");
            write_str(2, target);
            write_str(2, b"\n");
            None
        })?;
    }
    execute_install(&plan[..count], &local[..locals], targets, simulate, envp)
}

fn execute_install(
    plan: &[Selection], local: &[&[u8]], manual: &[&[u8]], simulate: bool, envp: *const usize,
) -> Option<usize> {
    if simulate {
        for item in plan {
            write_str(1, b"Inst ");
            write_str(1, item.name.get());
            write_str(1, b" (");
            write_str(1, item.version.get());
            write_str(1, b")\n");
        }
        for file in local {
            write_str(1, b"Inst ");
            write_str(1, file);
            write_str(1, b"\n");
        }
        return Some(0);
    }
    ensure_dir_p(ARCHIVES.strip_suffix(b"/")?);
    let mut paths = [([0u8; 256], 0); PLAN_CAPACITY];
    for (i, choice) in plan.iter().enumerate() {
        let (path, len) = &mut paths[i];
        *len = stage_package(choice, path)?;
    }
    let mut auto = AutoPackages::load()?;
    for (entry, (path, len)) in plan.iter().zip(&paths) {
        let path = &path[..*len];
        let was_installed = installed(entry.name.get()).is_some();
        let explicit = manual.iter().filter_map(|arg| query(arg))
            .any(|request| entry.binding().satisfies(request));
        let rc = run_dpkg(&[b"/usr/bin/dpkg", b"-i", path], envp);
        if rc != 0 {
            return Some(rc as usize);
        }
        if explicit {
            auto.forget(entry.name.get());
        } else if !was_installed {
            auto.add(entry.name)?;
        }
        auto.save()?;
    }
    for &path in local {
        let rc = run_dpkg(&[b"/usr/bin/dpkg", b"-i", path], envp);
        if rc != 0 {
            return Some(rc as usize);
        }
    }
    if !manual.is_empty() {
        installed_records(None, |record| {
            if manual.iter().filter_map(|arg| query(arg))
                .any(|request| record.binding().satisfies(request))
            {
                auto.forget(record.name.get());
            }
        })?;
        auto.save()?;
    }
    Some(0)
}

pub fn cmd_install(targets: &[&[u8]], simulate: bool, envp: *const usize) -> usize {
    if targets.is_empty() { 100 } else { plan_install(targets, simulate, envp).unwrap_or(100) }
}

#[derive(Clone, Copy)]
struct Upgrade {
    name: Field<128>,
    current: Field<128>,
    candidate: Field<128>,
}

fn upgrade(simulate: bool, envp: *const usize) -> Option<usize> {
    const EMPTY: Upgrade = Upgrade { name: Field::EMPTY, current: Field::EMPTY, candidate: Field::EMPTY };
    let mut upgrades = [EMPTY; 512];
    let mut n = 0;
    installed_records(None, |p| {
        if !p.held {
            if let Some(slot) = upgrades.get_mut(n) {
                *slot = Upgrade { name: p.name, current: p.version, candidate: Field::EMPTY };
            }
            n += 1;
        }
    })?;
    let upgrades = upgrades.get_mut(..n)?;
    upgrades.sort_unstable_by(|a, b| a.name.get().cmp(b.name.get()));
    repository_records(None, |base, record| {
        if !base.is_empty() && record.size.is_some() && record.sha.len == 64 && !record.filename.is_empty() {
            if let Ok(index) = upgrades.binary_search_by(|p| p.name.get().cmp(record.name.get())) {
                let p = &mut upgrades[index];
                let best = if p.candidate.is_empty() { p.current.get() } else { p.candidate.get() };
                if cmp_str(record.version.get(), best) == Some(Ordering::Greater) {
                    p.candidate = record.version;
                }
            }
        }
    })?;
    let mut plan = [Selection::EMPTY; PLAN_CAPACITY];
    let mut count = 0;
    for p in upgrades.iter().filter(|p| !p.candidate.is_empty()) {
        let prev = count;
        let requested = Request { name: p.name.get(), relation: b"=", version: p.candidate.get() };
        if resolve(requested, &mut plan, &mut count, None).is_none()
            || plan[prev..count].iter().any(|p| installed(p.name.get()).is_none())
        {
            count = prev;
            write_str(1, b"Kept back: ");
            write_str(1, p.name.get());
            write_str(1, b"\n");
        }
    }
    if count == 0 {
        write_str(1, b"0 upgraded.\n");
        return Some(0);
    }
    execute_install(&plan[..count], &[], &[], simulate, envp)
}

pub fn cmd_upgrade(simulate: bool, envp: *const usize) -> usize {
    upgrade(simulate, envp).unwrap_or(100)
}

pub fn cmd_clean(simulate: bool) -> usize {
    let mut failed = false;
    repository::entries(ARCHIVES, |name| {
        if name.ends_with(b".deb") {
            let mut path = [0; 512];
            let n = concat(&mut path, &[ARCHIVES, name])?;
            if simulate {
                write_str(1, &path[..n]);
                write_str(1, b"\n");
            } else {
                failed |= !matches!(sys_unlink(&path[..n], false), 0 | -2);
            }
        }
        Some(())
    });
    if failed { 100 } else { 0 }
}

struct AutoPackages {
    names: [Field<128>; 256],
    len: usize,
    dirty: bool,
}

impl AutoPackages {
    fn load() -> Option<Self> {
        let mut auto = Self { names: [Field::EMPTY; 256], len: 0, dirty: false };
        if Fd::open(EXTENDED_STATES, O_RDONLY, 0).is_none() {
            return Some(auto);
        }
        let raw = read_path_all(EXTENDED_STATES, 128 * 1024)?;
        let (mut name, mut arch, mut automatic) = (b"".as_slice(), b"".as_slice(), false);
        for row in raw.as_slice().split(|&b| b == b'\n').chain(core::iter::once(b"".as_slice())) {
            let row = trim_ws(row);
            if let Some(value) = row.strip_prefix(b"Package:") {
                name = trim_ws(value);
            } else if let Some(value) = row.strip_prefix(b"Architecture:") {
                arch = trim_ws(value);
            } else if let Some(value) = row.strip_prefix(b"Auto-Installed:") {
                automatic = trim_ws(value) == b"1";
            } else if row.is_empty() {
                if automatic && valid_name(name) && (arch.is_empty() || arch == NATIVE_ARCH || arch == b"all") {
                    auto.add(Field::new(name)?)?;
                }
                (name, arch, automatic) = (b"", b"", false);
            }
        }
        auto.dirty = false;
        Some(auto)
    }

    fn add(&mut self, name: Field<128>) -> Option<()> {
        if !self.names[..self.len].iter().any(|entry| entry.get() == name.get()) {
            *self.names.get_mut(self.len)? = name;
            self.len += 1;
            self.dirty = true;
        }
        Some(())
    }

    fn forget(&mut self, name: &[u8]) {
        if let Some(index) = self.names[..self.len].iter().position(|entry| entry.get() == name) {
            self.names.copy_within(index + 1..self.len, index);
            self.len -= 1;
            self.dirty = true;
        }
    }

    fn save(&mut self) -> Option<()> {
        if self.dirty {
            let staged = Staged::new(EXTENDED_STATES, 0o644)?;
            for name in &self.names[..self.len] {
                for bytes in [b"Package: ".as_slice(), name.get(), b"\nArchitecture: ",
                    NATIVE_ARCH, b"\nAuto-Installed: 1\n\n"]
                {
                    staged.fd.write(bytes)?;
                }
            }
            staged.commit(EXTENDED_STATES)?;
            self.dirty = false;
        }
        Some(())
    }
}

fn dependencies(record: &Record) -> impl Iterator<Item = &[u8]> {
    [record.pre_depends.get(), record.depends.get()].into_iter()
        .flat_map(|field| field.split(|&b| b == b','))
}

fn can_remove(name: &[u8], ordered: &[&[u8]], allow_absent: bool) -> Option<bool> {
    let mut candidate = None;
    installed_records(Some(name), |record| candidate = Some(record))?;
    let Some(candidate) = candidate else { return Some(allow_absent) };
    if candidate.essential || candidate.held {
        return Some(false);
    }
    let mut blocked = false;
    installed_records(None, |other| {
        if blocked || other.name.get() == name || ordered.contains(&other.name.get()) {
            return;
        }
        for group in dependencies(&other) {
            let alternatives = group.split(|&b| b == b'|');
            if alternatives.clone().filter_map(Request::parse).any(|req| candidate.binding().satisfies(req)) {
                let mut elsewhere = false;
                installed_records(None, |package| {
                    if package.name.get() != name && !ordered.contains(&package.name.get()) {
                        elsewhere |= alternatives.clone().filter_map(Request::parse)
                            .any(|req| package.binding().satisfies(req));
                    }
                });
                blocked |= !elsewhere;
            }
        }
    })?;
    Some(!blocked)
}

fn remove(names: &[&[u8]], automatic: bool, purge: bool, simulate: bool, envp: *const usize)
    -> Option<usize>
{
    let auto = AutoPackages::load()?;
    let mut candidates = [b"".as_slice(); 256];
    let count = if automatic {
        for (slot, name) in candidates.iter_mut().zip(&auto.names[..auto.len]) {
            *slot = name.get();
        }
        auto.len
    } else {
        for (slot, arg) in candidates.get_mut(..names.len())?.iter_mut().zip(names) {
            let request = Request::parse(arg)?;
            if !request.relation.is_empty() {
                return None;
            }
            *slot = request.name;
        }
        names.len()
    };
    let candidates = &candidates[..count];
    let mut ordered = [b"".as_slice(); 256];
    let mut n = 0;
    loop {
        let prev = n;
        for &name in candidates {
            if !ordered[..n].contains(&name) && can_remove(name, &ordered[..n], !automatic)? {
                ordered[n] = name;
                n += 1;
            }
        }
        if n == prev {
            break;
        }
    }
    if !automatic && candidates.iter().any(|name| !ordered[..n].contains(name)) {
        write_str(2, b"E: Removal is blocked by installed dependencies or protected packages\n");
        return Some(100);
    }
    if simulate {
        for &name in &ordered[..n] {
            write_str(1, b"Remv ");
            write_str(1, name);
            write_str(1, b"\n");
        }
        return Some(0);
    }
    let flag = if purge { b"-P" } else { b"-r" };
    let mut updated = AutoPackages::load()?;
    for &name in &ordered[..n] {
        let rc = run_dpkg(&[b"/usr/bin/dpkg", flag, name], envp);
        if rc != 0 {
            return Some(rc as usize);
        }
        updated.forget(name);
        updated.save()?;
    }
    Some(0)
}

pub fn cmd_remove(names: &[&[u8]], automatic: bool, purge: bool, simulate: bool, envp: *const usize)
    -> usize
{
    if names.is_empty() != automatic {
        return 100;
    }
    remove(names, automatic, purge, simulate, envp).unwrap_or(100)
}
