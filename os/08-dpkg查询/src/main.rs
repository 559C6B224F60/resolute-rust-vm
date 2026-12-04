// SPDX-License-Identifier: MIT
mod database;
mod show_format;

use show_format::ShowFormat;
use std::{
    env,
    ffi::{OsStr, OsString},
    io::{self, BufWriter, Write},
    os::unix::ffi::OsStrExt,
    path::PathBuf,
    process::ExitCode,
};

const FORMAT: &[u8] = b"${binary:Package}\\t${Version}\\n";

struct Options {
    admin: PathBuf,
    selectors: Vec<OsString>,
    format: ShowFormat,
}

fn options(args: impl IntoIterator<Item = OsString>) -> Result<Options, &'static str> {
    let mut args = args.into_iter();
    let mut admin = None;
    let mut show = false;
    let mut selectors = Vec::new();
    let mut format = OsStr::from_bytes(FORMAT).to_owned();
    while let Some(arg) = args.next() {
        let option = arg.as_bytes();
        match option {
            b"--" => {
                selectors.extend(args);
                break;
            }
            b"-W" | b"--show" => show = true,
            b"--admindir" => admin = Some(PathBuf::from(args.next().ok_or("missing admindir")?)),
            b"--showformat" | b"-f" => {
                format = args.next().ok_or("missing show format")?;
            }
            _ => {
                if let Some(value) = option.strip_prefix(b"--admindir=") {
                    admin = Some(PathBuf::from(OsStr::from_bytes(value)));
                } else if let Some(value) = option.strip_prefix(b"--showformat=").or_else(|| option.strip_prefix(b"-f")) {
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
    let admin = admin.filter(|path| !path.as_os_str().is_empty()).ok_or("explicit snapshot --admindir is required")?;
    if !show {
        return Err("only -W or --show is supported");
    }
    Ok(Options { admin, selectors, format: ShowFormat::parse(format.as_bytes())? })
}

fn selector(bytes: &[u8]) -> Result<(&[u8], Option<&[u8]>), &'static str> {
    // dpkg stops parsing options at the first package argument. No package name starts with '-'.
    if bytes.starts_with(b"-") {
        return Ok((bytes, None));
    }
    let (name, architecture) = match bytes.iter().position(|&byte| byte == b':') {
        Some(colon) => (&bytes[..colon], Some(&bytes[colon + 1..])),
        None => (bytes, None),
    };
    if !database::valid_name(name) || architecture.is_some_and(|value| !database::valid_architecture(value)) {
        return Err("only exact package names or name:architecture are supported");
    }
    Ok((name, architecture))
}

fn query(
    packages: &[database::Package<'_>],
    selectors: &[OsString],
    format: &ShowFormat,
    output: &mut impl Write,
    errors: &mut impl Write,
) -> Result<ExitCode, String> {
    let mut selected: Vec<_> = packages.iter().map(|package| selectors.is_empty() && package.present).collect();
    let mut missing = false;
    // A malformed request is declined before writing any results.
    let requests: Vec<_> = selectors.iter().map(|name| selector(name.as_bytes())).collect::<Result<_, _>>()?;
    for (request, (name, architecture)) in selectors.iter().zip(requests) {
        let start = packages.partition_point(|package| package.name < name);
        let mut found = false;
        for (package, flag) in packages[start..].iter().zip(&mut selected[start..]) {
            if package.name != name {
                break;
            }
            if architecture.is_none_or(|requested| package.architecture == requested) {
                *flag = true;
                found = true;
            }
        }
        if !found {
            missing = true;
            errors.write_all(b"dpkg-query: no packages found matching ").map_err(|error| error.to_string())?;
            errors.write_all(request.as_bytes()).map_err(|error| error.to_string())?;
            errors.write_all(b"\n").map_err(|error| error.to_string())?;
        }
    }
    for (package, selected) in packages.iter().zip(selected) {
        if selected {
            format.write(package, output).map_err(|error| error.to_string())?;
        }
    }
    output.flush().map_err(|error| error.to_string())?;
    Ok(if missing { ExitCode::from(1) } else { ExitCode::SUCCESS })
}

fn run() -> Result<ExitCode, String> {
    let opts = options(env::args_os().skip(1))?;
    let bytes = database::read(&opts.admin)?;
    let packages = database::parse(&bytes)?;
    let mut output = BufWriter::new(io::stdout().lock());
    query(&packages, &opts.selectors, &opts.format, &mut output, &mut io::stderr().lock())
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
