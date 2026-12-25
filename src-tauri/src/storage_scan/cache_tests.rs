//! AC-10: round trip, bad files moved aside, no paths in the JSON, path
//! rebuild.

use std::path::PathBuf;

use super::*;
use crate::privacy::BlockReason;
use crate::storage_scan::{CategoryResult, PartId};

fn cat(
    id: CategoryId,
    status: CategoryStatus,
    bytes: u64,
    parts: Vec<(PartId, u64)>,
) -> CategoryResult {
    CategoryResult {
        id,
        status,
        bytes,
        unreadable_dirs: 0,
        blocked_reason: (status == CategoryStatus::Blocked).then_some(BlockReason::FullDiskAccess),
        parts,
        node_modules_dirs: 0,
        paths: Vec::new(),
    }
}

pub fn sample() -> ScanReport {
    ScanReport {
        scanned_at_unix: 1_797_760_800,
        duration_ms: 6400,
        cpu_ms: 5900,
        full_disk_access: false,
        categories: vec![
            cat(CategoryId::Trash, CategoryStatus::Blocked, 0, vec![]),
            cat(CategoryId::AppCaches, CategoryStatus::Partial, 1000, vec![]),
            cat(
                CategoryId::Xcode,
                CategoryStatus::Measured,
                35_180_000_000,
                vec![
                    (PartId::DerivedData, 21_000_000_000),
                    (PartId::Simulators, 14_180_000_000),
                ],
            ),
            cat(
                CategoryId::NodeModules,
                CategoryStatus::Measured,
                77,
                vec![],
            ),
        ],
        local_snapshots: Some(0),
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "breathbar-scan-cache-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn round_trip_without_paths() {
    let mut r = sample();
    r.categories[1].paths.push(MeasuredPath {
        path: PathBuf::from("/Users/u/Library/Caches"),
        bytes: 1000,
    });
    let json = to_json(&r, &[]);
    let back = from_json(&json).unwrap().report;
    let mut want = r.clone();
    want.categories[1].paths.clear();
    assert_eq!(back, want);
    // No path in any value: no `/` anywhere in the file.
    assert!(!json.contains('/'), "{json}");
    assert!(json.starts_with("{\"version\":1,\"report\":{\"scannedAtUnix\":1797760800"));
    assert!(json.contains("\"parts\":[[\"derivedData\",21000000000]"));
    assert!(json.contains("\"blockedReason\":\"fullDiskAccess\""));
}

#[test]
fn bad_files_are_errors() {
    let good = to_json(&sample(), &[]);
    assert!(from_json("not json").is_err());
    assert!(matches!(
        from_json(&good.replace("\"version\":1", "\"version\":2")),
        Err(CacheError::Version(2))
    ));
    assert!(from_json(&good.replace("\"xcode\"", "\"iosBackups\"")).is_err());
    assert!(from_json(&good.replace("\"measured\"", "\"fine\"")).is_err());
    assert!(from_json("{\"version\":1}").is_err());
}

#[test]
fn load_moves_bad_files_aside() {
    for (name, text) in [
        ("json", "{oops".to_owned()),
        (
            "version",
            to_json(&sample(), &[]).replace("\"version\":1", "\"version\":2"),
        ),
        (
            "id",
            to_json(&sample(), &[]).replace("\"trash\"", "\"bin\""),
        ),
    ] {
        let dir = temp_dir(name);
        let path = dir.join(FILE_NAME);
        std::fs::write(&path, &text).unwrap();
        assert!(load(&path).is_none(), "{name}");
        assert!(!path.exists(), "{name}");
        assert_eq!(
            std::fs::read_to_string(dir.join(BAD_FILE_NAME)).unwrap(),
            text
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn save_then_load() {
    let dir = temp_dir("save");
    let path = dir.join("sub").join(FILE_NAME);
    assert!(load(&path).is_none(), "missing file is no report");
    save(&path, &sample(), &[]).unwrap();
    assert_eq!(
        load(&path).unwrap(),
        Cached {
            report: sample(),
            blocked: Some(Vec::new())
        }
    );
    assert!(!dir.join("sub").join("storage-scan.json.tmp").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(target_os = "macos")]
#[test]
fn rebuild_paths_for_catalog_categories() {
    let home = temp_dir("rebuild");
    std::fs::create_dir_all(home.join("Library/Developer/Xcode/iOS DeviceSupport")).unwrap();
    let mut r = sample();
    r.categories[2].parts.push((PartId::DeviceSupport, 5));
    rebuild_paths(&mut r, &home);
    assert!(r.categories[0].paths.is_empty(), "blocked: no paths");
    assert_eq!(
        r.categories[1].paths,
        [MeasuredPath {
            path: home.join("Library/Caches"),
            bytes: 1000
        }]
    );
    let xcode: Vec<(PathBuf, u64)> = r.categories[2]
        .paths
        .iter()
        .map(|p| (p.path.clone(), p.bytes))
        .collect();
    assert_eq!(
        xcode,
        [
            (
                home.join("Library/Developer/Xcode/DerivedData"),
                21_000_000_000
            ),
            (home.join("Library/Developer/Xcode/iOS DeviceSupport"), 5),
            (
                home.join("Library/Developer/CoreSimulator/Devices"),
                14_180_000_000
            ),
            (
                home.join("Library/Developer/CoreSimulator/Caches"),
                14_180_000_000
            ),
        ]
    );
    assert!(
        r.categories[3].paths.is_empty(),
        "nodeModules: never cached paths"
    );
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn path_override_and_default() {
    assert_eq!(
        path(Ok(PathBuf::from("/d")), None),
        Some(PathBuf::from("/d/storage-scan.json"))
    );
    assert_eq!(
        path(Ok(PathBuf::from("/d")), Some(PathBuf::from("/t/c.json"))),
        Some(PathBuf::from("/t/c.json"))
    );
    assert_eq!(path(Err("none".into()), None), None);
}
