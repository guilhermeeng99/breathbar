//! Reads folders on Windows (SPEC-0034 §3.4): `NtCreateFile` that refuses
//! reparse points, then one listing with sizes. No file is ever opened.

use std::os::windows::io::OwnedHandle;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::ERROR_NOT_SUPPORTED;

use super::entry::Entry;
use super::walk::DirError;
use crate::privacy::nofollow;

/// The system calls, all below the root of the home's drive. Records every
/// attempted path in test builds (AC-4/AC-5 of SPEC-0018).
pub struct DirReader {
    home: PathBuf,
    /// The drive's root, opened once; `Err(code)` makes every later call fail.
    base: Result<OwnedHandle, i32>,
    #[cfg(test)]
    pub attempted: Vec<PathBuf>,
}

impl DirReader {
    pub fn new(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
            base: nofollow::open_home(home),
            #[cfg(test)]
            attempted: Vec::new(),
        }
    }

    fn open(&self, dir: &Path) -> Result<OwnedHandle, i32> {
        let base = self.base.as_ref().map_err(|e| *e)?;
        nofollow::open_dir_below(base, &self.home, dir)
    }

    fn record(&mut self, _path: &Path) {
        #[cfg(test)]
        self.attempted.push(_path.to_path_buf());
    }

    /// The device of the root `path`, always 0 here: the listing has none, and
    /// other volumes are reparse points. An error when it is not a directory.
    // SPEC-0034 fills this.
    pub fn root_dev(&mut self, path: &Path) -> Result<u32, i32> {
        self.record(path);
        self.open(path).map(drop)?;
        Err(ERROR_NOT_SUPPORTED.0 as i32)
    }

    /// Opens `dir` and calls `f` for every entry.
    // SPEC-0034 fills this: the listing, through `parse_windows`.
    pub fn read(&mut self, dir: &Path, _f: impl FnMut(&Entry)) -> Result<(), DirError> {
        self.record(dir);
        self.open(dir).map(drop).map_err(DirError::Open)?;
        Err(DirError::Read)
    }
}
