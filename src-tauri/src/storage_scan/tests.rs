//! AC-3 (catalog and the gate verdicts), AC-9 (`decide`), AC-15 and the AC-3
//! grep tests.

use std::path::Path;
#[cfg(target_os = "macos")]
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
use super::catalog::{self, CATALOG, Root};
use super::*;
#[cfg(target_os = "macos")]
use crate::privacy::{self, AccessContext, FdaState, Gate};

#[cfg(target_os = "macos")]
const HOME: &str = "/Users/u";

#[cfg(target_os = "macos")]
fn ctx(fda: FdaState, scan_downloads: bool) -> AccessContext {
    privacy::access_context(Path::new(HOME), fda, scan_downloads, false, None)
}

#[cfg(target_os = "macos")]
fn all_roots() -> Vec<(CategoryId, Option<PartId>, PathBuf)> {
    let home = Path::new(HOME);
    let mut out = Vec::new();
    for u in CATALOG {
        for r in u.roots {
            let path = match r {
                Root::Fixed(rel) => {
                    assert!(Path::new(rel).is_relative(), "{rel}");
                    home.join(rel)
                }
                Root::DeviceSupportGlob => home.join(catalog::XCODE_DIR).join("iOS DeviceSupport"),
                other => panic!("{other:?} is not for macOS"),
            };
            out.push((u.category, u.part, path));
        }
    }
    out
}

#[cfg(target_os = "macos")]
#[test]
fn roots_are_under_home_and_never_skipped() {
    for (id, _, p) in all_roots() {
        assert!(p.starts_with(HOME), "{p:?}");
        for fda in [FdaState::Granted, FdaState::Denied] {
            assert_ne!(
                privacy::gate(&p, &ctx(fda, false)),
                Gate::Skip,
                "{id:?} {p:?}"
            );
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn carve_outs_are_derived() {
    let home = Path::new(HOME);
    let app_caches = CATALOG
        .iter()
        .find(|u| u.category == CategoryId::AppCaches)
        .unwrap();
    let mut carve = catalog::carve_outs(app_caches, home);
    carve.sort();
    let mut want: Vec<PathBuf> = ["Yarn", "pip", "Homebrew", "CocoaPods"]
        .iter()
        .map(|n| home.join("Library/Caches").join(n))
        .collect();
    want.sort();
    assert_eq!(carve, want);
    // No two roots overlap except through a carve-out.
    let roots = all_roots();
    for (a, pa, ra) in &roots {
        for (b, pb, rb) in &roots {
            if (a, pa, ra) == (b, pb, rb) || !rb.starts_with(ra) {
                continue;
            }
            let unit = CATALOG
                .iter()
                .find(|u| u.category == *a && u.part == *pa)
                .unwrap();
            assert!(
                catalog::carve_outs(unit, home).contains(rb),
                "{rb:?} ({b:?}) overlaps {ra:?}"
            );
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn gate_verdicts_by_default_and_with_access() {
    use crate::privacy::BlockReason::{DownloadsNotAllowed, FullDiskAccess};
    let denied = ctx(FdaState::Denied, false);
    for (id, part, p) in all_roots() {
        let want = match id {
            CategoryId::Downloads => Gate::Blocked(DownloadsNotAllowed),
            CategoryId::Trash
            | CategoryId::Docker
            | CategoryId::DeviceBackups
            | CategoryId::MailMessages => Gate::Blocked(FullDiskAccess),
            _ => Gate::Open,
        };
        assert_eq!(privacy::gate(&p, &denied), want, "{id:?} {part:?}");
        assert_eq!(
            privacy::gate(&p, &ctx(FdaState::Granted, true)),
            Gate::Open,
            "{id:?}"
        );
    }
    // Both mailMessages parts are listed.
    let mail: Vec<_> = catalog::units(CategoryId::MailMessages)
        .map(|u| u.part)
        .collect();
    assert_eq!(
        mail,
        [Some(PartId::MailData), Some(PartId::MessagesAttachments)]
    );
}

#[cfg(target_os = "macos")]
#[test]
fn roots_lists_static_roots() {
    let home = Path::new(HOME);
    assert_eq!(
        catalog::roots(CategoryId::PackageCaches, Some(PartId::Cargo), home),
        [home.join(".cargo/registry"), home.join(".cargo/git")]
    );
    assert!(catalog::roots(CategoryId::Xcode, Some(PartId::DeviceSupport), home).is_empty());
    assert_eq!(catalog::roots(CategoryId::Xcode, None, home).len(), 4);
    assert!(catalog::is_device_support(b"iOS DeviceSupport"));
    assert!(!catalog::is_device_support(b"DeviceSupport"));
    assert!(!catalog::is_device_support(b"Archives"));
}

#[cfg(target_os = "macos")]
#[test]
fn ids_serialise_as_spec_0020_names() {
    let ids: Vec<String> = catalog::categories()
        .iter()
        .map(|c| {
            serde_json::to_value(c)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(
        ids,
        [
            "trash",
            "downloads",
            "appCaches",
            "xcode",
            "packageCaches",
            "docker",
            "deviceBackups",
            "mailMessages",
            "nodeModules"
        ]
    );
    assert_eq!(
        serde_json::to_value(PartId::CocoaPods).unwrap(),
        "cocoaPods"
    );
    assert_eq!(
        serde_json::to_value(RescanOutcome::AlreadyRunning).unwrap(),
        "alreadyRunning"
    );
}

#[test]
fn decide_rules() {
    let now = Instant::now();
    let mut s = ScanState::default();
    assert_eq!(decide(&mut s, RescanWhy::User, now), RescanOutcome::Started);
    assert!(s.running);
    // Two calls in a row: the flag set by the first is the guard.
    assert_eq!(
        decide(&mut s, RescanWhy::User, now),
        RescanOutcome::AlreadyRunning
    );
    assert!(!s.rerun);
    assert_eq!(
        decide(&mut s, RescanWhy::AccessChanged, now),
        RescanOutcome::AlreadyRunning
    );
    assert!(s.rerun);

    let mut s = ScanState {
        last_finished: Some(now),
        ..ScanState::default()
    };
    let soon = now + Duration::from_secs(59);
    assert_eq!(
        decide(&mut s, RescanWhy::User, soon),
        RescanOutcome::TooSoon
    );
    assert!(!s.running);
    assert_eq!(
        decide(&mut s, RescanWhy::AccessChanged, soon),
        RescanOutcome::Started
    );
    let mut s = ScanState {
        last_finished: Some(now),
        ..ScanState::default()
    };
    assert_eq!(
        decide(&mut s, RescanWhy::User, now + Duration::from_secs(60)),
        RescanOutcome::Started
    );
}

fn sources(dir: &str) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(dir);
    let mut out = Vec::new();
    for e in std::fs::read_dir(root).unwrap().flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "rs") {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            out.push((name, std::fs::read_to_string(&p).unwrap()));
        }
    }
    out
}

/// SPEC-0034 §3.5: `Each` gives the place in every real folder, one level deep,
/// sorted; links are left out. The same on the three systems.
#[test]
fn each_lists_one_level_of_real_folders() {
    use super::catalog::Root;
    use super::walk::{DirReader, expand};
    use crate::privacy::bases::Base;
    use crate::privacy::{FdaState, access_context};

    #[cfg(target_os = "windows")]
    assert_eq!(super::os::forbid_materialisation(), 0);
    let dir = std::env::temp_dir().join(format!("breathbar-each-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for rel in [
        "apps/b/cache/deeper",
        "apps/a",
        "elsewhere/cache",
        "Downloads/x",
    ] {
        std::fs::create_dir_all(dir.join(rel)).unwrap();
    }
    std::fs::write(dir.join("apps/file"), b"x").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("apps/link")).unwrap();
    let home = dir.canonicalize().unwrap();
    #[cfg(target_os = "windows")]
    let home = std::path::PathBuf::from(
        crate::privacy::bases::without_verbatim(home.to_str().unwrap()).unwrap(),
    );
    let ctx = access_context(&home, FdaState::Granted, false, false, None);
    let mut io = DirReader::new(&home);
    let mut at = |root| expand(&mut io, &ctx, &root);
    let apps = home.join("apps");
    assert_eq!(
        at(Root::Each(Base::Home, "apps", "cache")),
        [apps.join("a").join("cache"), apps.join("b").join("cache")]
    );
    let itself = at(Root::Each(Base::Home, "apps", ""));
    assert_eq!(itself, [apps.join("a"), apps.join("b")]);
    let nothing: [std::path::PathBuf; 0] = [];
    assert_eq!(at(Root::Each(Base::Home, "missing", "")), nothing);
    // The gate comes first (Downloads is there, with its switch off), and a
    // fixture has no system folders.
    assert_eq!(at(Root::Each(Base::Downloads, "", "")), nothing);
    assert_eq!(at(Root::Each(Base::System, "", "")), nothing);
    assert_eq!(at(Root::In(Base::Home, "x/y")), [home.join("x").join("y")]);
    assert!(!io.attempted.contains(&home.join("Downloads")));
    let _ = std::fs::remove_dir_all(&home);
}

/// AC-3: no probe, gate or path list of its own under `storage_scan/`, and no
/// scanner-specific FDA override variable anywhere.
#[test]
fn no_policy_under_storage_scan() {
    let forbidden = [
        "fn probe",
        "fn gate",
        "Library/Safari",
        "Desktop\"",
        "CloudStorage",
        "\"Documents",
    ];
    for (name, text) in sources("storage_scan") {
        if name.ends_with("tests.rs") {
            continue;
        }
        for f in forbidden {
            let allowed = name == "node_modules.rs" && (f == "Desktop\"" || f == "\"Documents");
            assert!(allowed || !text.contains(f), "{name} contains {f}");
        }
    }
    let marker = ["BREATHBAR", "_SCAN_FDA"].concat();
    for dir in ["storage_scan", "privacy", ""] {
        for (name, text) in sources(dir) {
            assert!(!text.contains(&marker), "{dir}/{name}");
        }
    }
}

/// AC-15: read-only outside `cache.rs`. SPEC-0034 AC-10: neither do the files
/// that open folders and other programs on Windows and Linux, and none has a call
/// that empties the bin or downloads a cloud file.
#[test]
fn read_only_outside_cache() {
    let forbidden = [
        ["remove", "_file"].concat(),
        ["remove", "_dir"].concat(),
        ["O_WR", "ONLY"].concat(),
        ["O_R", "DWR"].concat(),
        ["File::", "create"].concat(),
        ["libc::", "unlink"].concat(),
        ["libc::", "rename"].concat(),
        ["libc::", "write"].concat(),
        ["SHEmpty", "RecycleBin"].concat(),
        ["SHFile", "Operation"].concat(),
        ["IFile", "Operation"].concat(),
        ["Delete", "File"].concat(),
        ["FILE_DELETE", "_ON_CLOSE"].concat(),
        ["FileDisposition", "Info"].concat(),
        ["SetFileInformation", "ByHandle"].concat(),
        ["NtSetInformation", "File"].concat(),
        ["CfHydrate", "Placeholder"].concat(),
        ["GENERIC", "_WRITE"].concat(),
        ["unlink", "at"].concat(),
        ["OFlags::", "CREATE"].concat(),
        ["OFlags::", "WRONLY"].concat(),
        ["OFlags::", "RDWR"].concat(),
        // The library does the same things in its own words.
        ["fs::", "rename"].concat(),
        ["fs::", "write"].concat(),
        ["fs::", "copy"].concat(),
        ["fs::", "create"].concat(),
        ["set_perm", "issions"].concat(),
        ["set_", "len("].concat(),
        [".write", "(true)"].concat(),
        [".append", "(true)"].concat(),
        ["Move", "File"].concat(),
        ["SetFile", "Attributes"].concat(),
        ["renam", "eat"].concat(),
        // GIO moves to the trash and deletes too.
        [".tra", "sh("].concat(),
        [".dele", "te("].concat(),
    ];
    let mut files = sources("storage_scan");
    files.extend(sources("storage_actions"));
    let others = [
        (
            "privacy",
            &["nofollow", "bases", "resolve", "gate_other", "fda_other"][..],
        ),
        ("", &["links_", "system_links"][..]),
    ];
    for (dir, names) in others {
        let found = sources(dir).into_iter();
        files.extend(found.filter(|(file, _)| names.iter().any(|n| file.starts_with(n))));
    }
    // The four folders were really read.
    for name in [
        "reader_windows.rs",
        "nofollow_linux.rs",
        "links_windows.rs",
        "reveal_plan.rs",
    ] {
        assert!(files.iter().any(|(file, _)| file == name), "{name}");
    }
    for (name, text) in files {
        // Test files build temp trees; the scanner code is the rest.
        if name == "cache.rs" || name.ends_with("tests.rs") {
            continue;
        }
        for f in &forbidden {
            assert!(!text.contains(f.as_str()), "{name} contains {f}");
        }
    }
}
