// SPDX-License-Identifier: MIT
use crate::database::Package;
use std::io::{self, Write};

const NATIVE_ARCH: &[u8] = b"amd64";

enum Part {
    Literal(Vec<u8>),
    Package,
    BinaryPackage,
    Version,
    Architecture,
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
                    let field = &input[1..end];
                    let part = if field.eq_ignore_ascii_case(b"Package") {
                        Part::Package
                    } else if field.eq_ignore_ascii_case(b"binary:Package") {
                        Part::BinaryPackage
                    } else if field.eq_ignore_ascii_case(b"Version") {
                        Part::Version
                    } else if field.eq_ignore_ascii_case(b"Architecture") {
                        Part::Architecture
                    } else {
                        return Err("unsupported show format field or width");
                    };
                    if !literal.is_empty() {
                        parts.push(Part::Literal(std::mem::take(&mut literal)));
                    }
                    parts.push(part);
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
                Part::Package => output.write_all(package.name)?,
                Part::Version => output.write_all(package.version)?,
                Part::Architecture => output.write_all(package.architecture)?,
                Part::BinaryPackage => {
                    output.write_all(package.name)?;
                    let arch = package.architecture;
                    if package.multiarch_same || (!arch.is_empty() && arch != b"all" && arch != NATIVE_ARCH) {
                        output.write_all(b":")?;
                        output.write_all(arch)?;
                    }
                }
            }
        }
        Ok(())
    }
}
