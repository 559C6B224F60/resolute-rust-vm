//! Lower the typed, constant port-write call in the stackless x86 code16 reset probe.
//!
//! This compiler stage consumes LLVM Machine IR after instruction selection.
//! LLVM keeps ownership of instruction encoding and object generation.
use std::env;
use std::fs;
use std::process::ExitCode;

const MARKER: &str = "@resolute_port_out_u8";
const CALL: &str =
    "CALLpcrel32 @resolute_port_out_u8, csr_32, implicit $esp, implicit $ssp, implicit-def $esp, implicit-def $ssp";
const DOWN: &str =
    "ADJCALLSTACKDOWN32 8, 0, 0, implicit-def dead $esp, implicit-def dead $eflags, implicit-def dead $ssp, implicit $esp, implicit $ssp";
const UP: &str =
    "ADJCALLSTACKUP32 8, 0, implicit-def dead $esp, implicit-def dead $eflags, implicit-def dead $ssp, implicit $esp, implicit $ssp";

fn stack_constant(line: &str, offset: u8) -> Result<i64, String> {
    let prefix = format!("MOV32mi %0, 1, $noreg, {offset}, $noreg, ");
    line.trim()
        .strip_prefix(&prefix)
        .and_then(|rest| rest.split_once(" :: "))
        .and_then(|(value, _)| value.parse().ok())
        .ok_or_else(|| format!("expected constant stack argument at offset {offset}"))
}

fn lower(text: &str) -> Result<String, String> {
    let (metadata, body) = text
        .split_once("\nbody:             |\n")
        .ok_or("missing LLVM MIR machine body")?;
    let lines: Vec<_> = body.lines().collect();
    if !metadata.contains("target triple = \"i386-unknown-none-code16\"")
        || !metadata.lines().any(|line| line.starts_with("name:") && line[5..].trim() == "reset")
        || metadata.matches(MARKER).count() != 2
        || !metadata.contains(
            "declare dso_local void @resolute_port_out_u8(i16 noundef zeroext, i8 noundef zeroext)",
        )
        || lines.iter().filter(|line| line.contains(MARKER)).count() != 1
        || metadata.split_whitespace().any(|word| word == "asm")
    {
        return Err("expected one stackless code16 reset and one typed Rust port write".into());
    }

    let instructions: Vec<_> = lines
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, line)| line.starts_with("    "))
        .map(|(index, line)| (index, line.trim()))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with("successors:"))
        .collect();
    let [(_, checkpoint), (replace_from, down), (_, copy), (_, value), (_, port),
         (_, call), (replace_to, up), (_, pause), (_, jump)] = instructions.as_slice()
    else {
        return Err("unsupported reset machine instruction sequence".into());
    };
    if !checkpoint.starts_with("MOV8mi $noreg, 1, $noreg, 1280, $noreg, ")
        || !checkpoint.contains("volatile store")
        || *down != DOWN
        || *copy != "%0:gr32 = COPY $esp"
        || *call != CALL
        || *up != UP
        || *pause != "PAUSE"
        || *jump != "JMP_1 %bb.1"
        || *replace_to != *replace_from + 5
    {
        return Err("unsupported calling convention or reset control flow".into());
    }
    let value = u8::try_from(stack_constant(value, 4)?).map_err(|_| "port byte is out of range")?;
    let port = u16::try_from(stack_constant(port, 0)?).map_err(|_| "port address is out of range")?;

    // Keep the original ordering between the volatile RAM checkpoint and the I/O.
    // The remaining code has no live values in DX or AL.
    let mut output = String::new();
    output.push_str(metadata);
    output.push_str("\nbody:             |\n");
    for line in &lines[..*replace_from] {
        output.push_str(line);
        output.push('\n');
    }
    output.push_str(&format!(
        "    $dx = MOV16ri {port}\n    $al = MOV8ri {value}\n    OUT8rr implicit $dx, implicit $al\n"
    ));
    for line in &lines[*replace_to + 1..] {
        output.push_str(line);
        output.push('\n');
    }
    Ok(output)
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [input, output] = args.as_slice() else {
        return Err("usage: lower-port-io <source.mir> <lowered.mir>".into());
    };
    let contents = fs::read_to_string(input).map_err(|error| error.to_string())?;
    let transformed = lower(&contents)?;
    fs::write(output, transformed).map_err(|error| error.to_string())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("lower-port-io: {error}");
            ExitCode::FAILURE
        }
    }
}
