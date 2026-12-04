#![no_std]
#![feature(stdarch_arm_hints)]
mod hal;
use hal::*;
include!(env!("RESOLUTE_MESSAGES_RS"));
include!("console.rs");
include!("block.rs");
include!("fdt.rs");
include!("rootfs.rs");
