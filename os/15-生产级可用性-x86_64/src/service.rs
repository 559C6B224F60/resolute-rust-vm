// SPDX-License-Identifier: MIT
use crate::guest::*;
use alloc::{format, vec::Vec};
use resolute_nostd_core::read_path_all;
use resolute_os_rt::*;

const STATE: &str = "/run/resolute";
const CONFIG: &str = "/etc/resolute/services.d";
const LOG: &str = "/run/log";

struct Service<'a> {
    name: &'a str,
}

impl Service<'_> {
    fn config(&self) -> Result<Vec<u8>> {
        let path = format!("{CONFIG}/{}.conf", self.name);
        let file =
            read_path_all(path.as_bytes(), 16 * 1024).ok_or("cannot read service configuration")?;
        let cmd = file
            .as_slice()
            .split(|&b| b == b'\n')
            .find_map(|line| line.strip_prefix(b"command="))
            .filter(|line| !line.is_empty())
            .ok_or("service configuration requires command=COMMAND")?;
        Ok(cmd.strip_suffix(b"\r").unwrap_or(cmd).to_vec())
    }

    fn state(&self) -> alloc::string::String {
        format!("{STATE}/{}.pid", self.name)
    }
    fn log(&self) -> alloc::string::String {
        format!("{LOG}/{}.log", self.name)
    }
    fn enabled(&self) -> alloc::string::String {
        format!("{CONFIG}/{}.enabled", self.name)
    }

    fn active(&self) -> Option<isize> {
        let data = read_path_all(self.state().as_bytes(), 128)?;
        let mut fields = core::str::from_utf8(data.as_slice())
            .ok()?
            .split_whitespace();
        let pid: isize = fields.next()?.parse().ok()?;
        let expected = fields.next()?.parse().ok()?;
        (pid > 1 && proc_start(pid) == Some(expected)).then_some(pid)
    }

    fn start(&self, env: Env) -> Result<()> {
        if self.active().is_some() {
            return Ok(());
        }
        let cmd = self.config()?;
        let log = Fd::open(
            self.log().as_bytes(),
            O_WRONLY | O_APPEND | O_CREAT | O_NOFOLLOW,
            0o640,
        )?;
        let null = Fd::open(b"/dev/null", O_RDONLY, 0)?;
        let mut pipe = [0; 2];
        if sys_pipe2(&mut pipe, O_CLOEXEC) < 0 {
            return Err("cannot create startup pipe");
        }
        let [reader, writer] = pipe.map(|fd| Fd(fd as usize));
        let pid = sys_fork();
        if pid < 0 {
            return Err("cannot fork service");
        }
        if pid == 0 {
            drop(reader);
            if syscall(nr::SETSID, [0; 6]) < 0
                || sys_dup2(null.0, 0) < 0
                || sys_dup2(log.0, 1) < 0
                || sys_dup2(log.0, 2) < 0
            {
                let _ = writer.write(b"!");
                sys_exit(125);
            }
            let _ = sys_chdir(b"/");
            let _ = exec(b"/bin/sh", &[b"-c", &cmd], env);
            let _ = writer.write(b"!");
            sys_exit(127);
        }
        drop(writer);
        let mut error = [0];
        if reader.read(&mut error)? != 0 {
            return Err("service failed to start");
        }
        let started = proc_start(pid).ok_or("service exited during startup")?;
        let state = self.state();
        let output = TempFile::adjacent(state.as_bytes())?;
        output.fd.write(format!("{pid} {started}\n").as_bytes())?;
        if let Err(e) = output.commit(state.as_bytes(), 0o600) {
            sys_kill(-pid, 15);
            return Err(e);
        }
        Ok(())
    }

    fn stop(&self) -> Result<()> {
        if let Some(pid) = self.active() {
            if sys_kill(-pid, 15) < 0 && self.active().is_some() {
                return Err("cannot signal service");
            }
            for _ in 0..20 {
                if sys_kill(-pid, 0) < 0 {
                    break;
                }
                sys_nanosleep(0, 100_000_000);
            }
            if sys_kill(-pid, 0) == 0 {
                sys_kill(-pid, 9);
            }
        }
        sys_unlink(self.state().as_bytes(), false);
        Ok(())
    }
}

fn proc_start(pid: isize) -> Option<u64> {
    let path = format!("/proc/{pid}/stat");
    let data = read_path_all(path.as_bytes(), 4096)?;
    let text = core::str::from_utf8(data.as_slice()).ok()?;
    let mut fields = text.rsplit_once(") ")?.1.split_whitespace();
    if fields.next()? == "Z" {
        return None;
    }
    fields.nth(18)?.parse().ok()
}

fn directory(path: &[u8], mut each: impl FnMut(&str)) -> Result<()> {
    let fd = Fd::open(path, O_RDONLY | O_DIRECTORY, 0)?;
    let mut buffer = [0u8; 4096];
    loop {
        let bytes = sys_getdents64(fd.0, &mut buffer);
        if bytes < 0 {
            return Err("cannot read service directory");
        }
        if bytes == 0 {
            return Ok(());
        }
        let mut offset = 0;
        while offset + 19 < bytes as usize {
            let row = &buffer[offset..bytes as usize];
            let n = u16::from_ne_bytes([row[16], row[17]]) as usize;
            if n < 20 || n > row.len() {
                return Err("invalid service directory entry");
            }
            let name = row[19..n].split(|&b| b == 0).next().unwrap_or_default();
            if let Ok(name) = core::str::from_utf8(name) {
                each(name);
            }
            offset += n;
        }
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

pub fn run(args: &[&[u8]], env: Env) -> Result<usize> {
    sys_mkdir(STATE.as_bytes(), 0o700);
    sys_mkdir(LOG.as_bytes(), 0o755);
    let lock = Fd::open(
        b"/run/resolute/services.lock",
        O_WRONLY | O_CREAT | O_NOFOLLOW,
        0o600,
    )?;
    if sys_flock_exclusive(lock.0) < 0 {
        return Err("cannot lock service state");
    }
    if sys_getpid() > 1 && syscall(110, [0; 6]) == 1 {
        if args == [b"boot"] {
            directory(CONFIG.as_bytes(), |entry| {
                if let Some(name) = entry
                    .strip_suffix(".enabled")
                    .filter(|name| valid_name(name))
                {
                    if let Err(error) = (Service { name }).start(env) {
                        write_str(2, format!("vm-service {name}: {error}\n").as_bytes());
                    }
                }
            })?;
            return Ok(0);
        }
        if args == [b"shutdown"] {
            directory(STATE.as_bytes(), |entry| {
                if let Some(name) = entry.strip_suffix(".pid").filter(|name| valid_name(name)) {
                    let _ = (Service { name }).stop();
                }
            })?;
            return Ok(0);
        }
    }
    let [action, name] = args else {
        return Err("usage: vm-service start|stop|restart|status|enable|logs NAME");
    };
    let name = core::str::from_utf8(name)
        .ok()
        .filter(|name| valid_name(name))
        .ok_or("invalid service name")?;
    let service = Service { name };
    match *action {
        b"start" => service.start(env)?,
        b"stop" => service.stop()?,
        b"restart" => {
            service.stop()?;
            service.start(env)?;
        }
        b"enable" => {
            service.config()?;
            Fd::open(
                service.enabled().as_bytes(),
                O_WRONLY | O_CREAT | O_NOFOLLOW,
                0o600,
            )?;
        }
        b"status" => {
            if let Some(pid) = service.active() {
                write_str(1, format!("{name} running (pid {pid})\n").as_bytes());
            } else {
                write_str(1, format!("{name} stopped\n").as_bytes());
                return Ok(3);
            }
        }
        b"logs" => {
            drop(lock);
            let file = Fd::open(service.log().as_bytes(), O_RDONLY | O_NOFOLLOW, 0)?;
            copy(&file, None, |chunk| {
                (write_all(1, chunk) == 0)
                    .then_some(())
                    .ok_or("stdout write failed")
            })?;
        }
        _ => return Err("unknown service action"),
    }
    Ok(0)
}

pub fn poweroff() -> Result<usize> {
    (sys_kill(1, 10) == 0)
        .then_some(0)
        .ok_or("cannot signal vm-init")
}
