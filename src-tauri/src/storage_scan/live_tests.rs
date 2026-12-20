//! Live walks on temp trees (CI's macOS runner): AC-4, AC-5, AC-6, AC-7 and
//! the AC-12 QoS check.

use std::collections::HashSet;
use std::fs;
use std::io::{Seek, SeekFrom, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::run::{self, ScanOptions, ScanOutput};
use super::walk::Limits;
use super::{CategoryId, CategoryResult, CategoryStatus, PartId};
use crate::privacy::{self, BlockReason, FdaState};

fn fixture(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("breathbar-scan-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn file(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![7u8; bytes]).unwrap();
}

fn opts(node_modules: bool) -> ScanOptions {
    ScanOptions {
        node_modules,
        docker_installed: true,
        limits: Limits::default(),
    }
}

fn scan(home: &Path, fda: FdaState, opts: &ScanOptions) -> ScanOutput {
    let ctx = privacy::access_context(home, fda, false, false, None);
    run::scan(&ctx, opts)
}

fn cat(out: &ScanOutput, id: CategoryId) -> Option<&CategoryResult> {
    out.categories.iter().find(|c| c.id == id)
}

fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

const FDA_ROOTS: [&str; 6] = [
    ".Trash",
    "Downloads",
    "Library/Mail",
    "Library/Messages/Attachments",
    "Library/Application Support/MobileSync/Backup",
    "Library/Containers/com.docker.docker/Data/vms",
];

#[test]
fn ac4_blocked_places_are_never_touched() {
    let home = fixture("ac4");
    for r in FDA_ROOTS {
        file(&home.join(r).join("x"), 10);
    }
    file(&home.join("Library/Caches/a/f"), 5000);
    file(&home.join("Library/Caches/com.apple.iTunesCloud/x"), 5000);
    let out = scan(&home, FdaState::Denied, &opts(false));
    let media = home.join("Library/Caches/com.apple.iTunesCloud");
    assert!(
        !out.attempted.iter().any(|p| p.starts_with(&media)),
        "gate Skip row"
    );
    use BlockReason::{DownloadsNotAllowed, FullDiskAccess};
    for (id, reason) in [
        (CategoryId::Downloads, DownloadsNotAllowed),
        (CategoryId::Trash, FullDiskAccess),
        (CategoryId::Docker, FullDiskAccess),
        (CategoryId::DeviceBackups, FullDiskAccess),
        (CategoryId::MailMessages, FullDiskAccess),
    ] {
        let c = cat(&out, id).unwrap();
        assert_eq!(
            (c.status, c.blocked_reason, c.bytes),
            (CategoryStatus::Blocked, Some(reason), 0),
            "{id:?}"
        );
    }
    for r in FDA_ROOTS
        .iter()
        .chain(&["Library/Containers", "Library/Messages"])
    {
        let root = home.join(r);
        assert!(
            !out.attempted.iter().any(|p| p.starts_with(&root)),
            "touched {r}"
        );
    }
    let units: Vec<(CategoryId, Option<PartId>)> =
        out.blocked.iter().map(|b| (b.category, b.part)).collect();
    assert_eq!(units.len(), 6, "one per unit: {units:?}");
    let distinct: HashSet<_> = units.iter().collect();
    assert_eq!(distinct.len(), units.len());
    assert_eq!(
        cat(&out, CategoryId::AppCaches).unwrap().status,
        CategoryStatus::Measured
    );
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn ac4_unreadable_root_and_sub_folder() {
    let home = fixture("ac4b");
    file(&home.join(".npm/a"), 10);
    file(&home.join("Library/Caches/ok/f"), 10);
    fs::create_dir_all(home.join("Library/Caches/locked")).unwrap();
    chmod(&home.join(".npm"), 0o000);
    chmod(&home.join("Library/Caches/locked"), 0o000);
    let out = scan(&home, FdaState::Granted, &opts(false));
    chmod(&home.join(".npm"), 0o755);
    chmod(&home.join("Library/Caches/locked"), 0o755);
    let npm: Vec<_> = out
        .blocked
        .iter()
        .filter(|b| b.part == Some(PartId::Npm))
        .map(|b| (b.category, b.root.clone(), b.reason))
        .collect();
    assert_eq!(
        npm,
        [(
            CategoryId::PackageCaches,
            home.join(".npm"),
            BlockReason::System
        )]
    );
    // Besides Downloads (no opt-in), nothing else is a blocked place.
    let others: Vec<_> = out
        .blocked
        .iter()
        .filter(|b| b.category != CategoryId::Downloads)
        .collect();
    assert_eq!(others.len(), 1, "{:?}", out.blocked);
    let caches = cat(&out, CategoryId::AppCaches).unwrap();
    assert_eq!(
        (caches.status, caches.unreadable_dirs),
        (CategoryStatus::Measured, 1)
    );
    assert_eq!(
        cat(&out, CategoryId::PackageCaches).unwrap().status,
        CategoryStatus::Blocked
    );
    let _ = fs::remove_dir_all(&home);
}

/// Detaches the disk image even when the test fails.
struct Mounted(PathBuf);

impl Drop for Mounted {
    fn drop(&mut self) {
        let _ = Command::new("/usr/bin/hdiutil")
            .arg("detach")
            .arg(&self.0)
            .arg("-force")
            .output();
    }
}

fn mount_image(dir: &Path, at: &Path) -> Option<Mounted> {
    let img = dir.join("img.dmg");
    let made = Command::new("/usr/bin/hdiutil")
        .args(["create", "-size", "4m", "-fs", "APFS", "-volname", "bbtest"])
        .arg(&img)
        .output()
        .ok()?;
    fs::create_dir_all(at).unwrap();
    let attached = Command::new("/usr/bin/hdiutil")
        .args(["attach", "-nobrowse", "-mountpoint"])
        .arg(at)
        .arg(&img)
        .output()
        .ok()?;
    if !made.status.success() || !attached.status.success() {
        eprintln!("AC-5: hdiutil refused; mount part not exercised");
        return None;
    }
    let guard = Mounted(at.to_path_buf());
    file(&at.join("inside"), 100_000);
    Some(guard)
}

/// Σ `st_blocks × 512` with lstat semantics, hard links once, `skip` excluded.
fn expected(dir: &Path, skip: &Path, seen: &mut HashSet<(u64, u64)>) -> u64 {
    let mut sum = 0;
    for e in fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        let m = fs::symlink_metadata(&p).unwrap();
        if p == skip || m.file_type().is_symlink() {
            continue;
        }
        if m.is_dir() {
            sum += m.blocks() * 512;
            if m.permissions().mode() & 0o777 != 0 {
                sum += expected(&p, skip, seen);
            }
        } else if m.nlink() <= 1 || seen.insert((m.dev(), m.ino())) {
            sum += m.blocks() * 512;
        }
    }
    sum
}

#[test]
fn ac5_temp_tree_matches_st_blocks() {
    let home = fixture("ac5");
    let tree = home.join("Library/Caches");
    file(&tree.join("a/b/c/deep"), 70_000);
    file(&tree.join("a/x"), 3);
    let mut sparse = fs::File::create(tree.join("sparse")).unwrap();
    sparse.set_len(1 << 30).unwrap();
    sparse.seek(SeekFrom::Start(0)).unwrap();
    sparse.write_all(&[1u8; 4096]).unwrap();
    sparse.sync_all().unwrap();
    fs::hard_link(tree.join("a/b/c/deep"), tree.join("a/hard")).unwrap();
    std::os::unix::fs::symlink("/usr", tree.join("link")).unwrap();
    fs::create_dir_all(tree.join("locked/inner")).unwrap();
    chmod(&tree.join("locked"), 0o000);
    let mnt = tree.join("mnt");
    let mounted = mount_image(&home, &mnt);

    let out = scan(&home, FdaState::Denied, &opts(false));
    chmod(&tree.join("locked"), 0o755);
    let want = expected(&tree, &mnt, &mut HashSet::new());
    let caches = cat(&out, CategoryId::AppCaches).unwrap();
    let was_mounted = mounted.is_some();
    drop(mounted);
    assert_eq!(caches.bytes, want);
    assert_eq!(caches.unreadable_dirs, 1);
    assert_eq!(caches.status, CategoryStatus::Measured);
    assert!(
        caches.bytes < 1 << 20,
        "the sparse file counts its allocation"
    );
    for not_entered in [tree.join("link"), mnt.clone()] {
        assert!(
            !out.attempted.iter().any(|p| p.starts_with(&not_entered)),
            "{not_entered:?} entered"
        );
    }
    if was_mounted {
        assert_eq!(out.mounts_skipped, 1);
    }
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn ac6_node_modules_search() {
    let home = fixture("ac6");
    file(&home.join("code/app/node_modules/pkg/index.js"), 9000);
    file(
        &home.join("code/app/node_modules/pkg/node_modules/dep/i.js"),
        9000,
    );
    file(&home.join("a/b/c/d/e/node_modules/x"), 100);
    file(&home.join("a/b/c/d/e/f/node_modules/x"), 100);
    file(&home.join(".hidden/node_modules/x"), 100);
    file(&home.join("code/.cache/node_modules/x"), 100);
    file(&home.join("Documents/p/node_modules/x"), 100);
    file(&home.join("Music/p/node_modules/x"), 100);
    let out = scan(&home, FdaState::Denied, &opts(true));
    let nm = cat(&out, CategoryId::NodeModules).unwrap();
    let found: Vec<PathBuf> = nm.paths.iter().map(|p| p.path.clone()).collect();
    assert_eq!(
        found,
        [
            home.join("a/b/c/d/e/node_modules"),
            home.join("code/app/node_modules")
        ]
    );
    assert_eq!(
        (nm.status, nm.node_modules_dirs),
        (CategoryStatus::Measured, 2)
    );
    assert!(nm.bytes >= 18_000);
    assert!(
        !out.attempted
            .iter()
            .any(|p| p.starts_with(home.join("Documents")))
    );
    assert!(
        !out.attempted
            .iter()
            .any(|p| p.starts_with(home.join("a/b/c/d/e/f")))
    );

    let mut capped = opts(true);
    capped.limits.search_visits = 2;
    let out = scan(&home, FdaState::Denied, &capped);
    assert_eq!(
        cat(&out, CategoryId::NodeModules).unwrap().status,
        CategoryStatus::Partial
    );
    let out = scan(&home, FdaState::Denied, &opts(false));
    assert!(
        cat(&out, CategoryId::NodeModules).is_none(),
        "option off: absent"
    );
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn ac7_budgets() {
    let home = fixture("ac7");
    for i in 0..10 {
        file(&home.join(format!("Library/Caches/d{i}/f")), 10);
    }
    file(&home.join("Library/Developer/Xcode/DerivedData/f"), 10);
    file(&home.join(".npm/f"), 10);
    let mut tiny_cpu = opts(false);
    tiny_cpu.limits.cpu = Duration::ZERO;
    let out = scan(&home, FdaState::Denied, &tiny_cpu);
    let status = |out: &ScanOutput, id| cat(out, id).map(|c| c.status);
    assert_eq!(
        status(&out, CategoryId::Trash),
        Some(CategoryStatus::Blocked)
    );
    assert_eq!(
        status(&out, CategoryId::AppCaches),
        Some(CategoryStatus::Partial)
    );
    assert_eq!(
        status(&out, CategoryId::Xcode),
        Some(CategoryStatus::Skipped)
    );
    assert_eq!(
        status(&out, CategoryId::PackageCaches),
        Some(CategoryStatus::Skipped)
    );
    assert_eq!(
        status(&out, CategoryId::Docker),
        Some(CategoryStatus::Skipped),
        "blocked root: present"
    );
    let mut tiny_entries = opts(false);
    tiny_entries.limits.entries_per_category = 3;
    let out = scan(&home, FdaState::Denied, &tiny_entries);
    assert_eq!(
        status(&out, CategoryId::AppCaches),
        Some(CategoryStatus::Partial)
    );
    assert_eq!(
        status(&out, CategoryId::Xcode),
        Some(CategoryStatus::Measured)
    );
    assert_eq!(
        status(&out, CategoryId::PackageCaches),
        Some(CategoryStatus::Measured)
    );
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn scanner_thread_runs_at_background_qos() {
    let qos = std::thread::spawn(|| {
        assert_eq!(super::worker::set_background_qos(), 0);
        crate::sampler::worker::current_qos()
    })
    .join()
    .unwrap();
    assert_eq!(qos, libc::qos_class_t::QOS_CLASS_BACKGROUND as u32);
}
