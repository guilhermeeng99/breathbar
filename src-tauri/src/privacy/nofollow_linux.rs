//! Opening a directory on Linux so that no component of the path may be a link
//! or another mount (SPEC-0034 §3.4). There is no fallback: a kernel without
//! `openat2` measures nothing.

use std::os::fd::OwnedFd;
use std::path::{Component, Path};

use rustix::fs::{CWD, Mode, OFlags, ResolveFlags, fstatfs, openat2};

use super::bases::is_remote;

/// Only a directory, only to list it. `NONBLOCK`: no wait for a device.
const DIR: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

const NO_LINKS: ResolveFlags = ResolveFlags::NO_SYMLINKS.union(ResolveFlags::NO_MAGICLINKS);

/// A base (the home, or `/var`), opened once per scan: only on this computer.
pub fn open_home(home: &Path) -> Result<OwnedFd, i32> {
    let fd = openat2(CWD, home, DIR, Mode::empty(), NO_LINKS).map_err(|e| e.raw_os_error())?;
    let fs = fstatfs(&fd).map_err(|e| e.raw_os_error())?;
    // The kernel's number is 32 bits in a wider, signed field.
    if is_remote(fs.f_type as u32) {
        return Err(libc::EREMOTE);
    }
    Ok(fd)
}

/// Opens the directory `path` (inside `base`) relative to `base_fd`. The kernel
/// refuses a link (`ELOOP`) and another mount (`EXDEV`) in any component.
pub fn open_dir_below(base_fd: &OwnedFd, base: &Path, path: &Path) -> Result<OwnedFd, i32> {
    let rel = path.strip_prefix(base).map_err(|_| libc::EXDEV)?;
    if !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(libc::EINVAL);
    }
    let rel = if rel.as_os_str().is_empty() {
        Path::new(".")
    } else {
        rel
    };
    let resolve = NO_LINKS
        .union(ResolveFlags::BENEATH)
        .union(ResolveFlags::NO_XDEV);
    openat2(base_fd, rel, DIR, Mode::empty(), resolve).map_err(|e| e.raw_os_error())
}
