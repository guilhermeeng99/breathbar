//! The space of the user's volume on Linux (SPEC-0031 §3.6). One read answers
//! both disk jobs.

use std::ffi::CString;
use std::io::Error;
use std::mem::MaybeUninit;
use std::os::unix::ffi::OsStrExt;

use super::sysctl::{CollectError, io};

/// Capacity and space available to this user, in bytes, of the volume of the
/// home folder: `/` can be a small image that never changes.
pub fn read() -> Result<(u64, u64), CollectError> {
    let home = std::env::home_dir()
        .and_then(|dir| CString::new(dir.as_os_str().as_bytes()).ok())
        .filter(|path| !path.is_empty())
        .ok_or(CollectError::Parse {
            what: "home folder",
        })?;
    let mut st = MaybeUninit::<libc::statvfs>::zeroed();
    // SAFETY: a NUL-terminated path and a writable statvfs.
    let rc = unsafe { libc::statvfs(home.as_ptr(), st.as_mut_ptr()) };
    if rc != 0 {
        return Err(io("statvfs", &Error::last_os_error()));
    }
    // SAFETY: statvfs returned 0, so it filled the struct (and it was zeroed).
    let st = unsafe { st.assume_init() };
    sizes(st.f_blocks, st.f_bavail, st.f_frsize)
}

/// Both counts are in units of `frsize`, not of `f_bsize`.
fn sizes(blocks: u64, available: u64, frsize: u64) -> Result<(u64, u64), CollectError> {
    // Some network volumes give no numbers at all: that is not a full disk.
    if blocks == 0 || frsize == 0 {
        return Err(CollectError::Parse {
            what: "size of the volume",
        });
    }
    let capacity = blocks.saturating_mul(frsize);
    Ok((capacity, available.saturating_mul(frsize).min(capacity)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_volume_without_a_size_is_unknown() {
        assert_eq!(sizes(1_000, 250, 4_096), Ok((4_096_000, 1_024_000)));
        assert_eq!(sizes(1_000, 0, 4_096), Ok((4_096_000, 0)), "full");
        assert!(sizes(0, 0, 4_096).is_err());
        assert!(sizes(1_000, 250, 0).is_err());
        assert_eq!(sizes(u64::MAX, u64::MAX, 2), Ok((u64::MAX, u64::MAX)));
    }
}
