// The fixture kernel refuses a guarded stack only for tasks inheriting TEST_NAME.
// Run two bounded requests and then exercise normal process and thread creation.
use std::ffi::{c_int, c_void, CStr};
use std::io;
use std::process::Command;

const PR_SET_NAME: c_int = 15;
const SIGCHLD: c_int = 17;
const CLONE_VM: c_int = 0x100;
const CLONE_SIGHAND: c_int = 0x800;
const CLONE_THREAD: c_int = 0x10000;
const CLONE_PARENT_SETTID: c_int = 0x100000;
const ENOMEM: c_int = 12;
const TEST_NAME: &CStr = c"rrvm-stack-test";

unsafe extern "C" {
    fn prctl(option: c_int, ...) -> c_int;
    fn clone(entry: extern "C" fn(*mut c_void) -> c_int, stack: *mut c_void,
             flags: c_int, arg: *mut c_void, ...) -> c_int;
}

fn set_name(name: &CStr) {
    // PR_SET_NAME copies the terminated string before the call returns.
    let rc = unsafe { prctl(PR_SET_NAME, name.as_ptr(), 0usize, 0usize, 0usize) };
    assert_eq!(rc, 0, "prctl: {}", io::Error::last_os_error());
}

extern "C" fn child(_: *mut c_void) -> c_int { 0 }

fn check_refusal(flags: c_int) {
    // Leak this short-lived test stack so even an unexpected success cannot
    // race deallocation with a child in the same address space.
    let stack = Box::leak(Box::new([0u128; 2048]));
    let top = stack.as_mut_ptr_range().end.cast::<c_void>();
    let mut parent_tid = -77i32;
    // The stack top is 16-byte aligned; only the parent-side TID pointer is used.
    let rc = unsafe { clone(child, top, flags | CLONE_PARENT_SETTID, std::ptr::null_mut(), &mut parent_tid as *mut i32) };
    let errno = io::Error::last_os_error().raw_os_error();
    assert_eq!(rc, -1, "expected the dedicated fault fixture");
    assert_eq!(errno, Some(ENOMEM));
    assert_eq!(parent_tid, -77, "published a TID for a failed allocation");
}

fn main() {
    set_name(TEST_NAME);
    check_refusal(SIGCHLD);
    check_refusal(CLONE_VM | CLONE_SIGHAND | CLONE_THREAD);
    set_name(c"rrvm-recovered");
    assert!(Command::new("/bin/true").status().unwrap().success());
    assert_eq!(std::thread::spawn(|| 42).join().unwrap(), 42);
    println!("PASS: process ENOMEM, thread ENOMEM, parent_tid preserved, process and thread retry succeeded");
}
