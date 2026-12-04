// SPDX-License-Identifier: MIT
use crate::console::{get_byte_blocking, put_bytes, put_hex, put_str, put_u64};
use crate::elf::{
    copy_from_user, copy_to_user, load_elf, setup_user_stack, user_vaddr_to_phys,
    USER_STACK_BOTTOM, USER_STACK_GUARD, USER_STACK_TOP,
};
use crate::ext2;
use crate::hal::*;
use crate::mmu::{self, alloc_user_frame, free_user_frame, PAGE_SIZE, USER_BASE, USER_PAGES, USER_PTE_RW};
use crate::trap::{self, TrapFrame};

const PL031_RTCDR: u64 = 0x0901_0000;
static mut CONSOLE_LFLAG: u32 = 0;
static mut CONSOLE_ROWS_COLS: [u8; 8] = [0; 8];
static mut CLOCK_BOOT: (u64, u64) = (0, 0);

pub fn init_clock() {
    let seconds = u64::from(rd32(PL031_RTCDR));
    let counter = read_cntvct_el0();
    unsafe {
        CLOCK_BOOT = (seconds, counter);
        CONSOLE_LFLAG = 8; // ECHO
        CONSOLE_ROWS_COLS = [24, 0, 80, 0, 0, 0, 0, 0];
    }
}

const MAX_PROCS: usize = 10;
const MAX_FDS: usize = 16;
const MAX_PIPES: usize = 8;

const ENOENT: isize = -2;
const ESRCH: isize = -3;
const EINTR: isize = -4;
const EBADF: isize = -9;
const ECHILD: isize = -10;
const EAGAIN: isize = -11;
const ENOMEM: isize = -12;
const EFAULT: isize = -14;
const EEXIST: isize = -17;
const ENOTDIR: isize = -20;
const EISDIR: isize = -21;
const EINVAL: isize = -22;
const ENOTTY: isize = -25;
const EMFILE: isize = -24;
const EPIPE: isize = -32;
const ENOSYS: isize = -38;
const ENOTEMPTY: isize = -39;

const O_WRONLY: usize = 1;
const O_RDWR: usize = 2;
const O_CREAT: usize = 0o100;
const O_EXCL: usize = 0o200;
const O_TRUNC: usize = 0o1000;
const O_APPEND: usize = 0o2000;
const O_DIRECTORY: usize = 0o200000;
const AT_REMOVEDIR: usize = 0x200;
const AT_SYMLINK_NOFOLLOW: usize = 0x100;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FdKind {
    None,
    ConsoleIn,
    ConsoleOut,
    DevNull,
    ProcMeminfo,
    Ext2File,
    Ext2Dir,
    PipeRead,
    PipeWrite,
    Socket,
}

#[derive(Clone, Copy)]
struct FdEntry {
    kind: FdKind,
    ino: u32,
    offset: u32,
    readable: bool,
    writable: bool,
    append: bool,
    exclusive_lock: bool,
    object_id: usize,
}

impl FdEntry {
    const fn none() -> Self {
        Self {
            kind: FdKind::None,
            ino: 0,
            offset: 0,
            readable: false,
            writable: false,
            append: false,
            exclusive_lock: false,
            object_id: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct Pipe {
    active: bool,
    buf: [u8; 2048],
    r_pos: usize,
    w_pos: usize,
    len: usize,
    readers: u16,
    writers: u16,
}

impl Pipe {
    const fn empty() -> Self {
        Self {
            active: false,
            buf: [0; 2048],
            r_pos: 0,
            w_pos: 0,
            len: 0,
            readers: 0,
            writers: 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProcState {
    Unused,
    Runnable,
    Sleeping,
    WaitingChild,
    BlockedPipeRead,
    Zombie,
}

const TRAP_SIGNALS: [u64; 2] = [2, 15];
const SA_RESTORER: u64 = 0x0400_0000;

#[derive(Clone, Copy)]
struct SignalAction {
    handler: u64,
    restorer: u64,
}

impl SignalAction {
    const DEFAULT: Self = Self { handler: 0, restorer: 0 };
}

#[derive(Clone, Copy)]
pub struct Proc {
    state: ProcState,
    pid: u16,
    ppid: u16,
    exit_code: i32,
    termination_signal: i32,
    signal_actions: [SignalAction; 2],
    pending_signals: u8,
    signal_frame: Option<TrapFrame>,
    cwd_ino: u32,
    cwd_path: [u8; 256],
    cwd_len: usize,
    brk_base: u64,
    brk_cur: u64,
    mmap_next: u64,
    wake_at: u64,
    wait_pid: isize,
    wait_status_ptr: u64,
    blocked_pipe_id: usize,
    blocked_buf_vaddr: u64,
    blocked_len: usize,
    tf: TrapFrame,
    pages: [u64; USER_PAGES],
    fds: [FdEntry; MAX_FDS],
}

impl Proc {
    const fn zeroed() -> Self {
        Self {
            state: ProcState::Unused,
            pid: 0,
            ppid: 0,
            exit_code: 0,
            termination_signal: 0,
            signal_actions: [SignalAction::DEFAULT; 2],
            pending_signals: 0,
            signal_frame: None,
            cwd_ino: 0,
            cwd_path: [0; 256],
            cwd_len: 0,
            brk_base: 0,
            brk_cur: 0,
            mmap_next: 0,
            wake_at: 0,
            wait_pid: 0,
            wait_status_ptr: 0,
            blocked_pipe_id: 0,
            blocked_buf_vaddr: 0,
            blocked_len: 0,
            tf: TrapFrame::empty(),
            pages: [0; USER_PAGES],
            fds: [FdEntry::none(); MAX_FDS],
        }
    }

    const fn empty() -> Self {
        Self {
            state: ProcState::Unused,
            pid: 0,
            ppid: 0,
            exit_code: 0,
            termination_signal: 0,
            signal_actions: [SignalAction::DEFAULT; 2],
            pending_signals: 0,
            signal_frame: None,
            cwd_ino: 2,
            cwd_path: [0; 256],
            cwd_len: 1,
            brk_base: USER_BASE,
            brk_cur: USER_BASE,
            mmap_next: 0x0068_0000,
            wake_at: 0,
            wait_pid: -1,
            wait_status_ptr: 0,
            blocked_pipe_id: 0,
            blocked_buf_vaddr: 0,
            blocked_len: 0,
            tf: TrapFrame::empty(),
            pages: [0; USER_PAGES],
            fds: [FdEntry::none(); MAX_FDS],
        }
    }
}

static mut PROCS: [Proc; MAX_PROCS] = [Proc::zeroed(); MAX_PROCS];
static mut PIPES: [Pipe; MAX_PIPES] = [Pipe::empty(); MAX_PIPES];
static mut NEXT_PID: u16 = 0;
static mut NEXT_OPEN_ID: usize = 0;
static mut TOTAL_RAM_BYTES: u64 = 0;

pub fn set_total_ram(bytes: u64) {
    unsafe {
        TOTAL_RAM_BYTES = bytes;
    }
}

fn free_proc_pages(p: &mut Proc) {
    for slot in p.pages.iter_mut() {
        if *slot != 0 {
            free_user_frame(*slot & 0x0000_FFFF_FFFF_F000);
            *slot = 0;
        }
    }
}

fn close_fd(p: &mut Proc, fd: usize) -> isize {
    if fd >= MAX_FDS || p.fds[fd].kind == FdKind::None {
        return EBADF;
    }
    let ent = p.fds[fd];
    p.fds[fd] = FdEntry::none();
    unsafe {
        match ent.kind {
            FdKind::PipeRead => {
                let pipe = &mut PIPES[ent.object_id];
                pipe.readers = pipe.readers.saturating_sub(1);
                if pipe.readers == 0 && pipe.writers == 0 {
                    pipe.active = false;
                }
            }
            FdKind::PipeWrite => {
                let pipe = &mut PIPES[ent.object_id];
                pipe.writers = pipe.writers.saturating_sub(1);
                if pipe.readers == 0 && pipe.writers == 0 {
                    pipe.active = false;
                }
            }
            FdKind::Socket => crate::net::close(ent.object_id),
            _ => {}
        }
    }
    0
}

// Regular file descriptors carry the same open ID across fork and dup.
// Closing the final reference releases its lock without writing to disk.
fn flock(idx: usize, fd: usize, operation: u64) -> isize {
    const EXCLUSIVE_NONBLOCKING: u64 = 2 | 4;
    const UNLOCK: u64 = 8;
    if !matches!(operation, EXCLUSIVE_NONBLOCKING | UNLOCK) {
        return ENOSYS;
    }
    if fd >= MAX_FDS {
        return EBADF;
    }
    unsafe {
        let file = PROCS[idx].fds[fd];
        if file.kind != FdKind::Ext2File {
            return EBADF;
        }
        let lock = operation == EXCLUSIVE_NONBLOCKING;
        if lock && (0..MAX_PROCS).any(|p| PROCS[p].fds.iter().any(|other| {
            other.kind == FdKind::Ext2File && other.ino == file.ino
                && other.object_id != file.object_id && other.exclusive_lock
        })) {
            return EAGAIN;
        }
        for p in 0..MAX_PROCS {
            for entry in &mut PROCS[p].fds {
                if entry.kind == FdKind::Ext2File && entry.object_id == file.object_id {
                    entry.exclusive_lock = lock;
                }
            }
        }
    }
    0
}

fn read_user_cstr(pages: &[u64; USER_PAGES], vaddr: u64, out: &mut [u8]) -> Result<usize, isize> {
    if vaddr == 0 {
        return Err(EFAULT);
    }
    for i in 0..out.len() {
        let mut b = [0u8; 1];
        if !copy_from_user(pages, vaddr + i as u64, &mut b) {
            return Err(EFAULT);
        }
        if b[0] == 0 {
            return Ok(i);
        }
        out[i] = b[0];
    }
    Err(EINVAL)
}

fn executable(path: &[u8], cwd_ino: u32) -> Option<(u32, usize)> {
    let ino = ext2::resolve_path_at(cwd_ino, path, true)?;
    let inode = ext2::read_inode(ino)?;
    inode.is_reg().then_some((ino, inode.size() as usize))
}

pub fn spawn_init() -> bool {
    let Some((ino, size)) = executable(b"/sbin/init", 2) else {
        return false;
    };
    unsafe {
        let p = &mut PROCS[0];
        *p = Proc::empty();
        let Some(loaded) = load_elf(ino, size, &mut p.pages) else {
            free_proc_pages(p);
            return false;
        };
        let argv = [b"/sbin/init".as_slice()];
        let envp = [
            b"HOME=/root".as_slice(),
            b"PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".as_slice(),
            b"PS1=resolute# ".as_slice(),
            b"TERM=xterm".as_slice(),
        ];
        let Some(sp) = setup_user_stack(&mut p.pages, &loaded, &argv, &envp) else {
            free_proc_pages(p);
            return false;
        };
        p.state = ProcState::Runnable;
        p.pid = 1;
        p.ppid = 0;
        NEXT_PID = 2;
        p.cwd_ino = 2;
        p.cwd_path[0] = b'/';
        p.cwd_len = 1;
        p.brk_base = loaded.brk;
        p.brk_cur = loaded.brk;
        p.tf = TrapFrame::empty();
        p.tf.elr_el1 = loaded.entry;
        p.tf.sp_el0 = sp;
        p.tf.spsr_el1 = 0; // EL0t
        p.fds[0] = FdEntry { kind: FdKind::ConsoleIn, readable: true, ..FdEntry::none() };
        p.fds[1] = FdEntry { kind: FdKind::ConsoleOut, writable: true, ..FdEntry::none() };
        p.fds[2] = FdEntry { kind: FdKind::ConsoleOut, writable: true, ..FdEntry::none() };
    }
    true
}

fn alloc_unique_pid() -> u16 {
    unsafe {
        for _ in 0..65000 {
            let candidate = NEXT_PID.max(2);
            NEXT_PID = if candidate >= 32767 { 2 } else { candidate + 1 };
            let used = (0..MAX_PROCS).any(|i| PROCS[i].state != ProcState::Unused && PROCS[i].pid == candidate);
            if !used {
                return candidate;
            }
        }
        NEXT_PID = NEXT_PID.wrapping_add(1).max(2);
        NEXT_PID
    }
}

fn wake_blocked_pipe_readers() {
    unsafe {
        for idx in 0..MAX_PROCS {
            if PROCS[idx].state == ProcState::BlockedPipeRead {
                let pid_id = PROCS[idx].blocked_pipe_id;
                let pipe = &mut PIPES[pid_id];
                if pipe.len > 0 || pipe.writers == 0 {
                    let mut tmp = [0u8; 512];
                    let max_r = PROCS[idx].blocked_len.min(tmp.len()).min(pipe.len);
                    for i in 0..max_r {
                        tmp[i] = pipe.buf[(pipe.r_pos + i) % pipe.buf.len()];
                    }
                    pipe.r_pos = (pipe.r_pos + max_r) % pipe.buf.len();
                    pipe.len -= max_r;
                    let vaddr = PROCS[idx].blocked_buf_vaddr;
                    let ok = copy_to_user(&PROCS[idx].pages, vaddr, &tmp[..max_r]);
                    PROCS[idx].tf.x[0] = if ok { max_r as u64 } else { EFAULT as u64 };
                    PROCS[idx].state = ProcState::Runnable;
                }
            }
        }
    }
}

fn try_reap_child(parent_idx: usize) -> Option<(u16, i32, usize)> {
    unsafe {
        let ppid = PROCS[parent_idx].pid;
        let target = PROCS[parent_idx].wait_pid;
        for c in 0..MAX_PROCS {
            if PROCS[c].state == ProcState::Zombie && PROCS[c].ppid == ppid {
                if target == -1 || target == PROCS[c].pid as isize {
                    let cpid = PROCS[c].pid;
                    let st = if PROCS[c].termination_signal != 0 {
                        PROCS[c].termination_signal
                    } else {
                        (PROCS[c].exit_code & 0xff) << 8
                    };
                    return Some((cpid, st, c));
                }
            }
        }
    }
    None
}

fn wake_waiting_parents() {
    unsafe {
        for p in 0..MAX_PROCS {
            if PROCS[p].state == ProcState::WaitingChild {
                if let Some((cpid, st, cidx)) = try_reap_child(p) {
                    let ptr = PROCS[p].wait_status_ptr;
                    let ok = ptr == 0 || copy_to_user(&PROCS[p].pages, ptr, &st.to_le_bytes());
                    if ok {
                        PROCS[cidx].state = ProcState::Unused;
                    }
                    PROCS[p].tf.x[0] = if ok { cpid as u64 } else { EFAULT as u64 };
                    PROCS[p].state = ProcState::Runnable;
                }
            }
        }
    }
}

fn terminate_proc(idx: usize, code: i32) {
    unsafe {
        for fd in 0..MAX_FDS {
            let _ = close_fd(&mut PROCS[idx], fd);
        }
        free_proc_pages(&mut PROCS[idx]);
        if PROCS[idx].pid == 1 {
            put_str("\n[kernel] PID 1 exited (status ");
            put_u64(code as u64);
            put_str("). Syncing & powering off.\n");
            let _ = ext2::sync();
            psci_system_off();
        }
        PROCS[idx].exit_code = code;
        PROCS[idx].state = ProcState::Zombie;
        // Reparent children to PID 1
        let dead_pid = PROCS[idx].pid;
        for c in 0..MAX_PROCS {
            if PROCS[c].state != ProcState::Unused && PROCS[c].ppid == dead_pid {
                PROCS[c].ppid = 1;
            }
        }
    }
    wake_blocked_pipe_readers();
    wake_waiting_parents();
}

fn signal_action(idx: usize, signal: u64, new: u64, old: u64, sigset_size: u64) -> isize {
    let Some(slot) = TRAP_SIGNALS.iter().position(|&number| number == signal) else {
        return EINVAL;
    };
    if sigset_size != 8 {
        return EINVAL;
    }
    let p = unsafe { &mut PROCS[idx] };
    let previous = p.signal_actions[slot];
    let proposed = if new != 0 {
        let mut bytes = [0u8; 32];
        if !copy_from_user(&p.pages, new, &mut bytes) {
            return EFAULT;
        }
        let handler = u64::from_le_bytes(bytes[0..8].try_into().unwrap());
        let flags = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        let restorer = u64::from_le_bytes(bytes[16..24].try_into().unwrap());
        if handler > 1 && (flags & SA_RESTORER == 0 || restorer == 0) {
            return EINVAL;
        }
        Some(SignalAction { handler, restorer })
    } else {
        None
    };
    if old != 0 {
        let mut bytes = [0u8; 32];
        bytes[..8].copy_from_slice(&previous.handler.to_le_bytes());
        if previous.handler > 1 {
            bytes[8..16].copy_from_slice(&SA_RESTORER.to_le_bytes());
            bytes[16..24].copy_from_slice(&previous.restorer.to_le_bytes());
        }
        if !copy_to_user(&p.pages, old, &bytes) {
            return EFAULT;
        }
    }
    if let Some(action) = proposed {
        p.signal_actions[slot] = action;
        if action.handler == 1 {
            p.pending_signals &= !(1 << slot);
        }
    }
    0
}

fn send_signal(pid: i32, signal: u64) -> isize {
    if pid <= 0 || !matches!(signal, 0 | 2 | 9 | 15) {
        return EINVAL;
    }
    let Some(idx) = (0..MAX_PROCS).find(|&idx| unsafe {
        PROCS[idx].state != ProcState::Unused && i32::from(PROCS[idx].pid) == pid
    }) else {
        return ESRCH;
    };
    if signal == 0 || unsafe { PROCS[idx].state == ProcState::Zombie } {
        return 0;
    }
    let action = TRAP_SIGNALS.iter().position(|&number| number == signal);
    if let Some(slot) = action {
        let p = unsafe { &mut PROCS[idx] };
        match p.signal_actions[slot].handler {
            1 => return 0,
            0 => {}
            _ => {
                p.pending_signals |= 1 << slot;
                if p.state != ProcState::Runnable {
                    p.tf.x[0] = EINTR as u64;
                    p.state = ProcState::Runnable;
                }
                return 0;
            }
        }
    }
    unsafe { PROCS[idx].termination_signal = signal as i32 };
    terminate_proc(idx, 128 + signal as i32);
    0
}

fn prepare_signal(idx: usize) -> bool {
    let p = unsafe { &mut PROCS[idx] };
    if p.pending_signals == 0 || p.signal_frame.is_some() {
        return true;
    }
    let slot = p.pending_signals.trailing_zeros() as usize;
    let signal = TRAP_SIGNALS[slot];
    p.pending_signals &= !(1 << slot);
    let action = p.signal_actions[slot];
    match action.handler {
        0 => {
            p.termination_signal = signal as i32;
            terminate_proc(idx, 128 + signal as i32);
            false
        }
        1 => true,
        _ => {
            p.signal_frame = Some(p.tf);
            p.tf.x[0] = signal;
            p.tf.x[30] = action.restorer;
            p.tf.elr_el1 = action.handler;
            true
        }
    }
}

fn format_meminfo(out: &mut [u8]) -> usize {
    let total_kb = unsafe { TOTAL_RAM_BYTES } / 1024;
    let avail_kb = (mmu::free_frames_count() as u64) * 4;
    let mut pos = 0usize;
    let push = |out: &mut [u8], pos: &mut usize, s: &[u8]| {
        let n = s.len().min(out.len() - *pos);
        out[*pos..*pos + n].copy_from_slice(&s[..n]);
        *pos += n;
    };
    let push_num = |out: &mut [u8], pos: &mut usize, mut v: u64| {
        let mut b = [0u8; 20];
        let mut i = b.len();
        loop {
            i -= 1;
            b[i] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        push(out, pos, &b[i..]);
    };
    push(out, &mut pos, b"MemTotal:\t");
    push_num(out, &mut pos, total_kb);
    push(out, &mut pos, b" kB\nMemAvailable:\t");
    push_num(out, &mut pos, avail_kb);
    push(out, &mut pos, b" kB\n");
    pos
}

fn fill_aarch64_stat(ino: u32, inode: &ext2::Inode) -> [u8; 128] {
    let mut st = [0u8; 128];
    st[0..8].copy_from_slice(&1u64.to_le_bytes()); // st_dev
    st[8..16].copy_from_slice(&(ino as u64).to_le_bytes()); // st_ino
    st[16..20].copy_from_slice(&(inode.mode() as u32).to_le_bytes()); // st_mode
    st[20..24].copy_from_slice(&(inode.links_count() as u32).to_le_bytes()); // st_nlink
    st[48..56].copy_from_slice(&(inode.size() as i64).to_le_bytes()); // st_size
    st[56..60].copy_from_slice(&(ext2::info().block_size as i32).to_le_bytes()); // st_blksize
    st[64..72].copy_from_slice(&(inode.blocks_512() as i64).to_le_bytes()); // st_blocks
    st
}

fn resolve_dirfd_ino(p: &Proc, dirfd: isize, path: &[u8]) -> Result<u32, isize> {
    if !path.is_empty() && path[0] == b'/' {
        return Ok(2);
    }
    if dirfd == -100 {
        return Ok(p.cwd_ino);
    }
    let fd = dirfd as usize;
    if fd >= MAX_FDS || p.fds[fd].kind != FdKind::Ext2Dir {
        return Err(EBADF);
    }
    Ok(p.fds[fd].ino)
}

fn handle_syscall(idx: usize) {
    let (nr, a0, a1, a2, a3, a4, _a5) = unsafe {
        let tf = &PROCS[idx].tf;
        (tf.x[8], tf.x[0], tf.x[1], tf.x[2], tf.x[3], tf.x[4], tf.x[5])
    };

    let ret: isize = match nr {
        // getcwd(buf, size)
        17 => {
            let p = unsafe { &PROCS[idx] };
            let len = p.cwd_len + 1;
            if (a1 as usize) < len {
                EINVAL
            } else if !copy_to_user(&p.pages, a0, &p.cwd_path[..p.cwd_len])
                || !copy_to_user(&p.pages, a0 + p.cwd_len as u64, b"\0")
            {
                EFAULT
            } else {
                len as isize
            }
        }
        // dup3(oldfd, newfd, flags)
        24 => {
            let p = unsafe { &mut PROCS[idx] };
            let oldfd = a0 as usize;
            let newfd = a1 as usize;
            if oldfd >= MAX_FDS || newfd >= MAX_FDS || p.fds[oldfd].kind == FdKind::None {
                EBADF
            } else if oldfd == newfd {
                newfd as isize
            } else {
                let _ = close_fd(p, newfd);
                let ent = p.fds[oldfd];
                p.fds[newfd] = ent;
                unsafe {
                    match ent.kind {
                        FdKind::PipeRead => PIPES[ent.object_id].readers += 1,
                        FdKind::PipeWrite => PIPES[ent.object_id].writers += 1,
                        FdKind::Socket => crate::net::retain(ent.object_id),
                        _ => {}
                    }
                }
                newfd as isize
            }
        }
        // Console termios and window size.
        29 => {
            let p = unsafe { &PROCS[idx] };
            match p.fds.get(a0 as usize).map(|fd| fd.kind) {
                None | Some(FdKind::None) => EBADF,
                Some(FdKind::ConsoleIn | FdKind::ConsoleOut) => match a1 {
                    0x5401 => {
                        let mut termios = [0u8; 36];
                        termios[12..16].copy_from_slice(&unsafe { CONSOLE_LFLAG }.to_le_bytes());
                        termios[22] = 1; // VMIN
                        if copy_to_user(&p.pages, a2, &termios) { 0 } else { EFAULT }
                    }
                    0x5402..=0x5404 => {
                        let mut termios = [0u8; 36];
                        if copy_from_user(&p.pages, a2, &mut termios) {
                            unsafe {
                                CONSOLE_LFLAG = u32::from_le_bytes(termios[12..16].try_into().unwrap());
                            }
                            0
                        } else {
                            EFAULT
                        }
                    }
                    0x5413 => {
                        let size = unsafe { CONSOLE_ROWS_COLS };
                        if copy_to_user(&p.pages, a2, &size) { 0 } else { EFAULT }
                    }
                    0x5414 => {
                        let mut size = [0u8; 8];
                        if copy_from_user(&p.pages, a2, &mut size) {
                            unsafe { CONSOLE_ROWS_COLS = size };
                            0
                        } else {
                            EFAULT
                        }
                    }
                    _ => ENOTTY,
                },
                _ => ENOTTY,
            }
        }
        32 => flock(idx, a0 as usize, a1),
        // mkdirat(dirfd, path, mode)
        34 => {
            let p = unsafe { &PROCS[idx] };
            let mut pbuf = [0u8; 256];
            match read_user_cstr(&p.pages, a1, &mut pbuf) {
                Ok(n) => {
                    let path = &pbuf[..n];
                    match resolve_dirfd_ino(p, a0 as isize, path) {
                        Ok(base_ino) => {
                            if ext2::create_dir(base_ino, path, (a2 as u16) & 0o777) {
                                0
                            } else {
                                EEXIST
                            }
                        }
                        Err(e) => e,
                    }
                }
                Err(e) => e,
            }
        }
        // unlinkat(dirfd, path, flags)
        35 => {
            let p = unsafe { &PROCS[idx] };
            let mut pbuf = [0u8; 256];
            match read_user_cstr(&p.pages, a1, &mut pbuf) {
                Ok(n) => {
                    let path = &pbuf[..n];
                    let rmdir = (a2 as usize & AT_REMOVEDIR) != 0;
                    match resolve_dirfd_ino(p, a0 as isize, path) {
                        Ok(base_ino) => {
                            if ext2::unlink_path(base_ino, path, rmdir) {
                                0
                            } else {
                                if rmdir { ENOTEMPTY } else { ENOENT }
                            }
                        }
                        Err(e) => e,
                    }
                }
                Err(e) => e,
            }
        }
        // symlinkat(target, newdirfd, linkpath)
        36 => {
            let p = unsafe { &PROCS[idx] };
            let mut tbuf = [0u8; 256];
            let mut lbuf = [0u8; 256];
            match (
                read_user_cstr(&p.pages, a0, &mut tbuf),
                read_user_cstr(&p.pages, a2, &mut lbuf),
            ) {
                (Ok(tn), Ok(ln)) => match resolve_dirfd_ino(p, a1 as isize, &lbuf[..ln]) {
                    Ok(base_ino) => {
                        if ext2::create_symlink(base_ino, &lbuf[..ln], &tbuf[..tn]) {
                            0
                        } else {
                            EEXIST
                        }
                    }
                    Err(e) => e,
                },
                (Err(e), _) | (_, Err(e)) => e,
            }
        }
        // chdir(path)
        // statfs(path, buffer)
        43 => {
            let p = unsafe { &PROCS[idx] };
            let mut path = [0u8; 256];
            match read_user_cstr(&p.pages, a0, &mut path) {
                Err(error) => error,
                Ok(len) if ext2::resolve_path_at(p.cwd_ino, &path[..len], true).is_none() => ENOENT,
                Ok(_) => {
                    if let Some(stats) = ext2::fs_stat() {
                        // The Linux arm64 layout has native 64-bit words and a packed fsid.
                        let bytes = unsafe { core::slice::from_raw_parts(stats.as_ptr().cast::<u8>(), 120) };
                        if copy_to_user(&p.pages, a1, bytes) { 0 } else { EFAULT }
                    } else {
                        -5
                    }
                }
            }
        }
        49 => {
            let p = unsafe { &mut PROCS[idx] };
            let mut pbuf = [0u8; 256];
            match read_user_cstr(&p.pages, a0, &mut pbuf) {
                Ok(n) => {
                    let path = &pbuf[..n];
                    if let Some(ino) = ext2::resolve_path_at(p.cwd_ino, path, true) {
                        if let Some(inode) = ext2::read_inode(ino) {
                            if inode.is_dir() {
                                p.cwd_ino = ino;
                                if path == b"/" {
                                    p.cwd_path[0] = b'/';
                                    p.cwd_len = 1;
                                } else if path.starts_with(b"/") {
                                    let len = path.len().min(p.cwd_path.len());
                                    p.cwd_path[..len].copy_from_slice(&path[..len]);
                                    p.cwd_len = len;
                                }
                                0
                            } else {
                                ENOTDIR
                            }
                        } else {
                            ENOENT
                        }
                    } else {
                        ENOENT
                    }
                }
                Err(e) => e,
            }
        }
        // fchmodat
        53 => {
            let p = unsafe { &PROCS[idx] };
            let mut path_buf = [0; 256];
            read_user_cstr(&p.pages, a1, &mut path_buf).and_then(|n| {
                let path = &path_buf[..n];
                let base = resolve_dirfd_ino(p, a0 as isize, path)?;
                let ino = ext2::resolve_path_at(base, path, true).ok_or(ENOENT)?;
                let mut inode = ext2::read_inode(ino).ok_or(ENOENT)?;
                inode.set_mode((inode.mode() & !0o7777) | (a2 as u16 & 0o7777));
                if ext2::write_inode(ino, &inode) { Ok(0) } else { Err(-5) }
            }).unwrap_or_else(|error| error)
        }
        // openat(dirfd, path, flags, mode)
        56 => {
            let p = unsafe { &mut PROCS[idx] };
            let mut pbuf = [0u8; 256];
            match read_user_cstr(&p.pages, a1, &mut pbuf) {
                Ok(n) => {
                    let path = &pbuf[..n];
                    let flags = a2 as usize;
                    let mode = (a3 as u16) & 0o777;
                    let free_fd = (0..MAX_FDS).find(|&f| p.fds[f].kind == FdKind::None);
                    if let Some(fd) = free_fd {
                        if path == b"/proc/meminfo" {
                            p.fds[fd] = FdEntry { kind: FdKind::ProcMeminfo, readable: true, ..FdEntry::none() };
                            fd as isize
                        } else if path == b"/dev/null" {
                            p.fds[fd] = FdEntry { kind: FdKind::DevNull, readable: true, writable: true, ..FdEntry::none() };
                            fd as isize
                        } else if let Ok(base_ino) = resolve_dirfd_ino(p, a0 as isize, path) {
                            let existing = ext2::resolve_path_at(base_ino, path, true);
                            let ino_opt = match existing {
                                Some(ino) => {
                                    if (flags & (O_CREAT | O_EXCL)) == (O_CREAT | O_EXCL) {
                                        Err(EEXIST)
                                    } else {
                                        Ok(ino)
                                    }
                                }
                                None => {
                                    if (flags & O_CREAT) != 0 {
                                        ext2::create_regular(base_ino, path, if mode == 0 { 0o644 } else { mode })
                                            .ok_or(ENOENT)
                                    } else {
                                        Err(ENOENT)
                                    }
                                }
                            };
                            match ino_opt {
                                Ok(ino) => {
                                    if let Some(inode) = ext2::read_inode(ino) {
                                        let acc = flags & 3;
                                        let readable = acc != O_WRONLY;
                                        let writable = acc == O_WRONLY || acc == O_RDWR;
                                        if inode.is_dir() {
                                            if writable {
                                                EISDIR
                                            } else {
                                                p.fds[fd] = FdEntry { kind: FdKind::Ext2Dir, ino, readable: true, ..FdEntry::none() };
                                                fd as isize
                                            }
                                        } else if (flags & O_DIRECTORY) != 0 {
                                            ENOTDIR
                                        } else {
                                            if writable && (flags & O_TRUNC) != 0 {
                                                ext2::truncate_inode(ino);
                                            }
                                            let append = (flags & O_APPEND) != 0;
                                            let start_off = if append {
                                                ext2::read_inode(ino).map_or(0, |i| i.size())
                                            } else {
                                                0
                                            };
                                            let id = unsafe {
                                                NEXT_OPEN_ID = NEXT_OPEN_ID.wrapping_add(1).max(1);
                                                NEXT_OPEN_ID
                                            };
                                            p.fds[fd] = FdEntry {
                                                kind: FdKind::Ext2File,
                                                ino,
                                                offset: start_off,
                                                readable,
                                                writable,
                                                append,
                                                exclusive_lock: false,
                                                object_id: id,
                                            };
                                            fd as isize
                                        }
                                    } else {
                                        ENOENT
                                    }
                                }
                                Err(e) => e,
                            }
                        } else {
                            EBADF
                        }
                    } else {
                        EMFILE
                    }
                }
                Err(e) => e,
            }
        }
        // close(fd)
        57 => {
            let rc = close_fd(unsafe { &mut PROCS[idx] }, a0 as usize);
            wake_blocked_pipe_readers();
            rc
        }
        // pipe2(fds_ptr, flags)
        59 => {
            let p = unsafe { &mut PROCS[idx] };
            let rfd = (0..MAX_FDS).find(|&f| p.fds[f].kind == FdKind::None);
            let wfd = rfd.and_then(|r| ((r + 1)..MAX_FDS).find(|&f| p.fds[f].kind == FdKind::None));
            let pid_slot = unsafe { (0..MAX_PIPES).find(|&i| !PIPES[i].active) };
            if let (Some(r), Some(w), Some(pid_id)) = (rfd, wfd, pid_slot) {
                unsafe {
                    PIPES[pid_id] = Pipe {
                        active: true,
                        buf: [0; 2048],
                        r_pos: 0,
                        w_pos: 0,
                        len: 0,
                        readers: 1,
                        writers: 1,
                    };
                }
                p.fds[r] = FdEntry { kind: FdKind::PipeRead, readable: true, object_id: pid_id, ..FdEntry::none() };
                p.fds[w] = FdEntry { kind: FdKind::PipeWrite, writable: true, object_id: pid_id, ..FdEntry::none() };
                let pair = [r as i32, w as i32];
                let mut raw = [0u8; 8];
                raw[0..4].copy_from_slice(&pair[0].to_le_bytes());
                raw[4..8].copy_from_slice(&pair[1].to_le_bytes());
                if copy_to_user(&p.pages, a0, &raw) {
                    0
                } else {
                    let _ = close_fd(p, r);
                    let _ = close_fd(p, w);
                    EFAULT
                }
            } else {
                EMFILE
            }
        }
        // getdents64(fd, dirp, count)
        61 => {
            let p = unsafe { &mut PROCS[idx] };
            let fd = a0 as usize;
            if fd >= MAX_FDS || p.fds[fd].kind != FdKind::Ext2Dir {
                EBADF
            } else {
                let mut kbuf = [0u8; 1024];
                let want = (a2 as usize).min(kbuf.len());
                let mut off = p.fds[fd].offset;
                if let Some(n) = ext2::getdents64(p.fds[fd].ino, &mut off, &mut kbuf[..want]) {
                    p.fds[fd].offset = off;
                    if copy_to_user(&p.pages, a1, &kbuf[..n]) {
                        n as isize
                    } else {
                        EFAULT
                    }
                } else {
                    EINVAL
                }
            }
        }
        // lseek(fd, offset, whence)
        62 => {
            let p = unsafe { &mut PROCS[idx] };
            let fd = a0 as usize;
            if fd >= MAX_FDS || p.fds[fd].kind != FdKind::Ext2File {
                EBADF
            } else if let Some(inode) = ext2::read_inode(p.fds[fd].ino) {
                let cur = p.fds[fd].offset as i64;
                let sz = inode.size() as i64;
                let off = a1 as i64;
                let next = match a2 {
                    0 => Some(off),
                    1 => cur.checked_add(off),
                    2 => sz.checked_add(off),
                    _ => None,
                };
                match next {
                    Some(n) if n >= 0 && n <= i32::MAX as i64 => {
                        p.fds[fd].offset = n as u32;
                        n as isize
                    }
                    _ => EINVAL,
                }
            } else {
                EBADF
            }
        }
        // read(fd, buf, count)
        63 => {
            let fd = a0 as usize;
            let count = a2 as usize;
            let p = unsafe { &mut PROCS[idx] };
            if fd >= MAX_FDS {
                EBADF
            } else {
                match p.fds[fd].kind {
                    FdKind::ConsoleIn => {
                        if count == 0 {
                            0
                        } else {
                            let mut ch = get_byte_blocking();
                            if ch == b'\r' {
                                ch = b'\n';
                            }
                            if unsafe { CONSOLE_LFLAG } & 8 != 0 {
                                if ch == 8 || ch == 127 {
                                    put_bytes(b"\x08 \x08");
                                } else if ch == b'\n' || (ch >= 32 && ch < 127) {
                                    put_bytes(&[ch]);
                                }
                            }
                            if copy_to_user(&p.pages, a1, &[ch]) {
                                1
                            } else {
                                EFAULT
                            }
                        }
                    }
                    FdKind::ProcMeminfo => {
                        let mut mbuf = [0u8; 256];
                        let total = format_meminfo(&mut mbuf);
                        let off = p.fds[fd].offset as usize;
                        if off >= total {
                            0
                        } else {
                            let n = count.min(total - off);
                            if copy_to_user(&p.pages, a1, &mbuf[off..off + n]) {
                                p.fds[fd].offset += n as u32;
                                n as isize
                            } else {
                                EFAULT
                            }
                        }
                    }
                    FdKind::Socket => {
                        let mut buf = [0u8; 2048];
                        let len = count.min(buf.len());
                        match crate::net::read(p.fds[fd].object_id, &mut buf[..len]) {
                            Ok(n) if copy_to_user(&p.pages, a1, &buf[..n]) => n as isize,
                            Ok(_) => EFAULT,
                            Err(errno) => errno,
                        }
                    }
                    FdKind::DevNull => 0,
                    FdKind::Ext2File if p.fds[fd].readable => {
                        let mut kbuf = [0u8; 4096];
                        let want = count.min(kbuf.len());
                        match ext2::read_file(p.fds[fd].ino, p.fds[fd].offset, &mut kbuf[..want]) {
                            Some(n) => {
                                if copy_to_user(&p.pages, a1, &kbuf[..n]) {
                                    p.fds[fd].offset += n as u32;
                                    n as isize
                                } else {
                                    EFAULT
                                }
                            }
                            None => EINVAL,
                        }
                    }
                    FdKind::PipeRead => {
                        let pipe_id = p.fds[fd].object_id;
                        let pipe = unsafe { &mut PIPES[pipe_id] };
                        if pipe.len == 0 && pipe.writers > 0 {
                            // Verify buffer is writable before blocking
                            if count > 0 && user_vaddr_to_phys(&p.pages, a1, true).is_none() {
                                EFAULT
                            } else {
                                p.state = ProcState::BlockedPipeRead;
                                p.blocked_pipe_id = pipe_id;
                                p.blocked_buf_vaddr = a1;
                                p.blocked_len = count;
                                return;
                            }
                        } else {
                            let mut tmp = [0u8; 512];
                            let n = count.min(tmp.len()).min(pipe.len);
                            for i in 0..n {
                                tmp[i] = pipe.buf[(pipe.r_pos + i) % pipe.buf.len()];
                            }
                            pipe.r_pos = (pipe.r_pos + n) % pipe.buf.len();
                            pipe.len -= n;
                            if copy_to_user(&p.pages, a1, &tmp[..n]) {
                                n as isize
                            } else {
                                EFAULT
                            }
                        }
                    }
                    _ => EBADF,
                }
            }
        }
        // write(fd, buf, count)
        64 => {
            let fd = a0 as usize;
            let count = a2 as usize;
            let p = unsafe { &mut PROCS[idx] };
            if fd >= MAX_FDS {
                EBADF
            } else {
                let mut kbuf = [0u8; 2048];
                let chunk = count.min(kbuf.len());
                if chunk > 0 && !copy_from_user(&p.pages, a1, &mut kbuf[..chunk]) {
                    EFAULT
                } else {
                    match p.fds[fd].kind {
                        FdKind::ConsoleOut | FdKind::DevNull => {
                            if p.fds[fd].kind == FdKind::ConsoleOut {
                                put_bytes(&kbuf[..chunk]);
                            }
                            chunk as isize
                        }
                        FdKind::Socket => crate::net::write(p.fds[fd].object_id, &kbuf[..chunk])
                            .map_or_else(|errno| errno, |n| n as isize),
                        FdKind::Ext2File if p.fds[fd].writable => {
                            if p.fds[fd].append {
                                if let Some(inode) = ext2::read_inode(p.fds[fd].ino) {
                                    p.fds[fd].offset = inode.size();
                                }
                            }
                            match ext2::write_file(p.fds[fd].ino, p.fds[fd].offset, &kbuf[..chunk]) {
                                Some(n) => {
                                    p.fds[fd].offset += n as u32;
                                    n as isize
                                }
                                None => EINVAL,
                            }
                        }
                        FdKind::PipeWrite => {
                            let pipe_id = p.fds[fd].object_id;
                            let pipe = unsafe { &mut PIPES[pipe_id] };
                            if pipe.readers == 0 {
                                EPIPE
                            } else {
                                let space = pipe.buf.len() - pipe.len;
                                if chunk > 0 && space == 0 {
                                    EAGAIN
                                } else {
                                    let n = chunk.min(space);
                                    for i in 0..n {
                                        pipe.buf[(pipe.w_pos + i) % pipe.buf.len()] = kbuf[i];
                                    }
                                    pipe.w_pos = (pipe.w_pos + n) % pipe.buf.len();
                                    pipe.len += n;
                                    wake_blocked_pipe_readers();
                                    n as isize
                                }
                            }
                        }
                        _ => EBADF,
                    }
                }
            }
        }
        // readlinkat(dirfd, path, buf, size)
        78 => {
            let p = unsafe { &PROCS[idx] };
            let mut path = [0u8; 256];
            match read_user_cstr(&p.pages, a1, &mut path) {
                Err(error) => error,
                Ok(_) if a3 == 0 => EINVAL,
                Ok(len) => {
                    let path = &path[..len];
                    let entry = resolve_dirfd_ino(p, a0 as isize, path)
                        .and_then(|cwd| ext2::resolve_path_at(cwd, path, false).ok_or(ENOENT))
                        .and_then(|ino| {
                            let inode = ext2::read_inode(ino).ok_or(ENOENT)?;
                            if inode.is_symlink() { Ok(ino) } else { Err(EINVAL) }
                        });
                    match entry {
                        Ok(ino) => {
                            let mut target = [0u8; 4096];
                            let len = (a3 as usize).min(target.len());
                            match ext2::read_file(ino, 0, &mut target[..len]) {
                                Some(n) if copy_to_user(&p.pages, a2, &target[..n]) => n as isize,
                                Some(_) => EFAULT,
                                None => -5,
                            }
                        }
                        Err(error) => error,
                    }
                }
            }
        }
        // newfstatat(dirfd, path, statbuf, flags)
        79 => {
            let p = unsafe { &PROCS[idx] };
            let mut pbuf = [0u8; 256];
            match read_user_cstr(&p.pages, a1, &mut pbuf) {
                Ok(n) => {
                    let path = &pbuf[..n];
                    let follow = (a3 as usize & AT_SYMLINK_NOFOLLOW) == 0;
                    if let Ok(base_ino) = resolve_dirfd_ino(p, a0 as isize, path) {
                        if let Some(ino) = ext2::resolve_path_at(base_ino, path, follow) {
                            if let Some(inode) = ext2::read_inode(ino) {
                                let st = fill_aarch64_stat(ino, &inode);
                                if copy_to_user(&p.pages, a2, &st) { 0 } else { EFAULT }
                            } else {
                                ENOENT
                            }
                        } else {
                            ENOENT
                        }
                    } else {
                        EBADF
                    }
                }
                Err(e) => e,
            }
        }
        // fstat(fd, statbuf)
        80 => {
            let p = unsafe { &PROCS[idx] };
            let fd = a0 as usize;
            if fd >= MAX_FDS || p.fds[fd].kind == FdKind::None {
                EBADF
            } else if let Some(inode) = ext2::read_inode(p.fds[fd].ino) {
                let st = fill_aarch64_stat(p.fds[fd].ino, &inode);
                if copy_to_user(&p.pages, a1, &st) { 0 } else { EFAULT }
            } else {
                let mut st = [0u8; 128];
                st[16..20].copy_from_slice(&0o020666u32.to_le_bytes());
                if copy_to_user(&p.pages, a1, &st) { 0 } else { EFAULT }
            }
        }
        // sync / fsync
        81 | 82 => {
            if ext2::sync() { 0 } else { -5 }
        }
        // exit / exit_group
        93 | 94 => {
            terminate_proc(idx, a0 as i32);
            return;
        }
        // set_tid_address
        96 => unsafe { PROCS[idx].pid as isize },
        // nanosleep
        101 => {
            let p = unsafe { &mut PROCS[idx] };
            let mut ts = [0u8; 16];
            if !copy_from_user(&p.pages, a0, &mut ts) {
                EFAULT
            } else {
                let seconds = u64::from_le_bytes(ts[..8].try_into().unwrap());
                let nanos = u64::from_le_bytes(ts[8..].try_into().unwrap());
                let hz = read_cntfrq_el0().max(1);
                if seconds > i64::MAX as u64 / hz || nanos >= 1_000_000_000 {
                    EINVAL
                } else {
                    let ticks = seconds * hz + (nanos * hz).div_ceil(1_000_000_000);
                    p.wake_at = read_cntvct_el0().wrapping_add(ticks);
                    p.state = ProcState::Sleeping;
                    0
                }
            }
        }
        // clock_gettime
        113 => {
            let p = unsafe { &PROCS[idx] };
            let (epoch, boot) = unsafe { CLOCK_BOOT };
            let ticks = read_cntvct_el0().wrapping_sub(boot);
            let hz = read_cntfrq_el0().max(1);
            let seconds = match a0 {
                0 | 5 => Some(epoch + ticks / hz), // REALTIME, REALTIME_COARSE
                1 | 4 | 6 | 7 => Some(ticks / hz), // MONOTONIC and related clocks
                _ => None,
            };
            if let Some(seconds) = seconds {
                let nanos = (ticks % hz) * 1_000_000_000 / hz;
                let mut ts = [0u8; 16];
                ts[..8].copy_from_slice(&seconds.to_le_bytes());
                ts[8..].copy_from_slice(&nanos.to_le_bytes());
                if copy_to_user(&p.pages, a1, &ts) { 0 } else { EFAULT }
            } else {
                EINVAL
            }
        }
        // kill
        129 => send_signal(a0 as i32, a1),
        // rt_sigaction
        134 => signal_action(idx, a0, a1, a2, a3),
        // rt_sigreturn
        139 => {
            let p = unsafe { &mut PROCS[idx] };
            if let Some(frame) = p.signal_frame.take() {
                p.tf = frame;
                return;
            }
            EINVAL
        }
        // reboot
        142 => {
            if a0 == 0xfee1_dead
                && matches!(a1, 0x2812_1969 | 0x0512_1996 | 0x1604_1998 | 0x2011_2000)
            {
                let _ = ext2::sync();
                put_str("\nSyncing virtual disk. Powering off.\n");
                psci_system_off();
            } else {
                EINVAL
            }
        }
        // setsid
        157 => unsafe { PROCS[idx].pid as isize },
        // uname(buf)
        160 => {
            let p = unsafe { &PROCS[idx] };
            let mut u = [0u8; 390];
            let write_f = |buf: &mut [u8], slot: usize, val: &[u8]| {
                let off = slot * 65;
                let n = val.len().min(64);
                buf[off..off + n].copy_from_slice(&val[..n]);
            };
            write_f(&mut u, 0, b"Linux");
            write_f(&mut u, 1, b"resolute-arm64");
            write_f(&mut u, 2, b"7.0.0-resolute-rust");
            write_f(&mut u, 3, b"#1 SMP Resolute Rust ARM64 v0.2");
            write_f(&mut u, 4, b"aarch64");
            write_f(&mut u, 5, b"(none)");
            if copy_to_user(&p.pages, a0, &u) { 0 } else { EFAULT }
        }
        // getpid / getppid / getuid / geteuid
        172 => unsafe { PROCS[idx].pid as isize },
        173 => unsafe { PROCS[idx].ppid as isize },
        174 | 175 => 0,
        // brk(addr)
        214 => {
            let p = unsafe { &mut PROCS[idx] };
            if a0 == 0 || a0 < p.brk_base || a0 >= 0x0068_0000 {
                p.brk_cur as isize
            } else if a0 < p.brk_cur {
                let new_end = ((a0 - USER_BASE) as usize).div_ceil(PAGE_SIZE);
                let old_end = ((p.brk_cur - USER_BASE) as usize).div_ceil(PAGE_SIZE);
                for pg in new_end..old_end {
                    if p.pages[pg] != 0 {
                        free_user_frame(p.pages[pg] & 0x0000_FFFF_FFFF_F000);
                        p.pages[pg] = 0;
                    }
                }
                p.brk_cur = a0;
                mmu::activate_user_pages(&p.pages);
                p.brk_cur as isize
            } else {
                let old_end = ((p.brk_cur - USER_BASE) as usize).div_ceil(PAGE_SIZE);
                let new_end = ((a0 - USER_BASE) as usize).div_ceil(PAGE_SIZE);
                let mut oom = false;
                let mut alloc_to = old_end;
                for pg in old_end..new_end {
                    if p.pages[pg] == 0 {
                        if let Some(pa) = alloc_user_frame() {
                            p.pages[pg] = pa | USER_PTE_RW;
                            alloc_to = pg + 1;
                        } else {
                            oom = true;
                            break;
                        }
                    }
                }
                if oom {
                    for pg in old_end..alloc_to {
                        if p.pages[pg] != 0 {
                            free_user_frame(p.pages[pg] & 0x0000_FFFF_FFFF_F000);
                            p.pages[pg] = 0;
                        }
                    }
                } else {
                    p.brk_cur = a0;
                    mmu::activate_user_pages(&p.pages);
                }
                p.brk_cur as isize
            }
        }
        // munmap(addr, len)
        215 => {
            let p = unsafe { &mut PROCS[idx] };
            let start = a0;
            let pages_len = (a1 as usize).div_ceil(PAGE_SIZE);
            if start < 0x0068_0000 || (start & (PAGE_SIZE as u64 - 1)) != 0 || pages_len == 0 {
                EINVAL
            } else {
                let start_pg = ((start - USER_BASE) as usize) / PAGE_SIZE;
                let max_pg = ((USER_STACK_GUARD - USER_BASE) as usize) / PAGE_SIZE;
                if start_pg + pages_len > max_pg {
                    EINVAL
                } else {
                    for pg in start_pg..start_pg + pages_len {
                        if p.pages[pg] != 0 {
                            free_user_frame(p.pages[pg] & 0x0000_FFFF_FFFF_F000);
                            p.pages[pg] = 0;
                        }
                    }
                    mmu::activate_user_pages(&p.pages);
                    0
                }
            }
        }
        // socket, connect and setsockopt for the guest's IPv4 clients.
        198 => {
            let p = unsafe { &mut PROCS[idx] };
            if let Some(fd) = p.fds.iter().position(|f| f.kind == FdKind::None) {
                match crate::net::socket(a0, a1, a2) {
                    Ok(id) => {
                        p.fds[fd] = FdEntry { kind: FdKind::Socket, object_id: id, ..FdEntry::none() };
                        fd as isize
                    }
                    Err(errno) => errno,
                }
            } else {
                EMFILE
            }
        }
        203 | 208 => {
            let p = unsafe { &PROCS[idx] };
            let fd = a0 as usize;
            if fd >= MAX_FDS || p.fds[fd].kind == FdKind::None {
                EBADF
            } else if p.fds[fd].kind != FdKind::Socket {
                -88 // ENOTSOCK
            } else {
                let (pointer, length) = if nr == 203 { (a1, a2) } else { (a3, a4) };
                let mut arg = [0u8; 16];
                if length < arg.len() as u64 {
                    EINVAL
                } else if !copy_from_user(&p.pages, pointer, &mut arg) {
                    EFAULT
                } else if nr == 203 {
                    crate::net::connect(p.fds[fd].object_id, &arg)
                } else {
                    crate::net::set_timeout(p.fds[fd].object_id, a1, a2, &arg)
                }
            }
        }
        // clone(flags, stack, ...) -> fork
        220 => {
            let child_slot = unsafe { (0..MAX_PROCS).find(|&i| PROCS[i].state == ProcState::Unused) };
            let Some(cidx) = child_slot else {
                unsafe { PROCS[idx].tf.x[0] = EAGAIN as u64; }
                return;
            };
            unsafe {
                let parent = &PROCS[idx];
                let mut child = Proc::empty();
                child.pid = alloc_unique_pid();
                child.ppid = parent.pid;
                child.cwd_ino = parent.cwd_ino;
                child.cwd_path = parent.cwd_path;
                child.cwd_len = parent.cwd_len;
                child.brk_base = parent.brk_base;
                child.brk_cur = parent.brk_cur;
                child.mmap_next = parent.mmap_next;
                child.signal_actions = parent.signal_actions;
                child.signal_frame = parent.signal_frame;
                child.tf = parent.tf;
                child.tf.x[0] = 0; // Child returns 0
                if a1 != 0 {
                    child.tf.sp_el0 = a1;
                }
                for pg in 0..USER_PAGES {
                    if parent.pages[pg] != 0 {
                        let Some(new_pa) = alloc_user_frame() else {
                            free_proc_pages(&mut child);
                            PROCS[idx].tf.x[0] = ENOMEM as u64;
                            return;
                        };
                        let old_pa = parent.pages[pg] & 0x0000_FFFF_FFFF_F000;
                        let perm = parent.pages[pg] & !0x0000_FFFF_FFFF_F000;
                        core::ptr::copy_nonoverlapping(old_pa as *const u8, new_pa as *mut u8, PAGE_SIZE);
                        child.pages[pg] = new_pa | perm;
                    }
                }
                mmu::sync_user_code(&child.pages);
                for fd in 0..MAX_FDS {
                    child.fds[fd] = parent.fds[fd];
                    match child.fds[fd].kind {
                        FdKind::PipeRead => PIPES[child.fds[fd].object_id].readers += 1,
                        FdKind::PipeWrite => PIPES[child.fds[fd].object_id].writers += 1,
                        FdKind::Socket => crate::net::retain(child.fds[fd].object_id),
                        _ => {}
                    }
                }
                child.state = ProcState::Runnable;
                let cpid = child.pid;
                PROCS[cidx] = child;
                PROCS[idx].tf.x[0] = cpid as u64;
            }
            return;
        }
        // execve(path, argv, envp)
        221 => {
            let p = unsafe { &mut PROCS[idx] };
            let mut path_buf = [0u8; 256];
            let Ok(plen) = read_user_cstr(&p.pages, a0, &mut path_buf) else {
                unsafe { PROCS[idx].tf.x[0] = EFAULT as u64; }
                return;
            };
            let Some((ino, size)) = executable(&path_buf[..plen], p.cwd_ino) else {
                unsafe { PROCS[idx].tf.x[0] = ENOENT as u64; }
                return;
            };

            let mut str_arena = [0u8; 2048];
            let mut arena_used = 0usize;
            let mut argv_lens = [(0usize, 0usize); 16];
            let mut narg = 0usize;
            if a1 != 0 {
                while narg < 16 {
                    let mut ptr_bytes = [0u8; 8];
                    if !copy_from_user(&p.pages, a1 + (narg * 8) as u64, &mut ptr_bytes) {
                        unsafe { PROCS[idx].tf.x[0] = EFAULT as u64; }
                        return;
                    }
                    let uptr = u64::from_le_bytes(ptr_bytes);
                    if uptr == 0 {
                        break;
                    }
                    match read_user_cstr(&p.pages, uptr, &mut str_arena[arena_used..]) {
                        Ok(len) => {
                            argv_lens[narg] = (arena_used, len);
                            arena_used += len;
                            narg += 1;
                        }
                        Err(e) => {
                            unsafe { PROCS[idx].tf.x[0] = e as u64; }
                            return;
                        }
                    }
                }
            }
            let mut envp_lens = [(0usize, 0usize); 16];
            let mut nenv = 0usize;
            if a2 != 0 {
                while nenv < 16 {
                    let mut ptr_bytes = [0u8; 8];
                    if !copy_from_user(&p.pages, a2 + (nenv * 8) as u64, &mut ptr_bytes) {
                        unsafe { PROCS[idx].tf.x[0] = EFAULT as u64; }
                        return;
                    }
                    let uptr = u64::from_le_bytes(ptr_bytes);
                    if uptr == 0 {
                        break;
                    }
                    match read_user_cstr(&p.pages, uptr, &mut str_arena[arena_used..]) {
                        Ok(len) => {
                            envp_lens[nenv] = (arena_used, len);
                            arena_used += len;
                            nenv += 1;
                        }
                        Err(e) => {
                            unsafe { PROCS[idx].tf.x[0] = e as u64; }
                            return;
                        }
                    }
                }
            }

            let mut new_pages = [0u64; USER_PAGES];
            let Some(loaded) = load_elf(ino, size, &mut new_pages) else {
                for slot in new_pages.iter() {
                    if *slot != 0 {
                        free_user_frame(*slot & 0x0000_FFFF_FFFF_F000);
                    }
                }
                unsafe { PROCS[idx].tf.x[0] = EINVAL as u64; }
                return;
            };
            let mut argv_slices: [&[u8]; 16] = [b""; 16];
            for i in 0..narg {
                let (s, l) = argv_lens[i];
                argv_slices[i] = &str_arena[s..s + l];
            }
            let mut envp_slices: [&[u8]; 16] = [b""; 16];
            for i in 0..nenv {
                let (s, l) = envp_lens[i];
                envp_slices[i] = &str_arena[s..s + l];
            }
            let Some(sp) = setup_user_stack(&mut new_pages, &loaded, &argv_slices[..narg], &envp_slices[..nenv]) else {
                for slot in new_pages.iter() {
                    if *slot != 0 {
                        free_user_frame(*slot & 0x0000_FFFF_FFFF_F000);
                    }
                }
                unsafe { PROCS[idx].tf.x[0] = ENOMEM as u64; }
                return;
            };

            free_proc_pages(p);
            p.pages = new_pages;
            p.brk_base = loaded.brk;
            p.brk_cur = loaded.brk;
            p.mmap_next = 0x0068_0000;
            p.signal_frame = None;
            for action in &mut p.signal_actions {
                if action.handler > 1 {
                    *action = SignalAction::DEFAULT;
                }
            }
            p.tf = TrapFrame::empty();
            p.tf.elr_el1 = loaded.entry;
            p.tf.sp_el0 = sp;
            p.tf.spsr_el1 = 0;
            mmu::activate_user_pages(&p.pages);
            return;
        }
        // mmap(addr, len, prot, flags, fd, off)
        222 => {
            let p = unsafe { &mut PROCS[idx] };
            let pages_needed = (a1 as usize).div_ceil(PAGE_SIZE);
            let min_pg = ((0x0068_0000 - USER_BASE) as usize) / PAGE_SIZE;
            let max_pg = ((USER_STACK_GUARD - USER_BASE) as usize) / PAGE_SIZE;
            let found_pg = if pages_needed == 0 || pages_needed > max_pg - min_pg {
                None
            } else {
                (min_pg..=max_pg - pages_needed).find(|&start| {
                    (0..pages_needed).all(|off| p.pages[start + off] == 0)
                })
            };
            if let Some(start_pg) = found_pg {
                let mut allocated = 0usize;
                for i in 0..pages_needed {
                    if let Some(pa) = alloc_user_frame() {
                        p.pages[start_pg + i] = pa | USER_PTE_RW;
                        allocated += 1;
                    } else {
                        for j in 0..allocated {
                            free_user_frame(p.pages[start_pg + j] & 0x0000_FFFF_FFFF_F000);
                            p.pages[start_pg + j] = 0;
                        }
                        allocated = usize::MAX;
                        break;
                    }
                }
                if allocated == usize::MAX {
                    ENOMEM
                } else {
                    let base = USER_BASE + (start_pg * PAGE_SIZE) as u64;
                    if base + (pages_needed * PAGE_SIZE) as u64 > p.mmap_next {
                        p.mmap_next = base + (pages_needed * PAGE_SIZE) as u64;
                    }
                    mmu::activate_user_pages(&p.pages);
                    base as isize
                }
            } else {
                ENOMEM
            }
        }
        // wait4(pid, wstatus, options, rusage)
        260 => {
            let target = a0 as isize;
            let wstatus_ptr = a1;
            let has_child = unsafe {
                let ppid = PROCS[idx].pid;
                (0..MAX_PROCS).any(|c| {
                    PROCS[c].state != ProcState::Unused
                        && PROCS[c].ppid == ppid
                        && (target == -1 || target == PROCS[c].pid as isize)
                })
            };
            if !has_child {
                ECHILD
            } else {
                unsafe {
                    PROCS[idx].wait_pid = target;
                    PROCS[idx].wait_status_ptr = wstatus_ptr;
                }
                if let Some((cpid, st, cidx)) = try_reap_child(idx) {
                    let p = unsafe { &PROCS[idx] };
                    if wstatus_ptr == 0 || copy_to_user(&p.pages, wstatus_ptr, &st.to_le_bytes()) {
                        unsafe { PROCS[cidx].state = ProcState::Unused; }
                        cpid as isize
                    } else {
                        EFAULT
                    }
                } else {
                    unsafe {
                        PROCS[idx].state = ProcState::WaitingChild;
                    }
                    return;
                }
            }
        }
        // renameat2(olddirfd, oldpath, newdirfd, newpath, flags)
        276 => {
            if a4 != 0 {
                EINVAL
            } else {
                let p = unsafe { &PROCS[idx] };
                let mut obuf = [0u8; 256];
                let mut nbuf = [0u8; 256];
                match (
                    read_user_cstr(&p.pages, a1, &mut obuf),
                    read_user_cstr(&p.pages, a3, &mut nbuf),
                ) {
                    (Ok(on), Ok(nn)) => {
                        let opath = &obuf[..on];
                        let npath = &nbuf[..nn];
                        if opath == npath && a0 == a2 {
                            0
                        } else if !opath.starts_with(b"/") && a0 != (-100isize) as u64 {
                            EBADF
                        } else if !npath.starts_with(b"/") && a2 != (-100isize) as u64 {
                            EBADF
                        } else if ext2::rename_path(p.cwd_ino, opath, npath) {
                            0
                        } else {
                            ENOENT
                        }
                    }
                    (Err(e), _) | (_, Err(e)) => e,
                }
            }
        }
        // getrandom: never substitute a predictable counter for entropy.
        278 => {
            let p = unsafe { &PROCS[idx] };
            let n = (a1 as usize).min(256);
            let mut tmp = [0u8; 256];
            if a2 & !3 != 0 {
                EINVAL
            } else if n == 0 {
                0
            } else {
                match crate::random::read(&mut tmp[..n], a2 & 1 != 0) {
                    Ok(read) if copy_to_user(&p.pages, a0, &tmp[..read]) => read as isize,
                    Ok(_) => EFAULT,
                    Err(code) => code,
                }
            }
        }
        _ => ENOSYS,
    };

    unsafe {
        PROCS[idx].tf.x[0] = ret as u64;
    }
}

fn grow_stack(p: &mut Proc) -> bool {
    let frame = &p.tf;
    let address = frame.far_el1;
    let sp = frame.sp_el0;
    let data_fault = frame.esr_el1 >> 26 == 0x24;
    let translation_fault = matches!(frame.esr_el1 & 0x3f, 0x04..=0x07);
    if !data_fault || !translation_fault
        || !(USER_STACK_BOTTOM..USER_STACK_TOP).contains(&address)
        || !(USER_STACK_BOTTOM..USER_STACK_TOP).contains(&sp)
        || address < sp
    {
        return false;
    }
    let slot = ((address - USER_BASE) as usize) / PAGE_SIZE;
    if p.pages[slot] != 0 {
        return false;
    }
    let Some(frame) = alloc_user_frame() else { return false };
    p.pages[slot] = frame | USER_PTE_RW;
    true
}

pub fn run_scheduler() -> ! {
    let mut cursor = 0usize;
    loop {
        let mut ran = false;
        let mut sleeping = false;
        for step in 0..MAX_PROCS {
            let idx = (cursor + step) % MAX_PROCS;
            let runnable = unsafe {
                let process = &mut PROCS[idx];
                if process.state == ProcState::Sleeping {
                    let elapsed = read_cntvct_el0().wrapping_sub(process.wake_at) as i64;
                    if elapsed >= 0 {
                        process.state = ProcState::Runnable;
                    } else {
                        sleeping = true;
                    }
                }
                process.state == ProcState::Runnable
            };
            if !runnable {
                continue;
            }
            ran = true;
            if !prepare_signal(idx) {
                continue;
            }
            unsafe {
                mmu::activate_user_pages(&PROCS[idx].pages);
                trap::run_el0(&mut PROCS[idx].tf);
                if PROCS[idx].tf.is_irq != 0 {
                    // Acknowledge spurious or UART IRQ
                    let gicc_iar = rd32(0x0801_000c);
                    if (gicc_iar & 0x3ff) != 0x3ff {
                        wr32(0x0801_0010, gicc_iar);
                    }
                } else {
                    let ec = PROCS[idx].tf.esr_el1 >> 26;
                    if ec == 0x15 {
                        handle_syscall(idx);
                    } else if !grow_stack(&mut PROCS[idx]) {
                        put_str("\n[ARM64 EL0 FAULT] pid=");
                        put_u64(PROCS[idx].pid as u64);
                        put_str(" EC=");
                        put_hex(ec);
                        put_str(" ELR=");
                        put_hex(PROCS[idx].tf.elr_el1);
                        put_str(" FAR=");
                        put_hex(PROCS[idx].tf.far_el1);
                        put_str("\n");
                        terminate_proc(idx, 139);
                    }
                }
            }
            cursor = (idx + 1) % MAX_PROCS;
            break;
        }
        if !ran {
            if sleeping {
                core::hint::spin_loop();
            } else {
                wait_for_interrupt();
            }
        }
    }
}
