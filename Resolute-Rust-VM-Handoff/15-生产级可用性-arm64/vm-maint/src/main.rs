// SPDX-License-Identifier: MIT

use std::{
    env, fs,
    fs::{File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::{fs::FileTypeExt, process::CommandExt},
    path::Path,
    process::{Command, ExitCode, Stdio},
    thread,
    time::{Duration, Instant},
};

const SERVICES: &str = "/etc/resolute/services.d";
const ENABLED: &str = "/etc/resolute/enabled";
const STATE: &str = "/run/resolute-services";
const LOG: &str = "/var/log/resolute";
const DISK: &str = "/dev/vdb";
const DATA: &str = "/data";

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn command(program: &str, args: &[&str]) -> io::Result<()> {
    let status = Command::new(program).args(args).status()?;
    if status.success() {
        return Ok(());
    }
    Err(io::Error::other(format!("{program} exited with {status}")))
}

fn prepare_data() -> io::Result<()> {
    let metadata = match fs::metadata(DISK) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if !metadata.file_type().is_block_device() {
        return Err(invalid("/dev/vdb must be a block device"));
    }
    fs::create_dir_all(DATA)?;
    let mut disk = File::open(DISK)?;
    let mut sector = [0; 4096];
    disk.read_exact(&mut sector)?;
    let is_ext2 = sector[1080..1082] == [0x53, 0xef];
    if !is_ext2 && env::var("VM_INIT_DATA_DISK").as_deref() == Ok("1") {
        if sector.iter().any(|&byte| byte != 0) {
            return Err(invalid("/dev/vdb has existing data"));
        }
        loop {
            let n = disk.read(&mut sector)?;
            if n == 0 {
                break;
            }
            if sector[..n].iter().any(|&byte| byte != 0) {
                return Err(invalid("/dev/vdb has existing data"));
            }
        }
        drop(disk);
        command("/usr/sbin/mke2fs", &[
            "-q", "-F", "-t", "ext2", "-b", "4096", "-O",
            "none,filetype,sparse_super,large_file", DISK,
        ])?;
    }
    command("/usr/bin/mount", &["-t", "ext2", "-o", "nodev,nosuid", DISK, DATA])
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

fn process_identity(pid: i32) -> Option<u64> {
    if pid <= 1 {
        return None;
    }
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (_, fields) = stat.rsplit_once(") ")?;
    let mut fields = fields.split_ascii_whitespace();
    if fields.next()? == "Z" {
        return None;
    }
    fields.nth(18)?.parse().ok()
}

fn service(op: &str, name: &str) -> io::Result<()> {
    if !valid_name(name) {
        return Err(invalid("invalid service name"));
    }

    fs::create_dir_all(STATE)?;
    fs::create_dir_all(LOG)?;
    let lock = OpenOptions::new().write(true).create(true).truncate(false)
        .open(format!("{STATE}/{name}.lock"))?;
    lock.lock()?;
    let pid_file = format!("{STATE}/{name}.pid");
    let script = format!("{SERVICES}/{name}");
    let running = || {
        let state = fs::read_to_string(&pid_file).ok()?;
        let (pid, start) = state.trim().split_once(' ')?;
        let pid = pid.parse().ok()?;
        let start = start.parse().ok()?;
        (process_identity(pid) == Some(start)).then_some((pid, start))
    };

    if matches!(op, "stop" | "restart") {
        if let Some((pid, start)) = running() {
            let deadline = Instant::now() + Duration::from_secs(5);
            // The service runs in a private process group.
            unsafe { kill(-pid, 15) };
            while process_identity(pid) == Some(start) && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(50));
            }
            if process_identity(pid) == Some(start) && unsafe { kill(-pid, 9) } < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        if Path::new(&pid_file).exists() {
            fs::remove_file(&pid_file)?;
        }
    }

    match op {
        "start" | "restart" => {
            if running().is_some() {
                return Ok(());
            }
            if !fs::metadata(&script)?.is_file() {
                return Err(invalid("service definition must be a file"));
            }
            let output = OpenOptions::new().append(true).create(true)
                .open(format!("{LOG}/{name}.log"))?;
            let mut child = Command::new("/bin/sh").arg(script)
                .env("PATH", "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin")
                .process_group(0)
                .stdin(Stdio::null()).stdout(output.try_clone()?).stderr(output)
                .spawn()?;
            let pid = child.id() as i32;
            let result = process_identity(pid).ok_or_else(|| io::Error::other("service exited"))
                .and_then(|start| fs::write(&pid_file, format!("{pid} {start}\n")));
            if result.is_err() {
                let _ = child.kill();
                let _ = child.wait();
            }
            result
        }
        "stop" => Ok(()),
        "status" => {
            if let Some((pid, _)) = running() {
                println!("{name}: running (PID {pid})");
                Ok(())
            } else {
                println!("{name}: stopped");
                Err(io::Error::other("service is stopped"))
            }
        }
        "enable" => {
            if !fs::metadata(&script)?.is_file() {
                return Err(invalid("service definition must be a file"));
            }
            fs::create_dir_all(ENABLED)?;
            fs::write(format!("{ENABLED}/{name}"), b"")
        }
        "logs" => {
            let mut file = File::open(format!("{LOG}/{name}.log"))?;
            io::copy(&mut file, &mut io::stdout())?;
            Ok(())
        }
        _ => Err(invalid("usage: vm-service start|stop|restart|status|enable|logs NAME")),
    }
}

fn services(folder: &str, suffix: &str, action: &str) -> io::Result<()> {
    if !Path::new(folder).exists() {
        return Ok(());
    }
    let mut errors = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let file = entry.file_name();
        if let Some(name) = file.to_str().and_then(|s| s.strip_suffix(suffix))
            && valid_name(name)
            && let Err(error) = service(action, name)
        {
            errors.push(format!("{name}: {error}"));
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(io::Error::other(errors.join("; "))) }
}

fn diagnostics(top: bool) -> io::Result<()> {
    let mem = fs::read_to_string("/proc/meminfo")?;
    for line in mem.lines().filter(|line| line.starts_with("MemTotal:") || line.starts_with("MemAvailable:")) {
        println!("{line}");
    }
    if top {
        return command("/usr/bin/ps", &[]);
    }
    command("/usr/bin/date", &["-u"])?;
    print!("{}", fs::read_to_string("/etc/resolv.conf")?);
    command("/usr/bin/df", &["/"])
}

fn apt(args: &[String]) -> io::Result<()> {
    if matches!(args, [command, option] if command == "list" && option == "--installed") {
        let mut child = Command::new("/usr/bin/dpkg-query")
            .args(["--showformat=${db:Status-Abbrev}\\t${binary:Package}\\t${Version}\\t${Architecture}\\n", "-W"])
            .stdout(Stdio::piped()).spawn()?;
        // The second character is the current state, independent of whether
        // the desired selection for this installed package is install or hold.
        let output = child.stdout.take().expect("piped stdout");
        let mut stdout = io::stdout().lock();
        for line in BufReader::new(output).split(b'\n') {
            let line = line?;
            if line.get(1) == Some(&b'i') && let Some(tab) = line.iter().position(|&c| c == b'\t') {
                stdout.write_all(&line[tab + 1..])?;
                stdout.write_all(b"\n")?;
            }
        }
        if child.wait()?.success() {
            return Ok(());
        }
        return Err(io::Error::other("dpkg-query failed"));
    }

    if matches!(args, [action] if action == "recover") {
        return Err(Command::new("/usr/bin/dpkg").args(["--configure", "-a"]).exec());
    }
    Err(Command::new("/usr/local/bin/resolute-apt").arg0("apt").args(args).exec())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let name = Path::new(&args[0]).file_name().and_then(|name| name.to_str());
    let result = match (name, &args[1..]) {
        (Some("apt"), args) => apt(args),
        (Some("vm-service"), [op, name]) => service(op, name),
        (Some("vm-doctor"), []) => diagnostics(false),
        (Some("vm-top"), []) => diagnostics(true),
        (Some("tty-resize"), [rows, cols])
            if rows.parse::<u16>().is_ok_and(|n| n > 0) && cols.parse::<u16>().is_ok_and(|n| n > 0) =>
        {
            command("/usr/bin/stty", &["rows", rows, "cols", cols])
        }
        (Some("vm-maint"), [op]) if op == "boot" => {
            let data = prepare_data();
            let enabled = services(ENABLED, "", "start");
            data.and(enabled)
        }
        (Some("vm-maint"), [op]) if op == "shutdown" => {
            let stopped = services(STATE, ".pid", "stop");
            let mounted = fs::read_to_string("/proc/mounts").is_ok_and(|mounts| {
                mounts.lines().any(|line| line.split_ascii_whitespace().nth(1) == Some(DATA))
            });
            let unmount = if mounted { command("/usr/bin/umount", &[DATA]) } else { Ok(()) };
            stopped.and(unmount)
        }
        _ => Err(invalid("usage: vm-service ACTION NAME | tty-resize ROWS COLS | vm-doctor | vm-top")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}: {error}", name.unwrap_or("vm-maint"));
            ExitCode::FAILURE
        }
    }
}
