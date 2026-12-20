//! Opening a directory below the home so that no path component below the
//! home may be a symlink (SPEC-0018 §3.5, code review fix 2026-12-20).
//! `O_NOFOLLOW` and `lstat` only refuse a symlink in the last component; a
//! symlinked parent (`~/.cargo` -> `/Volumes/SSD/cargo`) would still be
//! followed, while `gate` judges the path text. The home itself may contain a
//! symlink (`/var` -> `/private/var`), so the home is opened once (followed)
//! and every path below it is resolved with `openat(home_fd, rel,
//! O_NOFOLLOW_ANY)`: a symlink anywhere below the home fails with `ELOOP`.

use std::ffi::CString;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// The flags of every directory open below the home.
pub const DIR_FLAGS: libc::c_int =
    libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK | libc::O_CLOEXEC;

fn errno() -> i32 {
    std::io::Error::last_os_error()
        .raw_os_error()
        .unwrap_or(libc::EIO)
}

/// The home directory, opened once (the home path itself may be a symlink).
pub fn open_home(home: &Path) -> Result<OwnedFd, i32> {
    let c = CString::new(home.as_os_str().as_bytes()).map_err(|_| libc::EINVAL)?;
    let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NONBLOCK | libc::O_CLOEXEC;
    // SAFETY: `c` is a valid NUL-terminated path.
    let fd = unsafe { libc::open(c.as_ptr(), flags) };
    if fd < 0 {
        return Err(errno());
    }
    // SAFETY: `fd` was just returned by `open` and is owned from here on.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// Opens the directory `path` (inside `home`) with [`DIR_FLAGS`], relative to
/// `home_fd`. `EINVAL` for a path outside the home; `ELOOP` when any
/// component below the home is a symlink; `ENOTDIR` for a non-directory.
pub fn open_dir_below(home_fd: &OwnedFd, home: &Path, path: &Path) -> Result<OwnedFd, i32> {
    let rel = path.strip_prefix(home).map_err(|_| libc::EINVAL)?;
    let rel: &[u8] = if rel.as_os_str().is_empty() {
        b"."
    } else {
        rel.as_os_str().as_bytes()
    };
    let c = CString::new(rel).map_err(|_| libc::EINVAL)?;
    // SAFETY: `home_fd` is an open directory and `c` a NUL-terminated path.
    let fd = unsafe { libc::openat(home_fd.as_raw_fd(), c.as_ptr(), DIR_FLAGS) };
    if fd < 0 {
        return Err(errno());
    }
    // SAFETY: `fd` was just returned by `openat` and is owned from here on.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}
