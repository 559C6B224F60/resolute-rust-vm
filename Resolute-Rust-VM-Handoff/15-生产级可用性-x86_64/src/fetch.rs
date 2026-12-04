// SPDX-License-Identifier: MIT
use crate::guest::*;
use alloc::{format, vec::Vec};
use resolute_os_rt::*;

pub fn run(args: &[&[u8]], env: Env) -> Result<usize> {
    let mut output = None;
    let mut head = false;
    let mut digest = None;
    let mut retries = 2u8;
    let mut positional = Vec::new();
    let mut args = args.iter().copied();
    while let Some(arg) = args.next() {
        match arg {
            b"-o" | b"-O" => output = Some(args.next().ok_or("missing output path")?),
            b"-I" => head = true,
            b"--sha256" => digest = Some(args.next().ok_or("missing SHA-256")?),
            b"--retry" => {
                retries = args
                    .next()
                    .and_then(|s| core::str::from_utf8(s).ok())
                    .and_then(|s| s.parse().ok())
                    .filter(|&n| n <= 10)
                    .ok_or("retry count must be 0–10")?;
            }
            _ if !arg.starts_with(b"-") && positional.len() < 3 => positional.push(arg),
            _ => return Err("usage: fetch [-I] [-o FILE] [--retry N] [--sha256 HEX] URL"),
        }
    }
    let url = positional.first().copied().ok_or("missing URL")?;
    let output = output.or(positional.get(1).copied());
    let digest = digest.or(positional.get(2).and_then(|s| s.strip_prefix(b"SHA256:")));
    if positional.len() == 3 && digest.is_none() {
        return Err("invalid SHA-256 argument");
    }
    if let Some(hash) = digest {
        if hash.len() != 64 || unhex(hash).is_none() {
            return Err("invalid SHA-256 argument");
        }
    }
    if head {
        for attempt in 0..=retries {
            let status = wait_helper(b"/usr/lib/apt/apt-helper", &[b"head-file", url], env)?;
            if status == 0 || attempt == retries {
                return Ok(status);
            }
            sys_nanosleep(1, 0);
        }
    }
    let mut nonce = [0; 16];
    if sys_getrandom(&mut nonce) != 16 {
        return Err("cannot obtain a temporary file identifier");
    }
    let temp = format!(
        "/tmp/.fetch-{}",
        core::str::from_utf8(&hex(&nonce)).unwrap()
    );
    let target = output.filter(|&p| p != b"-").unwrap_or(temp.as_bytes());
    let mut arguments = alloc::vec![b"download-file".as_slice(), url, target];
    let hash = digest.map(|d| [b"SHA256:", d].concat());
    if let Some(ref hash) = hash {
        arguments.push(hash);
    }
    for attempt in 0..=retries {
        let status = wait_helper(b"/usr/lib/apt/apt-helper", &arguments, env)?;
        if status == 0 {
            if target == temp.as_bytes() {
                let file = Fd::open(target, O_RDONLY, 0);
                sys_unlink(target, false);
                copy(&file?, None, |chunk| {
                    (write_all(1, chunk) == 0)
                        .then_some(())
                        .ok_or("stdout write failed")
                })?;
            }
            return Ok(0);
        }
        if attempt == retries {
            return Ok(status);
        }
        sys_nanosleep(1, 0);
    }
    unreachable!()
}

fn wait_helper(path: &[u8], args: &[&[u8]], env: Env) -> Result<usize> {
    let pid = sys_fork();
    if pid < 0 {
        return Err("cannot start download");
    }
    if pid == 0 {
        let _ = exec(path, args, env);
        sys_exit(127);
    }
    let mut status = 0;
    loop {
        match sys_waitpid(pid, &mut status) {
            -4 => continue,
            n if n == pid => return Ok(wait_exit_code(status) as usize),
            _ => return Err("cannot wait for download"),
        }
    }
}
