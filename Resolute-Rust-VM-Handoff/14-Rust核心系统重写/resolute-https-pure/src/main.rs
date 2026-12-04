// SPDX-License-Identifier: MIT
#![no_std]
#![no_main]
extern crate alloc;

use alloc::{borrow::ToOwned, format, sync::Arc, vec};
use core::{fmt, time::Duration};
use resolute_nostd_core::{mmap_alloc::MmapAllocator, read_fd_all};
use resolute_os_rt::{
    O_RDONLY, cstr_slice, parse_stack, sys_clock_gettime, sys_close, sys_exit, sys_getrandom,
    sys_open, sys_read, syscall6, write_all, write_str,
};
use rustls::{
    ClientConfig, RootCertStore,
    client::{Resumption, UnbufferedClientConnection},
    pki_types::{CertificateDer, ServerName, UnixTime, pem::PemObject},
    time_provider::TimeProvider,
    unbuffered::{ConnectionState, UnbufferedStatus},
};

#[global_allocator]
static ALLOC: MmapAllocator<{ 4 * 1024 * 1024 }> = MmapAllocator;

const BUFFER_SIZE: usize = 32 * 1024;
const EINTR: isize = -4;
const EPIPE: isize = -32;
const ENOENT: isize = -2;

#[unsafe(naked)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.entry")]
unsafe extern "C" fn _start() -> ! {
    core::arch::naked_asm!(
        "mov rdi, rsp",
        "and rsp, -16",
        "call {main}",
        "ud2",
        main = sym entry,
    )
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    write_str(2, b"resolute-https: TLS helper failed\n");
    sys_exit(1)
}

// getrandom's custom backend may provide uninitialized storage. Initialize it
// before passing it to the Linux getrandom wrapper and reject short failure.
#[unsafe(no_mangle)]
unsafe extern "Rust" fn __getrandom_v03_custom(
    dest: *mut u8,
    len: usize,
) -> Result<(), getrandom::Error> {
    let mut bytes = unsafe {
        dest.write_bytes(0, len);
        core::slice::from_raw_parts_mut(dest, len)
    };
    while !bytes.is_empty() {
        match sys_getrandom(bytes) {
            EINTR => {}
            n if n > 0 && n as usize <= bytes.len() => bytes = &mut bytes[n as usize..],
            _ => return Err(getrandom::Error::UNEXPECTED),
        }
    }
    Ok(())
}

#[derive(Debug)]
struct WallClock;

impl TimeProvider for WallClock {
    fn current_time(&self) -> Option<UnixTime> {
        let (mut seconds, mut nanos) = (0, 0);
        if sys_clock_gettime(0, &mut seconds, &mut nanos) != 0 {
            return None;
        }
        Some(UnixTime::since_unix_epoch(Duration::from_secs(seconds.try_into().ok()?)))
    }
}

struct Stderr;

impl fmt::Write for Stderr {
    fn write_str(&mut self, message: &str) -> fmt::Result {
        write_str(2, message.as_bytes());
        Ok(())
    }
}

extern "C" fn entry(stack: *const usize) -> ! {
    let (argv, argc, _, _) = parse_stack(stack);
    if argc != 4 {
        fail(format_args!("invalid HTTP request"));
    }
    let arg = |index: usize| {
        let bytes = unsafe { cstr_slice(*argv.add(index) as *const u8) };
        if bytes.is_empty() || bytes.iter().any(|b| !(33..=126).contains(b)) {
            fail(format_args!("invalid HTTP request"));
        }
        core::str::from_utf8(bytes).unwrap()
    };
    let (host, authority, path) = (arg(1), arg(2), arg(3));
    if !path.starts_with('/') || authority.len() + path.len() > 4096 {
        fail(format_args!("invalid HTTP request"));
    }
    // APT can close stdout after consuming a framed HTTP response.
    // On x86-64 Linux, rt_sigaction expects the kernel's 8-byte signal set.
    let ignore_sigpipe = [1usize, 0, 0, 0];
    unsafe { syscall6(13, 13, ignore_sigpipe.as_ptr() as usize, 0, 8, 0, 0) };
    let config = configuration();
    let server = ServerName::try_from(host.to_owned()).unwrap_or_else(|e| fail(format_args!("{e}")));
    let mut connection = UnbufferedClientConnection::new(Arc::new(config), server)
        .unwrap_or_else(|e| fail(format_args!("{e}")));
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {authority}\r\nUser-Agent: Resolute-APT\r\nConnection: close\r\n\r\n"
    );
    exchange(&mut connection, request.as_bytes());
    sys_exit(0)
}

fn fail(message: fmt::Arguments<'_>) -> ! {
    use core::fmt::Write;
    let _ = writeln!(Stderr, "resolute-https: {message}");
    sys_exit(1)
}

fn configuration() -> ClientConfig {
    let mut roots = RootCertStore::empty();
    let fd = sys_open(b"/etc/ssl/certs/ca-certificates.crt", O_RDONLY, 0);
    if fd == ENOENT {
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    } else {
        if fd < 0 {
            fail(format_args!("cannot open the CA certificate bundle ({fd})"));
        }
        let bundle = read_fd_all(fd as usize, 4 * 1024 * 1024);
        sys_close(fd as usize);
        let bundle = bundle.unwrap_or_else(|| fail(format_args!("cannot read the CA certificate bundle")));
        for certificate in CertificateDer::pem_slice_iter(bundle.as_slice()) {
            let certificate = certificate.unwrap_or_else(|e| fail(format_args!("invalid CA certificate: {e}")));
            roots.add(certificate).unwrap_or_else(|e| fail(format_args!("invalid CA certificate: {e}")));
        }
    }
    let mut config = ClientConfig::builder_with_details(
        Arc::new(rustls_rustcrypto::provider()),
        Arc::new(WallClock),
    )
    .with_protocol_versions(&[&rustls::version::TLS13])
    .unwrap_or_else(|e| fail(format_args!("{e}")))
    .with_root_certificates(roots)
    .with_no_client_auth();
    config.resumption = Resumption::disabled();
    config
}

fn exchange(connection: &mut UnbufferedClientConnection, request: &[u8]) {
    let mut incoming = vec![0; BUFFER_SIZE];
    let mut outgoing = vec![0; BUFFER_SIZE];
    let mut filled = 0;
    let mut encoded = 0;
    let mut sent_request = false;
    loop {
        let UnbufferedStatus { mut discard, state } = connection.process_tls_records(&mut incoming[..filled]);
        let mut want_read = false;
        match state.unwrap_or_else(|e| fail(format_args!("{e}"))) {
            ConnectionState::EncodeTlsData(mut handshake) => {
                encoded += handshake.encode(&mut outgoing[encoded..]).unwrap_or_else(|e| fail(format_args!("{e}")));
            }
            ConnectionState::TransmitTlsData(handshake) => {
                send(&outgoing[..encoded]);
                encoded = 0;
                handshake.done();
            }
            ConnectionState::BlockedHandshake => want_read = true,
            ConnectionState::WriteTraffic(mut traffic) => {
                if sent_request {
                    want_read = true;
                } else {
                    let count = traffic.encrypt(request, &mut outgoing).unwrap_or_else(|e| fail(format_args!("{e}")));
                    send(&outgoing[..count]);
                    sent_request = true;
                }
            }
            ConnectionState::ReadTraffic(mut traffic) => {
                while let Some(record) = traffic.next_record() {
                    let record = record.unwrap_or_else(|e| fail(format_args!("{e}")));
                    discard += record.discard;
                    match write_all(1, record.payload) {
                        EPIPE => return,
                        n if n < 0 => fail(format_args!("writing the HTTP response failed ({n})")),
                        _ => {}
                    }
                }
            }
            ConnectionState::PeerClosed | ConnectionState::Closed if sent_request => return,
            _ => fail(format_args!("unexpected TLS state")),
        }
        if discard != 0 {
            incoming.copy_within(discard..filled, 0);
            filled -= discard;
        }
        if want_read {
            if filled == incoming.len() {
                fail(format_args!("TLS input exceeded the record buffer"));
            }
            let received = sys_read(0, &mut incoming[filled..]);
            match received {
                EINTR => {}
                0 if sent_request && filled == 0 => return, // APT validates the complete HTTP framing.
                n if n > 0 => filled += n as usize,
                _ => fail(format_args!("TLS transport ended before the record was complete ({received})")),
            }
        }
    }
}

fn send(data: &[u8]) {
    let count = write_all(0, data);
    if count < 0 {
        fail(format_args!("writing a TLS record failed ({count})"));
    }
}
