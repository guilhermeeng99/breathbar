//! Opening a directory on Linux so that no component of the path may be a link
//! or another mount (SPEC-0034 §3.4). There is no fallback: a kernel without
//! `openat2` measures nothing.

use std::os::fd::OwnedFd;
use std::path::Path;

/// The home directory, opened once per scan.
// SPEC-0034 fills this: `openat2`, and no file system of another computer.
pub fn open_home(_home: &Path) -> Result<OwnedFd, i32> {
    Err(libc::ENOSYS)
}

/// Opens the directory `path` (inside `home`) relative to `home_fd`.
// SPEC-0034 fills this.
pub fn open_dir_below(_home_fd: &OwnedFd, _home: &Path, _path: &Path) -> Result<OwnedFd, i32> {
    Err(libc::ENOSYS)
}
