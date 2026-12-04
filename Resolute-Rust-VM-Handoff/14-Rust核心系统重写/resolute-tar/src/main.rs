// SPDX-License-Identifier: MIT
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use lzma_rust2::{XzReader, XzWriter, XzOptions};
use ruzstd::decoding::StreamingDecoder;
use std::{
    env,
    fs::{self, File},
    io::{self, BufReader, Read, Write},
    os::unix::fs::{PermissionsExt, symlink},
    path::{Component, Path, PathBuf},
    process::ExitCode,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Comp {
    Auto,
    None,
    Gzip,
    Xz,
    Zstd,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Create,
    Extract,
    List,
}

fn parse_octal(b: &[u8]) -> u64 {
    let mut v = 0u64;
    for &c in b {
        if c == 0 || c == b' ' { if v > 0 { break; } continue; }
        if (b'0'..=b'7').contains(&c) { v = (v << 3) | ((c - b'0') as u64); }
    }
    v
}

fn write_octal(dst: &mut [u8], mut val: u64, digits: usize) {
    dst.fill(0);
    for i in (0..digits).rev() {
        dst[i] = b'0' + (val & 7) as u8;
        val >>= 3;
    }
}

fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|&x| x == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

fn sanitize_rel(raw: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in Path::new(raw).components() {
        match c {
            Component::Normal(p) => out.push(p),
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
            Component::ParentDir => return None,
        }
    }
    if out.as_os_str().is_empty() { None } else { Some(out) }
}

fn detect_comp(data: &[u8]) -> Comp {
    if data.starts_with(&[0x1f, 0x8b]) { Comp::Gzip }
    else if data.starts_with(&[0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00]) { Comp::Xz }
    else if data.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) { Comp::Zstd }
    else { Comp::None }
}

fn decompress_all(raw: Vec<u8>, comp: Comp) -> io::Result<Vec<u8>> {
    let actual = if comp == Comp::Auto { detect_comp(&raw) } else { comp };
    let mut out = Vec::new();
    match actual {
        Comp::None | Comp::Auto => return Ok(raw),
        Comp::Gzip => { GzDecoder::new(&raw[..]).read_to_end(&mut out)?; }
        Comp::Xz => { XzReader::new(&raw[..], true).read_to_end(&mut out)?; }
        Comp::Zstd => {
            let mut dec = StreamingDecoder::new(&raw[..]).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{e:?}")))?;
            dec.read_to_end(&mut out)?;
        }
    }
    Ok(out)
}

fn compress_all(tar_bytes: &[u8], comp: Comp) -> io::Result<Vec<u8>> {
    match comp {
        Comp::None | Comp::Auto => Ok(tar_bytes.to_vec()),
        Comp::Gzip => {
            let mut enc = GzEncoder::new(Vec::new(), Compression::default());
            enc.write_all(tar_bytes)?;
            enc.finish()
        }
        Comp::Xz => {
            let mut w = XzWriter::new(Vec::new(), XzOptions::default())?;
            w.write_all(tar_bytes)?;
            w.finish()
        }
        Comp::Zstd => Err(io::Error::new(io::ErrorKind::Unsupported, "zstd create unsupported")),
    }
}

fn append_tar_entry(out: &mut Vec<u8>, rel: &Path, fs_path: &Path, verbose: bool) -> io::Result<()> {
    let meta = fs::symlink_metadata(fs_path)?;
    if verbose {
        eprintln!("{}", rel.display());
    }
    let rel_str = rel.to_string_lossy();
    let rel_bytes = rel_str.as_bytes();
    if rel_bytes.len() > 100 {
        // GNU LongLink 'L'
        let mut lhdr = [0u8; 512];
        lhdr[..13].copy_from_slice(b"././@LongLink");
        write_octal(&mut lhdr[100..108], 0o644, 7);
        write_octal(&mut lhdr[124..136], (rel_bytes.len() + 1) as u64, 11);
        lhdr[148..156].fill(b' ');
        lhdr[156] = b'L';
        lhdr[257..263].copy_from_slice(b"ustar\0");
        lhdr[263..265].copy_from_slice(b"00");
        let csum: u32 = lhdr.iter().map(|&b| b as u32).sum();
        write_octal(&mut lhdr[148..156], csum as u64, 6);
        lhdr[154] = 0; lhdr[155] = b' ';
        out.extend_from_slice(&lhdr);
        out.extend_from_slice(rel_bytes);
        out.push(0);
        let rem = (512 - ((rel_bytes.len() + 1) % 512)) % 512;
        out.resize(out.len() + rem, 0);
    }

    let mut hdr = [0u8; 512];
    let take = rel_bytes.len().min(100);
    hdr[..take].copy_from_slice(&rel_bytes[..take]);
    write_octal(&mut hdr[100..108], (meta.permissions().mode() & 0o7777) as u64, 7);
    write_octal(&mut hdr[108..116], 0, 7);
    write_octal(&mut hdr[116..124], 0, 7);
    let mut file_data = Vec::new();
    if meta.is_file() {
        file_data = fs::read(fs_path)?;
        write_octal(&mut hdr[124..136], file_data.len() as u64, 11);
        hdr[156] = b'0';
    } else if meta.is_dir() {
        write_octal(&mut hdr[124..136], 0, 11);
        hdr[156] = b'5';
    } else if meta.file_type().is_symlink() {
        write_octal(&mut hdr[124..136], 0, 11);
        let tgt = fs::read_link(fs_path)?;
        let tb = tgt.to_string_lossy();
        let tn = tb.as_bytes().len().min(99);
        hdr[157..157 + tn].copy_from_slice(&tb.as_bytes()[..tn]);
        hdr[156] = b'2';
    }
    write_octal(&mut hdr[136..148], 0, 11);
    hdr[148..156].fill(b' ');
    hdr[257..263].copy_from_slice(b"ustar\0");
    hdr[263..265].copy_from_slice(b"00");
    let csum: u32 = hdr.iter().map(|&b| b as u32).sum();
    write_octal(&mut hdr[148..156], csum as u64, 6);
    hdr[154] = 0; hdr[155] = b' ';
    out.extend_from_slice(&hdr);
    if !file_data.is_empty() {
        out.extend_from_slice(&file_data);
        let rem = (512 - (file_data.len() % 512)) % 512;
        out.resize(out.len() + rem, 0);
    }
    if meta.is_dir() {
        for ent in fs::read_dir(fs_path)? {
            let ent = ent?;
            append_tar_entry(out, &rel.join(ent.file_name()), &ent.path(), verbose)?;
        }
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut mode: Option<Mode> = None;
    let mut comp = Comp::Auto;
    let mut file: Option<String> = None;
    let mut chdir: Option<PathBuf> = None;
    let mut to_stdout = false;
    let mut verbose = false;
    let mut preserve_perms = false;
    let mut targets: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--numeric-owner" || a == "--unlink-first" || a == "--no-same-owner" || a == "--same-owner" {
        } else if a == "--zstd" { comp = Comp::Zstd; }
        else if a == "--gzip" { comp = Comp::Gzip; }
        else if a == "--xz" { comp = Comp::Xz; }
        else if a == "--version" { println!("tar (Resolute Rust) 1.0.0"); return Ok(()); }
        else if a == "-f" && i + 1 < args.len() { i += 1; file = Some(args[i].clone()); }
        else if a == "-C" && i + 1 < args.len() { i += 1; chdir = Some(PathBuf::from(&args[i])); }
        else if a.starts_with('-') && !a.starts_with("--") {
            let mut ci = 1;
            let bytes = a.as_bytes();
            while ci < bytes.len() {
                match bytes[ci] {
                    b'c' => mode = Some(Mode::Create),
                    b'x' => mode = Some(Mode::Extract),
                    b't' => mode = Some(Mode::List),
                    b'z' => comp = Comp::Gzip,
                    b'J' => comp = Comp::Xz,
                    b'O' => to_stdout = true,
                    b'v' => verbose = true,
                    b'p' => preserve_perms = true,
                    b'f' => {
                        if ci + 1 < bytes.len() { file = Some(a[ci + 1..].to_string()); }
                        else if i + 1 < args.len() { i += 1; file = Some(args[i].clone()); }
                        break;
                    }
                    b'C' => {
                        if ci + 1 < bytes.len() { chdir = Some(PathBuf::from(&a[ci + 1..])); }
                        else if i + 1 < args.len() { i += 1; chdir = Some(PathBuf::from(&args[i])); }
                        break;
                    }
                    _ => {}
                }
                ci += 1;
            }
        } else {
            targets.push(a.clone());
        }
        i += 1;
    }

    let mode = mode.ok_or("tar: must specify -c, -x, or -t")?;
    if mode == Mode::Create {
        let mut tar_buf = Vec::new();
        for t in &targets {
            let fs_path = match chdir {
                Some(ref cd) => cd.join(t),
                None => PathBuf::from(t),
            };
            append_tar_entry(&mut tar_buf, Path::new(t), &fs_path, verbose).map_err(|e| e.to_string())?;
        }
        tar_buf.resize(tar_buf.len() + 1024, 0);
        let out_bytes = compress_all(&tar_buf, comp).map_err(|e| e.to_string())?;
        match file.as_deref() {
            Some("-") | None => io::stdout().write_all(&out_bytes).map_err(|e| e.to_string())?,
            Some(p) => fs::write(p, &out_bytes).map_err(|e| e.to_string())?,
        }
        return Ok(());
    }

    let mut raw = Vec::new();
    match file.as_deref() {
        Some("-") | None => io::stdin().read_to_end(&mut raw).map_err(|e| e.to_string())?,
        Some(p) => BufReader::new(File::open(p).map_err(|e| e.to_string())?).read_to_end(&mut raw).map_err(|e| e.to_string())?,
    };
    let buf = decompress_all(raw, comp).map_err(|e| e.to_string())?;
    let mut pos = 0usize;
    let mut next_longname: Option<String> = None;
    let mut next_longlink: Option<String> = None;
    let base = chdir.unwrap_or_else(|| PathBuf::from("."));

    while pos + 512 <= buf.len() {
        let hdr = &buf[pos..pos + 512];
        if hdr.iter().all(|&b| b == 0) { break; }
        let name = cstr(&hdr[0..100]);
        let prefix = cstr(&hdr[345..500]);
        let perm = (parse_octal(&hdr[100..108]) & 0o7777) as u32;
        let sz = parse_octal(&hdr[124..136]) as usize;
        let kind = hdr[156];
        pos += 512;
        if pos + sz > buf.len() { return Err("truncated tar archive".into()); }
        let payload = &buf[pos..pos + sz];
        pos += (sz + 511) & !511;

        if kind == b'L' { next_longname = Some(cstr(payload)); continue; }
        if kind == b'K' { next_longlink = Some(cstr(payload)); continue; }
        if kind == b'x' || kind == b'g' { continue; }

        let full_name = next_longname.take().unwrap_or_else(|| {
            if prefix.is_empty() { name } else { format!("{prefix}/{name}") }
        });
        let link_target = next_longlink.take().unwrap_or_else(|| cstr(&hdr[157..257]));

        if mode == Mode::List {
            println!("{full_name}");
            continue;
        }
        if verbose { eprintln!("{full_name}"); }
        if to_stdout {
            if kind == b'0' || kind == 0 {
                io::stdout().write_all(payload).map_err(|e| e.to_string())?;
            }
            continue;
        }
        let Some(rel) = sanitize_rel(&full_name) else { continue; };
        let dst = base.join(&rel);
        if let Some(par) = dst.parent() { let _ = fs::create_dir_all(par); }
        if kind == b'5' {
            let _ = fs::create_dir_all(&dst);
            if preserve_perms { let _ = fs::set_permissions(&dst, fs::Permissions::from_mode(perm)); }
        } else if kind == b'2' {
            let _ = fs::remove_file(&dst);
            symlink(&link_target, &dst).map_err(|e| e.to_string())?;
        } else {
            let _ = fs::remove_file(&dst);
            fs::write(&dst, payload).map_err(|e| e.to_string())?;
            let _ = fs::set_permissions(&dst, fs::Permissions::from_mode(perm));
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => { eprintln!("{e}"); ExitCode::from(2) }
    }
}
