//! The Full Disk Access probe (SPEC-0019 §3.4, contract owner; written first by
//! SPEC-0018). The only FDA probe in the code base: it opens four user-space
//! TCC-protected directories (open + close, nothing read) and never any TCC
//! database.

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::FdaState;

/// The probe paths, in order, relative to the home.
pub const PROBES: [&str; 4] = [
    "Library/Safari",
    ".Trash",
    "Library/Mail",
    "Library/Messages",
];

/// The real opener's flags: a directory, never followed, never blocking.
pub const PROBE_FLAGS: libc::c_int =
    libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC;

/// Opens and closes a directory; `Err(errno)` on failure. Injectable for tests.
pub trait Opener {
    fn open_dir(&self, path: &Path) -> Result<(), i32>;
}

/// `libc::open` + `close`; no byte is read, no directory listed.
pub struct RealOpener;

impl Opener for RealOpener {
    fn open_dir(&self, path: &Path) -> Result<(), i32> {
        let c = CString::new(path.as_os_str().as_bytes()).map_err(|_| libc::EINVAL)?;
        // SAFETY: `c` is a valid NUL-terminated path for the duration of the call.
        let fd = unsafe { libc::open(c.as_ptr(), PROBE_FLAGS) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error()
                .raw_os_error()
                .unwrap_or(libc::EIO));
        }
        // SAFETY: `fd` was just returned by `open` and is closed exactly once.
        unsafe { libc::close(fd) };
        Ok(())
    }
}

/// First success → `Granted` (later probes not called); else any `EPERM` →
/// `Denied`; else (all `ENOENT`, or only other errors) → `Unknown`.
pub fn probe(home: &Path, opener: &dyn Opener) -> FdaState {
    let mut denied = false;
    for rel in PROBES {
        match opener.open_dir(&home.join(rel)) {
            Ok(()) => return FdaState::Granted,
            Err(libc::EPERM) => denied = true,
            Err(_) => {}
        }
    }
    if denied {
        FdaState::Denied
    } else {
        FdaState::Unknown
    }
}
