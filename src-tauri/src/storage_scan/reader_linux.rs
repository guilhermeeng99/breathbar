//! Reads folders on Linux (SPEC-0034 §3.4): `openat2` that refuses links and
//! mounts, then `getdents64` and `statx`. No file is ever opened.

use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use super::entry::Entry;
use super::walk::DirError;
use crate::privacy::nofollow;

/// The system calls, all below one base. Records every attempted path in test
/// builds (AC-4/AC-5 of SPEC-0018).
pub struct DirReader {
    home: PathBuf,
    /// The home, opened once; `Err(errno)` makes every later call fail.
    home_fd: Result<OwnedFd, i32>,
    #[cfg(test)]
    pub attempted: Vec<PathBuf>,
}

impl DirReader {
    pub fn new(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
            home_fd: nofollow::open_home(home),
            #[cfg(test)]
            attempted: Vec::new(),
        }
    }

    fn open(&self, dir: &Path) -> Result<OwnedFd, i32> {
        let home_fd = self.home_fd.as_ref().map_err(|e| *e)?;
        nofollow::open_dir_below(home_fd, &self.home, dir)
    }

    fn record(&mut self, _path: &Path) {
        #[cfg(test)]
        self.attempted.push(_path.to_path_buf());
    }

    /// The device of the root `path`; an error when it is not a directory.
    // SPEC-0034 fills this: `statx` of the opened folder.
    pub fn root_dev(&mut self, path: &Path) -> Result<u32, i32> {
        self.record(path);
        self.open(path).map(drop)?;
        Err(libc::ENOSYS)
    }

    /// Opens `dir` and calls `f` for every entry.
    // SPEC-0034 fills this: the entries.
    pub fn read(&mut self, dir: &Path, _f: impl FnMut(&Entry)) -> Result<(), DirError> {
        self.record(dir);
        self.open(dir).map(drop).map_err(DirError::Open)?;
        Err(DirError::Read)
    }
}
