//! Replace the documented firmware call sites after X86 instruction selection.
use std::{env, fs, process::ExitCode};

#[allow(dead_code)]
#[path = "../layout.rs"]
mod layout;
use layout::*;

#[derive(Clone, Copy)]
enum Mode {
    Entry32,
    Paging,
    Switch32,
    DmaProbe,
    Kick,
    Pci,
    EnterKernel,
    BootFail,
    Long,
}

impl Mode {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "entry32" => Ok(Self::Entry32),
            "paging" => Ok(Self::Paging),
            "switch32" => Ok(Self::Switch32),
            "dma-probe" => Ok(Self::DmaProbe),
            "kick" => Ok(Self::Kick),
            "pci" => Ok(Self::Pci),
            "enter" => Ok(Self::EnterKernel),
            "fail" => Ok(Self::BootFail),
            "long" => Ok(Self::Long),
            _ => Err(format!("unknown stage: {value}")),
        }
    }

    fn target(self) -> (&'static str, &'static str, u8, &'static str) {
        match self {
            Self::Entry32 => ("i386-unknown-none", "protected_main", 32, "esp"),
            Self::Paging => ("i386-unknown-none", "prepare_tables", 32, "esp"),
            Self::Switch32 => ("i386-unknown-none", "switch_to_long", 32, "esp"),
            Self::DmaProbe => ("i386-unknown-none", "probe_dma", 32, "esp"),
            Self::Pci => ("i386-unknown-none", "pci_access", 32, "esp"),
            Self::Kick => ("i386-unknown-none", "fwcfg_kick", 32, "esp"),
            Self::EnterKernel => ("i386-unknown-none", "enter_kernel", 32, "esp"),
            Self::BootFail => ("i386-unknown-none", "load_failure", 32, "esp"),
            Self::Long => ("x86_64-unknown-none-elf", "long_main", 64, "rsp"),
        }
    }
}

fn lower_call(
    body: &mut Vec<String>,
    mode: Mode,
    marker: &str,
    arguments: &[i32],
    terminal: bool,
    replacement: &str,
) -> Result<(), String> {
    let (_, _, bits, sp) = mode.target();
    let opcode = match mode {
        Mode::Long => "CALL64pcrel32",
        _ => "CALLpcrel32",
    };
    let call = format!(
        "{opcode} @{marker}, csr_{bits}, implicit ${sp}, implicit $ssp, implicit-def ${sp}, implicit-def $ssp"
    );
    let matches: Vec<_> = body.iter().enumerate()
        .filter_map(|(index, line)| (line.trim() == call).then_some(index))
        .collect();
    let [call_index] = matches.as_slice() else {
        return Err(format!("expected one direct ABI call to {marker}"));
    };
    let call_index = *call_index;
    let has_arguments = !arguments.is_empty();
    if has_arguments && bits != 32 {
        return Err("64-bit markers must have no arguments".into());
    }
    let argument_lines = arguments.len() + usize::from(has_arguments);
    let start = call_index.checked_sub(1 + argument_lines).ok_or("missing call sequence")?;
    let size = arguments.len() * 4;
    let stack = format!(
        "implicit-def dead ${sp}, implicit-def dead $eflags, implicit-def dead $ssp, implicit ${sp}, implicit $ssp"
    );
    let down = format!("ADJCALLSTACKDOWN{bits} {size}, 0, 0, {stack}");
    let up = format!("ADJCALLSTACKUP{bits} {size}, 0, {stack}");
    if body[start].trim() != down
        || body.get(call_index + 1).map(|line| line.trim()) != Some(up.as_str())
    {
        return Err(format!("invalid stack adjustment around {marker}"));
    }
    if terminal && body[call_index + 2..].iter().any(|line| {
        !line.trim().is_empty() && line.trim() != "..."
    }) {
        return Err(format!("{marker} is not the final machine operation"));
    }
    if has_arguments {
        let register = body[start + 1].trim().strip_suffix(":gr32 = COPY $esp")
            .filter(|name| name.strip_prefix('%').is_some_and(|id| id.parse::<u32>().is_ok()))
            .ok_or("missing stack base for marker arguments")?;
        // The X86 call lowering emits stack argument stores from right to left.
        for (index, (slot, value)) in arguments.iter().enumerate().rev().enumerate() {
            let offset = slot * 4;
            let prefix = format!("MOV32mi {register}, 1, $noreg, {offset}, $noreg, {value} :: (store (s32) into stack");
            if !body[start + 2 + index].trim().starts_with(&prefix) {
                return Err(format!("unexpected value at stack offset {offset} for {marker}"));
            }
        }
    }
    body.splice(start..=call_index + 1, replacement.lines().map(|line| format!("    {line}")));
    Ok(())
}

fn add_entry_liveins(body: &mut Vec<String>, registers: &str) -> Result<(), String> {
    // These physical inputs arrive outside the function's ordinary ABI.
    if !body.first().is_some_and(|line| line.starts_with("  bb.0.") || line == "  bb.0:")
        || body.iter().skip(1).any(|line| {
            let line = line.trim_start();
            line.starts_with("bb.") || line.starts_with("liveins:") || line.starts_with("successors:")
        })
    {
        return Err("expected one entry block without physical live-ins".into());
    }
    body.insert(1, format!("    liveins: {registers}"));
    Ok(())
}

fn serial_marker(byte: u8) -> String {
    format!("$dx = MOV16ri {COM1}\n$al = MOV8ri {byte}\nOUT8rr implicit $dx, implicit $al")
}

fn kick_dma() -> String {
    let low_port = DMA_PORT + 4;
    // The device register is big-endian. Write the upper zero dword first.
    let wire_address = DMA_DESCRIPTOR.swap_bytes() as i32;
    format!(
        "$dx = MOV16ri {DMA_PORT}\n\
         $eax = MOV32ri 0\n\
         OUT32rr implicit $dx, implicit $eax\n\
         $dx = MOV16ri {low_port}\n\
         $eax = MOV32ri {wire_address}\n\
         OUT32rr implicit $dx, implicit $eax"
    )
}

fn pci_cycle(write: bool) -> String {
    let select = format!(
        "$dx = MOV16ri 3320\n$eax = MOV32rm $noreg, 1, $noreg, {PCI_ADDRESS}, $noreg\nOUT32rr implicit $dx, implicit $eax\n$dx = MOV16ri 3324"
    );
    let data = if write {
        format!("$eax = MOV32rm $noreg, 1, $noreg, {PCI_VALUE}, $noreg\nOUT32rr implicit $dx, implicit $eax")
    } else {
        format!("IN32rr implicit-def $eax, implicit $dx\nMOV32mr $noreg, 1, $noreg, {PCI_VALUE}, $noreg, $eax")
    };
    format!("{select}\n{data}")
}

fn multiboot_jump() -> String {
    format!(
        "CLI implicit-def dead $eflags, implicit $eflags\n\
         CLD implicit-def $df\n\
         $ax = MOV16ri {DATA_SELECTOR}\n\
         $fs = MOV16sr $ax\n\
         $gs = MOV16sr $ax\n\
         $edx = MOV32rm $noreg, 1, $noreg, {KERNEL_LATCH}, $noreg\n\
         $eax = MOV32ri {MULTIBOOT_MAGIC}\n\
         $ebx = MOV32ri {MULTIBOOT_INFO}\n\
         JMP32r $edx, implicit $eax, implicit $ebx"
    )
}

fn lower(mode: Mode, mir: &str) -> Result<String, String> {
    let (target, symbol, _, _) = mode.target();
    let (metadata, source) = mir.split_once("\nbody:             |\n").ok_or("missing MIR body")?;
    if !metadata.lines().any(|line| line.trim() == format!("target triple = \"{target}\""))
        || !metadata.lines().any(|line| line.strip_prefix("name:").is_some_and(|name| name.trim() == symbol))
        || metadata.split_whitespace().any(|word| word == "asm")
        || source.lines().filter(|line| line.trim() == "...").count() != 1
        || source.lines().last() != Some("...")
    {
        return Err("unexpected target, function, or assembly in MIR".into());
    }
    let mut body: Vec<String> = source.lines().map(str::to_owned).collect();

    match mode {
        Mode::Entry32 => {
            lower_call(&mut body, mode, "resolute_begin_paging",
                &[DATA_SELECTOR.into(), ESP32 as i32, PAGING_ENTRY as i32], true,
                &format!(
                    "$ax = MOV16ri {DATA_SELECTOR}\n\
                     $ds = MOV16sr $ax\n\
                     $es = MOV16sr $ax\n\
                     $ss = MOV16sr $ax\n\
                     $esp = MOV32ri {ESP32}\n\
                     FARJMP32i {}, 8",
                    PAGING_ENTRY as i32
                ))?;
        }
        Mode::Paging => {
            lower_call(&mut body, mode, "resolute_paging_ready", &[SWITCH_ENTRY as i32], true,
                &format!("FARJMP32i {}, 8", SWITCH_ENTRY as i32))?;
        }
        Mode::Switch32 => {
            add_entry_liveins(&mut body, "$cr0, $cr4")?;
            lower_call(&mut body, mode, "resolute_enter_long",
                &[GDTR as i32, PML4 as i32, LONG_ENTRY as i32, LONG_SELECTOR.into(), RSP64 as i32],
                true, &format!(
                    "LGDT32m $noreg, 1, $noreg, {GDTR}, $noreg\n\
                     $eax = MOV32rc $cr4\n\
                     $eax = OR32ri8 $eax, 32, implicit-def dead $eflags\n\
                     $cr4 = MOV32cr $eax\n\
                     $eax = MOV32ri {PML4}\n\
                     $cr3 = MOV32cr $eax\n\
                     $ecx = MOV32ri -1073741696\n\
                     RDMSR implicit-def $eax, implicit-def $edx, implicit $ecx\n\
                     $eax = OR32ri $eax, 256, implicit-def dead $eflags\n\
                     WRMSR implicit $eax, implicit $edx, implicit $ecx\n\
                     $esp = MOV32ri {RSP64}\n\
                     $eax = MOV32rc $cr0\n\
                     $eax = OR32ri $eax, -2147418112, implicit-def dead $eflags\n\
                     $cr0 = MOV32cr $eax\n\
                     FARJMP32i {}, {LONG_SELECTOR}",
                    LONG_ENTRY as i32
                ))?;
        }
        Mode::DmaProbe => {
            lower_call(&mut body, mode, "resolute_fwcfg_dma_kick", &[], false, &kick_dma())?;
            lower_call(&mut body, mode, "resolute_dma_success", &[], false, &serial_marker(b'D'))?;
            lower_call(&mut body, mode, "resolute_dma_failure", &[], false, &serial_marker(b'E'))?;
            lower_call(&mut body, mode, "resolute_dma_idle", &[], false, "HLT")?;
        }
        Mode::Kick => {
            lower_call(&mut body, mode, "resolute_fwcfg_dma_kick", &[], false, &kick_dma())?;
        }
        Mode::Pci => {
            lower_call(&mut body, mode, "resolute_pci_read", &[], false, &pci_cycle(false))?;
            lower_call(&mut body, mode, "resolute_pci_write", &[], false, &pci_cycle(true))?;
        }
        Mode::EnterKernel => {
            add_entry_liveins(&mut body, "$eflags")?;
            lower_call(&mut body, mode, "resolute_enter_multiboot", &[], true, &multiboot_jump())?;
        }
        Mode::BootFail => {
            lower_call(&mut body, mode, "resolute_boot_fail_marker", &[], false, &serial_marker(b'F'))?;
            lower_call(&mut body, mode, "resolute_boot_idle", &[], false, "HLT")?;
        }
        Mode::Long => {
            lower_call(&mut body, mode, "resolute_report_long", &[], false, &serial_marker(LONG_MARKER))?;
            lower_call(&mut body, mode, "resolute_idle", &[], false, "HLT")?;
        }
    }

    if body.iter().any(|line| line.contains("CALL") || line.contains("INLINEASM")) {
        return Err("an unrecognized call or inline assembly remained in the machine body".into());
    }
    // No call survives. Prevent call-frame/callee-save handling for the leaf entry
    // functions. The paging function can still save registers on the initialized stack.
    let metadata = metadata.replace("hasCalls:        true", "hasCalls:        false")
        .replace("adjustsStack:    true", "adjustsStack:    false");
    Ok(format!("{metadata}\nbody:             |\n{}\n", body.join("\n")))
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [stage, input, output] = args.as_slice() else {
        return Err("usage: lower-long entry32|paging|switch32|dma-probe|kick|pci|enter|fail|long <source.mir> <lowered.mir>".into());
    };
    let mode = Mode::parse(stage.to_str().ok_or("invalid stage")?)?;
    let mir = fs::read_to_string(input).map_err(|error| error.to_string())?;
    let lowered = lower(mode, &mir)?;
    fs::write(output, lowered).map_err(|error| error.to_string())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("lower-long: {error}");
            ExitCode::FAILURE
        }
    }
}
