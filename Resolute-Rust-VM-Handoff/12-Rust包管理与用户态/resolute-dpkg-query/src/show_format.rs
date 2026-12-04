// SPDX-License-Identifier: MIT
use crate::database::Package;
use std::io::{self, Write};

const NATIVE_ARCH: &[u8] = b"amd64";

enum FieldKind {
    Package,
    BinaryPackage,
    Version,
    Architecture,
    StatusAbbrev,
    StatusWant,
    StatusState,
    StatusEflag,
    Named(Vec<u8>),
}

enum Part {
    Literal(Vec<u8>),
    Field { kind: FieldKind, width: i32 },
}

pub struct ShowFormat(Vec<Part>);

impl ShowFormat {
    pub fn parse(mut input: &[u8]) -> Result<Self, &'static str> {
        if input.is_empty() {
            return Err("empty show format");
        }
        let mut parts = Vec::new();
        let mut literal = Vec::new();
        while let Some((&byte, rest)) = input.split_first() {
            input = rest;
            match byte {
                b'\\' => {
                    let (&escape, rest) = input.split_first().ok_or("unsupported trailing escape")?;
                    literal.push(match escape {
                        b'n' => b'\n',
                        b'r' => b'\r',
                        b't' => b'\t',
                        b'\\' => b'\\',
                        _ => return Err("unsupported show format escape"),
                    });
                    input = rest;
                }
                b'$' if input.starts_with(b"{") => {
                    let end = input.iter().position(|&ch| ch == b'}').ok_or("unclosed field")?;
                    let spec = &input[1..end];
                    let (field, width) = match spec.iter().position(|&ch| ch == b';') {
                        Some(semi) => {
                            let w_bytes = &spec[semi + 1..];
                            let w_str = std::str::from_utf8(w_bytes).map_err(|_| "invalid field width")?;
                            let w: i32 = w_str.parse().map_err(|_| "invalid field width")?;
                            (&spec[..semi], w)
                        }
                        None => (spec, 0),
                    };
                    if field.is_empty() {
                        return Err("empty field name");
                    }
                    let kind = if field.eq_ignore_ascii_case(b"Package") {
                        FieldKind::Package
                    } else if field.eq_ignore_ascii_case(b"binary:Package") {
                        FieldKind::BinaryPackage
                    } else if field.eq_ignore_ascii_case(b"Version") {
                        FieldKind::Version
                    } else if field.eq_ignore_ascii_case(b"Architecture") {
                        FieldKind::Architecture
                    } else if field.eq_ignore_ascii_case(b"db:Status-Abbrev") {
                        FieldKind::StatusAbbrev
                    } else if field.eq_ignore_ascii_case(b"db:Status-Want") {
                        FieldKind::StatusWant
                    } else if field.eq_ignore_ascii_case(b"db:Status-Status") {
                        FieldKind::StatusState
                    } else if field.eq_ignore_ascii_case(b"db:Status-Eflag") {
                        FieldKind::StatusEflag
                    } else {
                        FieldKind::Named(field.to_vec())
                    };
                    if !literal.is_empty() {
                        parts.push(Part::Literal(std::mem::take(&mut literal)));
                    }
                    parts.push(Part::Field { kind, width });
                    input = &input[end + 1..];
                }
                _ => literal.push(byte),
            }
        }
        if !literal.is_empty() {
            parts.push(Part::Literal(literal));
        }
        Ok(Self(parts))
    }

    pub fn write(&self, package: &Package<'_>, output: &mut impl Write) -> io::Result<()> {
        for part in &self.0 {
            match part {
                Part::Literal(bytes) => output.write_all(bytes)?,
                Part::Field { kind, width } => {
                    let mut owned = Vec::new();
                    let val: &[u8] = match kind {
                        FieldKind::Package => package.name,
                        FieldKind::Version => package.version,
                        FieldKind::Architecture => package.architecture,
                        FieldKind::StatusAbbrev => {
                            owned.extend_from_slice(&package.status_abbrev());
                            &owned
                        }
                        FieldKind::StatusWant => package.status_want,
                        FieldKind::StatusState => package.status_state,
                        FieldKind::StatusEflag => package.status_eflag,
                        FieldKind::BinaryPackage => {
                            owned.extend_from_slice(package.name);
                            let arch = package.architecture;
                            if package.multiarch_same
                                || (!arch.is_empty() && arch != b"all" && arch != NATIVE_ARCH)
                            {
                                owned.push(b':');
                                owned.extend_from_slice(arch);
                            }
                            &owned
                        }
                        FieldKind::Named(name) => package.field(name).unwrap_or(b""),
                    };
                    write_padded(val, *width, output)?;
                }
            }
        }
        Ok(())
    }
}

fn write_padded(val: &[u8], width: i32, output: &mut impl Write) -> io::Result<()> {
    if width == 0 {
        return output.write_all(val);
    }
    let abs_w = width.unsigned_abs() as usize;
    if val.len() >= abs_w {
        return output.write_all(val);
    }
    let pad = abs_w - val.len();
    let spaces = [b' '; 64];
    if width > 0 {
        let mut rem = pad;
        while rem > 0 {
            let chunk = rem.min(spaces.len());
            output.write_all(&spaces[..chunk])?;
            rem -= chunk;
        }
        output.write_all(val)
    } else {
        output.write_all(val)?;
        let mut rem = pad;
        while rem > 0 {
            let chunk = rem.min(spaces.len());
            output.write_all(&spaces[..chunk])?;
            rem -= chunk;
        }
        Ok(())
    }
}
