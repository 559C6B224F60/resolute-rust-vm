// SPDX-License-Identifier: MIT
//! Guest test. Point VDSO_ELF at the built library while compiling.
use std::{
    ffi::{c_char, c_void, CString},
    mem, ptr, slice,
};
extern "C" {
    fn getauxval(key: usize) -> usize;
    fn dlopen(name: *const c_char, flags: i32) -> *mut c_void;
    fn dlvsym(handle: *mut c_void, name: *const c_char, version: *const c_char) -> *mut c_void;
    fn syscall(n: isize, ...) -> isize;
}
#[repr(C)]
#[derive(Default, Debug, PartialOrd, Ord, PartialEq, Eq)]
struct Ts(i64, i64);
type Clock = unsafe extern "C" fn(i32, *mut Ts) -> isize;
fn main() {
    unsafe {
        let base = getauxval(33);
        assert_ne!(base, 0);
        let wanted = include_bytes!(env!("VDSO_ELF"));
        assert!(wanted.len() <= 4096);
        let same = slice::from_raw_parts(base as *const u8, wanted.len()) == wanted;
        let baseline = std::env::args().nth(1).as_deref() == Some("baseline");
        assert_eq!(same, !baseline, "guest vDSO byte identity");
        let h = dlopen(c"linux-vdso.so.1".as_ptr(), 2);
        assert!(!h.is_null());
        let sym = |name: &str| {
            let name = CString::new(name).unwrap();
            let addr = dlvsym(h, name.as_ptr(), c"LINUX_2.6".as_ptr());
            assert!((base..base + 4096).contains(&(addr as usize)));
            addr
        };
        for n in [
            "clock_gettime",
            "clock_getres",
            "getcpu",
            "time",
            "gettimeofday",
        ] {
            assert_eq!(sym(n), sym(&format!("__vdso_{n}")));
        }
        let clock: Clock = mem::transmute(sym("clock_gettime"));
        for id in [0, 1, 2, 3, 4, 5, 6, 7] {
            let mut prev = Ts::default();
            for _ in 0..128 {
                let mut before = Ts::default();
                assert_eq!(syscall(228, id, &mut before), 0);
                let mut t = Ts::default();
                assert_eq!(clock(id, &mut t), 0);
                assert!((0..1_000_000_000).contains(&t.1));
                assert!(prev <= t);
                let mut kernel = Ts::default();
                assert_eq!(syscall(228, id, &mut kernel), 0);
                assert!(
                    (kernel.0 - t.0).abs() <= 1,
                    "clock {id}: {t:?} vs {kernel:?}"
                );
                if matches!(id, 0 | 1 | 4 | 7) {
                    let ns = |v: &Ts| i128::from(v.0) * 1_000_000_000 + i128::from(v.1);
                    assert!(
                        ns(&before) - 2_000_000 <= ns(&t) && ns(&t) <= ns(&kernel) + 2_000_000,
                        "clock {id}: {before:?} {t:?} {kernel:?}"
                    );
                }
                prev = t;
            }
        }
        assert!(clock(1000, &mut Ts::default()) < 0);
        let res: Clock = mem::transmute(sym("clock_getres"));
        let mut t = Ts::default();
        assert_eq!(res(1, ptr::null_mut()), 0);
        assert_eq!(res(5, &mut t), 0);
        assert_eq!(t, Ts(0, 4_000_000));
        let cpu: unsafe extern "C" fn(*mut u32, *mut u32, usize) -> isize =
            mem::transmute(sym("getcpu"));
        let (mut c, mut n) = (99, 99);
        assert_eq!(cpu(&mut c, &mut n, 0), 0);
        println!("getcpu returned cpu={c} node={n}");
        if !baseline {
            let cpus = std::thread::available_parallelism().unwrap().get();
            assert!((c as usize) < cpus);
            assert_eq!(n, 0);
        }
        let time: unsafe extern "C" fn(*mut i64) -> isize = mem::transmute(sym("time"));
        let mut sec = 0;
        assert_eq!(time(&mut sec), sec as isize);
        let tod: unsafe extern "C" fn(*mut Ts, *mut i32) -> isize =
            mem::transmute(sym("gettimeofday"));
        let mut tz = [9; 2];
        assert_eq!(tod(&mut t, tz.as_mut_ptr()), 0);
        assert!((sec - t.0).abs() <= 1);
        assert!((0..1_000_000).contains(&t.1));
        assert_eq!(tod(ptr::null_mut(), ptr::null_mut()), 0);
        println!("VDSO-PASS baseline={baseline} clocks=8 reads=1024 aliases=5");
    }
}
