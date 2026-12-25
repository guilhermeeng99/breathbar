//! The Full Disk Access probe (SPEC-0019 §3.4, contract owner; written first by
//! SPEC-0018). The only FDA probe in the code base: it opens four user-space
//! TCC-protected directories (open + close, nothing read) and never any TCC
//! database.

use std::path::Path;

use super::{FdaState, nofollow};

/// The probe paths, in order, relative to the home.
pub const PROBES: [&str; 4] = [
    "Library/Safari",
    ".Trash",
    "Library/Mail",
    "Library/Messages",
];

/// The `open_dir` error that means the system refused the access.
pub const DENIED: i32 = libc::EPERM;

/// Opens and closes the directory `home/rel`; `Err(errno)` on failure.
/// Injectable for tests.
pub trait Opener {
    fn open_dir(&self, home: &Path, rel: &str) -> Result<(), i32>;
}

/// `openat(home_fd, rel, nofollow::DIR_FLAGS)` + `close`; no byte is read, no
/// directory listed. A symlink below the home (`~/Library` -> elsewhere) fails
/// with `ELOOP`, so the probe never opens a place outside the home.
pub struct RealOpener;

impl Opener for RealOpener {
    fn open_dir(&self, home: &Path, rel: &str) -> Result<(), i32> {
        let home_fd = nofollow::open_home(home)?;
        // Both fds close on drop.
        nofollow::open_dir_below(&home_fd, home, &home.join(rel)).map(drop)
    }
}

/// First success → `Granted` (later probes not called); else any `EPERM` →
/// `Denied`; else (all `ENOENT`, or only other errors) → `Unknown`.
pub fn probe(home: &Path, opener: &dyn Opener) -> FdaState {
    let mut denied = false;
    for rel in PROBES {
        match opener.open_dir(home, rel) {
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
