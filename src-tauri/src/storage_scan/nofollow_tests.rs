//! Code review fix 2026-12-20 (SPEC-0018 §3.5): a symlinked ancestor below the
//! home is never followed. The temp home is left non-canonical on purpose
//! (`/var` -> `/private/var`): a symlink in the home path itself is allowed.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use super::cache::{self, tests::sample};
use super::run::{self, ScanOptions};
use super::walk::{self, DirReader, Limits};
use super::{CategoryId, PartId};
use crate::privacy::{self, FdaState};

fn base(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("breathbar-nofollow-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn file(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![7u8; bytes]).unwrap();
}

#[test]
fn symlinked_ancestor_of_a_root_is_never_walked() {
    let base = base("scan");
    let (home, outside) = (base.join("home"), base.join("outside"));
    file(&home.join(".npm/a"), 10_000);
    file(&outside.join("cargo/registry/big"), 100_000);
    file(&outside.join("dev/Xcode/iOS DeviceSupport/x"), 100_000);
    file(&outside.join("dev/CoreSimulator/Devices/y"), 100_000);
    fs::create_dir_all(home.join("Library")).unwrap();
    symlink(outside.join("cargo"), home.join(".cargo")).unwrap();
    symlink(outside.join("dev"), home.join("Library/Developer")).unwrap();

    let ctx = privacy::access_context(&home, FdaState::Denied, false, false, None);
    let opts = ScanOptions {
        node_modules: false,
        docker_installed: true,
        limits: Limits::default(),
    };
    let out = run::scan(&ctx, &opts);
    let pkg = out
        .categories
        .iter()
        .find(|c| c.id == CategoryId::PackageCaches)
        .expect("npm makes packageCaches present");
    assert!(pkg.parts.iter().any(|(p, _)| *p == PartId::Npm), "{pkg:?}");
    assert!(
        !pkg.parts.iter().any(|(p, _)| *p == PartId::Cargo),
        "cargo below a symlinked ~/.cargo counted: {pkg:?}"
    );
    assert!(pkg.bytes < 100_000, "{pkg:?}");
    if let Some(x) = out.categories.iter().find(|c| c.id == CategoryId::Xcode) {
        assert_eq!(
            x.bytes, 0,
            "xcode below a symlinked ~/Library/Developer: {x:?}"
        );
    }
    // Below the symlinks only the roots themselves are tried, never entered.
    let roots: Vec<PathBuf> = [
        ".cargo/registry",
        ".cargo/git",
        "Library/Developer/Xcode",
        "Library/Developer/Xcode/DerivedData",
        "Library/Developer/Xcode/Archives",
        "Library/Developer/CoreSimulator/Devices",
        "Library/Developer/CoreSimulator/Caches",
    ]
    .iter()
    .map(|r| home.join(r))
    .collect();
    for p in &out.attempted {
        assert!(!p.starts_with(&outside), "{p:?}");
        if p.starts_with(home.join(".cargo")) || p.starts_with(home.join("Library/Developer")) {
            assert!(roots.contains(p), "entered below a symlink: {p:?}");
        }
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn device_support_listing_refuses_symlinked_ancestor() {
    let base = base("devsup");
    let (home, outside) = (base.join("home"), base.join("outside"));
    fs::create_dir_all(outside.join("Xcode/iOS DeviceSupport")).unwrap();
    fs::create_dir_all(home.join("Library")).unwrap();
    symlink(&outside, home.join("Library/Developer")).unwrap();
    let ctx = privacy::access_context(&home, FdaState::Denied, false, false, None);
    assert!(walk::device_support_dirs(&mut DirReader::new(&home), &ctx).is_empty());

    let mut r = sample();
    r.categories[2].parts.push((PartId::DeviceSupport, 5));
    cache::rebuild_paths(&mut r, &home);
    assert!(
        !r.categories[2]
            .paths
            .iter()
            .any(|p| p.path.to_string_lossy().contains("DeviceSupport")),
        "{:?}",
        r.categories[2].paths
    );

    // Control: a real folder is listed.
    fs::remove_file(home.join("Library/Developer")).unwrap();
    fs::create_dir_all(home.join("Library/Developer/Xcode/iOS DeviceSupport")).unwrap();
    assert_eq!(
        walk::device_support_dirs(&mut DirReader::new(&home), &ctx),
        [home.join("Library/Developer/Xcode/iOS DeviceSupport")]
    );
    let _ = fs::remove_dir_all(&base);
}
