//! SPEC-0034 AC-3 to AC-6, AC-9 and AC-11: real folders on Windows and Linux.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::entry::{Entry, Kind};
use super::reader::DirReader;
use super::run::{self, ScanOptions, ScanOutput};
use super::walk::{DirError, Limits, thread_cpu};
use super::{CategoryId, CategoryResult, CategoryStatus, PartId, os};
use crate::privacy::{self, BlockReason, FdaState};

/// Removes its tree at the end, also after a failed test.
pub struct Fixture(pub PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Fixture {
    /// An empty home. Also makes this thread one that may scan.
    pub fn new(name: &str) -> Self {
        assert_eq!(os::forbid_materialisation(), 0);
        let dir =
            std::env::temp_dir().join(format!("breathbar-0034-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let real = dir.canonicalize().unwrap();
        #[cfg(target_os = "windows")]
        let real: PathBuf = privacy::bases::without_verbatim(real.to_str().unwrap())
            .unwrap()
            .into();
        Self(real)
    }

    /// `rel` uses `/`.
    pub fn at(&self, rel: &str) -> PathBuf {
        self.0.join(rel.split('/').collect::<PathBuf>())
    }

    pub fn file(&self, rel: &str, bytes: usize) -> PathBuf {
        let path = self.at(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, vec![7u8; bytes]).unwrap();
        path
    }

    /// A new file that is open until the value is dropped, and shared with nobody.
    /// Never closed before: a virus scanner opens what was just closed.
    #[cfg(target_os = "windows")]
    pub fn hold(&self, rel: &str) -> fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        let path = self.at(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true).share_mode(0);
        options.open(path).unwrap()
    }

    pub fn scan(&self, options: &ScanOptions, downloads: bool) -> ScanOutput {
        let ctx = privacy::access_context(&self.0, FdaState::Granted, downloads, false, None);
        run::scan(&ctx, options)
    }
}

pub fn options(node_modules: bool) -> ScanOptions {
    ScanOptions {
        node_modules,
        docker_installed: true,
        limits: Limits::default(),
    }
}

pub fn category(out: &ScanOutput, id: CategoryId) -> Option<&CategoryResult> {
    out.categories.iter().find(|c| c.id == id)
}

/// A link to a folder: a junction on Windows, which needs no rights.
pub fn link(target: &Path, at: &Path) {
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    #[cfg(target_os = "linux")]
    std::os::unix::fs::symlink(target, at).unwrap();
    #[cfg(target_os = "windows")]
    {
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([at, target])
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
    }
}

/// What the file takes on the disk, asked in another way than the scan does.
#[cfg(target_os = "linux")]
pub fn allocated(file: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    fs::symlink_metadata(file).unwrap().blocks() * 512
}

#[cfg(target_os = "windows")]
pub fn allocated(file: &Path) -> u64 {
    allocated_of(&fs::File::open(file).unwrap())
}

#[cfg(target_os = "windows")]
pub fn allocated_of(open: &fs::File) -> u64 {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        FILE_STANDARD_INFO, FileStandardInfo, GetFileInformationByHandleEx,
    };
    let mut info = FILE_STANDARD_INFO::default();
    // SAFETY: `open` lives for the call; `info` has the size of its class.
    unsafe {
        GetFileInformationByHandleEx(
            HANDLE(open.as_raw_handle()),
            FileStandardInfo,
            (&raw mut info).cast(),
            size_of::<FILE_STANDARD_INFO>() as u32,
        )
    }
    .unwrap();
    u64::try_from(info.AllocationSize).unwrap()
}

/// `(name, kind, error)` of every entry, sorted.
pub fn list(io: &mut DirReader, dir: &Path) -> Result<Vec<(String, Kind, u32)>, DirError> {
    let mut all = Vec::new();
    io.read(dir, |e: &Entry| {
        all.push((e.name.to_string_lossy().into_owned(), e.kind, e.error));
    })?;
    all.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(all)
}

#[test]
fn normal_folder_opens() {
    let home = Fixture::new("normal");
    home.file("place/one", 10);
    home.file("place/sub/two", 10);
    fs::create_dir_all(home.at("place/empty")).unwrap();
    let mut io = DirReader::new(&home.0);
    assert!(io.root_dev(&home.at("place")).is_ok());
    assert_eq!(io.take_refused(), None);
    let all = list(&mut io, &home.at("place")).unwrap();
    let want = [
        ("empty".to_owned(), Kind::Dir, 0),
        ("one".to_owned(), Kind::File, 0),
        ("sub".to_owned(), Kind::Dir, 0),
    ];
    assert_eq!(all, want);
    assert_eq!(list(&mut io, &home.at("place/empty")).unwrap(), []);
    // The home itself, for the search.
    assert_eq!(list(&mut io, &home.0).unwrap().len(), 1);
    // A file is not opened, and what is missing is not worth a line in the log.
    assert!(io.root_dev(&home.at("place/one")).is_err());
    io.take_refused();
    assert!(io.root_dev(&home.at("place/nothing")).is_err());
    assert_eq!(io.take_refused(), None);
    // Outside its base nothing opens.
    #[cfg(target_os = "windows")]
    let outside = [r"D:\", r"C:\", r"\\localhost\c$\Windows"];
    #[cfg(target_os = "linux")]
    let outside = ["/etc", "/"];
    for path in outside {
        assert!(io.root_dev(Path::new(path)).is_err(), "{path}");
    }
}

/// More entries than one buffer holds.
#[test]
fn long_listings_are_complete() {
    let home = Fixture::new("many");
    let dir = home.at("place");
    fs::create_dir_all(&dir).unwrap();
    for i in 0..4000 {
        fs::write(
            dir.join(format!("a rather long name of a file {i:05}")),
            b"",
        )
        .unwrap();
    }
    let all = list(&mut DirReader::new(&home.0), &dir).unwrap();
    assert_eq!(all.len(), 4000);
    let last = all.last().unwrap();
    assert_eq!(last.0, "a rather long name of a file 03999");
}

#[test]
fn long_and_accented_paths() {
    let home = Fixture::new("long");
    let deep = "uma pasta com nome comprido e acentuação/".repeat(9);
    let rel = format!(".cargo/registry/{deep}arquivo da Júlia 📁");
    let file = home.file(&rel, 5000);
    assert!(file.as_os_str().len() > 300);
    let mut io = DirReader::new(&home.0);
    let all = list(&mut io, file.parent().unwrap()).unwrap();
    assert_eq!(all, [("arquivo da Júlia 📁".to_owned(), Kind::File, 0)]);
    let out = home.scan(&options(false), false);
    let packages = category(&out, CategoryId::PackageCaches).unwrap();
    assert_eq!(packages.bytes, allocated(&file));
    assert_eq!(packages.unreadable_dirs, 0);
}

#[test]
fn links_are_never_entered() {
    let home = Fixture::new("links");
    home.file("outside/registry/big", 3_000_000);
    home.file("outside/repository/big", 3_000_000);
    // The root is a link; a link in the middle of the path; one inside.
    link(&home.at("outside/registry"), &home.at(".cargo/registry"));
    link(&home.at("outside"), &home.at(".m2"));
    let real = home.file(".gradle/caches/real", 5000);
    link(&home.at("outside"), &home.at(".gradle/caches/link"));
    // The search of `node_modules` neither.
    home.file("outside/app/node_modules/big", 3_000_000);
    link(&home.at("outside/app"), &home.at("code/app"));
    link(
        &home.at("outside/app/node_modules"),
        &home.at("code/node_modules"),
    );

    let mut io = DirReader::new(&home.0);
    for path in [
        ".cargo/registry",
        ".m2",
        ".m2/repository",
        "code/app/node_modules",
    ] {
        let path = home.at(path);
        assert!(path.is_dir(), "{path:?} leads somewhere");
        assert!(io.root_dev(&path).is_err(), "{path:?}");
        // Not like a place that is not there, also when the link is the last name.
        assert!(io.take_refused().is_some(), "{path:?}");
        let refused = list(&mut io, &path).unwrap_err();
        #[cfg(target_os = "linux")]
        assert!(matches!(refused, DirError::Open(libc::ELOOP)), "{path:?}");
        #[cfg(target_os = "windows")]
        assert!(matches!(refused, DirError::Open(_)), "{path:?}");
    }
    assert!(io.root_dev(&home.at("missing")).is_err());
    assert_eq!(io.take_refused(), None);
    let inside = list(&mut io, &home.at(".gradle/caches")).unwrap();
    let want = [
        ("link".to_owned(), Kind::Symlink, 0),
        ("real".to_owned(), Kind::File, 0),
    ];
    assert_eq!(inside, want);

    let out = home.scan(&options(false), false);
    let packages = category(&out, CategoryId::PackageCaches).unwrap();
    assert_eq!(packages.parts, [(PartId::Gradle, allocated(&real))]);
    assert_eq!(packages.unreadable_dirs, 0);
    assert_eq!(packages.status, CategoryStatus::Measured);
    assert!(!out.attempted.iter().any(|p| p.ends_with("link")));

    // Only the real folder of the search is found.
    let out = home.scan(&options(true), false);
    let modules = category(&out, CategoryId::NodeModules).unwrap();
    let found: Vec<_> = modules.paths.iter().map(|p| p.path.clone()).collect();
    assert_eq!(found, [home.at("outside/app/node_modules")]);
}

#[cfg(target_os = "linux")]
#[test]
fn mounts_are_never_entered() {
    use super::entry::MOUNT_POINT;
    use super::tally::{Descend, Sums, Tally};
    use crate::privacy::nofollow;

    let root = Path::new("/");
    let fd = nofollow::open_home(root).unwrap();
    let refused = nofollow::open_dir_below(&fd, root, Path::new("/proc"));
    assert_eq!(refused.err(), Some(libc::EXDEV));

    let mut io = DirReader::new(root);
    let dev = io.root_dev(root).unwrap();
    let mut seen = 0;
    io.read(root, |e| {
        if e.name == c"proc" {
            seen += 1;
            assert_eq!((e.kind, e.error), (Kind::Dir, 0));
            assert_eq!(e.mount_status & MOUNT_POINT, MOUNT_POINT);
            let mut tally = Tally::new(1);
            let descend = tally.add(e, dev, &mut Sums::default());
            assert_eq!((descend, tally.mounts_skipped), (Descend::No, 1));
        }
    })
    .unwrap();
    assert_eq!(seen, 1);
}

#[test]
fn tree_matches_allocated_size() {
    let home = Fixture::new("sizes");
    let mut want = 0;
    for (i, size) in [5000, 70_000, 1 << 20, 3_333_333].into_iter().enumerate() {
        want += allocated(&home.file(&format!(".cargo/registry/{i}/{i}/file"), size));
        want += allocated(&home.file(&format!(".m2/repository/{i}"), size));
    }
    assert!(want > 8_000_000, "{want}");
    let out = home.scan(&options(false), false);
    let packages = category(&out, CategoryId::PackageCaches).unwrap();
    assert_eq!(packages.bytes, want);
    assert_eq!(packages.status, CategoryStatus::Measured);
    let parts: Vec<PartId> = packages.parts.iter().map(|(p, _)| *p).collect();
    assert_eq!(parts, [PartId::Cargo, PartId::Maven]);
}

/// The second folder is one of the places with a whole Windows, which only the
/// reader of Windows must know by name.
#[test]
fn hard_link_counts_once() {
    let home = Fixture::new("hard");
    let system = home.file(".cargo/registry/Windows.old/WinSxS/file", 100_000);
    let system32 = home.at(".cargo/registry/Windows.old/System32");
    fs::create_dir_all(&system32).unwrap();
    fs::hard_link(&system, system32.join("file")).unwrap();
    let file = home.file("code/app/node_modules/a/file", 100_000);
    let second = home.at("code/app/node_modules/b");
    fs::create_dir_all(&second).unwrap();
    fs::hard_link(&file, second.join("file")).unwrap();
    // Another file of the same size counts.
    let other = home.file("code/app/node_modules/c/file", 100_000);
    let out = home.scan(&options(true), false);
    let modules = category(&out, CategoryId::NodeModules).unwrap();
    assert_eq!(modules.bytes, allocated(&file) + allocated(&other));
    assert_eq!(modules.node_modules_dirs, 1);
    let packages = category(&out, CategoryId::PackageCaches).unwrap();
    assert_eq!(packages.bytes, allocated(&system));
}

#[cfg(target_os = "linux")]
#[test]
fn sparse_file() {
    use std::os::unix::fs::FileExt;
    let home = Fixture::new("sparse");
    let path = home.file(".cargo/registry/disk.img", 0);
    let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.write_all_at(b"end", 50 << 20).unwrap();
    drop(file);
    let out = home.scan(&options(false), false);
    let bytes = category(&out, CategoryId::PackageCaches).unwrap().bytes;
    assert_eq!(bytes, allocated(&path));
    assert!(bytes > 0 && bytes < 1 << 20, "{bytes}");
}

#[cfg(target_os = "linux")]
#[test]
fn refused_root_is_left_out() {
    use std::os::unix::fs::PermissionsExt;
    let home = Fixture::new("refused");
    let chmod = |rel: &str, mode: u32| {
        fs::set_permissions(home.at(rel), fs::Permissions::from_mode(mode)).unwrap();
    };
    home.file(".m2/repository/x", 5000);
    home.file(".docker/desktop/vms/0/data/closed/x", 5000);
    chmod(".m2/repository", 0o000);
    chmod(".docker/desktop/vms/0/data/closed", 0o000);
    if fs::read_dir(home.at(".m2/repository")).is_ok() {
        eprintln!("root reads everything: nothing to check");
        return;
    }
    let mut io = DirReader::new(&home.0);
    let refused = io.root_dev(&home.at(".m2/repository"));
    assert_eq!(refused, Err(libc::EACCES));
    assert_eq!(io.take_refused(), Some(libc::EACCES));
    let out = home.scan(&options(false), true);
    chmod(".m2/repository", 0o755);
    chmod(".docker/desktop/vms/0/data/closed", 0o755);
    assert!(category(&out, CategoryId::PackageCaches).is_none());
    assert_eq!(out.blocked, [], "no place to unblock");
    // Below a root it counts, and the row says "at least".
    let docker = category(&out, CategoryId::Docker).unwrap();
    assert_eq!((docker.unreadable_dirs, docker.bytes), (1, 0));
}

#[test]
fn tiny_budget_is_partial() {
    let home = Fixture::new("budget");
    home.file(".cargo/registry/x", 5000);
    home.file(".m2/repository/x", 5000);
    let docker = if cfg!(target_os = "windows") {
        "AppData/Local/Docker/wsl/x"
    } else {
        ".docker/desktop/vms/0/data/x"
    };
    home.file(docker, 5000);
    let mut tiny = options(false);
    tiny.limits.cpu = Duration::ZERO;
    let out = home.scan(&tiny, false);
    let status = |id| category(&out, id).map(|c| c.status);
    assert_eq!(
        status(CategoryId::PackageCaches),
        Some(CategoryStatus::Partial)
    );
    assert_eq!(status(CategoryId::Docker), Some(CategoryStatus::Skipped));
    let downloads = category(&out, CategoryId::Downloads).unwrap();
    let reason = Some(BlockReason::DownloadsNotAllowed);
    assert_eq!(downloads.blocked_reason, reason);
}

/// For `os::tests` of both systems. Windows moves this clock 64 times a second.
pub fn assert_cpu_clock_moves() {
    let start = thread_cpu();
    let wall = Instant::now();
    let mut x = 0u64;
    while thread_cpu() - start < Duration::from_millis(40) {
        x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(1));
        assert!(wall.elapsed() < Duration::from_secs(60), "no CPU time");
    }
    // Sleep is no work.
    let before = thread_cpu();
    std::thread::sleep(Duration::from_millis(200));
    assert!(thread_cpu() - before < Duration::from_millis(100));
}
