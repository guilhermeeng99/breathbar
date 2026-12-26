//! Opening a directory on Linux so that no component of the path may be a link
//! or another mount (SPEC-0034 §3.4). There is no fallback: a kernel without
//! `openat2` measures nothing.

use std::ffi::OsString;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStringExt;
use std::path::{Component, Path, PathBuf};

use rustix::fs::{
    AtFlags, CWD, FileType, Mode, OFlags, ResolveFlags, StatxFlags, fstatfs, openat2, readlinkat,
    statx,
};
use rustix::io::Errno;

use super::bases::is_remote;
use super::resolve::Look;

/// Only a directory, only to list it. `NONBLOCK`: no wait for a device. Not
/// `NOFOLLOW`: with it the kernel stops at a link that is the last name and then
/// answers `ENOTDIR`, like for a file. `NO_SYMLINKS` alone refuses it.
const DIR: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

const NO_LINKS: ResolveFlags = ResolveFlags::NO_SYMLINKS.union(ResolveFlags::NO_MAGICLINKS);

/// Below a base: also no other mount, and no way up.
const BELOW: ResolveFlags = NO_LINKS
    .union(ResolveFlags::BENEATH)
    .union(ResolveFlags::NO_XDEV);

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

/// `path` relative to `base`; only real names.
fn relative<'a>(base: &Path, path: &'a Path) -> Result<&'a Path, i32> {
    let rel = path.strip_prefix(base).map_err(|_| libc::EXDEV)?;
    if !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(libc::EINVAL);
    }
    Ok(rel)
}

/// Opens the directory `path` (inside `base`) relative to `base_fd`. The kernel
/// refuses a link (`ELOOP`) and another mount (`EXDEV`) in any component, also
/// in the last one.
pub fn open_dir_below(base_fd: &OwnedFd, base: &Path, path: &Path) -> Result<OwnedFd, i32> {
    let rel = relative(base, path)?;
    let rel = if rel.as_os_str().is_empty() {
        Path::new(".")
    } else {
        rel
    };
    openat2(base_fd, rel, DIR, Mode::empty(), BELOW).map_err(|e| e.raw_os_error())
}

/// What is at `rel`, a path below `base_fd` whose folders are known to be real.
/// `EXDEV` for another mount. Nothing is followed, opened or mounted: for a
/// descriptor that is only a `PATH`, the kernel leaves an automount folder that
/// is the last name as it is.
fn look_at(base_fd: &OwnedFd, rel: &Path) -> Result<Look, Errno> {
    let itself = OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let fd = openat2(base_fd, rel, itself, Mode::empty(), BELOW)?;
    let local = AtFlags::EMPTY_PATH | AtFlags::NO_AUTOMOUNT | AtFlags::STATX_DONT_SYNC;
    let st = statx(&fd, "", local, StatxFlags::TYPE)?;
    if FileType::from_raw_mode(st.stx_mode.into()) != FileType::Symlink {
        return Ok(Look::Itself);
    }
    // An empty name is the link that the descriptor stands for.
    let target = readlinkat(&fd, "", Vec::new())?;
    let target = OsString::from_vec(target.into_bytes());
    Ok(Look::Link(target.into()))
}

/// The same for `path` inside `base`.
pub fn look(base_fd: &OwnedFd, base: &Path, path: &Path) -> Result<Look, i32> {
    look_at(base_fd, relative(base, path)?).map_err(|e| e.raw_os_error())
}

/// An error like that of `open_dir_below`, but found one name after the other.
/// Before Linux 6.18 a walk *through* an automount folder first mounts it, and
/// only then `NO_XDEV` refuses it. A folder found in a listing needs no such
/// check: the listing says what is a mount.
pub fn check_names(base_fd: &OwnedFd, base: &Path, path: &Path) -> Result<(), i32> {
    let mut at = PathBuf::new();
    for name in relative(base, path)?.components() {
        at.push(name);
        match look_at(base_fd, &at).map_err(|e| e.raw_os_error())? {
            Look::Itself => {}
            Look::Link(_) => return Err(libc::ELOOP),
        }
    }
    Ok(())
}
