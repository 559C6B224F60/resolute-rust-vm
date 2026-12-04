// SPDX-License-Identifier: MIT
use rustls::pki_types::{CertificateDer, ServerName, pem::PemObject};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io::{self, Write};
use std::net::TcpStream;
use std::os::fd::FromRawFd;
use std::path::Path;
use std::sync::Arc;

fn main() {
    if let Err(err) = exchange() {
        eprintln!("resolute-https: {err}");
        std::process::exit(1);
    }
}

fn exchange() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let host = args.next().ok_or("missing hostname")?;
    let authority = args.next().ok_or("missing HTTP authority")?;
    let path = args.next().ok_or("missing HTTP path")?;
    if args.next().is_some() || !path.starts_with('/')
        || [&host, &authority, &path].iter().any(|arg| {
            arg.is_empty() || arg.bytes().any(|b| !(33..=126).contains(&b))
        })
    {
        return Err("invalid HTTP request".into());
    }

    let cert_bundle = Path::new("/etc/ssl/certs/ca-certificates.crt");
    let mut roots = RootCertStore::empty();
    if cert_bundle.exists() {
        for cert in CertificateDer::pem_file_iter(cert_bundle)? {
            roots.add(cert?)?;
        }
    } else {
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    }
    let config = ClientConfig::builder_with_provider(Arc::new(rustls_rustcrypto::provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let conn = ClientConnection::new(Arc::new(config), ServerName::try_from(host)?)?;
    // The caller connects the socket and passes ownership through stdin. stdout
    // contains only the authenticated HTTP stream.
    let socket = unsafe { TcpStream::from_raw_fd(0) };
    let mut tls = StreamOwned::new(conn, socket);
    write!(tls, "GET {path} HTTP/1.1\r\nHost: {authority}\r\nUser-Agent: Resolute-APT\r\nConnection: close\r\n\r\n")?;
    tls.flush()?;
    if let Err(err) = io::copy(&mut tls, &mut io::stdout().lock()) {
        if !matches!(err.kind(), io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe) {
            return Err(err.into());
        }
    }
    Ok(())
}
