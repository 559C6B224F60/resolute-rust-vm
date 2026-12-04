// SPDX-License-Identifier: MIT
//! External consumer of the documented C layout, for comparison with the stock DSO.
use std::{
    env,
    ffi::{c_char, c_void, CStr, CString},
    mem, ptr,
};
#[repr(C)]
struct Client {
    data: *mut c_char,
    command: unsafe extern "C" fn(*mut Client, *const c_char, ...) -> i32,
    commandf: unsafe extern "C" fn(*mut Client, *const c_char, ...) -> i32,
    get: unsafe extern "C" fn(*mut Client) -> *mut c_char,
    out: *mut c_void,
}
unsafe extern "C" {
    fn dlopen(name: *const c_char, flags: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}
fn main() {
    unsafe {
        let path = CString::new(env::args().nth(1).unwrap()).unwrap();
        let h = dlopen(path.as_ptr(), 2);
        assert!(!h.is_null());
        let sym = |name: &CStr| {
            let p = dlsym(h, name.as_ptr());
            assert!(!p.is_null());
            p
        };
        let init: unsafe extern "C" fn() = mem::transmute(sym(c"debconfclient_init"));
        let new: unsafe extern "C" fn() -> *mut Client = mem::transmute(sym(c"debconfclient_new"));
        let delete: unsafe extern "C" fn(*mut Client) =
            mem::transmute(sym(c"debconfclient_delete"));
        init();
        let client = new();
        assert!(!client.is_null());
        assert!((*client).data.is_null());
        let calls = [0, 1, 2, 3, 4];
        for i in calls {
            let rc = match i {
                0 => ((*client).command)(
                    client,
                    c"GET".as_ptr(),
                    c"pkg/q".as_ptr(),
                    ptr::null::<c_char>(),
                ),
                1 => ((*client).commandf)(
                    client,
                    c"SUBST %s %d %.2f".as_ptr(),
                    c"pkg/q".as_ptr(),
                    42i32,
                    0.5f64,
                ),
                2 => ((*client).command)(client, c"GO".as_ptr(), ptr::null::<c_char>()),
                3 => ((*client).command)(
                    client,
                    c"SET".as_ptr(),
                    c"a".as_ptr(),
                    c"b".as_ptr(),
                    c"c".as_ptr(),
                    c"d".as_ptr(),
                    c"e".as_ptr(),
                    c"f".as_ptr(),
                    ptr::null::<c_char>(),
                ),
                _ => ((*client).commandf)(client, c"STOP".as_ptr()),
            };
            let value = ((*client).get)(client);
            assert_eq!(value, (*client).data);
            eprintln!("reply {i} code {rc} {:?}", CStr::from_ptr(value).to_bytes());
        }
        delete(client);
    }
}
