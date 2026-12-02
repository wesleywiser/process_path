//! # Executable & Dynamic Library Paths
//! Utility functions to get the path of the currently executing
//! process or the the current dynamic library.
//!
//! The latter is particularly useful for ‘plug-in’ type dynamic
//! libraries that need to load resources stored relative to the
//! location of the library in the file system.
//! ## Example
//! ```
//! let path = process_path::get_executable_path();
//! match path {
//!     None => println!("The process path could not be determined"),
//!     Some(path) => println!("{:?}", path)
//! }
//! ```
//! ## Supported Platforms
//! * Linux
//! * FreeBSD
//! * NetBSD
//! * DragonflyBSD
//! * macOS
//! * Windows
//! * illumos
//! * Android
use std::path::PathBuf;

#[cfg(any(target_os = "linux", target_os = "illumos", target_os = "android"))]
mod linux;
#[cfg(any(target_os = "linux", target_os = "illumos", target_os = "android"))]
use linux as os;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as os;

#[cfg(any(target_os = "freebsd", target_os = "dragonfly", target_os = "netbsd"))]
mod bsd;
#[cfg(any(target_os = "freebsd", target_os = "dragonfly", target_os = "netbsd"))]
use bsd as os;

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "netbsd",
    target_os = "macos",
    target_os = "illumos",
    target_os = "android"
))]
mod nix;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as os;

/// Gets the path of the currently running process. If the path cannot be determined,
/// `None` is returned.
#[inline]
pub fn get_executable_path() -> Option<PathBuf> {
    os::get_executable_path()
}

/// Gets the path of the current dynamic library. If the path cannot be determined,
/// `None` is returned.
#[inline]
pub fn get_dylib_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        os::get_dylib_path()
    }
    #[cfg(not(target_os = "windows"))]
    {
        nix::get_dylib_path()
    }
}

// Safety: `fetch` must write a NUL-terminated string into `buf[..cap]` when it returns `0`.
#[cfg(any(target_os = "macos", test))]
pub(crate) unsafe fn read_dyld_buf<F>(mut fetch: F) -> Option<Vec<u8>>
where
    F: FnMut(*mut std::os::raw::c_char, &mut u32) -> std::os::raw::c_int,
{
    let mut cap: u32 = 256;
    loop {
        let mut buf: Vec<std::os::raw::c_char> = Vec::with_capacity(cap as usize);
        let mut needed = cap;
        let result = fetch(buf.as_mut_ptr(), &mut needed);
        if result == 0 {
            return cstr_nonempty_bytes(buf.as_ptr()).map(|b| b.to_vec());
        } else if result == -1 && needed > cap {
            cap = needed;
        } else {
            return None;
        }
    }
}

// Safety: when returning `0` with a non-null buffer, `sysctl_call` must initialize `buf[..*len]`.
#[cfg(any(target_os = "freebsd", test))]
pub(crate) unsafe fn read_sysctl_buf<F>(mut sysctl_call: F) -> Option<Vec<u8>>
where
    F: FnMut(*mut u8, &mut usize) -> std::os::raw::c_int,
{
    let mut buf: Vec<u8> = Vec::with_capacity(1024);
    let mut cb = buf.capacity();
    if sysctl_call(buf.as_mut_ptr(), &mut cb) != 0 {
        let mut needed: usize = 0;
        if sysctl_call(core::ptr::null_mut(), &mut needed) != 0 || needed <= 1 {
            return None;
        }
        buf = Vec::with_capacity(needed);
        cb = buf.capacity();
        if sysctl_call(buf.as_mut_ptr(), &mut cb) != 0 {
            return None;
        }
    }
    if cb <= 1 || cb > buf.capacity() {
        return None;
    }
    buf.set_len(cb);
    if let Some(nul) = buf.iter().position(|&b| b == 0) {
        buf.truncate(nul);
    }
    if buf.is_empty() { None } else { Some(buf) }
}

// Safety: `ptr` must be null or point to a valid NUL-terminated C string.
#[cfg(any(not(target_os = "windows"), test))]
pub(crate) unsafe fn cstr_nonempty_bytes<'a>(ptr: *const std::os::raw::c_char) -> Option<&'a [u8]> {
    if ptr.is_null() {
        return None;
    }
    let bytes = std::ffi::CStr::from_ptr(ptr).to_bytes();
    if bytes.is_empty() { None } else { Some(bytes) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::raw::c_char;

    #[test]
    fn current_executable_and_dylib_paths_exist() {
        assert!(get_executable_path().expect("exe").exists());
        assert!(get_dylib_path().expect("dylib").exists());
    }

    #[test]
    fn dyld_and_sysctl_helpers_handle_resize_and_non_utf8() {
        let raw = b"/tmp/\xff\xfe/app\0";
        let got = unsafe {
            read_dyld_buf(|buf, len| {
                core::ptr::write_bytes(buf, 0xAA, *len as usize);
                core::ptr::copy_nonoverlapping(raw.as_ptr().cast::<c_char>(), buf, raw.len());
                0
            })
        };
        assert_eq!(got.as_deref(), Some(&raw[..raw.len() - 1]));
        let long = vec![b'x'; 300];
        let resized = unsafe {
            read_dyld_buf(|buf, len| {
                if (*len as usize) <= long.len() { *len = (long.len() + 1) as u32; return -1; }
                core::ptr::copy_nonoverlapping(long.as_ptr().cast::<c_char>(), buf, long.len());
                *buf.add(long.len()) = 0; 0
            })
        };
        assert_eq!(resized, Some(long));
        assert_eq!(unsafe { read_dyld_buf(|_, _| -1) }, None);
        assert_eq!(unsafe { read_sysctl_buf(|_, len| { *len = 0; 0 }) }, None);
        let big = vec![b'a'; 1200];
        let sysctl = unsafe {
            read_sysctl_buf(|buf, len| {
                let req = big.len() + 1;
                if buf.is_null() { *len = req; return 0; }
                if *len < req { return -1; }
                core::ptr::copy_nonoverlapping(big.as_ptr(), buf, big.len());
                *buf.add(big.len()) = 0; *len = req; 0
            })
        };
        assert_eq!(sysctl, Some(big));
        assert_eq!(unsafe { cstr_nonempty_bytes(core::ptr::null()) }, None);
        assert_eq!(unsafe { cstr_nonempty_bytes(b"\0".as_ptr().cast::<c_char>()) }, None);
        assert_eq!(unsafe { cstr_nonempty_bytes(b"\xff\0".as_ptr().cast::<c_char>()) }, Some(&b"\xff"[..]));
    }
}
