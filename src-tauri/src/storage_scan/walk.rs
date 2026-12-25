//! The walker (SPEC-0018 §3.5): `privacy::gate` before every path syscall,
//! then `openat` + `fstat` (roots) or `openat` + `getattrlistbulk` into one
//! reused 256 KiB buffer. Every open is relative to the home fd with
//! `O_NOFOLLOW_ANY`: no component below the home may be a symlink.
//! Iterative DFS, no recursion; regular files are never opened.
//! Budget checks after each directory (§3.7).

#[cfg(unix)]
use std::ffi::OsStr;
#[cfg(unix)]
use std::mem::MaybeUninit;
#[cfg(target_os = "macos")]
use std::os::fd::{AsRawFd, OwnedFd};
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
// The clock of `Budget`: it must not count sleep.
#[cfg(unix)]
pub use std::time::Instant as Awake;

use super::catalog::{self, Root};
#[cfg(any(test, not(target_os = "macos")))]
use super::entry::DATALESS;
use super::entry::{Entry, Kind};
#[cfg(target_os = "windows")]
pub use super::os::{Awake, thread_cpu};
#[cfg(target_os = "macos")]
use super::parse;
#[cfg(not(target_os = "macos"))]
pub use super::reader::DirReader;
use super::tally::{Descend, LINK_CAP, Sums, Tally};
#[cfg(any(test, not(target_os = "macos")))]
use crate::privacy::bases::{Base, Bases};
#[cfg(target_os = "macos")]
use crate::privacy::nofollow;
use crate::privacy::{self, AccessContext, BlockReason, Gate};

#[cfg(target_os = "macos")]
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
#[cfg(unix)]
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

/// Scan-wide CPU and awake wall time (`Awake` stops during sleep).
#[derive(Debug)]
pub struct Budget {
    pub limits: Limits,
    wall_start: Awake,
    cpu_start: Duration,
}

impl Budget {
    pub fn start(limits: Limits) -> Self {
        Self {
            limits,
            wall_start: Awake::now(),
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
    /// Missing, a symlink (in any component below the home), not a
    /// directory, or `Skip`: absent.
    Missing,
    Blocked(BlockReason),
    Read(Option<Stop>),
}

#[derive(Debug)]
pub enum DirError {
    Open(i32),
    Read,
}

/// The syscalls, all below one home. Records every attempted path in test
/// builds (AC-4/AC-5).
#[cfg(target_os = "macos")]
pub struct DirReader {
    buf: Vec<u8>,
    home: PathBuf,
    /// The home, opened once (it may itself be a symlink); `Err(errno)`
    /// makes every later call fail with that errno.
    home_fd: Result<OwnedFd, i32>,
    #[cfg(test)]
    pub attempted: Vec<PathBuf>,
}

#[cfg(target_os = "macos")]
impl DirReader {
    pub fn new(home: &Path) -> Self {
        Self {
            buf: vec![0; BUF_SIZE],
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

    #[allow(clippy::unused_self)]
    fn record(&mut self, _path: &Path) {
        #[cfg(test)]
        self.attempted.push(_path.to_path_buf());
    }

    /// The `stat` of the directory `path`, opened with `O_NOFOLLOW_ANY`:
    /// `ELOOP` for a symlink in any component below the home, `ENOTDIR` for a
    /// non-directory (a regular file is never opened).
    fn stat_dir(&mut self, path: &Path) -> Result<libc::stat, i32> {
        self.record(path);
        let fd = self.open(path)?;
        let mut st = MaybeUninit::<libc::stat>::zeroed();
        // SAFETY: `fd` is open and `st` a valid out-pointer.
        if unsafe { libc::fstat(fd.as_raw_fd(), st.as_mut_ptr()) } != 0 {
            return Err(std::io::Error::last_os_error()
                .raw_os_error()
                .unwrap_or(libc::EIO));
        }
        // SAFETY: fstat succeeded and filled `st`.
        Ok(unsafe { st.assume_init() })
    }

    /// The device of the root `path`; `ENOTDIR` when it is not a directory.
    pub fn root_dev(&mut self, path: &Path) -> Result<u32, i32> {
        let st = self.stat_dir(path)?;
        if st.st_mode & libc::S_IFMT != libc::S_IFDIR {
            return Err(libc::ENOTDIR);
        }
        Ok(st.st_dev as u32)
    }

    /// Opens `dir` (no symlink in any component below the home) and calls
    /// `f` for every entry.
    pub fn read(&mut self, dir: &Path, mut f: impl FnMut(&Entry)) -> Result<(), DirError> {
        self.record(dir);
        let fd = self.open(dir).map_err(DirError::Open)?;
        let mut list = libc::attrlist {
            bitmapcount: libc::ATTR_BIT_MAP_COUNT,
            reserved: 0,
            commonattr: parse::COMMON,
            volattr: 0,
            dirattr: parse::DIR,
            fileattr: parse::FILE,
            forkattr: 0,
        };
        // `fd` closes on drop.
        loop {
            // SAFETY: `fd` is open; `list` and `buf` are valid for the call and
            // `buf.len()` is its real size.
            let n = unsafe {
                libc::getattrlistbulk(
                    fd.as_raw_fd(),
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
        }
    }
}

/// `dir` joined with an entry name.
#[cfg(unix)]
pub fn child(dir: &Path, e: &Entry) -> PathBuf {
    dir.join(OsStr::from_bytes(e.name.to_bytes()))
}

/// The same on Windows, where the reader gives names as UTF-8 (SPEC-0034 §3.4).
#[cfg(target_os = "windows")]
pub fn child(dir: &Path, e: &Entry) -> PathBuf {
    dir.join(e.name.to_string_lossy().as_ref())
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
            io: DirReader::new(&ctx.home),
            tally: Tally::new(limits.hard_links),
            budget: Budget::start(limits),
        }
    }

    /// The no-follow `stat` of a catalog root after `gate` said `Open`: the
    /// root's device, or the outcome that ends this root. A symlink anywhere
    /// below the home (`ELOOP`) makes the root absent.
    pub fn check_root(&mut self, root: &Path, sums: &mut Sums) -> Result<u32, RootOutcome> {
        match privacy::gate(root, self.ctx) {
            Gate::Skip => return Err(RootOutcome::Missing),
            Gate::Blocked(r) => return Err(RootOutcome::Blocked(r)),
            Gate::Open => {}
        }
        match self.io.root_dev(root) {
            Ok(dev) => Ok(dev),
            Err(e) if privacy::root_is_absent(e, root) => Err(RootOutcome::Missing),
            Err(e) => match privacy::classify_root_errno(e, root, self.ctx) {
                Some(r) => Err(RootOutcome::Blocked(r)),
                None => {
                    sums.unreadable_dirs += 1;
                    Err(RootOutcome::Read(None))
                }
            },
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

    /// The directories of a catalog root.
    pub fn expand(&mut self, root: &Root) -> Vec<PathBuf> {
        expand(&mut self.io, self.ctx, root)
    }
}

/// The directories of a catalog root (shared with the cache's path rebuild): a
/// static root as it is, the glob as the folders that are there now.
pub fn expand(io: &mut DirReader, ctx: &AccessContext, root: &Root) -> Vec<PathBuf> {
    match root {
        Root::Fixed(_) => catalog::path_of(root, &ctx.home).into_iter().collect(),
        #[cfg(target_os = "macos")]
        Root::DeviceSupportGlob => device_support_dirs(io, ctx),
        #[cfg(any(test, not(target_os = "macos")))]
        Root::In(..) => catalog::path_of(root, &ctx.home).into_iter().collect(),
        #[cfg(any(test, not(target_os = "macos")))]
        Root::Each(base, parent, rel) => each(io, ctx, *base, parent, rel),
        #[cfg(target_os = "windows")]
        Root::WslDisks => {
            let bases = Bases::of(&ctx.home);
            let paths = super::os::wsl_base_paths();
            paths.iter().filter_map(|p| bases.wsl_disk(p)).collect()
        }
        #[cfg(any(all(test, target_os = "macos"), target_os = "linux"))]
        Root::WslDisks => Vec::new(),
    }
}

/// `rel` in every real folder directly in `parent`: links, mounts and cloud
/// folders are left out (SPEC-0034 §3.5).
#[cfg(any(test, not(target_os = "macos")))]
fn each(
    io: &mut DirReader,
    ctx: &AccessContext,
    base: Base,
    parent: &str,
    rel: &str,
) -> Vec<PathBuf> {
    let bases = Bases::of(&ctx.home);
    let Some(parent) = bases.join(base, parent) else {
        return Vec::new();
    };
    if privacy::gate(&parent, ctx) != Gate::Open || io.root_dev(&parent).is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let _ = io.read(&parent, |e| {
        let here = e.mount_status == 0 && e.flags & DATALESS == 0;
        if e.kind == Kind::Dir && e.error == 0 && here {
            out.push(bases.style.join(&child(&parent, e), rel));
        }
    });
    out.sort();
    out
}

/// Every `Library/Developer/Xcode/*DeviceSupport` directory, behind `gate`
/// and the no-follow open.
#[cfg(target_os = "macos")]
pub fn device_support_dirs(io: &mut DirReader, ctx: &AccessContext) -> Vec<PathBuf> {
    let xcode = ctx.home.join(catalog::XCODE_DIR);
    if privacy::gate(&xcode, ctx) != Gate::Open {
        return Vec::new();
    }
    let mut out = Vec::new();
    let _ = io.read(&xcode, |e| {
        if e.kind == Kind::Dir && e.error == 0 && catalog::is_device_support(e.name.to_bytes()) {
            out.push(child(&xcode, e));
        }
    });
    out.sort();
    out
}
