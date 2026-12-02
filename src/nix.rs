use std::{ffi::OsStr, os::raw::c_void, os::unix::ffi::OsStrExt, path::PathBuf};

#[inline]
pub(crate) fn get_dylib_path() -> Option<PathBuf> {
    let mut dl_info = libc::Dl_info {
        dli_fname: core::ptr::null(),
        dli_fbase: core::ptr::null_mut(),
        dli_sname: core::ptr::null(),
        dli_saddr: core::ptr::null_mut(),
    };

    if unsafe {
        libc::dladdr(
            get_dylib_path as *const c_void,
            &mut dl_info as *mut libc::Dl_info,
        ) != 0
    } {
        unsafe { crate::cstr_nonempty_bytes(dl_info.dli_fname) }
            .map(|bytes| PathBuf::from(OsStr::from_bytes(bytes)))
    } else {
        None
    }
}
