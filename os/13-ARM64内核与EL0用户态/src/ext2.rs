// SPDX-License-Identifier: MIT
use crate::block;

pub const EXT2_S_IFMT: u16 = 0xf000;
pub const EXT2_S_IFLNK: u16 = 0xa000;
pub const EXT2_S_IFREG: u16 = 0x8000;
pub const EXT2_S_IFDIR: u16 = 0x4000;

pub const EXT2_FT_REG_FILE: u8 = 1;
pub const EXT2_FT_DIR: u8 = 2;
pub const EXT2_FT_SYMLINK: u8 = 7;

#[derive(Clone, Copy)]
pub struct FsInfo {
    pub mounted: bool,
    pub block_size: u32,
    pub inodes_per_group: u32,
    pub blocks_per_group: u32,
    pub inode_size: u16,
    pub first_data_block: u32,
    pub blocks_count: u32,
    pub inodes_count: u32,
    pub groups_count: u32,
}

impl FsInfo {
    const fn empty() -> Self {
        Self {
            mounted: false,
            block_size: 0,
            inodes_per_group: 0,
            blocks_per_group: 0,
            inode_size: 0,
            first_data_block: 0,
            blocks_count: 0,
            inodes_count: 0,
            groups_count: 0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Inode {
    pub raw: [u8; 256],
}

impl Inode {
    pub const fn empty() -> Self {
        Self { raw: [0; 256] }
    }
    pub fn mode(&self) -> u16 {
        u16::from_le_bytes([self.raw[0], self.raw[1]])
    }
    pub fn set_mode(&mut self, v: u16) {
        self.raw[0..2].copy_from_slice(&v.to_le_bytes());
    }
    pub fn size(&self) -> u32 {
        u32::from_le_bytes([self.raw[4], self.raw[5], self.raw[6], self.raw[7]])
    }
    pub fn set_size(&mut self, v: u32) {
        self.raw[4..8].copy_from_slice(&v.to_le_bytes());
    }
    pub fn links_count(&self) -> u16 {
        u16::from_le_bytes([self.raw[26], self.raw[27]])
    }
    pub fn set_links_count(&mut self, v: u16) {
        self.raw[26..28].copy_from_slice(&v.to_le_bytes());
    }
    pub fn blocks_512(&self) -> u32 {
        u32::from_le_bytes([self.raw[28], self.raw[29], self.raw[30], self.raw[31]])
    }
    pub fn set_blocks_512(&mut self, v: u32) {
        self.raw[28..32].copy_from_slice(&v.to_le_bytes());
    }
    pub fn block_ptr(&self, idx: usize) -> u32 {
        let off = 40 + idx * 4;
        u32::from_le_bytes([self.raw[off], self.raw[off + 1], self.raw[off + 2], self.raw[off + 3]])
    }
    pub fn set_block_ptr(&mut self, idx: usize, v: u32) {
        let off = 40 + idx * 4;
        self.raw[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    pub fn is_dir(&self) -> bool {
        (self.mode() & EXT2_S_IFMT) == EXT2_S_IFDIR
    }
    pub fn is_reg(&self) -> bool {
        (self.mode() & EXT2_S_IFMT) == EXT2_S_IFREG
    }
    pub fn is_symlink(&self) -> bool {
        (self.mode() & EXT2_S_IFMT) == EXT2_S_IFLNK
    }
}

static mut FS: FsInfo = FsInfo::empty();
static mut BLK_BUF: [u8; 4096] = [0; 4096];
static mut IO_BUF: [u8; 4096] = [0; 4096];
static mut BMP_BUF: [u8; 4096] = [0; 4096];

fn rd_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}
fn rd_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
fn wr_u16(b: &mut [u8], off: usize, v: u16) {
    b[off..off + 2].copy_from_slice(&v.to_le_bytes());
}
fn wr_u32(b: &mut [u8], off: usize, v: u32) {
    b[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn read_sb(buf: &mut [u8; 4096]) -> bool {
    // Superblock is at byte offset 1024. On 4k blocks it's in block 0[1024..2048];
    // on 1k blocks it's block 1[0..1024]. Reading 4096 bytes from sector 0 covers offset 1024..2048.
    block::read_block(0, 4096, buf)
}

pub fn fs_stat() -> Option<[u64; 15]> {
    let buffer = unsafe { &mut *(&raw mut BLK_BUF) };
    if !read_sb(buffer) { return None; }
    let superblock = &buffer[1024..2048];
    let info = info();
    let free = rd_u32(superblock, 12);
    let available = free.saturating_sub(rd_u32(superblock, 8));
    Some([
        0xef53, u64::from(info.block_size), u64::from(info.blocks_count), u64::from(free),
        u64::from(available), u64::from(info.inodes_count), u64::from(rd_u32(superblock, 16)),
        0, 255, u64::from(info.block_size), 0, 0, 0, 0, 0,
    ])
}

pub fn init() -> bool {
    let buf = unsafe { &mut *(&raw mut BLK_BUF) };
    if !read_sb(buf) {
        return false;
    }
    let sb = &buf[1024..2048];
    if rd_u16(sb, 56) != 0xef53 {
        return false;
    }
    let log_bs = rd_u32(sb, 24);
    let block_size = 1024u32.checked_shl(log_bs).unwrap_or(0);
    if block_size != 1024 && block_size != 4096 {
        return false;
    }
    let inodes_count = rd_u32(sb, 0);
    let blocks_count = rd_u32(sb, 4);
    let first_data_block = rd_u32(sb, 20);
    let blocks_per_group = rd_u32(sb, 32);
    let inodes_per_group = rd_u32(sb, 40);
    let inode_size = if rd_u32(sb, 76) >= 1 { rd_u16(sb, 88) } else { 128 };
    if inodes_per_group == 0 || blocks_per_group == 0 || (inode_size != 128 && inode_size != 256) {
        return false;
    }
    let groups_count = blocks_count.div_ceil(blocks_per_group);
    unsafe {
        FS = FsInfo {
            mounted: true,
            block_size,
            inodes_per_group,
            blocks_per_group,
            inode_size,
            first_data_block,
            blocks_count,
            inodes_count,
            groups_count,
        };
    }
    true
}

pub fn info() -> FsInfo {
    unsafe { FS }
}

fn read_fs_block(blk: u32, buf: &mut [u8]) -> bool {
    let bs = unsafe { FS.block_size };
    if blk == 0 && bs == 1024 {
        return false;
    }
    block::read_block(blk, bs, &mut buf[..bs as usize])
}

fn write_fs_block(blk: u32, buf: &[u8]) -> bool {
    let bs = unsafe { FS.block_size };
    block::write_block(blk, bs, &buf[..bs as usize])
}

fn update_sb_counts(delta_blocks: i32, delta_inodes: i32) -> bool {
    let buf = unsafe { &mut *(&raw mut IO_BUF) };
    let bs = unsafe { FS.block_size };
    let sb_blk = if bs == 4096 { 0 } else { 1 };
    let sb_off = if bs == 4096 { 1024 } else { 0 };
    if !read_fs_block(sb_blk, buf) {
        return false;
    }
    let fb = (rd_u32(buf, sb_off + 12) as i32 + delta_blocks).max(0) as u32;
    let fi = (rd_u32(buf, sb_off + 16) as i32 + delta_inodes).max(0) as u32;
    wr_u32(buf, sb_off + 12, fb);
    wr_u32(buf, sb_off + 16, fi);
    write_fs_block(sb_blk, buf)
}

fn read_bgd(group: u32, out: &mut [u8; 32]) -> bool {
    let fs = info();
    let bgd_blk = fs.first_data_block + 1 + (group * 32) / fs.block_size;
    let off = ((group * 32) % fs.block_size) as usize;
    let buf = unsafe { &mut *(&raw mut IO_BUF) };
    if !read_fs_block(bgd_blk, buf) {
        return false;
    }
    out.copy_from_slice(&buf[off..off + 32]);
    true
}

fn write_bgd(group: u32, bgd: &[u8; 32]) -> bool {
    let fs = info();
    let bgd_blk = fs.first_data_block + 1 + (group * 32) / fs.block_size;
    let off = ((group * 32) % fs.block_size) as usize;
    let buf = unsafe { &mut *(&raw mut IO_BUF) };
    if !read_fs_block(bgd_blk, buf) {
        return false;
    }
    buf[off..off + 32].copy_from_slice(bgd);
    write_fs_block(bgd_blk, buf)
}

pub fn read_inode(ino: u32) -> Option<Inode> {
    let fs = info();
    if !fs.mounted || ino == 0 || ino > fs.inodes_count {
        return None;
    }
    let group = (ino - 1) / fs.inodes_per_group;
    let index = (ino - 1) % fs.inodes_per_group;
    let mut bgd = [0u8; 32];
    if !read_bgd(group, &mut bgd) {
        return None;
    }
    let itable_blk = rd_u32(&bgd, 8);
    let byte_off = (index as usize) * (fs.inode_size as usize);
    let blk = itable_blk + (byte_off / fs.block_size as usize) as u32;
    let off = byte_off % fs.block_size as usize;
    let buf = unsafe { &mut *(&raw mut IO_BUF) };
    if !read_fs_block(blk, buf) {
        return None;
    }
    let mut inode = Inode::empty();
    let sz = fs.inode_size as usize;
    inode.raw[..sz].copy_from_slice(&buf[off..off + sz]);
    Some(inode)
}

pub fn write_inode(ino: u32, inode: &Inode) -> bool {
    let fs = info();
    if !fs.mounted || ino == 0 || ino > fs.inodes_count {
        return false;
    }
    let group = (ino - 1) / fs.inodes_per_group;
    let index = (ino - 1) % fs.inodes_per_group;
    let mut bgd = [0u8; 32];
    if !read_bgd(group, &mut bgd) {
        return false;
    }
    let itable_blk = rd_u32(&bgd, 8);
    let byte_off = (index as usize) * (fs.inode_size as usize);
    let blk = itable_blk + (byte_off / fs.block_size as usize) as u32;
    let off = byte_off % fs.block_size as usize;
    let buf = unsafe { &mut *(&raw mut IO_BUF) };
    if !read_fs_block(blk, buf) {
        return false;
    }
    let sz = fs.inode_size as usize;
    buf[off..off + sz].copy_from_slice(&inode.raw[..sz]);
    write_fs_block(blk, buf)
}

fn alloc_block() -> Option<u32> {
    let fs = info();
    let buf = unsafe { &mut *(&raw mut BMP_BUF) };
    for g in 0..fs.groups_count {
        let mut bgd = [0u8; 32];
        if !read_bgd(g, &mut bgd) {
            return None;
        }
        let free_cnt = rd_u16(&bgd, 12);
        if free_cnt == 0 {
            continue;
        }
        let bmp_blk = rd_u32(&bgd, 0);
        if !read_fs_block(bmp_blk, buf) {
            return None;
        }
        let group_start = fs.first_data_block.checked_add(g.checked_mul(fs.blocks_per_group)?)?;
        let max_bits = fs.blocks_per_group.min(fs.blocks_count.saturating_sub(group_start));
        for bit in 0..max_bits {
            let byte = (bit / 8) as usize;
            let mask = 1u8 << (bit % 8);
            if (buf[byte] & mask) == 0 {
                buf[byte] |= mask;
                if !write_fs_block(bmp_blk, buf) {
                    return None;
                }
                wr_u16(&mut bgd, 12, free_cnt - 1);
                if !write_bgd(g, &bgd) || !update_sb_counts(-1, 0) {
                    return None;
                }
                let blk_no = group_start + bit;
                buf[..fs.block_size as usize].fill(0);
                let _ = write_fs_block(blk_no, buf);
                return Some(blk_no);
            }
        }
    }
    None
}

fn free_block(blk_no: u32) {
    let fs = info();
    if blk_no < fs.first_data_block || blk_no >= fs.blocks_count {
        return;
    }
    let rel = blk_no - fs.first_data_block;
    let g = rel / fs.blocks_per_group;
    let bit = rel % fs.blocks_per_group;
    let mut bgd = [0u8; 32];
    if !read_bgd(g, &mut bgd) {
        return;
    }
    let bmp_blk = rd_u32(&bgd, 0);
    let buf = unsafe { &mut *(&raw mut BMP_BUF) };
    if !read_fs_block(bmp_blk, buf) {
        return;
    }
    let byte = (bit / 8) as usize;
    let mask = 1u8 << (bit % 8);
    if (buf[byte] & mask) != 0 {
        buf[byte] &= !mask;
        let _ = write_fs_block(bmp_blk, buf);
        let free_cnt = rd_u16(&bgd, 12);
        wr_u16(&mut bgd, 12, free_cnt + 1);
        let _ = write_bgd(g, &bgd);
        let _ = update_sb_counts(1, 0);
    }
}

fn alloc_inode(is_dir: bool) -> Option<u32> {
    let fs = info();
    let buf = unsafe { &mut *(&raw mut BMP_BUF) };
    for g in 0..fs.groups_count {
        let mut bgd = [0u8; 32];
        if !read_bgd(g, &mut bgd) {
            return None;
        }
        let free_cnt = rd_u16(&bgd, 14);
        if free_cnt == 0 {
            continue;
        }
        let bmp_blk = rd_u32(&bgd, 4);
        if !read_fs_block(bmp_blk, buf) {
            return None;
        }
        for bit in 0..fs.inodes_per_group {
            let ino = g * fs.inodes_per_group + bit + 1;
            if ino < 11 {
                continue;
            }
            let byte = (bit / 8) as usize;
            let mask = 1u8 << (bit % 8);
            if (buf[byte] & mask) == 0 {
                buf[byte] |= mask;
                if !write_fs_block(bmp_blk, buf) {
                    return None;
                }
                wr_u16(&mut bgd, 14, free_cnt - 1);
                if is_dir {
                    let dirs = rd_u16(&bgd, 16);
                    wr_u16(&mut bgd, 16, dirs + 1);
                }
                if !write_bgd(g, &bgd) || !update_sb_counts(0, -1) {
                    return None;
                }
                return Some(ino);
            }
        }
    }
    None
}

fn free_inode(ino: u32, is_dir: bool) {
    let fs = info();
    if ino == 0 || ino > fs.inodes_count {
        return;
    }
    let g = (ino - 1) / fs.inodes_per_group;
    let bit = (ino - 1) % fs.inodes_per_group;
    let mut bgd = [0u8; 32];
    if !read_bgd(g, &mut bgd) {
        return;
    }
    let bmp_blk = rd_u32(&bgd, 4);
    let buf = unsafe { &mut *(&raw mut BMP_BUF) };
    if !read_fs_block(bmp_blk, buf) {
        return;
    }
    let byte = (bit / 8) as usize;
    let mask = 1u8 << (bit % 8);
    if (buf[byte] & mask) != 0 {
        buf[byte] &= !mask;
        let _ = write_fs_block(bmp_blk, buf);
        let free_cnt = rd_u16(&bgd, 14);
        wr_u16(&mut bgd, 14, free_cnt + 1);
        if is_dir {
            let dirs = rd_u16(&bgd, 16);
            wr_u16(&mut bgd, 16, dirs.saturating_sub(1));
        }
        let _ = write_bgd(g, &bgd);
        let _ = update_sb_counts(0, 1);
        let _ = write_inode(ino, &Inode::empty());
    }
}

fn get_or_alloc_data_block(inode: &mut Inode, logical: u32, create: bool) -> Option<u32> {
    let fs = info();
    let ptrs_per_blk = fs.block_size / 4;
    let sec_per_blk = fs.block_size / 512;

    if logical < 12 {
        let b = inode.block_ptr(logical as usize);
        if b != 0 {
            return Some(b);
        }
        if !create {
            return None;
        }
        let nb = alloc_block()?;
        inode.set_block_ptr(logical as usize, nb);
        inode.set_blocks_512(inode.blocks_512() + sec_per_blk);
        return Some(nb);
    }

    let idx = logical - 12;
    if idx >= ptrs_per_blk {
        return None;
    }
    let mut ind_blk = inode.block_ptr(12);
    if ind_blk == 0 {
        if !create {
            return None;
        }
        ind_blk = alloc_block()?;
        inode.set_block_ptr(12, ind_blk);
        inode.set_blocks_512(inode.blocks_512() + sec_per_blk);
    }
    let buf = unsafe { &mut *(&raw mut IO_BUF) };
    if !read_fs_block(ind_blk, buf) {
        return None;
    }
    let b = rd_u32(buf, (idx as usize) * 4);
    if b != 0 {
        return Some(b);
    }
    if !create {
        return None;
    }
    let nb = alloc_block()?;
    // Re-read ind_blk since alloc_block uses IO_BUF
    if !read_fs_block(ind_blk, buf) {
        return None;
    }
    wr_u32(buf, (idx as usize) * 4, nb);
    if !write_fs_block(ind_blk, buf) {
        return None;
    }
    inode.set_blocks_512(inode.blocks_512() + sec_per_blk);
    Some(nb)
}

pub fn read_file(ino: u32, offset: u32, out: &mut [u8]) -> Option<usize> {
    let mut inode = read_inode(ino)?;
    if inode.is_symlink() && inode.size() <= 60 {
        let sz = inode.size() as usize;
        if offset as usize >= sz {
            return Some(0);
        }
        let n = out.len().min(sz - offset as usize);
        out[..n].copy_from_slice(&inode.raw[40 + offset as usize..40 + offset as usize + n]);
        return Some(n);
    }
    let file_size = inode.size();
    if offset >= file_size {
        return Some(0);
    }
    let bs = info().block_size;
    let total = out.len().min((file_size - offset) as usize);
    let mut done = 0usize;
    let bbuf = unsafe { &mut *(&raw mut BLK_BUF) };

    while done < total {
        let pos = offset as usize + done;
        let logical = (pos as u32) / bs;
        let in_blk = pos % bs as usize;
        let chunk = (total - done).min(bs as usize - in_blk);
        if let Some(pblk) = get_or_alloc_data_block(&mut inode, logical, false) {
            if !read_fs_block(pblk, bbuf) {
                return None;
            }
            out[done..done + chunk].copy_from_slice(&bbuf[in_blk..in_blk + chunk]);
        } else {
            out[done..done + chunk].fill(0);
        }
        done += chunk;
    }
    Some(done)
}

pub fn truncate_inode(ino: u32) -> bool {
    let Some(mut inode) = read_inode(ino) else {
        return false;
    };
    if inode.is_symlink() && inode.size() <= 60 {
        inode.raw[40..100].fill(0);
        inode.set_size(0);
        inode.set_blocks_512(0);
        return write_inode(ino, &inode);
    }
    for i in 0..12 {
        let b = inode.block_ptr(i);
        if b != 0 {
            free_block(b);
            inode.set_block_ptr(i, 0);
        }
    }
    let ind = inode.block_ptr(12);
    if ind != 0 {
        let mut ind_copy = [0u8; 4096];
        let bs = info().block_size as usize;
        if read_fs_block(ind, &mut ind_copy) {
            for i in 0..(bs / 4) {
                let b = rd_u32(&ind_copy, i * 4);
                if b != 0 {
                    free_block(b);
                }
            }
        }
        free_block(ind);
        inode.set_block_ptr(12, 0);
    }
    let dind = inode.block_ptr(13);
    if dind != 0 {
        let mut l1 = [0u8; 4096];
        let mut l2 = [0u8; 4096];
        let bs = info().block_size as usize;
        if read_fs_block(dind, &mut l1) {
            for i in 0..(bs / 4) {
                let b1 = rd_u32(&l1, i * 4);
                if b1 != 0 {
                    if read_fs_block(b1, &mut l2) {
                        for j in 0..(bs / 4) {
                            let b2 = rd_u32(&l2, j * 4);
                            if b2 != 0 { free_block(b2); }
                        }
                    }
                    free_block(b1);
                }
            }
        }
        free_block(dind);
        inode.set_block_ptr(13, 0);
    }
    let tind = inode.block_ptr(14);
    if tind != 0 {
        // Free triple-indirect metadata block cleanly if encountered
        let mut l1 = [0u8; 4096];
        let mut l2 = [0u8; 4096];
        let mut l3 = [0u8; 4096];
        let bs = info().block_size as usize;
        if read_fs_block(tind, &mut l1) {
            for i in 0..(bs / 4) {
                let b1 = rd_u32(&l1, i * 4);
                if b1 != 0 {
                    if read_fs_block(b1, &mut l2) {
                        for j in 0..(bs / 4) {
                            let b2 = rd_u32(&l2, j * 4);
                            if b2 != 0 {
                                if read_fs_block(b2, &mut l3) {
                                    for k in 0..(bs / 4) {
                                        let b3 = rd_u32(&l3, k * 4);
                                        if b3 != 0 { free_block(b3); }
                                    }
                                }
                                free_block(b2);
                            }
                        }
                    }
                    free_block(b1);
                }
            }
        }
        free_block(tind);
        inode.set_block_ptr(14, 0);
    }
    inode.set_size(0);
    inode.set_blocks_512(0);
    write_inode(ino, &inode)
}

pub fn write_file(ino: u32, offset: u32, data: &[u8]) -> Option<usize> {
    let mut inode = read_inode(ino)?;
    let bs = info().block_size;
    let mut done = 0usize;
    let bbuf = unsafe { &mut *(&raw mut BLK_BUF) };

    while done < data.len() {
        let pos = (offset as usize).checked_add(done)?;
        if pos >= u32::MAX as usize {
            break;
        }
        let logical = (pos as u32) / bs;
        let in_blk = pos % bs as usize;
        let chunk = (data.len() - done).min(bs as usize - in_blk);
        let Some(pblk) = get_or_alloc_data_block(&mut inode, logical, true) else {
            let new_end = offset.saturating_add(done as u32);
            if new_end > inode.size() { inode.set_size(new_end); }
            let _ = write_inode(ino, &inode);
            return if done > 0 { Some(done) } else { None };
        };
        if chunk < bs as usize {
            if !read_fs_block(pblk, bbuf) {
                let _ = write_inode(ino, &inode);
                return if done > 0 { Some(done) } else { None };
            }
        }
        bbuf[in_blk..in_blk + chunk].copy_from_slice(&data[done..done + chunk]);
        if !write_fs_block(pblk, bbuf) {
            let _ = write_inode(ino, &inode);
            return if done > 0 { Some(done) } else { None };
        }
        done += chunk;
    }
    let new_end = offset.saturating_add(done as u32);
    if new_end > inode.size() {
        inode.set_size(new_end);
    }
    if !write_inode(ino, &inode) {
        return None;
    }
    Some(done)
}

pub fn lookup_dir(dir_ino: u32, name: &[u8]) -> Option<u32> {
    let mut inode = read_inode(dir_ino)?;
    if !inode.is_dir() {
        return None;
    }
    let bs = info().block_size;
    let nblks = inode.size().div_ceil(bs);
    let bbuf = unsafe { &mut *(&raw mut BLK_BUF) };
    for l in 0..nblks {
        let Some(pblk) = get_or_alloc_data_block(&mut inode, l, false) else {
            continue;
        };
        if !read_fs_block(pblk, bbuf) {
            return None;
        }
        let mut off = 0usize;
        while off + 8 <= bs as usize {
            let e_ino = rd_u32(bbuf, off);
            let rec_len = rd_u16(bbuf, off + 4) as usize;
            let name_len = bbuf[off + 6] as usize;
            if rec_len < 8 || off + rec_len > bs as usize {
                break;
            }
            if e_ino != 0 && off + 8 + name_len <= off + rec_len {
                if &bbuf[off + 8..off + 8 + name_len] == name {
                    return Some(e_ino);
                }
            }
            off += rec_len;
        }
    }
    None
}

fn dir_add_entry(dir_ino: u32, child_ino: u32, name: &[u8], ftype: u8) -> bool {
    if name.is_empty() || name.len() > 255 {
        return false;
    }
    let Some(mut dir_inode) = read_inode(dir_ino) else {
        return false;
    };
    let bs = info().block_size;
    let needed = ((8 + name.len() + 3) & !3) as usize;
    let nblks = dir_inode.size().div_ceil(bs);
    let bbuf = unsafe { &mut *(&raw mut BLK_BUF) };

    for l in 0..nblks {
        let Some(pblk) = get_or_alloc_data_block(&mut dir_inode, l, false) else {
            continue;
        };
        if !read_fs_block(pblk, bbuf) {
            return false;
        }
        let mut off = 0usize;
        while off + 8 <= bs as usize {
            let e_ino = rd_u32(bbuf, off);
            let rec_len = rd_u16(bbuf, off + 4) as usize;
            let name_len = bbuf[off + 6] as usize;
            if rec_len < 8 || off + rec_len > bs as usize {
                break;
            }
            let actual_len = if e_ino == 0 { 0 } else { (8 + name_len + 3) & !3 };
            if rec_len >= actual_len + needed {
                if e_ino == 0 {
                    wr_u32(bbuf, off, child_ino);
                    bbuf[off + 6] = name.len() as u8;
                    bbuf[off + 7] = ftype;
                    bbuf[off + 8..off + 8 + name.len()].copy_from_slice(name);
                } else {
                    wr_u16(bbuf, off + 4, actual_len as u16);
                    let noff = off + actual_len;
                    wr_u32(bbuf, noff, child_ino);
                    wr_u16(bbuf, noff + 4, (rec_len - actual_len) as u16);
                    bbuf[noff + 6] = name.len() as u8;
                    bbuf[noff + 7] = ftype;
                    bbuf[noff + 8..noff + 8 + name.len()].copy_from_slice(name);
                }
                return write_fs_block(pblk, bbuf);
            }
            off += rec_len;
        }
    }

    let Some(new_blk) = get_or_alloc_data_block(&mut dir_inode, nblks, true) else {
        return false;
    };
    bbuf[..bs as usize].fill(0);
    wr_u32(bbuf, 0, child_ino);
    wr_u16(bbuf, 4, bs as u16);
    bbuf[6] = name.len() as u8;
    bbuf[7] = ftype;
    bbuf[8..8 + name.len()].copy_from_slice(name);
    if !write_fs_block(new_blk, bbuf) {
        return false;
    }
    dir_inode.set_size(dir_inode.size() + bs);
    write_inode(dir_ino, &dir_inode)
}

fn dir_remove_entry(dir_ino: u32, name: &[u8]) -> Option<u32> {
    let mut dir_inode = read_inode(dir_ino)?;
    let bs = info().block_size;
    let nblks = dir_inode.size().div_ceil(bs);
    let bbuf = unsafe { &mut *(&raw mut BLK_BUF) };
    for l in 0..nblks {
        let Some(pblk) = get_or_alloc_data_block(&mut dir_inode, l, false) else {
            continue;
        };
        if !read_fs_block(pblk, bbuf) {
            return None;
        }
        let mut off = 0usize;
        let mut prev_off: Option<usize> = None;
        while off + 8 <= bs as usize {
            let e_ino = rd_u32(bbuf, off);
            let rec_len = rd_u16(bbuf, off + 4) as usize;
            let name_len = bbuf[off + 6] as usize;
            if rec_len < 8 || off + rec_len > bs as usize {
                break;
            }
            if e_ino != 0 && off + 8 + name_len <= off + rec_len && &bbuf[off + 8..off + 8 + name_len] == name {
                if let Some(poff) = prev_off {
                    let prev_len = rd_u16(bbuf, poff + 4) as usize;
                    wr_u16(bbuf, poff + 4, (prev_len + rec_len) as u16);
                } else {
                    wr_u32(bbuf, off, 0);
                }
                if !write_fs_block(pblk, bbuf) {
                    return None;
                }
                return Some(e_ino);
            }
            prev_off = Some(off);
            off += rec_len;
        }
    }
    None
}

fn is_dir_empty(dir_ino: u32) -> bool {
    let Some(mut inode) = read_inode(dir_ino) else {
        return false;
    };
    let bs = info().block_size;
    let nblks = inode.size().div_ceil(bs);
    let bbuf = unsafe { &mut *(&raw mut BLK_BUF) };
    for l in 0..nblks {
        let Some(pblk) = get_or_alloc_data_block(&mut inode, l, false) else {
            continue;
        };
        if !read_fs_block(pblk, bbuf) {
            return false;
        }
        let mut off = 0usize;
        while off + 8 <= bs as usize {
            let e_ino = rd_u32(bbuf, off);
            let rec_len = rd_u16(bbuf, off + 4) as usize;
            let name_len = bbuf[off + 6] as usize;
            if rec_len < 8 || off + rec_len > bs as usize {
                break;
            }
            if e_ino != 0 {
                if off + 8 + name_len > off + rec_len {
                    return false;
                }
                let nm = &bbuf[off + 8..off + 8 + name_len];
                if nm != b"." && nm != b".." {
                    return false;
                }
            }
            off += rec_len;
        }
    }
    true
}

pub fn resolve_path_at(cwd_ino: u32, path: &[u8], follow_last: bool) -> Option<u32> {
    resolve_depth(cwd_ino, path, follow_last, 0)
}

fn resolve_depth(cwd_ino: u32, path: &[u8], follow_last: bool, depth: u32) -> Option<u32> {
    if depth > 8 || path.is_empty() {
        return None;
    }
    let mut cur = if path[0] == b'/' { 2 } else { cwd_ino };
    let mut comps: [&[u8]; 32] = [b""; 32];
    let mut ncomp = 0usize;
    for part in path.split(|&b| b == b'/') {
        if part.is_empty() || part == b"." {
            continue;
        }
        if ncomp < comps.len() {
            comps[ncomp] = part;
            ncomp += 1;
        } else {
            return None;
        }
    }
    for (idx, &comp) in comps[..ncomp].iter().enumerate() {
        let is_last = idx + 1 == ncomp;
        let next = lookup_dir(cur, comp)?;
        let inode = read_inode(next)?;
        if inode.is_symlink() && (!is_last || follow_last) {
            let mut target = [0u8; 256];
            let tlen = read_file(next, 0, &mut target)?;
            cur = resolve_depth(cur, &target[..tlen], true, depth + 1)?;
        } else {
            cur = next;
        }
    }
    Some(cur)
}

pub fn split_parent(cwd_ino: u32, path: &[u8]) -> Option<(u32, &[u8])> {
    let trimmed = if path.len() > 1 {
        path.strip_suffix(b"/").unwrap_or(path)
    } else {
        path
    };
    match trimmed.iter().rposition(|&b| b == b'/') {
        Some(0) => Some((2, &trimmed[1..])),
        Some(pos) => {
            let parent = resolve_path_at(cwd_ino, &trimmed[..pos], true)?;
            Some((parent, &trimmed[pos + 1..]))
        }
        None => Some((cwd_ino, trimmed)),
    }
}

pub fn create_regular(cwd_ino: u32, path: &[u8], mode: u16) -> Option<u32> {
    let (parent, name) = split_parent(cwd_ino, path)?;
    if name.is_empty() || name == b"." || name == b".." || lookup_dir(parent, name).is_some() {
        return None;
    }
    let ino = alloc_inode(false)?;
    let mut inode = Inode::empty();
    inode.set_mode(EXT2_S_IFREG | (mode & 0o7777));
    inode.set_links_count(1);
    if !write_inode(ino, &inode) || !dir_add_entry(parent, ino, name, EXT2_FT_REG_FILE) {
        free_inode(ino, false);
        return None;
    }
    Some(ino)
}

pub fn create_dir(cwd_ino: u32, path: &[u8], mode: u16) -> bool {
    let Some((parent, name)) = split_parent(cwd_ino, path) else {
        return false;
    };
    if name.is_empty() || name == b"." || name == b".." || lookup_dir(parent, name).is_some() {
        return false;
    }
    let Some(ino) = alloc_inode(true) else {
        return false;
    };
    let Some(blk) = alloc_block() else {
        free_inode(ino, true);
        return false;
    };
    let bs = info().block_size;
    let bbuf = unsafe { &mut *(&raw mut BLK_BUF) };
    bbuf[..bs as usize].fill(0);
    // "."
    wr_u32(bbuf, 0, ino);
    wr_u16(bbuf, 4, 12);
    bbuf[6] = 1;
    bbuf[7] = EXT2_FT_DIR;
    bbuf[8] = b'.';
    // ".."
    wr_u32(bbuf, 12, parent);
    wr_u16(bbuf, 16, (bs - 12) as u16);
    bbuf[18] = 2;
    bbuf[19] = EXT2_FT_DIR;
    bbuf[20] = b'.';
    bbuf[21] = b'.';
    if !write_fs_block(blk, bbuf) {
        free_block(blk);
        free_inode(ino, true);
        return false;
    }
    let mut inode = Inode::empty();
    inode.set_mode(EXT2_S_IFDIR | (mode & 0o7777));
    inode.set_size(bs);
    inode.set_links_count(2);
    inode.set_blocks_512(bs / 512);
    inode.set_block_ptr(0, blk);
    if !write_inode(ino, &inode) || !dir_add_entry(parent, ino, name, EXT2_FT_DIR) {
        free_block(blk);
        free_inode(ino, true);
        return false;
    }
    if let Some(mut p_inode) = read_inode(parent) {
        p_inode.set_links_count(p_inode.links_count() + 1);
        let _ = write_inode(parent, &p_inode);
    }
    true
}

pub fn create_symlink(cwd_ino: u32, path: &[u8], target: &[u8]) -> bool {
    let Some((parent, name)) = split_parent(cwd_ino, path) else {
        return false;
    };
    if name.is_empty() || lookup_dir(parent, name).is_some() {
        return false;
    }
    let Some(ino) = alloc_inode(false) else {
        return false;
    };
    let mut inode = Inode::empty();
    inode.set_mode(EXT2_S_IFLNK | 0o777);
    inode.set_links_count(1);
    if target.len() <= 60 {
        inode.set_size(target.len() as u32);
        inode.raw[40..40 + target.len()].copy_from_slice(target);
        if !write_inode(ino, &inode) || !dir_add_entry(parent, ino, name, EXT2_FT_SYMLINK) {
            free_inode(ino, false);
            return false;
        }
    } else {
        if !write_inode(ino, &inode)
            || write_file(ino, 0, target).is_none()
            || !dir_add_entry(parent, ino, name, EXT2_FT_SYMLINK)
        {
            truncate_inode(ino);
            free_inode(ino, false);
            return false;
        }
    }
    true
}

pub fn unlink_path(cwd_ino: u32, path: &[u8], rmdir: bool) -> bool {
    let Some((parent, name)) = split_parent(cwd_ino, path) else {
        return false;
    };
    if name.is_empty() || name == b"." || name == b".." {
        return false;
    }
    let Some(ino) = lookup_dir(parent, name) else {
        return false;
    };
    let Some(mut inode) = read_inode(ino) else {
        return false;
    };
    if rmdir {
        if !inode.is_dir() || !is_dir_empty(ino) {
            return false;
        }
    } else if inode.is_dir() {
        return false;
    }
    if dir_remove_entry(parent, name).is_none() {
        return false;
    }
    if rmdir {
        truncate_inode(ino);
        free_inode(ino, true);
        if let Some(mut p_inode) = read_inode(parent) {
            p_inode.set_links_count(p_inode.links_count().saturating_sub(1));
            let _ = write_inode(parent, &p_inode);
        }
    } else {
        let links = inode.links_count().saturating_sub(1);
        if links == 0 {
            truncate_inode(ino);
            free_inode(ino, false);
        } else {
            inode.set_links_count(links);
            let _ = write_inode(ino, &inode);
        }
    }
    true
}

fn dir_update_dotdot(dir_ino: u32, new_parent: u32) {
    let Some(mut inode) = read_inode(dir_ino) else { return; };
    let Some(pblk) = get_or_alloc_data_block(&mut inode, 0, false) else { return; };
    let bs = info().block_size as usize;
    let bbuf = unsafe { &mut *(&raw mut BLK_BUF) };
    if !read_fs_block(pblk, bbuf) { return; }
    let mut off = 0usize;
    while off + 8 <= bs {
        let e_ino = rd_u32(bbuf, off);
        let rec_len = rd_u16(bbuf, off + 4) as usize;
        let name_len = bbuf[off + 6] as usize;
        if rec_len < 8 || off + rec_len > bs { break; }
        if e_ino != 0 && off + 8 + name_len <= off + rec_len && &bbuf[off + 8..off + 8 + name_len] == b".." {
            wr_u32(bbuf, off, new_parent);
            let _ = write_fs_block(pblk, bbuf);
            return;
        }
        off += rec_len;
    }
}

fn is_dir_ancestor(anc_ino: u32, mut cur_ino: u32) -> bool {
    for _ in 0..64 {
        if cur_ino == anc_ino { return true; }
        if cur_ino == 2 || cur_ino == 0 { return false; }
        cur_ino = match lookup_dir(cur_ino, b"..") {
            Some(p) => p,
            None => return false,
        };
    }
    true
}

pub fn rename_path(cwd_ino: u32, old_path: &[u8], new_path: &[u8]) -> bool {
    let Some((old_p, old_n)) = split_parent(cwd_ino, old_path) else {
        return false;
    };
    let Some((new_p, new_n)) = split_parent(cwd_ino, new_path) else {
        return false;
    };
    if old_n.is_empty() || new_n.is_empty() || old_n == b"." || old_n == b".." || new_n == b"." || new_n == b".." {
        return false;
    }
    let Some(ino) = lookup_dir(old_p, old_n) else {
        return false;
    };
    let Some(inode) = read_inode(ino) else {
        return false;
    };
    if inode.is_dir() && is_dir_ancestor(ino, new_p) {
        return false;
    }
    let existing_dst = lookup_dir(new_p, new_n);
    if let Some(dst_ino) = existing_dst {
        if dst_ino == ino {
            return true;
        }
        let Some(dst_inode) = read_inode(dst_ino) else {
            return false;
        };
        if dst_inode.is_dir() || inode.is_dir() {
            return false;
        }
    }
    let ftype = if inode.is_dir() {
        EXT2_FT_DIR
    } else if inode.is_symlink() {
        EXT2_FT_SYMLINK
    } else {
        EXT2_FT_REG_FILE
    };
    // Ensure target directory entry is added BEFORE unlinking destination/source so ENOSPC never loses data
    if existing_dst.is_none() && !dir_add_entry(new_p, ino, new_n, ftype) {
        return false;
    }
    if existing_dst.is_some() {
        if !unlink_path(cwd_ino, new_path, false) {
            return false;
        }
        if !dir_add_entry(new_p, ino, new_n, ftype) {
            return false;
        }
    }
    let _ = dir_remove_entry(old_p, old_n);
    if inode.is_dir() && old_p != new_p {
        dir_update_dotdot(ino, new_p);
        if let Some(mut op) = read_inode(old_p) {
            op.set_links_count(op.links_count().saturating_sub(1));
            let _ = write_inode(old_p, &op);
        }
        if let Some(mut np) = read_inode(new_p) {
            np.set_links_count(np.links_count() + 1);
            let _ = write_inode(new_p, &np);
        }
    }
    true
}

pub fn getdents64(dir_ino: u32, byte_off: &mut u32, out: &mut [u8]) -> Option<usize> {
    let mut inode = read_inode(dir_ino)?;
    if !inode.is_dir() {
        return None;
    }
    let bs = info().block_size;
    let total_size = inode.size();
    let mut written = 0usize;
    let bbuf = unsafe { &mut *(&raw mut BLK_BUF) };

    while *byte_off < total_size {
        let blk_idx = *byte_off / bs;
        let in_blk = (*byte_off % bs) as usize;
        let Some(pblk) = get_or_alloc_data_block(&mut inode, blk_idx, false) else {
            *byte_off = (blk_idx + 1) * bs;
            continue;
        };
        if !read_fs_block(pblk, bbuf) {
            return None;
        }
        if in_blk + 8 > bs as usize {
            *byte_off = (blk_idx + 1) * bs;
            continue;
        }
        let e_ino = rd_u32(bbuf, in_blk);
        let rec_len = rd_u16(bbuf, in_blk + 4) as usize;
        let name_len = bbuf[in_blk + 6] as usize;
        let ftype = bbuf[in_blk + 7];
        if rec_len < 8 || in_blk + rec_len > bs as usize {
            *byte_off = (blk_idx + 1) * bs;
            continue;
        }
        if e_ino != 0 && name_len > 0 && in_blk + 8 + name_len <= in_blk + rec_len {
            let linux_reclen = (19 + name_len + 1 + 7) & !7;
            if written + linux_reclen > out.len() {
                break;
            }
            let d_type = match ftype {
                EXT2_FT_DIR => 4u8,
                EXT2_FT_SYMLINK => 10u8,
                _ => 8u8,
            };
            let dst = &mut out[written..written + linux_reclen];
            dst.fill(0);
            dst[0..8].copy_from_slice(&(e_ino as u64).to_le_bytes());
            dst[8..16].copy_from_slice(&((*byte_off as usize + rec_len) as u64).to_le_bytes());
            dst[16..18].copy_from_slice(&(linux_reclen as u16).to_le_bytes());
            dst[18] = d_type;
            dst[19..19 + name_len].copy_from_slice(&bbuf[in_blk + 8..in_blk + 8 + name_len]);
            written += linux_reclen;
        }
        *byte_off += rec_len as u32;
    }
    Some(written)
}

pub fn sync() -> bool {
    block::flush()
}
