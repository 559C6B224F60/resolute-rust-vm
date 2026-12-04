// SPDX-License-Identifier: MIT
use alloc::vec::Vec;
use core::str;
use resolute_nostd_core::regex::Regex;
use resolute_os_rt::{O_RDONLY, sys_close, sys_open, write_all, write_str, write_u64};

use crate::records;

const RECORD_LIMIT: usize = 64 * 1024;

enum Value<'a> {
    Field(usize),
    LastField,
    FieldCount,
    RecordNumber,
    Literal(&'a [u8]),
}

enum Select {
    All,
    Begin,
    End,
    Pattern(Regex),
    RecordNumber(u8, usize),
}

struct Program<'a> {
    select: Select,
    output: Vec<Value<'a>>,
}

fn decimal(bytes: &[u8]) -> Option<usize> {
    str::from_utf8(bytes).ok()?.parse().ok()
}

fn quoted_end(bytes: &[u8], delimiter: u8) -> Option<usize> {
    let mut escaped = false;
    for (index, &byte) in bytes.iter().enumerate() {
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == delimiter {
            return Some(index);
        }
    }
    None
}

impl<'a> Program<'a> {
    fn parse(program: &'a [u8]) -> Option<Self> {
        let program = program.trim_ascii();
        let (select, action) = if let Some(pattern) = program.strip_prefix(b"/") {
            let close = quoted_end(pattern, b'/')?;
            (Select::Pattern(Regex::compile(&pattern[..close], true, false, false, false)?),
             pattern[close + 1..].trim_ascii())
        } else {
            let brace = program.iter().position(|&byte| byte == b'{').unwrap_or(program.len());
            let select = match program[..brace].trim_ascii() {
                b"" => Select::All,
                b"BEGIN" => Select::Begin,
                b"END" => Select::End,
                predicate => {
                    let relation = predicate.strip_prefix(b"NR")?.trim_ascii();
                    let (&op, rest) = relation.split_first()?;
                    let value = match op {
                        b'=' => rest.strip_prefix(b"=")?,
                        b'>' | b'<' => rest,
                        _ => return None,
                    };
                    Select::RecordNumber(op, decimal(value.trim_ascii())?)
                }
            };
            (select, &program[brace..])
        };
        let mut output = Vec::new();
        if action.is_empty() && matches!(select, Select::All | Select::Begin | Select::End) {
            return None;
        }
        if !action.is_empty() {
            let body = action.strip_prefix(b"{")?.strip_suffix(b"}")?.trim_ascii();
            let mut pending = body.strip_prefix(b"print")?.trim_ascii();
            if pending.starts_with(b";") { return None; }
            while !pending.is_empty() {
                let (value, rest) = if let Some(quoted) = pending.strip_prefix(b"\"") {
                    let close = quoted_end(quoted, b'"')?;
                    (Value::Literal(&quoted[..close]), &quoted[close + 1..])
                } else {
                    let end = pending.iter().position(|byte| matches!(byte, b',' | b';')).unwrap_or(pending.len());
                    let value = match pending[..end].trim_ascii() {
                        b"NR" => Value::RecordNumber,
                        b"NF" => Value::FieldCount,
                        b"$NF" => Value::LastField,
                        operand => Value::Field(decimal(operand.strip_prefix(b"$")?)?),
                    };
                    (value, &pending[end..])
                };
                output.push(value);
                if output.len() > 32 { return None; }
                pending = match rest.trim_ascii() {
                    b"" | b";" => b"",
                    rest => rest.strip_prefix(b",")?.trim_ascii_start(),
                };
            }
        }
        if output.is_empty() { output.push(Value::Field(0)); }
        Some(Self { select, output })
    }

    fn print(&self, row: &[u8], separator: Option<u8>, number: usize) -> Option<()> {
        let fields = || row.split(|byte| separator.map_or(byte.is_ascii_whitespace(), |sep| *byte == sep))
            .filter(|field| separator.is_some() || !field.is_empty());
        let count = if row.is_empty() { 0 } else { fields().count() };
        for (index, value) in self.output.iter().enumerate() {
            if index != 0 && write_all(1, b" ") < 0 { return None; }
            match value {
                Value::FieldCount => write_u64(1, count as u64),
                Value::RecordNumber => write_u64(1, number as u64),
                Value::Field(0) => {
                    if write_all(1, row) < 0 { return None; }
                }
                Value::Field(n) => {
                    if write_all(1, fields().nth(n - 1).unwrap_or(b"")) < 0 { return None; }
                }
                Value::LastField => {
                    if write_all(1, fields().last().unwrap_or(b"")) < 0 { return None; }
                }
                Value::Literal(literal) => write_literal(literal)?,
            }
        }
        (write_all(1, b"\n") >= 0).then_some(())
    }
}

fn write_literal(mut bytes: &[u8]) -> Option<()> {
    loop {
        let Some(escape) = bytes.iter().position(|&byte| byte == b'\\') else {
            return (write_all(1, bytes) >= 0).then_some(());
        };
        if write_all(1, &bytes[..escape]) < 0 { return None; }
        let byte = match *bytes.get(escape + 1)? {
            b'n' => b'\n',
            b't' => b'\t',
            b'r' => b'\r',
            other => other,
        };
        if write_all(1, &[byte]) < 0 { return None; }
        bytes = &bytes[escape + 2..];
    }
}

fn execute(mut args: &[&[u8]]) -> Option<()> {
    let mut separator = None;
    if let Some(rest) = args.first().and_then(|arg| arg.strip_prefix(b"-F")) {
        let (value, after) = if rest.is_empty() {
            let (&value, after) = args.get(1..)?.split_first()?;
            (value, after)
        } else {
            (rest, &args[1..])
        };
        separator = match value {
            b" " => None,
            b"\\t" => Some(b'\t'),
            [sep] => Some(*sep),
            _ => return None,
        };
        args = after;
    }
    let (&script, files) = args.split_first()?;
    let program = Program::parse(script)?;
    if matches!(program.select, Select::Begin) {
        return program.print(b"", separator, 0);
    }
    let files = if files.is_empty() { &[b"-".as_slice()][..] } else { files };
    let mut row = Vec::new();
    let mut last = Vec::new();
    let mut number = 0;
    for &file in files {
        let fd = if file == b"-" { 0 } else { usize::try_from(sys_open(file, O_RDONLY, 0)).ok()? };
        let result = (|| {
            let mut input = records::input(fd);
            while records::read_line(&mut input, &mut row, RECORD_LIMIT)? {
                number += 1;
                let show = match &program.select {
                    Select::All => true,
                    Select::Pattern(pattern) => pattern.is_match(&row),
                    Select::RecordNumber(b'=', value) => number == *value,
                    Select::RecordNumber(b'>', value) => number > *value,
                    Select::RecordNumber(b'<', value) => number < *value,
                    Select::End => {
                        last.clear();
                        last.extend_from_slice(&row);
                        false
                    }
                    _ => return None,
                };
                if show { program.print(&row, separator, number)?; }
            }
            Some(())
        })();
        if fd != 0 { let _ = sys_close(fd); }
        result?;
    }
    if matches!(program.select, Select::End) { program.print(&last, separator, number)?; }
    Some(())
}

pub fn run(args: &[&[u8]]) -> usize {
    if execute(args).is_some() {
        0
    } else {
        write_str(2, b"awk: unsupported program, input error or record longer than 64 KiB\n");
        2
    }
}
