//! Reads folders on Windows (SPEC-0034 §3.4): `NtCreateFile` that refuses
//! reparse points, then one listing with sizes. No file is ever opened; the size
//! of a virtual machine's disk is asked by its name.

use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::Once;

use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES, ERROR_NOT_SUPPORTED, ERROR_PATH_NOT_FOUND, HANDLE,
};
use windows::Win32::Storage::FileSystem::{FileIdExtdDirectoryInfo, GetFileInformationByHandleEx};

use super::entry::Entry;
use super::os;
use super::parse_windows::{self, HEADER};
use super::walk::{DirError, child};
use crate::privacy::nofollow;

/// 256 KiB, in `u64` because the entries need its alignment.
const WORDS: usize = 256 * 1024 / 8;

/// The system calls, all below the root of the home's drive. Records every
/// attempted path in test builds (AC-4/AC-5 of SPEC-0018).
pub struct DirReader {
    buf: Vec<u64>,
    home: PathBuf,
    /// The drive's root, opened once; `Err(code)` makes every later call fail.
    base: Result<OwnedHandle, i32>,
    refused: Option<i32>,
    #[cfg(test)]
    pub attempted: Vec<PathBuf>,
}

impl DirReader {
    pub fn new(home: &Path) -> Self {
        // On a thread where cloud folders look like local ones, nothing opens:
        // the check of the attributes would prove nothing.
        let base = if os::cloud_files_are_visible() {
            nofollow::open_home(home)
        } else {
            Err(ERROR_NOT_SUPPORTED.0 as i32)
        };
        if let Err(code) = &base {
            static LOGGED: Once = Once::new();
            LOGGED.call_once(|| {
                log::warn!(
                    "scan: the drive does not open safely (code {code}), nothing is measured"
                );
            });
        }
        Self {
            buf: vec![0; WORDS],
            home: home.to_path_buf(),
            base,
            refused: None,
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
    pub fn root_dev(&mut self, path: &Path) -> Result<u32, i32> {
        self.record(path);
        match self.open(path) {
            Ok(_) => Ok(0),
            Err(code) => {
                let missing = [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND];
                let is_missing = missing.iter().any(|m| m.0 as i32 == code);
                self.refused = (!is_missing).then_some(code);
                Err(code)
            }
        }
    }

    /// Why the last root that gives no row did not open; `None` when it is just
    /// not there. Each answer is given once.
    pub fn take_refused(&mut self) -> Option<i32> {
        self.refused.take()
    }

    /// Opens `dir` and calls `f` for every entry.
    pub fn read(&mut self, dir: &Path, mut f: impl FnMut(&Entry)) -> Result<(), DirError> {
        self.record(dir);
        let handle = self.open(dir).map_err(DirError::Open)?;
        let base = self.base.as_ref().map_err(|e| DirError::Open(*e))?;
        let home = &self.home;
        let mut now = |e: &Entry| {
            let is_disk = parse_windows::is_disk_file(e);
            let asked = is_disk.then(|| nofollow::allocated(base, home, &child(dir, e)));
            // Without an answer, the size of the listing.
            let alloc = asked.flatten().unwrap_or(e.alloc);
            f(&Entry { alloc, ..*e });
        };
        let linked = parse_windows::is_linked(dir);
        let mut first = true;
        loop {
            // The call does not say how much it wrote. An empty first entry is an
            // error for the parser, so the last listing is never read twice.
            self.buf[..HEADER.div_ceil(8)].fill(0);
            let size = size_of_val(self.buf.as_slice()) as u32;
            // SAFETY: `handle` is open, and `buf` is writable, aligned to 8 bytes
            // and `size` bytes long.
            let read = unsafe {
                GetFileInformationByHandleEx(
                    HANDLE(handle.as_raw_handle()),
                    FileIdExtdDirectoryInfo,
                    self.buf.as_mut_ptr().cast(),
                    size,
                )
            };
            match read.map_err(|e| nofollow::code_of(&e)) {
                Ok(()) => {}
                Err(code) if code == ERROR_NO_MORE_FILES.0 as i32 => return Ok(()),
                // A folder with nothing at all, not even `.`.
                Err(code) if first && code == ERROR_FILE_NOT_FOUND.0 as i32 => return Ok(()),
                Err(_) => return Err(DirError::Read),
            }
            first = false;
            // SAFETY: any `u64` is eight valid bytes, and the borrow of `buf`
            // lasts as long as the slice.
            let (_, bytes, _) = unsafe { self.buf.align_to::<u8>() };
            parse_windows::parse(bytes, linked, &mut now).map_err(|_| DirError::Read)?;
        }
    }
}
