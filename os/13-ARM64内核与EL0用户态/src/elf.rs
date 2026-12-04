// SPDX-License-Identifier: MIT
use crate::{ext2, mmu::*};

pub const USER_STACK_TOP: u64 = USER_END;
const USER_STACK_PAGES: usize = 32; // Commit 128 KiB initially.
pub const USER_STACK_BOTTOM: u64 = USER_STACK_TOP - 768 * 1024;
pub const USER_STACK_GUARD: u64 = USER_STACK_BOTTOM - PAGE_SIZE as u64;

pub struct LoadedElf {
    pub entry: u64,
    pub brk: u64,
    pub phdr_vaddr: u64,
    pub phent: u16,
    pub phnum: u16,
}

fn rd16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn rd32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn rd64(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes([
        b[o], b[o + 1], b[o + 2], b[o + 3], b[o + 4], b[o + 5], b[o + 6], b[o + 7],
    ])
}

pub fn load_elf(inode: u32, size: usize, pages: &mut [u64; USER_PAGES]) -> Option<LoadedElf> {
    let mut elf = [0u8; 64];
    if size < elf.len()
        || ext2::read_file(inode, 0, &mut elf)? != elf.len()
        || &elf[0..7] != b"\x7fELF\x02\x01\x01"
        || rd16(&elf, 16) != 2 // ET_EXEC
        || rd16(&elf, 18) != 183 // EM_AARCH64
    {
        return None;
    }
    let entry = rd64(&elf, 24);
    let phoff = usize::try_from(rd64(&elf, 32)).ok()?;
    let phent = rd16(&elf, 54);
    let phnum = rd16(&elf, 56);
    if phent != 56
        || (phnum as usize)
            .checked_mul(56)
            .and_then(|n| phoff.checked_add(n))
            .is_none_or(|e| e > size)
    {
        return None;
    }
    if entry < USER_BASE || entry >= USER_STACK_GUARD {
        return None;
    }

    let mut max_end = USER_BASE;
    let mut phdr_vaddr = 0u64;

    for i in 0..phnum as usize {
        let offset = u32::try_from(phoff + i * 56).ok()?;
        let mut ph = [0u8; 56];
        if ext2::read_file(inode, offset, &mut ph)? != ph.len() {
            return None;
        }
        let p_type = rd32(&ph, 0);
        let p_flags = rd32(&ph, 4);
        let p_offset = rd64(&ph, 8) as usize;
        let p_vaddr = rd64(&ph, 16);
        let p_filesz = rd64(&ph, 32) as usize;
        let p_memsz = rd64(&ph, 40) as usize;

        if p_type == 3 { // PT_INTERP
            return None;
        }
        if p_type != 1 || p_memsz == 0 {
            continue;
        }
        if p_filesz > p_memsz
            || p_offset.checked_add(p_filesz).is_none_or(|e| e > size)
            || p_vaddr < USER_BASE
            || p_vaddr.checked_add(p_memsz as u64).is_none_or(|e| e > USER_STACK_GUARD)
        {
            return None;
        }
        if phdr_vaddr == 0 && p_offset == 0 {
            phdr_vaddr = p_vaddr + phoff as u64;
        }
        let seg_end = p_vaddr + p_memsz as u64;
        if seg_end > max_end {
            max_end = seg_end;
        }

        let perm = match (p_flags & 2 != 0, p_flags & 1 != 0) {
            (true, true) => USER_PTE_RWX,
            (true, false) => USER_PTE_RW,
            (false, true) => USER_PTE_RX,
            (false, false) => USER_PTE_RO,
        };

        let start_page = ((p_vaddr - USER_BASE) as usize) / PAGE_SIZE;
        let end_page = ((seg_end - USER_BASE) as usize).div_ceil(PAGE_SIZE);
        for pg in start_page..end_page {
            let paddr = if pages[pg] != 0 {
                pages[pg] & 0x0000_FFFF_FFFF_F000
            } else {
                alloc_user_frame()?
            };
            // Combine permissions conservatively if two segments share a boundary page
            let old_perm = pages[pg] & !0x0000_FFFF_FFFF_F000;
            let mut merged = paddr | perm;
            if old_perm != 0 {
                let is_w = ((old_perm & (0b10 << 6)) == 0) || ((perm & (0b10 << 6)) == 0);
                let is_x = ((old_perm & (1 << 54)) == 0) || ((perm & (1 << 54)) == 0);
                merged = paddr
                    | match (is_w, is_x) {
                        (true, true) => USER_PTE_RWX,
                        (true, false) => USER_PTE_RW,
                        (false, true) => USER_PTE_RX,
                        (false, false) => USER_PTE_RO,
                    };
            }
            pages[pg] = merged;

            let va_start = USER_BASE + (pg * PAGE_SIZE) as u64;
            let va_end = va_start + PAGE_SIZE as u64;
            let file_end = p_vaddr + p_filesz as u64;
            let copy_start = va_start.max(p_vaddr);
            let copy_end = va_end.min(file_end);
            if copy_end > copy_start {
                let dst_off = (copy_start - va_start) as usize;
                let src_off = p_offset + (copy_start - p_vaddr) as usize;
                let len = (copy_end - copy_start) as usize;
                // Each destination frame has just been allocated or is owned
                // by this loader and has not been published in the CPU page table.
                let dst = unsafe { core::slice::from_raw_parts_mut((paddr as *mut u8).add(dst_off), len) };
                if ext2::read_file(inode, u32::try_from(src_off).ok()?, dst)? != len {
                    return None;
                }
            }
        }
    }

    sync_user_code(pages);

    // Allocate stack pages at top of user region
    for pg in (USER_PAGES - USER_STACK_PAGES)..USER_PAGES {
        if pages[pg] == 0 {
            let paddr = alloc_user_frame()?;
            pages[pg] = paddr | USER_PTE_RW;
        }
    }

    let aligned_brk = (max_end + PAGE_SIZE as u64 - 1) & !(PAGE_SIZE as u64 - 1);
    Some(LoadedElf {
        entry,
        brk: aligned_brk,
        phdr_vaddr,
        phent,
        phnum,
    })
}

pub fn user_vaddr_to_phys(pages: &[u64; USER_PAGES], vaddr: u64, write: bool) -> Option<u64> {
    if vaddr < USER_BASE || vaddr >= USER_END {
        return None;
    }
    let pg = ((vaddr - USER_BASE) as usize) / PAGE_SIZE;
    let pte = pages[pg];
    if (pte & 1) == 0 {
        return None;
    }
    // AP[2] (bit 7): 0 = RW, 1 = RO
    if write && (pte & (1 << 7)) != 0 {
        return None;
    }
    let frame = pte & 0x0000_FFFF_FFFF_F000;
    Some(frame + (vaddr & (PAGE_SIZE as u64 - 1)))
}

pub fn copy_to_user(pages: &[u64; USER_PAGES], mut vaddr: u64, mut src: &[u8]) -> bool {
    while !src.is_empty() {
        let Some(paddr) = user_vaddr_to_phys(pages, vaddr, true) else {
            return false;
        };
        let in_page = (vaddr as usize) & (PAGE_SIZE - 1);
        let chunk = src.len().min(PAGE_SIZE - in_page);
        unsafe {
            core::ptr::copy_nonoverlapping(src.as_ptr(), paddr as *mut u8, chunk);
        }
        vaddr += chunk as u64;
        src = &src[chunk..];
    }
    true
}

pub fn copy_from_user(pages: &[u64; USER_PAGES], mut vaddr: u64, mut dst: &mut [u8]) -> bool {
    while !dst.is_empty() {
        let Some(paddr) = user_vaddr_to_phys(pages, vaddr, false) else {
            return false;
        };
        let in_page = (vaddr as usize) & (PAGE_SIZE - 1);
        let chunk = dst.len().min(PAGE_SIZE - in_page);
        unsafe {
            core::ptr::copy_nonoverlapping(paddr as *const u8, dst.as_mut_ptr(), chunk);
        }
        vaddr += chunk as u64;
        dst = &mut dst[chunk..];
    }
    true
}

pub fn setup_user_stack(
    pages: &mut [u64; USER_PAGES],
    loaded: &LoadedElf,
    argv: &[&[u8]],
    envp: &[&[u8]],
) -> Option<u64> {
    let mut sp = USER_STACK_TOP;
    let mut push_bytes = |data: &[u8]| -> Option<u64> {
        sp -= data.len() as u64;
        if !copy_to_user(pages, sp, data) {
            return None;
        }
        Some(sp)
    };

    let mut rand_bytes = [0x5au8; 16];
    let rand_ptr = push_bytes(&rand_bytes)?;

    let mut env_ptrs = [0u64; 32];
    let nenv = envp.len().min(32);
    for i in (0..nenv).rev() {
        push_bytes(b"\0")?;
        env_ptrs[i] = push_bytes(envp[i])?;
    }

    let mut arg_ptrs = [0u64; 32];
    let narg = argv.len().min(32);
    for i in (0..narg).rev() {
        push_bytes(b"\0")?;
        arg_ptrs[i] = push_bytes(argv[i])?;
    }
    let execfn_ptr = if narg > 0 { arg_ptrs[0] } else { 0 };

    sp &= !15;
    // Total u64 slots: 1(argc) + narg + 1(0) + nenv + 1(0) + 14(7 auxv pairs)
    let auxv: [(u64, u64); 7] = [
        (3, loaded.phdr_vaddr),        // AT_PHDR
        (4, loaded.phent as u64),      // AT_PHENT
        (5, loaded.phnum as u64),      // AT_PHNUM
        (6, PAGE_SIZE as u64),         // AT_PAGESZ
        (9, loaded.entry),             // AT_ENTRY
        (25, rand_ptr),                // AT_RANDOM
        (31, execfn_ptr),              // AT_EXECFN
    ];
    let slots = 1 + narg + 1 + nenv + 1 + (auxv.len() + 1) * 2;
    sp -= (slots * 8) as u64;
    if slots % 2 == 1 {
        sp -= 8;
    }
    sp &= !15;

    let mut cur = sp;
    let mut write_u64 = |v: u64| -> bool {
        let ok = copy_to_user(pages, cur, &v.to_le_bytes());
        cur += 8;
        ok
    };
    if !write_u64(narg as u64) {
        return None;
    }
    for i in 0..narg {
        if !write_u64(arg_ptrs[i]) {
            return None;
        }
    }
    if !write_u64(0) {
        return None;
    }
    for i in 0..nenv {
        if !write_u64(env_ptrs[i]) {
            return None;
        }
    }
    if !write_u64(0) {
        return None;
    }
    for (k, v) in auxv {
        if !write_u64(k) || !write_u64(v) {
            return None;
        }
    }
    if !write_u64(0) || !write_u64(0) {
        return None;
    }
    let _ = &mut rand_bytes;
    Some(sp)
}
