//! Lower the bootstrap's typed stack marker before LLVM emits the reset object.
use std::env;
use std::fs;
use std::process::ExitCode;

fn lower(text: &str) -> Result<String, String> {
    let (metadata, body) = text
        .split_once("\nbody:             |\n")
        .ok_or("missing LLVM MIR machine body")?;
    if !metadata.contains("target triple = \"i386-unknown-none-code16\"")
        || !metadata.lines().any(|line| line.starts_with("name:") && line[5..].trim() == "reset")
        || !metadata.contains("declare dso_local void @resolute_init_stack(i32 noundef)")
        || !metadata.contains("declare dso_local void @firmware_main()")
        || metadata.split_whitespace().any(|word| word == "asm")
    {
        return Err("expected one code16 reset with the typed stack marker".into());
    }

    let instructions: Vec<_> = body.lines()
        .filter(|line| line.starts_with("    "))
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let [down, copy, stack, marker, up, call_down, firmware, call_up] = instructions.as_slice()
    else {
        return Err("unsupported reset instruction sequence".into());
    };
    let stack_effects =
        "implicit-def dead $esp, implicit-def dead $eflags, implicit-def dead $ssp, implicit $esp, implicit $ssp";
    let call_effects = "csr_32, implicit $esp, implicit $ssp, implicit-def $esp, implicit-def $ssp";
    if body.lines().filter(|line| line.trim_start().starts_with("bb.")).count() != 1
        || *down != format!("ADJCALLSTACKDOWN32 4, 0, 0, {stack_effects}")
        || *copy != "%0:gr32 = COPY $esp"
        || *marker != format!("CALLpcrel32 @resolute_init_stack, {call_effects}")
        || *up != format!("ADJCALLSTACKUP32 4, 0, {stack_effects}")
        || *call_down != format!("ADJCALLSTACKDOWN32 0, 0, 0, {stack_effects}")
        || *firmware != format!("CALLpcrel32 @firmware_main, {call_effects}")
        || *call_up != format!("ADJCALLSTACKUP32 0, 0, {stack_effects}")
    {
        return Err("unsupported call sequence before stack setup".into());
    }
    let stack_top = stack
        .strip_prefix("MOV32mi %0, 1, $noreg, 0, $noreg, ")
        .and_then(|value| value.strip_suffix(" :: (store (s32) into stack)"))
        .and_then(|value| value.parse::<u16>().ok())
        .filter(|top| (0x2000..=0xfff0).contains(top) && top % 16 == 0)
        .ok_or("expected a 16-byte aligned real-mode stack top between 0x2000 and 0xfff0")?;

    // Keep LLVM's actual call and its ABI metadata. Only the stack marker is lowered.
    Ok(format!(
        "{metadata}\nbody:             |\n  bb.0.start:\n    $esp = MOV32ri {stack_top}\n    {call_down}\n    {firmware}\n    {call_up}\n...\n"
    ))
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [input, output] = args.as_slice() else {
        eprintln!("usage: lower-stack <input.mir> <output.mir>");
        return ExitCode::FAILURE;
    };
    match fs::read_to_string(input)
        .map_err(|error| error.to_string())
        .and_then(|text| lower(&text))
        .and_then(|text| fs::write(output, text).map_err(|error| error.to_string()))
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("lower-stack: {error}");
            ExitCode::FAILURE
        }
    }
}
