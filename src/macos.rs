use libc::c_int;
use std::{ffi::OsString, os::raw::c_char, os::unix::ffi::OsStringExt, path::PathBuf};

extern "C" {
    #[link(name = "dyld")]
    fn _NSGetExecutablePath(buf: *mut c_char, bufsize: *mut u32) -> c_int;
}

pub fn get_executable_path() -> Option<PathBuf> {
    let fetch = |buf: *mut c_char, len: &mut u32| unsafe { _NSGetExecutablePath(buf, len) };
    unsafe { crate::read_dyld_buf(fetch) }
        .map(OsString::from_vec)
        .map(PathBuf::from)
}
