//! SPEC-0019 AC-1, AC-2, AC-3 (classification), AC-4 (`BeforeScan` part) and
//! AC-21, written with SPEC-0018 (which merges first).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::fda::{self, Opener};
use super::*;

const HOME: &str = "/Users/u";

fn ctx(fda: FdaState, scan_downloads: bool, downloads_denied: bool) -> AccessContext {
    access_context(Path::new(HOME), fda, scan_downloads, downloads_denied, None)
}

fn g(path: &str, c: &AccessContext) -> Gate {
    gate(Path::new(path), c)
}

/// Fake opener: a result per relative path, `ENOENT` by default; records calls.
struct FakeOpener {
    results: HashMap<&'static str, Result<(), i32>>,
    calls: RefCell<Vec<PathBuf>>,
}

impl FakeOpener {
    fn new(results: &[(&'static str, Result<(), i32>)]) -> Self {
        Self {
            results: results.iter().copied().collect(),
            calls: RefCell::new(Vec::new()),
        }
    }
}

impl Opener for FakeOpener {
    fn open_dir(&self, home: &Path, rel: &str) -> Result<(), i32> {
        self.calls.borrow_mut().push(home.join(rel));
        *self.results.get(rel).unwrap_or(&Err(libc::ENOENT))
    }
}

#[test]
fn probe_order_and_results() {
    let all_missing = FakeOpener::new(&[]);
    assert_eq!(fda::probe(Path::new(HOME), &all_missing), FdaState::Unknown);
    let calls: Vec<PathBuf> = all_missing.calls.into_inner();
    let want: Vec<PathBuf> = [
        "Library/Safari",
        ".Trash",
        "Library/Mail",
        "Library/Messages",
    ]
    .iter()
    .map(|r| Path::new(HOME).join(r))
    .collect();
    assert_eq!(calls, want);
    assert!(
        calls.iter().all(|p| p.starts_with(HOME)),
        "no path outside the home (no TCC.db)"
    );

    let first_ok = FakeOpener::new(&[("Library/Safari", Ok(()))]);
    assert_eq!(fda::probe(Path::new(HOME), &first_ok), FdaState::Granted);
    assert_eq!(first_ok.calls.borrow().len(), 1, "later probes not called");

    let denied = FakeOpener::new(&[("Library/Safari", Err(libc::EPERM))]);
    assert_eq!(fda::probe(Path::new(HOME), &denied), FdaState::Denied);

    let eacces = FakeOpener::new(&[(".Trash", Err(libc::EACCES))]);
    assert_eq!(fda::probe(Path::new(HOME), &eacces), FdaState::Unknown);

    let late_ok = FakeOpener::new(&[
        ("Library/Safari", Err(libc::EPERM)),
        ("Library/Mail", Ok(())),
    ]);
    assert_eq!(fda::probe(Path::new(HOME), &late_ok), FdaState::Granted);
}

#[test]
fn real_opener_flags() {
    assert_eq!(
        super::nofollow::DIR_FLAGS,
        libc::O_RDONLY
            | libc::O_DIRECTORY
            | libc::O_NOFOLLOW_ANY
            | libc::O_NONBLOCK
            | libc::O_CLOEXEC
    );
    let src = include_str!("fda.rs");
    assert!(
        src.contains("nofollow::open_dir_below"),
        "the probe uses DIR_FLAGS"
    );
    assert!(!src.contains("libc::read"), "the probe never reads");
    assert!(!src.contains("TCC.db"));
}

#[test]
fn gate_skip_rows_and_look_alikes() {
    let c = ctx(FdaState::Granted, true, false);
    for skip in [
        "/Users/u/Desktop",
        "/Users/u/Desktop/x",
        "/Users/u/DESKTOP",
        "/Users/u/Documents",
        "/Users/u/Library/Mobile Documents/com~apple~CloudDocs",
        "/Users/u/Library/CloudStorage/Dropbox",
        "/Users/u/Pictures/Photos Library.photoslibrary",
        "/Users/u/Pictures/a/b/Old.photoslibrary/database",
        "/Users/u/Library/Application Support/AddressBook",
        "/Users/u/Library/Calendars",
        // Media caches (MediaLibrary prompt seen in the SPEC-0018 AC-12 run).
        "/Users/u/Library/Caches/com.apple.iTunesCloud",
        "/Users/u/Library/Caches/com.apple.Music/x",
        "/Users/u/Library/Caches/com.apple.AMPLibraryAgent",
        "/Users/u/Library/Caches/com.apple.TV",
        "/Volumes/X",
        "/private/var",
        "/Users/other/Library/Caches",
        "/Users/u/Documents/../Library/Caches",
        "/Users/u/Library/./Caches",
        "Library/Caches",
        "/Users",
    ] {
        assert_eq!(g(skip, &c), Gate::Skip, "{skip}");
    }
    for open in [
        "/Users/u",
        "/Users/u/Desktop2",
        "/Users/u/Library/Caches",
        "/Users/u/Library/Caches/",
        "/Users/u//Library/Caches",
        "/Users/u/Library/Developer/Xcode/DerivedData",
        "/Users/u/.npm",
        "/Users/u/Library/Caches/com.apple.Safari",
        "/Users/u/Library/Caches/com.apple.TVx",
    ] {
        assert_eq!(g(open, &c), Gate::Open, "{open}");
    }
}

#[test]
fn gate_downloads_consent() {
    let p = "/Users/u/Downloads/a";
    assert_eq!(
        g(p, &ctx(FdaState::Granted, false, false)),
        Gate::Blocked(BlockReason::DownloadsNotAllowed)
    );
    assert_eq!(g(p, &ctx(FdaState::Granted, true, false)), Gate::Open);
    assert_eq!(
        g(p, &ctx(FdaState::Granted, true, true)),
        Gate::Blocked(BlockReason::DownloadsDenied)
    );
    assert_eq!(
        g(p, &ctx(FdaState::Granted, false, true)),
        Gate::Blocked(BlockReason::DownloadsDenied)
    );
}

#[test]
fn gate_fda_places_and_containers() {
    let places = [
        "/Users/u/.Trash",
        "/Users/u/Library/Mail",
        "/Users/u/Library/Messages/Attachments",
        "/Users/u/Library/Application Support/MobileSync/Backup",
        "/Users/u/Library/Safari",
        "/Users/u/Library/Containers",
        "/Users/u/Library/Containers/com.docker.docker/Data/vms",
        "/Users/u/Library/Group Containers/x",
    ];
    for fda in [FdaState::Granted, FdaState::Denied, FdaState::Unknown] {
        let c = ctx(fda, false, false);
        for p in places {
            let want = if fda == FdaState::Granted {
                Gate::Open
            } else {
                Gate::Blocked(BlockReason::FullDiskAccess)
            };
            assert_eq!(g(p, &c), want, "{p} {fda:?}");
        }
    }
}

#[test]
fn classify_root_errno_table() {
    let trash = Path::new("/Users/u/.Trash");
    let downloads = Path::new("/Users/u/Downloads");
    let caches = Path::new("/Users/u/Library/Caches");
    for fda in [FdaState::Granted, FdaState::Denied, FdaState::Unknown] {
        let c = ctx(fda, true, false);
        let fda_reason = if fda == FdaState::Granted {
            BlockReason::System
        } else {
            BlockReason::FullDiskAccess
        };
        assert_eq!(
            classify_root_errno(libc::EPERM, trash, &c),
            Some(fda_reason)
        );
        assert_eq!(
            classify_root_errno(libc::EPERM, downloads, &c),
            Some(BlockReason::DownloadsDenied)
        );
        assert_eq!(
            classify_root_errno(libc::EPERM, caches, &c),
            Some(BlockReason::System)
        );
        for root in [trash, downloads, caches] {
            assert_eq!(
                classify_root_errno(libc::EACCES, root, &c),
                Some(BlockReason::System)
            );
            assert_eq!(classify_root_errno(libc::ELOOP, root, &c), None);
            assert_eq!(classify_root_errno(libc::ENOENT, root, &c), None);
        }
    }
}

#[test]
fn access_context_fake_only_narrows() {
    let home = Path::new(HOME);
    let fake = |value, fixture_home| {
        Some(FakeFda {
            value,
            fixture_home,
        })
    };
    for value in [FdaState::Denied, FdaState::Unknown] {
        let c = access_context(home, FdaState::Granted, false, false, fake(value, false));
        assert_eq!(c.fda, value);
        assert_eq!(
            g("/Users/u/.Trash", &c),
            Gate::Blocked(BlockReason::FullDiskAccess)
        );
        assert_eq!(
            g("/Users/u/Library/Containers/x", &c),
            Gate::Blocked(BlockReason::FullDiskAccess)
        );
    }
    let c = access_context(
        home,
        FdaState::Denied,
        false,
        false,
        fake(FdaState::Granted, false),
    );
    assert_eq!(
        c.fda,
        FdaState::Denied,
        "fake grant ignored on the real home"
    );
    let c = access_context(
        home,
        FdaState::Denied,
        false,
        false,
        fake(FdaState::Granted, true),
    );
    assert_eq!(
        c.fda,
        FdaState::Granted,
        "fake grant honoured with a fixture home"
    );
    for real in [FdaState::Granted, FdaState::Denied, FdaState::Unknown] {
        assert_eq!(access_context(home, real, false, false, None).fda, real);
    }
    assert_eq!(parse_fake_fda("granted"), Some(FdaState::Granted));
    assert_eq!(parse_fake_fda("Granted"), None);
}

#[test]
fn fake_fda_is_read_only_in_debug_builds() {
    let src = include_str!("../storage_scan/mod.rs");
    let at = src.find("BREATHBAR_FAKE_FDA\")").unwrap();
    let gate = src[..at].rfind("#[cfg(debug_assertions)]").unwrap();
    assert!(
        src[gate..at].contains("impl ScanConfig"),
        "read only inside the debug impl"
    );
}

#[test]
fn refresh_before_scan_probes_on_the_caller_thread() {
    assert_eq!(AccessState::default().fda, FdaState::Unknown);
    assert!(AccessState::default().checked_at.is_none());
    struct ThreadOpener(RefCell<Vec<std::thread::ThreadId>>);
    impl Opener for ThreadOpener {
        fn open_dir(&self, _: &Path, _: &str) -> Result<(), i32> {
            self.0.borrow_mut().push(std::thread::current().id());
            Err(libc::EPERM)
        }
    }
    let shared = crate::state::SharedAppState::default();
    let opener = ThreadOpener(RefCell::new(Vec::new()));
    let got = refresh_with(&shared, Path::new(HOME), &opener, Trigger::BeforeScan);
    assert_eq!(got, FdaState::Denied);
    assert!(
        opener
            .0
            .borrow()
            .iter()
            .all(|t| *t == std::thread::current().id())
    );
    let s = crate::state::lock(&shared);
    assert_eq!(s.access.fda, FdaState::Denied);
    assert!(s.access.checked_at.is_some());
}

/// Prints the real `FdaState` of the process running it (no assertion).
#[test]
#[ignore = "prints the live probe"]
fn live_probe() {
    let home = real_home().unwrap();
    println!("fda = {:?}", fda::probe(&home, &fda::RealOpener));
}

/// Code review fix 2026-12-20: a symlinked ancestor below the home is never
/// followed by the FDA probe (`~/Library` -> an outside folder with `Safari`).
#[test]
fn real_opener_refuses_symlinked_ancestor() {
    let base = std::env::temp_dir().join(format!("bb-fda-nofollow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let home = base.join("home");
    let outside = base.join("outside");
    std::fs::create_dir_all(outside.join("Safari")).unwrap();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    std::os::unix::fs::symlink(&outside, home.join("Library")).unwrap();
    assert_eq!(
        fda::RealOpener.open_dir(&home, "Library/Safari"),
        Err(libc::ELOOP)
    );
    // A real directory still opens (the temp home itself may be below a symlink).
    assert_eq!(fda::RealOpener.open_dir(&home, ".Trash"), Ok(()));
    let _ = std::fs::remove_dir_all(&base);
}
