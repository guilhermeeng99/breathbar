//! The walker (SPEC-0018 §3.5): `privacy::gate` before every path syscall,
//! then `lstat` (roots) or `open` + `getattrlistbulk` into one reused 256 KiB
//! buffer. Iterative DFS, no recursion; regular files are never opened.
//! Budget checks after each directory (§3.7).

use std::ffi::{CString, OsStr};
use std::mem::MaybeUninit;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::catalog;
use super::parse::{self, Entry, Kind};
use super::tally::{Descend, LINK_CAP, Sums, Tally};
use crate::privacy::{self, AccessContext, BlockReason, Gate};

const BUF_SIZE: usize = 256 * 1024;

/// The cost caps of §3.7 (injectable for tests).
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub cpu: Duration,
    pub wall: Duration,
    pub entries_per_category: u64,
    pub search_visits: u32,
    pub hard_links: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            cpu: Duration::from_secs(60),
            wall: Duration::from_secs(15 * 60),
            entries_per_category: 3_000_000,
            search_visits: 200_000,
            hard_links: LINK_CAP,
        }
    }
}

/// The calling thread's CPU time.
pub fn thread_cpu() -> Duration {
    let mut ts = MaybeUninit::<libc::timespec>::zeroed();
    // SAFETY: `ts` is a valid out-pointer; the clock id is a constant.
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, ts.as_mut_ptr()) };
    if rc != 0 {
        return Duration::ZERO;
    }
    // SAFETY: clock_gettime succeeded and filled `ts` (it was zeroed anyway).
    let ts = unsafe { ts.assume_init() };
    Duration::new(
        u64::try_from(ts.tv_sec).unwrap_or(0),
        u32::try_from(ts.tv_nsec).unwrap_or(0),
    )
}

/// Scan-wide CPU and awake wall time (`Instant` stops during sleep).
#[derive(Debug)]
pub struct Budget {
    pub limits: Limits,
    wall_start: Instant,
    cpu_start: Duration,
}

impl Budget {
    pub fn start(limits: Limits) -> Self {
        Self {
            limits,
            wall_start: Instant::now(),
            cpu_start: thread_cpu(),
        }
    }
    pub fn cpu_used(&self) -> Duration {
        thread_cpu().saturating_sub(self.cpu_start)
    }
    pub fn wall_used(&self) -> Duration {
        self.wall_start.elapsed()
    }
    pub fn scan_exhausted(&self) -> bool {
        self.cpu_used() >= self.limits.cpu || self.wall_used() >= self.limits.wall
    }
}

/// Why a walk stopped early.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// CPU or wall cap: this category `Partial`, the rest `Skipped`.
    Scan,
    /// Entries per category: this category `Partial`, the scan continues.
    Entries,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootOutcome {
    /// Missing, a symlink, not a directory, or `Skip`: absent.
    Missing,
    Blocked(BlockReason),
    Read(Option<Stop>),
}

#[derive(Debug)]
pub enum DirError {
    Open(i32),
    Read,
}

fn errno() -> i32 {
    std::io::Error::last_os_error()
        .raw_os_error()
        .unwrap_or(libc::EIO)
}

fn cpath(path: &Path) -> Result<CString, i32> {
    CString::new(path.as_os_str().as_bytes()).map_err(|_| libc::EINVAL)
}

/// The syscalls. Records every attempted path in test builds (AC-4/AC-5).
pub struct DirReader {
    buf: Vec<u8>,
    #[cfg(test)]
    pub attempted: Vec<PathBuf>,
}

impl DirReader {
    pub fn new() -> Self {
        Self {
            buf: vec![0; BUF_SIZE],
            #[cfg(test)]
            attempted: Vec::new(),
        }
    }

    #[allow(clippy::unused_self)]
    fn record(&mut self, _path: &Path) {
        #[cfg(test)]
        self.attempted.push(_path.to_path_buf());
    }

    pub fn lstat(&mut self, path: &Path) -> Result<libc::stat, i32> {
        self.record(path);
        let c = cpath(path)?;
        let mut st = MaybeUninit::<libc::stat>::zeroed();
        // SAFETY: `c` is NUL-terminated and `st` a valid out-pointer.
        if unsafe { libc::lstat(c.as_ptr(), st.as_mut_ptr()) } != 0 {
            return Err(errno());
        }
        // SAFETY: lstat succeeded and filled `st`.
        Ok(unsafe { st.assume_init() })
    }

    /// Opens `dir` (never following a symlink) and calls `f` for every entry.
    pub fn read(&mut self, dir: &Path, mut f: impl FnMut(&Entry)) -> Result<(), DirError> {
        self.record(dir);
        let c = cpath(dir).map_err(DirError::Open)?;
        let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        // SAFETY: `c` is a valid NUL-terminated path.
        let fd = unsafe { libc::open(c.as_ptr(), flags) };
        if fd < 0 {
            return Err(DirError::Open(errno()));
        }
        let mut list = libc::attrlist {
            bitmapcount: libc::ATTR_BIT_MAP_COUNT,
            reserved: 0,
            commonattr: parse::COMMON,
            volattr: 0,
            dirattr: parse::DIR,
            fileattr: parse::FILE,
            forkattr: 0,
        };
        let result = loop {
            // SAFETY: `fd` is open; `list` and `buf` are valid for the call and
            // `buf.len()` is its real size.
            let n = unsafe {
                libc::getattrlistbulk(
                    fd,
                    (&raw mut list).cast(),
                    self.buf.as_mut_ptr().cast(),
                    self.buf.len(),
                    u64::from(libc::FSOPT_PACK_INVAL_ATTRS),
                )
            };
            if n < 0 {
                break Err(DirError::Read);
            }
            if n == 0 {
                break Ok(());
            }
            match parse::parse(&self.buf, n as usize) {
                Ok(entries) => entries.iter().for_each(&mut f),
                Err(_) => break Err(DirError::Read),
            }
        };
        // SAFETY: `fd` was opened above and is closed exactly once.
        unsafe { libc::close(fd) };
        result
    }
}

/// `dir` joined with an entry name.
pub fn child(dir: &Path, e: &Entry) -> PathBuf {
    dir.join(OsStr::from_bytes(e.name.to_bytes()))
}

pub struct Walker<'a> {
    pub ctx: &'a AccessContext,
    pub io: DirReader,
    pub tally: Tally,
    pub budget: Budget,
}

impl<'a> Walker<'a> {
    pub fn new(ctx: &'a AccessContext, limits: Limits) -> Self {
        Self {
            ctx,
            io: DirReader::new(),
            tally: Tally::new(limits.hard_links),
            budget: Budget::start(limits),
        }
    }

    /// The `lstat` of a catalog root after `gate` said `Open`: the root's
    /// device, or the outcome that ends this root.
    pub fn check_root(&mut self, root: &Path, sums: &mut Sums) -> Result<u32, RootOutcome> {
        match privacy::gate(root, self.ctx) {
            Gate::Skip => return Err(RootOutcome::Missing),
            Gate::Blocked(r) => return Err(RootOutcome::Blocked(r)),
            Gate::Open => {}
        }
        match self.io.lstat(root) {
            Err(libc::ENOENT | libc::ENOTDIR) => Err(RootOutcome::Missing),
            Err(e) => match privacy::classify_root_errno(e, root, self.ctx) {
                Some(r) => Err(RootOutcome::Blocked(r)),
                None => {
                    sums.unreadable_dirs += 1;
                    Err(RootOutcome::Read(None))
                }
            },
            Ok(st) if st.st_mode & libc::S_IFMT != libc::S_IFDIR => Err(RootOutcome::Missing),
            Ok(st) => Ok(st.st_dev as u32),
        }
    }

    /// Walks one catalog root (or a found `node_modules`) into `sums`,
    /// skipping `carve` paths.
    pub fn walk_root(&mut self, root: &Path, carve: &[PathBuf], sums: &mut Sums) -> RootOutcome {
        let root_dev = match self.check_root(root, sums) {
            Ok(dev) => dev,
            Err(outcome) => return outcome,
        };
        self.walk_from(root, root_dev, true, carve, sums)
    }

    /// The DFS below an already checked directory.
    pub fn walk_from(
        &mut self,
        root: &Path,
        root_dev: u32,
        classify_root: bool,
        carve: &[PathBuf],
        sums: &mut Sums,
    ) -> RootOutcome {
        let mut stack: Vec<(PathBuf, bool)> = vec![(root.to_path_buf(), true)];
        while let Some((dir, is_root)) = stack.pop() {
            if !is_root {
                match privacy::gate(&dir, self.ctx) {
                    Gate::Open => {}
                    Gate::Skip => continue,
                    Gate::Blocked(_) => {
                        sums.unreadable_dirs += 1;
                        continue;
                    }
                }
            }
            let tally = &mut self.tally;
            let read = self.io.read(&dir, |e| {
                if tally.add(e, root_dev, sums) == Descend::Yes {
                    let c = child(&dir, e);
                    if !carve.contains(&c) {
                        stack.push((c, false));
                    }
                }
            });
            match read {
                Ok(()) => {}
                Err(DirError::Open(e)) if is_root && classify_root => {
                    match privacy::classify_root_errno(e, &dir, self.ctx) {
                        Some(r) => return RootOutcome::Blocked(r),
                        None => sums.unreadable_dirs += 1,
                    }
                }
                Err(_) => sums.unreadable_dirs += 1,
            }
            if self.budget.scan_exhausted() {
                return RootOutcome::Read(Some(Stop::Scan));
            }
            if sums.entries >= self.budget.limits.entries_per_category {
                return RootOutcome::Read(Some(Stop::Entries));
            }
        }
        RootOutcome::Read(None)
    }

    /// Every `Library/Developer/Xcode/*DeviceSupport` directory.
    pub fn device_support_roots(&mut self) -> Vec<PathBuf> {
        let xcode = self.ctx.home.join(catalog::XCODE_DIR);
        if privacy::gate(&xcode, self.ctx) != Gate::Open {
            return Vec::new();
        }
        match self.io.lstat(&xcode) {
            Ok(st) if st.st_mode & libc::S_IFMT == libc::S_IFDIR => {}
            _ => return Vec::new(),
        }
        let mut out = Vec::new();
        let _ = self.io.read(&xcode, |e| {
            if e.kind == Kind::Dir && e.error == 0 && catalog::is_device_support(e.name.to_bytes())
            {
                out.push(child(&xcode, e));
            }
        });
        out.sort();
        out
    }
}
