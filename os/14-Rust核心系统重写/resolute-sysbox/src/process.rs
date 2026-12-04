// SPDX-License-Identifier: MIT
use resolute_os_rt::{sys_kill, write_str, write_u64};

const SIGNALS: [&[u8]; 32] = [
    b"", b"HUP", b"INT", b"QUIT", b"ILL", b"TRAP", b"ABRT", b"BUS", b"FPE", b"KILL",
    b"USR1", b"SEGV", b"USR2", b"PIPE", b"ALRM", b"TERM", b"STKFLT", b"CHLD", b"CONT",
    b"STOP", b"TSTP", b"TTIN", b"TTOU", b"URG", b"XCPU", b"XFSZ", b"VTALRM", b"PROF",
    b"WINCH", b"IO", b"PWR", b"SYS",
];

fn signal_number(name: &[u8]) -> Option<usize> {
    if let Ok(number) = core::str::from_utf8(name).ok()?.parse::<usize>() {
        return (number <= 64).then_some(number);
    }
    let name = if name.get(..3).is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"SIG")) {
        &name[3..]
    } else {
        name
    };
    (1..SIGNALS.len()).find(|&number| SIGNALS[number].eq_ignore_ascii_case(name))
}

fn list_signals(args: &[&[u8]]) -> usize {
    match args {
        [] => {
            for name in &SIGNALS[1..] {
                write_str(1, name);
                write_str(1, b"\n");
            }
        }
        [arg] => {
            if let Some(number) = core::str::from_utf8(arg).ok().and_then(|arg| arg.parse::<usize>().ok()) {
                let number = number.checked_sub(128).unwrap_or(number);
                let Some(name) = SIGNALS.get(number).filter(|name| !name.is_empty()) else {
                    return invalid_signal();
                };
                write_str(1, name);
            } else if let Some(number) = signal_number(arg) {
                write_u64(1, number as u64);
            } else {
                return invalid_signal();
            }
            write_str(1, b"\n");
        }
        _ => return invalid_signal(),
    }
    0
}

pub fn kill(args: &[&[u8]]) -> usize {
    let (signal, args) = match args {
        [b"-l" | b"--list", rest @ ..] => return list_signals(rest),
        [b"-s" | b"--signal" | b"-n", name, rest @ ..] => (signal_number(name), rest),
        [option, rest @ ..] if option.starts_with(b"-") && *option != b"--" => {
            (signal_number(option.strip_prefix(b"--signal=").unwrap_or(&option[1..])), rest)
        }
        _ => (Some(15), args),
    };
    let Some(signal) = signal else { return invalid_signal() };
    let args = args.strip_prefix(&[b"--".as_slice()]).unwrap_or(args);
    if args.is_empty() {
        write_str(2, b"usage: kill [-s SIGNAL] PID...\n");
        return 2;
    }
    let mut failed = false;
    for arg in args {
        let Some(pid) = core::str::from_utf8(arg).ok().and_then(|s| s.parse::<i32>().ok()) else {
            write_str(2, b"kill: invalid PID\n");
            return 2;
        };
        let result = sys_kill(pid as isize, signal);
        if result < 0 {
            write_str(2, b"kill: ");
            write_str(2, arg);
            write_str(2, match result {
                -3 => b": no such process\n",
                -1 | -13 => b": permission denied\n",
                _ => b": signal failed\n",
            });
            failed = true;
        }
    }
    usize::from(failed)
}

fn invalid_signal() -> usize {
    write_str(2, b"kill: invalid signal\n");
    2
}
