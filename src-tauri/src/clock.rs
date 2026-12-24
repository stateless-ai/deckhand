//! The time, for file names.

use std::io;
use std::mem::MaybeUninit;
use std::ptr;

/// Such as "2026-12-23-184512".
pub fn local_time() -> io::Result<String> {
    let mut parts = MaybeUninit::<libc::tm>::uninit();
    // SAFETY: `time` may be given null, and `localtime_r` fills `parts` unless
    // it returns null.
    let parts = unsafe {
        let now = libc::time(ptr::null_mut());
        if libc::localtime_r(&raw const now, parts.as_mut_ptr()).is_null() {
            return Err(io::Error::last_os_error());
        }
        parts.assume_init()
    };
    Ok(format!(
        "{:04}-{:02}-{:02}-{:02}{:02}{:02}",
        parts.tm_year + 1900,
        parts.tm_mon + 1,
        parts.tm_mday,
        parts.tm_hour,
        parts.tm_min,
        parts.tm_sec
    ))
}
