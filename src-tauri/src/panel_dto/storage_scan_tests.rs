//! SPEC-0020 AC-1 (and the `revealable` half of AC-2).

use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};

use super::*;
use crate::privacy::FdaState;
use crate::storage_scan::{MeasuredPath, PartId};

pub const HOME: &str = "/Users/u";
const MB: u64 = 1_000_000;
const GB: u64 = 1_000_000_000;

pub fn ctx(fda: FdaState, scan_downloads: bool) -> AccessContext {
    privacy::access_context(Path::new(HOME), fda, scan_downloads, false, None)
}

pub fn cat(id: CategoryId, status: CategoryStatus, bytes: u64, rels: &[&str]) -> CategoryResult {
    CategoryResult {
        id,
        status,
        bytes,
        unreadable_dirs: 0,
        blocked_reason: None,
        parts: Vec::new(),
        node_modules_dirs: 0,
        paths: rels
            .iter()
            .map(|r| MeasuredPath {
                path: Path::new(HOME).join(r),
                bytes,
            })
            .collect(),
    }
}

pub fn report(categories: Vec<CategoryResult>, local_snapshots: Option<u32>) -> ScanReport {
    ScanReport {
        scanned_at_unix: 1_797_750_000,
        duration_ms: 10,
        cpu_ms: 5,
        full_disk_access: false,
        categories,
        local_snapshots,
    }
}

fn state(r: ScanReport) -> ScanState {
    ScanState {
        report: Some(Arc::new(r)),
        last_attempt_unix: Some(1_797_750_000),
        ..ScanState::default()
    }
}

fn build(s: &ScanState, c: Option<&AccessContext>) -> StorageScanDto {
    StorageScanDto::build(ScanInput { scan: s, ctx: c })
}

use CategoryStatus::{Blocked, Measured, Partial, Skipped};

fn sample() -> ScanReport {
    let mut caches = cat(
        CategoryId::AppCaches,
        Measured,
        12 * GB,
        &["Library/Caches"],
    );
    // An `EPERM` sub-folder of Library/Caches (moved here from SPEC-0019 AC-3).
    caches.unreadable_dirs = 1;
    report(
        vec![
            cat(CategoryId::Trash, Blocked, 0, &[]),
            cat(CategoryId::Downloads, Skipped, 0, &[]),
            caches,
            cat(
                CategoryId::Xcode,
                Partial,
                12 * GB,
                &["Library/Developer/Xcode/DerivedData"],
            ),
            cat(CategoryId::PackageCaches, Measured, 30 * GB, &[".npm"]),
            cat(CategoryId::DeviceBackups, Measured, MB - 1, &[]),
            cat(CategoryId::Docker, Measured, 5 * GB, &[]),
        ],
        Some(3),
    )
}

#[cfg(target_os = "macos")]
#[test]
fn rows_filter_sort_and_flags() {
    let s = state(sample());
    let c = ctx(FdaState::Denied, false);
    let dto = build(&s, Some(&c));
    let r = dto.result.unwrap();
    let ids: Vec<CategoryIdDto> = r.categories.iter().map(|c| c.id).collect();
    // Bytes desc; AppCaches and Xcode tie at 12 GB → enum order; count-only last.
    assert_eq!(
        ids,
        [
            CategoryIdDto::PackageCaches,
            CategoryIdDto::AppCaches,
            CategoryIdDto::Xcode,
            CategoryIdDto::Docker,
            CategoryIdDto::LocalSnapshots,
        ]
    );
    assert_eq!(r.hidden_count, 1, "device backups under 1 MB");
    assert_eq!(r.finished_at_unix, 1_797_750_000);
    let by = |id| r.categories.iter().find(|c| c.id == id).unwrap();
    assert!(by(CategoryIdDto::PackageCaches).complete);
    assert!(
        !by(CategoryIdDto::AppCaches).complete,
        "unreadable_dirs ≥ 1"
    );
    assert!(!by(CategoryIdDto::Xcode).complete, "Partial");
    assert!(by(CategoryIdDto::Xcode).revealable);
    assert!(!by(CategoryIdDto::Docker).revealable, "pathless");
    let snaps = by(CategoryIdDto::LocalSnapshots);
    assert_eq!((snaps.bytes, snaps.count), (None, Some(3)));
    assert!(!snaps.revealable);
}

#[test]
fn exactly_one_mb_is_a_row_and_zero_snapshots_none() {
    let s = state(report(
        vec![cat(CategoryId::Docker, Measured, MB, &[])],
        Some(0),
    ));
    let r = build(&s, None).result.unwrap();
    assert_eq!(r.categories.len(), 1);
    assert_eq!(r.hidden_count, 0);
    assert!(!r.categories[0].revealable, "no context → not revealable");
}

#[test]
fn not_opted_in_node_modules_is_absent() {
    let r = build(&state(sample()), None).result.unwrap();
    assert!(
        !r.categories
            .iter()
            .any(|c| c.id == CategoryIdDto::NodeModules)
    );
}

/// AC-2's `revealable` half: the same gate as the reveal.
#[cfg(target_os = "macos")]
#[test]
fn gated_rows_are_not_revealable_without_access() {
    let r = report(
        vec![
            cat(
                CategoryId::Docker,
                Measured,
                40 * GB,
                &["Library/Containers/com.docker.docker/Data/vms"],
            ),
            cat(CategoryId::Downloads, Measured, 30 * GB, &["Downloads"]),
            cat(CategoryId::Trash, Measured, 12 * GB, &[".Trash"]),
        ],
        None,
    );
    let s = state(r);
    let denied = ctx(FdaState::Denied, false);
    let rows = build(&s, Some(&denied)).result.unwrap().categories;
    assert!(rows.iter().all(|c| !c.revealable));
    let granted = ctx(FdaState::Granted, true);
    let rows = build(&s, Some(&granted)).result.unwrap().categories;
    assert!(rows.iter().all(|c| c.revealable));
}

#[test]
fn flags_without_result() {
    let s = ScanState {
        running: true,
        last_failed: true,
        last_attempt_unix: None,
        ..ScanState::default()
    };
    let dto = build(&s, None);
    assert_eq!(
        serde_json::to_value(dto).unwrap(),
        json!({"running": true, "lastAttemptUnix": null, "failed": true, "result": null})
    );
}

fn collect_strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| collect_strings(x, out)),
        Value::Object(m) => m.values().for_each(|x| collect_strings(x, out)),
        _ => {}
    }
}

#[test]
fn json_keys_ids_and_no_paths() {
    let mut multi = cat(CategoryId::PackageCaches, Measured, 30 * GB, &[".npm"]);
    multi.parts = vec![(PartId::Npm, 30 * GB)];
    let mut r = sample();
    r.categories.push(multi);
    let s = state(r);
    let c = ctx(FdaState::Granted, true);
    let v = serde_json::to_value(build(&s, Some(&c))).unwrap();
    let keys = |v: &Value| {
        let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
        k.sort();
        k
    };
    assert_eq!(keys(&v), ["failed", "lastAttemptUnix", "result", "running"]);
    assert_eq!(
        keys(&v["result"]),
        ["categories", "finishedAtUnix", "hiddenCount"]
    );
    assert_eq!(
        keys(&v["result"]["categories"][0]),
        ["bytes", "complete", "count", "id", "revealable"]
    );
    let text = v.to_string();
    assert!(!text.contains("fullDiskAccess") && !text.contains("blockedCount"));
    let mut strings = Vec::new();
    collect_strings(&v, &mut strings);
    assert!(strings.iter().all(|s| !s.contains('/')), "{strings:?}");
    for (id, word) in [
        (CategoryIdDto::Trash, "trash"),
        (CategoryIdDto::AppCaches, "appCaches"),
        (CategoryIdDto::DeviceBackups, "deviceBackups"),
        (CategoryIdDto::NodeModules, "nodeModules"),
        (CategoryIdDto::PackageCaches, "packageCaches"),
        (CategoryIdDto::MailMessages, "mailMessages"),
        (CategoryIdDto::LocalSnapshots, "localSnapshots"),
    ] {
        assert_eq!(serde_json::to_value(id).unwrap(), word);
    }
}

#[test]
fn ids_map_one_to_one() {
    for id in [
        CategoryId::Trash,
        CategoryId::Downloads,
        CategoryId::AppCaches,
        CategoryId::Xcode,
        CategoryId::PackageCaches,
        CategoryId::Docker,
        CategoryId::DeviceBackups,
        CategoryId::MailMessages,
        CategoryId::NodeModules,
    ] {
        let dto = CategoryIdDto::from(id);
        assert_eq!(dto.scan_id(), Some(id));
        assert_eq!(
            serde_json::to_value(dto).unwrap(),
            serde_json::to_value(id).unwrap()
        );
    }
    assert_eq!(CategoryIdDto::LocalSnapshots.scan_id(), None);
}
