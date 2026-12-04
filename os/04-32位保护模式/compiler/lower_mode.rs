//! Lower the protected-mode probe's architecture markers in LLVM 22.1.8 MIR.
use std::env;
use std::fs;
use std::process::ExitCode;

const STACK: &str =
    "implicit-def dead $esp, implicit-def dead $eflags, implicit-def dead $ssp, implicit $esp, implicit $ssp";
const CALL: &str =
    "csr_32, implicit $esp, implicit $ssp, implicit-def $esp, implicit-def $ssp";

fn lower_marker(
    body: &mut Vec<String>,
    marker: &str,
    slots: &[u8],
    emit: impl FnOnce(&[i32]) -> Result<String, String>,
) -> Result<(), String> {
    let calls: Vec<_> = body.iter().enumerate()
        .filter(|(_, line)| line.trim() == format!("CALLpcrel32 @{marker}, {CALL}"))
        .map(|(index, _)| index)
        .collect();
    let [call] = calls.as_slice() else {
        return Err(format!("expected exactly one {marker} call"));
    };
    let start = call.checked_sub(slots.len() + 2).ok_or("missing call arguments")?;
    let size = slots.len() * 4;
    let before = format!("ADJCALLSTACKDOWN32 {size}, 0, 0, {STACK}");
    let after = format!("ADJCALLSTACKUP32 {size}, 0, {STACK}");
    if body[start].trim() != before || body.get(call + 1).map(|line| line.trim()) != Some(&after) {
        return Err(format!("unsupported stack adjustment for {marker}"));
    }
    let stack_register = body[start + 1].trim().strip_suffix(":gr32 = COPY $esp")
        .filter(|register| {
            register.strip_prefix('%').and_then(|number| number.parse::<u32>().ok()).is_some()
        })
        .ok_or("expected a stack pointer copy")?;
    let mut arguments = Vec::with_capacity(slots.len());
    for (index, slot) in slots.iter().enumerate() {
        let prefix = format!("MOV32mi {stack_register}, 1, $noreg, {slot}, $noreg, ");
        let source = body[start + 2 + index].trim().strip_prefix(&prefix)
            .and_then(|line| line.split_once(" :: (store (s32) into stack"))
            .and_then(|(value, _)| value.parse().ok())
            .ok_or_else(|| format!("expected a constant argument at stack offset {slot}"))?;
        arguments.push(source);
    }
    let replacement = emit(&arguments)?;
    body.splice(start..=call+1, replacement.lines().map(|line| format!("    {line}")));
    Ok(())
}

fn lower(mode: &str, mir: &str) -> Result<String, String> {
    let (metadata, source) = mir.split_once("\nbody:             |\n").ok_or("missing LLVM MIR body")?;
    let (symbol, target) = match mode {
        "transition" => ("firmware_main", "i386-unknown-none-code16"),
        "protected" => ("protected_main", "i386-unknown-none"),
        _ => return Err("unknown mode".into()),
    };
    if !metadata.contains(&format!("target triple = \"{target}\""))
        || !metadata.lines().any(|line| line.starts_with("name:") && line[5..].trim() == symbol)
        || metadata.split_whitespace().any(|word| word == "asm")
        || source.matches("\n...").count() != 1
    {
        return Err("unexpected source function or target".into());
    }
    let mut body: Vec<String> = source.lines().map(str::to_owned).collect();

    if mode == "transition" {
        if source.lines().filter(|line| line.trim_start().starts_with("bb.")).count() != 1
            || !metadata.contains("declare dso_local void @resolute_enter_protected(i32 noundef, i32 noundef, i16 noundef zeroext)")
        {
            return Err("expected one transition block and the typed marker".into());
        }
        if body.first().map(String::as_str) != Some("  bb.0.start:") {
            return Err("unexpected transition entry label".into());
        }
        // CR0 is live from CPU reset, outside of the Rust function ABI.
        body.insert(1, "    liveins: $cr0".into());
        lower_marker(&mut body, "resolute_enter_protected", &[8, 4, 0], |arguments| {
            let [selector, entry, gdtr] = arguments else { return Err("wrong transition arity".into()) };
            if *selector != 8 || *entry as u32 != 0xffff3000 || *gdtr != 0x620 {
                return Err("protected entry, code selector, or GDTR address disagrees with probe layout".into());
            }
            Ok(format!(
                "LGDT32m $noreg, 1, $noreg, {gdtr}, $noreg\n\
                 $eax = MOV32rc $cr0\n\
                 $eax = OR32ri8 $eax, 1, implicit-def dead $eflags\n\
                 $cr0 = MOV32cr $eax\n\
                 FARJMP32i {entry}, {selector}"
            ))
        })?;
    } else {
        if !metadata.contains("declare dso_local void @resolute_set_pm_data_and_stack(i16 noundef zeroext, i32 noundef)")
            || !metadata.contains("declare dso_local void @resolute_port_out_u8(i16 noundef zeroext, i8 noundef zeroext)")
        {
            return Err("expected typed protected-mode markers".into());
        }
        lower_marker(&mut body, "resolute_set_pm_data_and_stack", &[4, 0], |arguments| {
            let [stack, selector] = arguments else { return Err("wrong data setup arity".into()) };
            if *selector != 0x10 || *stack != 0x7800 {
                return Err("protected data selector or stack disagrees with probe layout".into());
            }
            Ok(format!(
                "$ax = MOV16ri {selector}\n                 $ds = MOV16sr $ax\n                 $es = MOV16sr $ax\n                 $ss = MOV16sr $ax\n                 $esp = MOV32ri {stack}"
            ))
        })?;
        lower_marker(&mut body, "resolute_port_out_u8", &[4, 0], |arguments| {
            let [value, port] = arguments else { return Err("wrong output arity".into()) };
            let byte = u8::try_from(*value).map_err(|_| "port byte is out of range")?;
            let port = u16::try_from(*port).map_err(|_| "port address is out of range")?;
            Ok(format!("$dx = MOV16ri {port}\n$al = MOV8ri {byte}\nOUT8rr implicit $dx, implicit $al"))
        })?;
    }

    if body.iter().any(|line| line.contains("CALL") || line.contains("INLINEASM")) {
        return Err("only the expected architecture markers may be called".into());
    }
    Ok(format!("{metadata}\nbody:             |\n{}\n", body.join("\n")))
}

fn run() -> Result<(), String> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let [mode, input, output] = arguments.as_slice() else {
        return Err("usage: lower-mode transition|protected <source.mir> <lowered.mir>".into());
    };
    let mode = mode.to_str().ok_or("invalid mode")?;
    let mir = fs::read_to_string(input).map_err(|error| error.to_string())?;
    fs::write(output, lower(mode, &mir)?).map_err(|error| error.to_string())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("lower-mode: {error}");
            ExitCode::FAILURE
        }
    }
}
