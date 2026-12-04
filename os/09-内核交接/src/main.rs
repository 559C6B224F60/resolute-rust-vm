// SPDX-License-Identifier: MIT
use std::{env, fs, io::Read, process::ExitCode};

use resolute_kernel_handoff::{CMDLINE, INFO_BASE, INFO_BYTES, MULTIBOOT_MAGIC, files, plan};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [kernel, directory, map, output] = args.as_slice() else {
        return Err("usage: resolute-kernel-handoff IMAGE FW_CFG_DIRECTORY E820 INFO_OUT".into());
    };
    let descriptors = files(&fs::read(directory)?)?;
    let mut image = fs::File::open(kernel)?;
    let file_length = u32::try_from(image.metadata()?.len())?;
    let mut header = [0; 32];
    image.read_exact(&mut header)?;
    let map = fs::read(map)?;
    if file_length != descriptors.kernel.length || usize::try_from(descriptors.e820.length)? != map.len() {
        return Err("fw_cfg descriptor lengths do not match the input files".into());
    }

    let mut info = [0; INFO_BYTES];
    let layout = plan(&header, file_length, &map, CMDLINE, &mut info)?;
    let dma = descriptors.kernel.dma_read(layout.start, layout.file_end - layout.start)?;
    fs::write(output, info)?;
    println!("kernel={:#x}..{:#x} bss={:#x}..{:#x} entry={:#x} eax={MULTIBOOT_MAGIC:#x} ebx={INFO_BASE:#x}",
             layout.start, layout.file_end, layout.file_end, layout.memory_end, layout.entry);
    print!("fw_cfg_dma=");
    for byte in dma {
        print!("{byte:02x}");
    }
    println!();
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("kernel handoff: {error}");
            ExitCode::FAILURE
        }
    }
}
