// SPDX-License-Identifier: MIT
#![no_std]
#![no_main]

use core::panic::PanicInfo;
use resolute_nostd_core::openpgp::{Keyring, VerifyStatus, verify_cleartext, verify_detached};
use resolute_nostd_core::read_path_all;
use resolute_os_rt::{
    cstr_slice, parse_stack, sys_exit, sys_open, sys_close, write_all, write_str,
    O_CREAT, O_TRUNC, O_WRONLY,
};

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    sys_exit(2);
}

#[cfg(target_arch = "x86_64")]
#[unsafe(naked)]
#[unsafe(link_section = ".text.entry")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn _start() -> ! {
    core::arch::naked_asm!(
        "mov rdi, rsp",
        "and rsp, -16",
        "call {main}",
        "ud2",
        main = sym entry_main,
    );
}

#[cfg(target_arch = "aarch64")]
#[unsafe(naked)]
#[unsafe(link_section = ".text.entry")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn _start() -> ! {
    core::arch::naked_asm!(
        "mov x0, sp",
        "and sp, x0, #-16",
        "bl {main}",
        "brk #0",
        main = sym entry_main,
    );
}

extern "C" fn entry_main(sp: *const usize) -> ! {
    let (argv, argc, _, _) = parse_stack(sp);
    sys_exit(entry(argc, argv));
}

fn parse_usize(s: &[u8]) -> Option<usize> {
    if s.is_empty() { return None; }
    let mut v = 0usize;
    for &b in s {
        if !b.is_ascii_digit() { return None; }
        v = v.checked_mul(10)?.checked_add((b - b'0') as usize)?;
    }
    Some(v)
}

fn emit_status(fd: Option<usize>, line: &[u8]) {
    if let Some(f) = fd {
        let _ = write_all(f, b"[GNUPG:] ");
        let _ = write_all(f, line);
        let _ = write_all(f, b"\n");
    }
}

fn entry(argc: usize, argv: *const usize) -> usize {
    let mut keyrings: [&[u8]; 16] = [b""; 16];
    let mut n_keyrings = 0usize;
    let mut status_fd: Option<usize> = None;
    let mut out_path: Option<&[u8]> = None;
    let mut quiet = false;
    let mut files: [&[u8]; 4] = [b""; 4];
    let mut n_files = 0usize;
    let mut end_opts = false;

    let mut i = 1usize;
    while i < argc {
        let arg = unsafe { cstr_slice(*argv.add(i) as *const u8) };
        if !end_opts && arg == b"--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if !end_opts && arg.starts_with(b"-") && arg.len() > 1 {
            if arg == b"--keyring" && i + 1 < argc {
                i += 1;
                if n_keyrings < keyrings.len() {
                    keyrings[n_keyrings] = unsafe { cstr_slice(*argv.add(i) as *const u8) };
                    n_keyrings += 1;
                }
            } else if let Some(val) = arg.strip_prefix(b"--keyring=") {
                if n_keyrings < keyrings.len() {
                    keyrings[n_keyrings] = val;
                    n_keyrings += 1;
                }
            } else if arg == b"--status-fd" && i + 1 < argc {
                i += 1;
                status_fd = parse_usize(unsafe { cstr_slice(*argv.add(i) as *const u8) });
            } else if let Some(val) = arg.strip_prefix(b"--status-fd=") {
                status_fd = parse_usize(val);
            } else if (arg == b"--output" || arg == b"-o") && i + 1 < argc {
                i += 1;
                out_path = Some(unsafe { cstr_slice(*argv.add(i) as *const u8) });
            } else if let Some(val) = arg.strip_prefix(b"--output=") {
                out_path = Some(val);
            } else if (arg == b"--homedir" || arg == b"--weak-digest" || arg == b"--logger-fd") && i + 1 < argc {
                i += 1;
            } else if arg == b"-q" || arg == b"--quiet" {
                quiet = true;
            } else if arg == b"--version" {
                write_str(1, b"gpgv (Resolute Rust) 1.0.0\n");
                return 0;
            } else if arg == b"--ignore-time-conflict" || arg == b"--no-options" || arg == b"--batch"
                || arg.starts_with(b"--weak-digest=") || arg.starts_with(b"--homedir=") || arg.starts_with(b"--logger-fd=")
            {
                // Accepted for APT gpgv compatibility
            }
        } else if n_files < files.len() {
            files[n_files] = arg;
            n_files += 1;
        }
        i += 1;
    }

    if n_files == 0 {
        write_str(2, b"gpgv: missing signature file\n");
        return 2;
    }
    if n_keyrings == 0 {
        keyrings[0] = b"/etc/apt/trusted.gpg";
        n_keyrings = 1;
    }

    let Some(sig_buf) = read_path_all(files[0], 16 * 1024 * 1024) else {
        write_str(2, b"gpgv: can't open signature file\n");
        return 2;
    };

    let data_buf = if n_files >= 2 {
        let Some(d) = read_path_all(files[1], 32 * 1024 * 1024) else {
            write_str(2, b"gpgv: can't open signed data file\n");
            return 2;
        };
        Some(d)
    } else {
        None
    };

    emit_status(status_fd, b"NEWSIG");

    let mut any_key = false;
    let mut saw_bad = false;
    for ki in 0..n_keyrings {
        let Some(kbytes) = read_path_all(keyrings[ki], 2 * 1024 * 1024) else {
            continue;
        };
        let Some(keys) = Keyring::parse(kbytes.as_slice()) else {
            continue;
        };
        for key in keys {
            any_key = true;
            let (st, plain_opt) = if let Some(ref d) = data_buf {
                (verify_detached(sig_buf.as_slice(), d.as_slice(), &key), None)
            } else {
                verify_cleartext(sig_buf.as_slice(), &key)
            };

            if st == VerifyStatus::Valid {
                if let Some(op) = out_path {
                    if let Some(ref plain) = plain_opt {
                        let fd = sys_open(op, O_WRONLY | O_CREAT | O_TRUNC, 0o644);
                        if fd >= 0 {
                            let _ = write_all(fd as usize, plain.as_slice());
                            let _ = sys_close(fd as usize);
                        }
                    }
                }
                if !quiet {
                    write_str(2, b"gpgv: Good signature from \"");
                    write_str(2, &key.uid[..key.uid_len]);
                    write_str(2, b"\"\n");
                }
                let mut gbuf = [0u8; 256];
                let mut gp = 0usize;
                let push_g = |buf: &mut [u8], pos: &mut usize, s: &[u8]| {
                    let n = s.len().min(buf.len() - *pos);
                    buf[*pos..*pos + n].copy_from_slice(&s[..n]);
                    *pos += n;
                };
                push_g(&mut gbuf, &mut gp, b"GOODSIG ");
                let mut upper_id = [0u8; 16];
                for j in 0..16 { upper_id[j] = key.keyid_hex[j].to_ascii_uppercase(); }
                push_g(&mut gbuf, &mut gp, &upper_id);
                push_g(&mut gbuf, &mut gp, b" ");
                push_g(&mut gbuf, &mut gp, &key.uid[..key.uid_len]);
                emit_status(status_fd, &gbuf[..gp]);

                let mut vbuf = [0u8; 128];
                let mut vp = 0usize;
                push_g(&mut vbuf, &mut vp, b"VALIDSIG ");
                let mut upper_fpr = [0u8; 40];
                for j in 0..40 { upper_fpr[j] = key.fpr_hex[j].to_ascii_uppercase(); }
                push_g(&mut vbuf, &mut vp, &upper_fpr);
                push_g(&mut vbuf, &mut vp, b" 2026-01-01 1767225600 0 4 0 1 10 01 ");
                push_g(&mut vbuf, &mut vp, &upper_fpr);
                emit_status(status_fd, &vbuf[..vp]);
                return 0;
            } else if st == VerifyStatus::BadSignature {
                saw_bad = true;
            }
        }
    }

    if !any_key {
        emit_status(status_fd, b"NO_PUBKEY 0000000000000000");
        write_str(2, b"gpgv: Can't check signature: No public key\n");
        return 2;
    }
    if saw_bad {
        emit_status(status_fd, b"BADSIG 0000000000000000");
        write_str(2, b"gpgv: BAD signature\n");
        return 1;
    }
    emit_status(status_fd, b"ERRSIG 0000000000000000 1 10 01 0 9");
    write_str(2, b"gpgv: invalid signature data\n");
    2
}
