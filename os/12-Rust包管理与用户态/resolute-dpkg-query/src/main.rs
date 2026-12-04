// SPDX-License-Identifier: MIT
mod database;
mod show_format;

use database::{glob_match, Package};
use show_format::ShowFormat;
use std::{
    collections::BTreeMap,
    env,
    ffi::{OsStr, OsString},
    fs,
    io::{self, BufWriter, Write},
    os::unix::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

const FORMAT: &[u8] = b"${binary:Package}\\t${Version}\\n";
const DISTRIB_BACKEND: &str = "/usr/lib/resolute/dpkg-query.distrib";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Show,
    Status,
    ListFiles,
    Search,
    List,
}

struct Options {
    admin: PathBuf,
    mode: Mode,
    selectors: Vec<OsString>,
    format: ShowFormat,
}

fn parse_options(args: impl IntoIterator<Item = OsString>) -> Result<Options, &'static str> {
    let mut args = args.into_iter();
    let mut admin = PathBuf::from("/var/lib/dpkg");
    let mut mode = None;
    let mut selectors = Vec::new();
    let mut format = OsStr::from_bytes(FORMAT).to_owned();

    while let Some(arg) = args.next() {
        let option = arg.as_bytes();
        match option {
            b"--" => {
                selectors.extend(args);
                break;
            }
            b"-W" | b"--show" => mode = Some(Mode::Show),
            b"-s" | b"--status" => mode = Some(Mode::Status),
            b"-L" | b"--listfiles" => mode = Some(Mode::ListFiles),
            b"-S" | b"--search" => mode = Some(Mode::Search),
            b"-l" | b"--list" => mode = Some(Mode::List),
            b"--admindir" => {
                let val = args.next().ok_or("missing admindir")?;
                if val.is_empty() {
                    return Err("empty admindir");
                }
                admin = PathBuf::from(val);
            }
            b"--showformat" | b"-f" => {
                format = args.next().ok_or("missing show format")?;
            }
            _ => {
                if let Some(value) = option.strip_prefix(b"--admindir=") {
                    if value.is_empty() {
                        return Err("empty admindir");
                    }
                    admin = PathBuf::from(OsStr::from_bytes(value));
                } else if let Some(value) = option
                    .strip_prefix(b"--showformat=")
                    .or_else(|| option.strip_prefix(b"-f"))
                {
                    format = OsStr::from_bytes(value).to_owned();
                } else if option.starts_with(b"-") {
                    return Err("unsupported dpkg-query option");
                } else {
                    selectors.push(arg);
                    selectors.extend(args);
                    break;
                }
            }
        }
    }

    let mode = mode.ok_or("missing query action")?;
    Ok(Options {
        admin,
        mode,
        selectors,
        format: ShowFormat::parse(format.as_bytes())?,
    })
}

fn parse_selector(bytes: &[u8]) -> Result<(&[u8], Option<&[u8]>, bool), &'static str> {
    if bytes.starts_with(b"-") {
        return Ok((bytes, None, false));
    }
    let (name, architecture) = match bytes.iter().position(|&byte| byte == b':') {
        Some(colon) => (&bytes[..colon], Some(&bytes[colon + 1..])),
        None => (bytes, None),
    };
    let has_glob = name.iter().any(|b| matches!(b, b'*' | b'?' | b'['));
    if has_glob {
        if architecture.is_some_and(|v| !database::valid_architecture(v)) {
            return Err("invalid architecture in selector");
        }
        return Ok((name, architecture, true));
    }
    if !database::valid_name(name)
        || architecture.is_some_and(|value| !database::valid_architecture(value))
    {
        return Err("invalid package name");
    }
    Ok((name, architecture, false))
}

fn select_packages<'a>(
    packages: &'a [Package<'a>],
    selectors: &[OsString],
    default_present_only: bool,
    missing_prefix: &[u8],
    errors: &mut impl Write,
) -> Result<(Vec<bool>, bool), String> {
    let mut selected: Vec<bool> = packages
        .iter()
        .map(|package| selectors.is_empty() && (!default_present_only || package.present))
        .collect();
    let mut missing = false;
    let requests: Vec<_> = selectors
        .iter()
        .map(|name| parse_selector(name.as_bytes()))
        .collect::<Result<_, _>>()?;

    for (request, (name, architecture, is_glob)) in selectors.iter().zip(requests) {
        let mut found = false;
        if is_glob {
            for (package, flag) in packages.iter().zip(&mut selected) {
                if !package.present {
                    continue;
                }
                if glob_match(name, package.name)
                    && architecture.is_none_or(|req| package.architecture == req)
                {
                    *flag = true;
                    found = true;
                }
            }
        } else {
            let start = packages.partition_point(|package| package.name < name);
            for (package, flag) in packages[start..].iter().zip(&mut selected[start..]) {
                if package.name != name {
                    break;
                }
                if architecture.is_none_or(|requested| package.architecture == requested) {
                    *flag = true;
                    found = true;
                }
            }
        }
        if !found {
            missing = true;
            errors
                .write_all(missing_prefix)
                .map_err(|e| e.to_string())?;
            errors
                .write_all(request.as_bytes())
                .map_err(|e| e.to_string())?;
            errors.write_all(b"\n").map_err(|e| e.to_string())?;
        }
    }
    Ok((selected, missing))
}

fn run_show(
    packages: &[Package<'_>],
    selectors: &[OsString],
    format: &ShowFormat,
    output: &mut impl Write,
    errors: &mut impl Write,
) -> Result<ExitCode, String> {
    let (selected, missing) = select_packages(
        packages,
        selectors,
        true,
        b"dpkg-query: no packages found matching ",
        errors,
    )?;
    for (package, is_sel) in packages.iter().zip(selected) {
        if is_sel {
            format.write(package, output).map_err(|e| e.to_string())?;
        }
    }
    output.flush().map_err(|e| e.to_string())?;
    Ok(if missing {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

const STATUS_ORDER: &[&[u8]] = &[
    b"Package", b"Status", b"Priority", b"Section", b"Installed-Size",
    b"Maintainer", b"Architecture", b"Multi-Arch", b"Source", b"Version",
    b"Replaces", b"Provides", b"Pre-Depends", b"Depends", b"Recommends",
    b"Suggests", b"Conflicts", b"Breaks", b"Conffiles", b"Description",
];

fn has_status_info(pkg: &Package<'_>) -> bool {
    pkg.present
        || pkg.field(b"Priority").is_some()
        || pkg.field(b"Section").is_some()
        || matches!(pkg.status_want, b"install" | b"hold")
}

fn write_stanza(pkg: &Package<'_>, output: &mut impl Write) -> io::Result<()> {
    let available_only = !pkg.present && !matches!(pkg.status_want, b"install" | b"hold");
    let mut emitted = vec![false; pkg.fields.len()];
    for &key in STATUS_ORDER {
        if let Some(idx) = pkg.fields.iter().position(|(k, _)| k.eq_ignore_ascii_case(key)) {
            emitted[idx] = true;
            let (k, v) = &pkg.fields[idx];
            if available_only
                && !matches!(
                    k.to_ascii_lowercase().as_slice(),
                    b"package" | b"status" | b"priority" | b"section" | b"architecture"
                )
            {
                continue;
            }
            if k.eq_ignore_ascii_case(b"Multi-Arch") && v.as_slice() == b"no" {
                continue;
            }
            output.write_all(k)?;
            output.write_all(b": ")?;
            if k.eq_ignore_ascii_case(b"Status") && available_only && pkg.status_want == b"purge" {
                output.write_all(b"unknown ok not-installed")?;
            } else if k.eq_ignore_ascii_case(b"Version") {
                output.write_all(pkg.version)?;
            } else {
                output.write_all(v)?;
            }
            output.write_all(b"\n")?;
        }
    }
    if !available_only {
        for ((k, v), done) in pkg.fields.iter().zip(emitted) {
            if !done {
                output.write_all(k)?;
                output.write_all(b": ")?;
                output.write_all(v)?;
                output.write_all(b"\n")?;
            }
        }
    }
    Ok(())
}

fn run_status(
    packages: &[Package<'_>],
    selectors: &[OsString],
    output: &mut impl Write,
    errors: &mut impl Write,
) -> Result<ExitCode, String> {
    let mut printed_any = false;
    if selectors.is_empty() {
        for pkg in packages.iter().filter(|p| p.present) {
            if printed_any {
                output.write_all(b"\n").map_err(|e| e.to_string())?;
            }
            printed_any = true;
            write_stanza(pkg, output).map_err(|e| e.to_string())?;
        }
        output.flush().map_err(|e| e.to_string())?;
        return Ok(ExitCode::SUCCESS);
    }

    let mut missing = false;
    for sel in selectors {
        let (name, arch, is_glob) = parse_selector(sel.as_bytes())?;
        if is_glob {
            return Err("wildcards not supported in --status".into());
        }
        let mut found = false;
        let start = packages.partition_point(|p| p.name < name);
        for pkg in &packages[start..] {
            if pkg.name != name {
                break;
            }
            if arch.is_none_or(|a| pkg.architecture == a) && has_status_info(pkg) {
                if printed_any {
                    output.write_all(b"\n").map_err(|e| e.to_string())?;
                }
                printed_any = true;
                write_stanza(pkg, output).map_err(|e| e.to_string())?;
                found = true;
            }
        }
        if !found {
            missing = true;
            errors
                .write_all(b"dpkg-query: package '")
                .map_err(|e| e.to_string())?;
            errors.write_all(sel.as_bytes()).map_err(|e| e.to_string())?;
            errors
                .write_all(b"' is not installed and no information is available\nUse dpkg --info (= dpkg-deb --info) to examine archive files.\n")
                .map_err(|e| e.to_string())?;
        }
    }
    output.flush().map_err(|e| e.to_string())?;
    Ok(if missing {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn find_list_file(admin: &Path, pkg: &Package<'_>) -> Option<PathBuf> {
    let info = admin.join("info");
    if pkg.multiarch_same {
        let mut name_arch = OsString::from(OsStr::from_bytes(pkg.name));
        name_arch.push(":");
        name_arch.push(OsStr::from_bytes(pkg.architecture));
        name_arch.push(".list");
        let p1 = info.join(name_arch);
        if p1.is_file() {
            return Some(p1);
        }
    }
    let mut plain = OsString::from(OsStr::from_bytes(pkg.name));
    plain.push(".list");
    let p2 = info.join(plain);
    if p2.is_file() {
        return Some(p2);
    }
    None
}

fn run_listfiles(
    admin: &Path,
    packages: &[Package<'_>],
    selectors: &[OsString],
    output: &mut impl Write,
    errors: &mut impl Write,
) -> Result<ExitCode, String> {
    if selectors.is_empty() {
        return Err("--listfiles needs at least one package name argument".into());
    }
    let mut missing = false;
    for (idx, sel) in selectors.iter().enumerate() {
        let (name, arch, _) = parse_selector(sel.as_bytes())?;
        let start = packages.partition_point(|p| p.name < name);
        let mut matched: Option<&Package<'_>> = None;
        for pkg in &packages[start..] {
            if pkg.name != name {
                break;
            }
            if arch.is_none_or(|a| pkg.architecture == a) && has_status_info(pkg) {
                matched = Some(pkg);
                break;
            }
        }
        let Some(pkg) = matched else {
            missing = true;
            errors
                .write_all(b"dpkg-query: package '")
                .map_err(|e| e.to_string())?;
            errors.write_all(sel.as_bytes()).map_err(|e| e.to_string())?;
            errors
                .write_all(b"' is not installed\nUse dpkg --contents (= dpkg-deb --contents) to list archive files contents.\n")
                .map_err(|e| e.to_string())?;
            continue;
        };
        if idx > 0 {
            output.write_all(b"\n").map_err(|e| e.to_string())?;
        }
        if let Some(list_path) = find_list_file(admin, pkg) {
            let content = fs::read(&list_path).map_err(|e| e.to_string())?;
            if content.is_empty() {
                output
                    .write_all(b"Package '")
                    .map_err(|e| e.to_string())?;
                output.write_all(pkg.name).map_err(|e| e.to_string())?;
                output
                    .write_all(b"' does not contain any files (!)\n")
                    .map_err(|e| e.to_string())?;
            } else {
                output.write_all(&content).map_err(|e| e.to_string())?;
                if !content.ends_with(b"\n") {
                    output.write_all(b"\n").map_err(|e| e.to_string())?;
                }
            }
        } else {
            output
                .write_all(b"Package '")
                .map_err(|e| e.to_string())?;
            output.write_all(pkg.name).map_err(|e| e.to_string())?;
            output
                .write_all(b"' does not contain any files (!)\n")
                .map_err(|e| e.to_string())?;
        }
    }
    output.flush().map_err(|e| e.to_string())?;
    Ok(if missing {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn binary_name(pkg: &Package<'_>) -> Vec<u8> {
    let mut out = pkg.name.to_vec();
    let arch = pkg.architecture;
    if pkg.multiarch_same || (!arch.is_empty() && arch != b"all" && arch != b"amd64") {
        out.push(b':');
        out.extend_from_slice(arch);
    }
    out
}

fn run_search(
    admin: &Path,
    packages: &[Package<'_>],
    selectors: &[OsString],
    output: &mut impl Write,
    errors: &mut impl Write,
) -> Result<ExitCode, String> {
    if selectors.is_empty() {
        return Err("--search needs at least one file name pattern argument".into());
    }
    let mut entries: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for pkg in packages {
        if !pkg.present || pkg.status_state == b"config-files" {
            continue;
        }
        let bname = binary_name(pkg);
        if let Some(list_path) = find_list_file(admin, pkg) {
            if let Ok(data) = fs::read(&list_path) {
                entries.push((bname, data));
            }
        } else {
            errors.write_all(b"dpkg-query: warning: files list file for package '").map_err(|e| e.to_string())?;
            errors.write_all(&bname).map_err(|e| e.to_string())?;
            errors.write_all(b"' missing; assuming package has no files currently installed\n").map_err(|e| e.to_string())?;
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut missing = false;
    for sel in selectors {
        let pat = sel.as_bytes();
        let has_glob = pat.iter().any(|b| matches!(b, b'*' | b'?' | b'['));
        let mut by_path: BTreeMap<Vec<u8>, Vec<Vec<u8>>> = BTreeMap::new();
        for (pkg, data) in &entries {
            for line in data.split(|&b| b == b'\n') {
                if line.is_empty() {
                    continue;
                }
                let matched = if has_glob {
                    glob_match(pat, line)
                } else if pat.contains(&b'/') {
                    line == pat
                } else {
                    line.windows(pat.len()).any(|w| w == pat)
                };
                if matched {
                    by_path
                        .entry(line.to_vec())
                        .or_default()
                        .push(pkg.clone());
                }
            }
        }
        if by_path.is_empty() {
            missing = true;
            errors
                .write_all(b"dpkg-query: no path found matching pattern ")
                .map_err(|e| e.to_string())?;
            if !has_glob && !pat.contains(&b'/') {
                errors.write_all(b"*").map_err(|e| e.to_string())?;
                errors.write_all(pat).map_err(|e| e.to_string())?;
                errors.write_all(b"*\n").map_err(|e| e.to_string())?;
            } else {
                errors.write_all(pat).map_err(|e| e.to_string())?;
                errors.write_all(b"\n").map_err(|e| e.to_string())?;
            }
        } else {
            for (path, pkgs) in by_path {
                for (i, p) in pkgs.iter().enumerate() {
                    if i > 0 {
                        output.write_all(b", ").map_err(|e| e.to_string())?;
                    }
                    output.write_all(p).map_err(|e| e.to_string())?;
                }
                output.write_all(b": ").map_err(|e| e.to_string())?;
                output.write_all(&path).map_err(|e| e.to_string())?;
                output.write_all(b"\n").map_err(|e| e.to_string())?;
            }
        }
    }
    output.flush().map_err(|e| e.to_string())?;
    Ok(if missing {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn run_list(
    packages: &[Package<'_>],
    selectors: &[OsString],
    output: &mut impl Write,
    errors: &mut impl Write,
) -> Result<ExitCode, String> {
    let (selected, missing) = select_packages(
        packages,
        selectors,
        true,
        b"dpkg-query: no packages found matching ",
        errors,
    )?;
    let any = selected.iter().any(|&b| b);
    if any {
        output
            .write_all(
                b"Desired=Unknown/Install/Remove/Purge/Hold\n\
                  | Status=Not/Inst/Conf-files/Unpacked/halF-conf/Half-inst/trig-aWait/Trig-pend\n\
                  |/ Err?=(none)/Reinst-required (Status,Err: uppercase=bad)\n\
                  ||/ Name                          Version                  Architecture Description\n\
                  +++-=============================-========================-============-====================================\n",
            )
            .map_err(|e| e.to_string())?;
        let fmt = ShowFormat::parse(
            b"${db:Status-Abbrev} ${binary:Package;-29} ${Version;-24} ${Architecture;-12} ${Description}\\n",
        )?;
        for (pkg, is_sel) in packages.iter().zip(selected) {
            if is_sel {
                // Use first line of description for -l table
                let mut line_buf = Vec::new();
                fmt.write(pkg, &mut line_buf).map_err(|e| e.to_string())?;
                if let Some(nl) = line_buf.iter().position(|&b| b == b'\n') {
                    output
                        .write_all(&line_buf[..nl + 1])
                        .map_err(|e| e.to_string())?;
                } else {
                    output.write_all(&line_buf).map_err(|e| e.to_string())?;
                }
            }
        }
    }
    output.flush().map_err(|e| e.to_string())?;
    Ok(if missing {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn try_fallback() -> ! {
    if env::var_os("RESOLUTE_STRICT_RUST").as_deref() != Some(OsStr::new("1"))
        && Path::new(DISTRIB_BACKEND).is_file()
    {
        let _ = Command::new(DISTRIB_BACKEND).args(env::args_os().skip(1)).exec();
    }
    std::process::exit(2);
}

fn run() -> Result<ExitCode, String> {
    let opts = match parse_options(env::args_os().skip(1)) {
        Ok(o) => o,
        Err(msg) => {
            if env::var_os("RESOLUTE_STRICT_RUST").as_deref() != Some(OsStr::new("1"))
                && Path::new(DISTRIB_BACKEND).is_file()
            {
                try_fallback();
            }
            return Err(msg.into());
        }
    };
    let bytes = match database::read(&opts.admin) {
        Ok(b) => b,
        Err(msg) => {
            if env::var_os("RESOLUTE_STRICT_RUST").as_deref() != Some(OsStr::new("1"))
                && Path::new(DISTRIB_BACKEND).is_file()
            {
                try_fallback();
            }
            return Err(msg);
        }
    };
    let packages = database::parse(&bytes)?;
    let mut output = BufWriter::new(io::stdout().lock());
    let mut errors = io::stderr().lock();
    match opts.mode {
        Mode::Show => run_show(&packages, &opts.selectors, &opts.format, &mut output, &mut errors),
        Mode::Status => run_status(&packages, &opts.selectors, &mut output, &mut errors),
        Mode::ListFiles => run_listfiles(&opts.admin, &packages, &opts.selectors, &mut output, &mut errors),
        Mode::Search => run_search(&opts.admin, &packages, &opts.selectors, &mut output, &mut errors),
        Mode::List => run_list(&packages, &opts.selectors, &mut output, &mut errors),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("dpkg-query: error: {error}");
            ExitCode::from(2)
        }
    }
}
