// SPDX-License-Identifier: MIT
mod deb;
mod tx;
mod version;

use std::{
    env,
    ffi::{OsStr, OsString},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

const DISTRIB_DPKG: &str = "/usr/lib/resolute/dpkg.distrib";
const DPKG_QUERY: &str = "/usr/bin/dpkg-query";

fn fallback(args: &[OsString]) -> ! {
    if env::var_os("RESOLUTE_STRICT_RUST").as_deref() != Some(OsStr::new("1"))
        && Path::new(DISTRIB_DPKG).is_file()
    {
        let err = Command::new(DISTRIB_DPKG).arg0("dpkg").args(args).exec();
        eprintln!("dpkg: failed to exec {DISTRIB_DPKG}: {err}");
    }
    std::process::exit(2);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Install,
    Unpack,
    Configure,
    Remove,
    Purge,
    Audit,
    Verify,
    PrintArch,
    PrintForeignArch,
    QueryPassthrough,
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<OsString> = env::args_os().skip(1).collect();

    if let Some(ok) = version::handle_cli(&args) {
        return Ok(if ok { ExitCode::SUCCESS } else { ExitCode::from(1) });
    }

    let mut root = PathBuf::from("/");
    let mut admindir: Option<PathBuf> = None;
    let mut action: Option<Action> = None;
    let mut pending = false;
    let mut targets: Vec<OsString> = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let s = args[i].to_string_lossy();
        match s.as_ref() {
            "--" => {
                targets.extend_from_slice(&args[i + 1..]);
                break;
            }
            "-i" | "--install" => action = Some(Action::Install),
            "--unpack" => action = Some(Action::Unpack),
            "--configure" => action = Some(Action::Configure),
            "-a" | "--pending" => pending = true,
            "-r" | "--remove" => action = Some(Action::Remove),
            "-P" | "--purge" => action = Some(Action::Purge),
            "-C" | "--audit" => action = Some(Action::Audit),
            "-V" | "--verify" => action = Some(Action::Verify),
            "--print-architecture" => action = Some(Action::PrintArch),
            "--print-foreign-architectures" => action = Some(Action::PrintForeignArch),
            "-l" | "--list" | "-s" | "--status" | "-L" | "--listfiles" | "-S" | "--search" => {
                action = Some(Action::QueryPassthrough);
            }
            "--root" => {
                i += 1;
                root = PathBuf::from(args.get(i).ok_or("missing --root value")?);
            }
            "--admindir" => {
                i += 1;
                admindir = Some(PathBuf::from(args.get(i).ok_or("missing --admindir value")?));
            }
            _ if s.starts_with("--root=") => {
                root = PathBuf::from(&s["--root=".len()..]);
            }
            _ if s.starts_with("--admindir=") => {
                admindir = Some(PathBuf::from(&s["--admindir=".len()..]));
            }
            _ if s.starts_with('-') => {
                fallback(&args);
            }
            _ => targets.push(args[i].clone()),
        }
        i += 1;
    }

    let Some(act) = action else {
        fallback(&args);
    };

    let admindir = admindir.unwrap_or_else(|| {
        if root == Path::new("/") {
            PathBuf::from("/var/lib/dpkg")
        } else {
            root.join("var/lib/dpkg")
        }
    });

    match act {
        Action::PrintArch => {
            println!("{}", tx::NATIVE_ARCH);
            Ok(ExitCode::SUCCESS)
        }
        Action::PrintForeignArch => Ok(ExitCode::SUCCESS),
        Action::Audit => {
            tx::audit(&admindir)?;
            Ok(ExitCode::SUCCESS)
        }
        Action::Verify => {
            let tlist: Vec<String> = targets.iter().map(|t| t.to_string_lossy().into_owned()).collect();
            let ok = tx::verify_pkgs(&root, &admindir, &tlist)?;
            Ok(if ok { ExitCode::SUCCESS } else { ExitCode::from(1) })
        }
        Action::QueryPassthrough => {
            let err = Command::new(DPKG_QUERY).args(&args).exec();
            Err(format!("failed to exec {DPKG_QUERY}: {err}"))
        }
        Action::Install | Action::Unpack | Action::Configure | Action::Remove | Action::Purge => {
            if act == Action::Configure && pending && targets.is_empty() {
                tx::configure_all(&root, &admindir)?;
                return Ok(ExitCode::SUCCESS);
            }
            if targets.is_empty() {
                return Err("no package or archive arguments provided".into());
            }
            match act {
                Action::Unpack => {
                    for t in &targets {
                        tx::unpack_deb(&root, &admindir, Path::new(t))?;
                    }
                }
                Action::Configure => {
                    for t in &targets {
                        tx::configure_pkg(&root, &admindir, &t.to_string_lossy())?;
                    }
                }
                Action::Install => {
                    let mut unpacked = Vec::new();
                    for t in &targets {
                        let (pkg, arch) = tx::unpack_deb(&root, &admindir, Path::new(t))?;
                        unpacked.push(format!("{pkg}:{arch}"));
                    }
                    for spec in &unpacked {
                        tx::configure_pkg(&root, &admindir, spec)?;
                    }
                }
                Action::Remove => {
                    for t in &targets {
                        tx::remove_or_purge(&root, &admindir, &t.to_string_lossy(), false)?;
                    }
                }
                Action::Purge => {
                    for t in &targets {
                        tx::remove_or_purge(&root, &admindir, &t.to_string_lossy(), true)?;
                    }
                }
                _ => unreachable!(),
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(err) => {
            eprintln!("dpkg: error: {err}");
            ExitCode::from(2)
        }
    }
}
