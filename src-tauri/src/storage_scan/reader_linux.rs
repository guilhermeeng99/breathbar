//! Reads folders on Linux (SPEC-0034 §3.4): `openat2` that refuses links and
//! mounts, then `getdents64` and `statx`. No file is ever opened.

use std::ffi::CStr;
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::sync::Once;

use rustix::fs::{AtFlags, FileType, RawDir, Statx, StatxAttributes, StatxFlags, statx};
use rustix::io::Errno;

use super::entry::{Entry, Kind, MOUNT_POINT, TRIGGER};
use super::walk::DirError;
use crate::privacy::bases::Bases;
use crate::privacy::{self, nofollow};

const BUF_SIZE: usize = 64 * 1024;

/// What an entry needs; without one of them its size is unknown.
const WANTED: StatxFlags = StatxFlags::TYPE
    .union(StatxFlags::NLINK)
    .union(StatxFlags::INO)
    .union(StatxFlags::BLOCKS);

/// Of the entry itself, from this computer, and never mounting anything.
const LOOK: AtFlags = AtFlags::SYMLINK_NOFOLLOW
    .union(AtFlags::NO_AUTOMOUNT)
    .union(AtFlags::STATX_DONT_SYNC);

/// A folder that others are opened below, and its descriptor or `errno`.
struct Opened {
    path: PathBuf,
    fd: Result<OwnedFd, i32>,
}

/// The system calls, all below the home or `/var`. Records every attempted path
/// in test builds (AC-4/AC-5 of SPEC-0018).
pub struct DirReader {
    buf: Vec<MaybeUninit<u8>>,
    /// The home first: it may itself be below `/var`.
    bases: Vec<Opened>,
    refused: Option<i32>,
    #[cfg(test)]
    pub attempted: Vec<PathBuf>,
}

impl DirReader {
    pub fn new(home: &Path) -> Self {
        let known = Bases::of(home);
        let bases: Vec<Opened> = [Some(home), known.system.as_deref()]
            .into_iter()
            .flatten()
            .map(|path| Opened {
                path: path.to_path_buf(),
                fd: nofollow::open_home(path),
            })
            .collect();
        if let Some(code) = bases.iter().find_map(|b| b.fd.as_ref().err()) {
            static LOGGED: Once = Once::new();
            LOGGED.call_once(|| {
                log::warn!("scan: a base does not open safely (errno {code}), it is not measured");
            });
        }
        Self {
            buf: vec![MaybeUninit::uninit(); BUF_SIZE],
            bases,
            refused: None,
            #[cfg(test)]
            attempted: Vec::new(),
        }
    }

    /// The base that `dir` is below, and its path.
    fn base(&self, dir: &Path) -> Result<(&OwnedFd, &Path), i32> {
        let mut bases = self.bases.iter();
        let base = bases.find(|b| dir.starts_with(&b.path));
        let base = base.ok_or(libc::EXDEV)?;
        Ok((base.fd.as_ref().map_err(|e| *e)?, &base.path))
    }

    fn open(&self, dir: &Path) -> Result<OwnedFd, i32> {
        let (fd, base) = self.base(dir)?;
        nofollow::open_dir_below(fd, base, dir)
    }

    /// The same for a place that no listing has shown yet.
    fn open_root(&self, dir: &Path) -> Result<OwnedFd, i32> {
        let (fd, base) = self.base(dir)?;
        nofollow::check_names(fd, base, dir)?;
        nofollow::open_dir_below(fd, base, dir)
    }

    fn record(&mut self, _path: &Path) {
        #[cfg(test)]
        self.attempted.push(_path.to_path_buf());
    }

    /// The device of the root `path`; an error when it is not a directory.
    pub fn root_dev(&mut self, path: &Path) -> Result<u32, i32> {
        self.record(path);
        let dev = self.open_root(path).and_then(|fd| {
            statx(&fd, "", LOOK | AtFlags::EMPTY_PATH, WANTED)
                .map(|st| device(&st))
                .map_err(|e| e.raw_os_error())
        });
        if let Err(code) = dev {
            // A link is there: it answers `ELOOP`. `ENOTDIR` is a file.
            let is_missing = matches!(code, libc::ENOENT | libc::ENOTDIR);
            // The other roots are shown in the list of places without access.
            let no_row = privacy::root_is_absent(code, path);
            self.refused = (no_row && !is_missing).then_some(code);
        }
        dev
    }

    /// Why the last root that gives no row did not open; `None` when it is just
    /// not there. Each answer is given once.
    pub fn take_refused(&mut self) -> Option<i32> {
        self.refused.take()
    }

    /// Opens `dir` and calls `f` for every entry.
    pub fn read(&mut self, dir: &Path, mut f: impl FnMut(&Entry)) -> Result<(), DirError> {
        self.record(dir);
        let fd = self.open(dir).map_err(DirError::Open)?;
        let mut list = RawDir::new(&fd, &mut self.buf);
        while let Some(found) = list.next() {
            let found = found.map_err(|_| DirError::Read)?;
            let name = found.file_name();
            if matches!(name.to_bytes(), b"." | b"..") {
                continue;
            }
            if let Some(entry) = describe(&fd, name, found.file_type()) {
                f(&entry);
            }
        }
        Ok(())
    }
}

/// 12 bits of the major and 20 of the minor number, as the kernel has them.
fn device(st: &Statx) -> u32 {
    (st.stx_dev_major << 20) | (st.stx_dev_minor & 0xF_FFFF)
}

fn kind_of(file_type: FileType) -> Kind {
    match file_type {
        FileType::RegularFile => Kind::File,
        FileType::Directory => Kind::Dir,
        FileType::Symlink => Kind::Symlink,
        _ => Kind::Other,
    }
}

/// The entry `name` of `dir`. `None`: it was deleted since the listing.
fn describe<'a>(dir: &OwnedFd, name: &'a CStr, listed: FileType) -> Option<Entry<'a>> {
    let entry = Entry {
        name,
        kind: kind_of(listed),
        dev: 0,
        ino: 0,
        flags: 0,
        mount_status: 0,
        links: 1,
        alloc: 0,
        error: 0,
    };
    // Links, sockets and devices count nothing, so they cost no call. Some file
    // systems do not say the type in the listing.
    if entry.kind == Kind::Symlink || (entry.kind == Kind::Other && listed != FileType::Unknown) {
        return Some(entry);
    }
    let st = match statx(dir, name, LOOK, WANTED) {
        Ok(st) => st,
        Err(Errno::NOENT) => return None,
        Err(e) => {
            return Some(Entry {
                error: e.raw_os_error().unsigned_abs(),
                ..entry
            });
        }
    };
    if !StatxFlags::from_bits_retain(st.stx_mask).contains(WANTED) {
        return Some(Entry { error: 1, ..entry });
    }
    let marks = [
        (StatxAttributes::MOUNT_ROOT, MOUNT_POINT),
        (StatxAttributes::AUTOMOUNT, TRIGGER),
    ];
    Some(Entry {
        kind: kind_of(FileType::from_raw_mode(st.stx_mode.into())),
        dev: device(&st),
        ino: st.stx_ino,
        mount_status: marks
            .iter()
            .filter(|(attribute, _)| st.stx_attributes.contains(*attribute))
            .fold(0, |all, (_, mark)| all | mark),
        links: st.stx_nlink,
        alloc: st.stx_blocks.saturating_mul(512),
        ..entry
    })
}
