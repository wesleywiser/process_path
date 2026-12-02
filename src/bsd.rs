use libc::*;
use std::fs::read_link;
use std::path::PathBuf;
use std::ptr;

// http://stackoverflow.com/q/799679
// http://stackoverflow.com/a/1024937

#[cfg(target_os = "netbsd")]
pub fn get_executable_path() -> Option<PathBuf> {
    read_link("/proc/curproc/exe").ok()
}

#[cfg(target_os = "dragonfly")]
pub fn get_executable_path() -> Option<PathBuf> {
    read_link("/proc/curproc/file").ok()
}

#[cfg(target_os = "freebsd")]
pub fn get_executable_path() -> Option<PathBuf> {
    let mib = [CTL_KERN, KERN_PROC, KERN_PROC_PATHNAME, -1];
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};

    let fetch = |buf: *mut u8, len: &mut usize| {
        let mut cb = *len as size_t;
        let result = unsafe {
            sysctl(
                mib.as_ptr(),
                4,
                buf as *mut c_void,
                &mut cb as *mut size_t,
                ptr::null(),
                0,
            )
        };
        *len = cb as usize;
        result
    };
    unsafe { crate::read_sysctl_buf(fetch) }
        .map(OsString::from_vec)
        .map(PathBuf::from)
        .or_else(|| read_link("/proc/curproc/file").ok())
}
