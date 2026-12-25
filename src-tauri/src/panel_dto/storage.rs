//! The storage sub-DTO (SPEC-0009 §3.1), extended by SPEC-0012 §3.2 with
//! `level` and `byRealFree`, and by SPEC-0019 §3.6 with `access` (the one
//! Full Disk Access / blocked-places contract), and by SPEC-0020 §3.2 with
//! `scan` (what takes the most space). PURE.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::health::{HealthReport, StorageLevel, by_real_free};
use crate::privacy::{AccessState, BlockReason, FdaState};
use crate::sampler::DiskSample;
use crate::storage_scan::{CategoryId, PartId};

use super::storage_scan::{ScanInput, StorageScanDto};

/// At most this many places travel in the snapshot; `blocked_count` counts all.
pub const MAX_PLACES: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageDto {
    /// `NSURLVolumeTotalCapacityKey` on "/".
    pub capacity: u64,
    /// Finder's number (important usage).
    pub available: u64,
    /// `statfs("/System/Volumes/Data")`.
    pub real_free: u64,
    /// The gated forecast (`HealthReport.forecast`), in days.
    pub forecast_days: Option<u32>,
    /// `report.dims.storage.level` (SPEC-0012).
    pub level: StorageLevelDto,
    /// `health::by_real_free` on the same disk (SPEC-0012).
    pub by_real_free: bool,
    /// Full Disk Access and the places the scanner could not see (SPEC-0019).
    pub access: AccessDto,
    /// The category list and its scan state (SPEC-0020).
    pub scan: StorageScanDto,
}

/// SPEC-0019 §3.6. SPEC-0020 consumes it as is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessDto {
    /// The UI value: the debug fake when set, else the real probe.
    pub fda: FdaState,
    pub awaiting_grant: bool,
    /// `AccessState.blocked` is `Some` (a scan finished in this run, or the
    /// cached scan's places were restored at launch).
    pub scanned: bool,
    /// At most [`MAX_PLACES`], SPEC-0018 catalog order.
    pub places: Vec<BlockedPlaceDto>,
    pub blocked_count: u32,
    /// Which system tools the footer may offer (SPEC-0034 §3.8). Only Linux
    /// sends it: elsewhere they always exist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<LinksDto>,
}

/// The system tools that are installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinksDto {
    pub system_monitor: bool,
    pub disk_tool: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedPlaceDto {
    pub category: CategoryId,
    pub part: Option<PartId>,
    /// `~/Library/Mail`; the home itself is `~`.
    pub display_path: String,
    pub reason: BlockReason,
}

/// `path` with the `home` prefix (component-wise) replaced by `~`; any other
/// path is shown as is.
pub fn display_path(path: &Path, home: Option<&Path>) -> String {
    // Windows has no `~` (SPEC-0034 §3.8).
    #[cfg(target_os = "windows")]
    let home = home.filter(|_| false);
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rel) if rel.as_os_str().is_empty() => "~".to_owned(),
        Some(rel) => format!("~/{}", rel.to_string_lossy()),
        None => path.display().to_string(),
    }
}

/// Built from `AccessState` in the same brief lock as the rest.
pub fn build_access(access: &AccessState) -> AccessDto {
    let home = access.scan_home.as_deref();
    let blocked = access.blocked.as_deref().unwrap_or_default();
    AccessDto {
        fda: access.ui_fda(),
        awaiting_grant: access.awaiting_grant,
        scanned: access.blocked.is_some(),
        places: blocked
            .iter()
            .take(MAX_PLACES)
            .map(|p| BlockedPlaceDto {
                category: p.category,
                part: p.part,
                display_path: display_path(&p.root, home),
                reason: p.reason,
            })
            .collect(),
        blocked_count: u32::try_from(blocked.len()).unwrap_or(u32::MAX),
        links: access.links,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StorageLevelDto {
    Ok,
    Low,
    Critical,
}

impl From<StorageLevel> for StorageLevelDto {
    fn from(level: StorageLevel) -> Self {
        match level {
            StorageLevel::Ok => Self::Ok,
            StorageLevel::Low => Self::Low,
            StorageLevel::Critical => Self::Critical,
        }
    }
}

/// `None` until the sampler has a `DiskSample`. `report` is the shown report
/// (`tray::shown_report`); a forced report keeps `dims.storage` real.
pub fn build(
    disk: Option<&DiskSample>,
    report: &HealthReport,
    access: &AccessState,
    scan: ScanInput<'_>,
) -> Option<StorageDto> {
    let level = report.dims.storage.level;
    disk.map(|d| StorageDto {
        capacity: d.capacity,
        available: d.available,
        real_free: d.real_free,
        forecast_days: report.forecast.map(|f| f.days),
        level: level.into(),
        by_real_free: by_real_free(level, d),
        access: build_access(access),
        scan: StorageScanDto::build(scan),
    })
}

#[cfg(test)]
#[path = "access_tests.rs"]
mod access_tests;

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::health::Level;
    use crate::health::forecast::Forecast;
    use crate::health::tests::{GB, Stream, disk};

    fn none() -> AccessState {
        AccessState::default()
    }

    fn no_scan() -> ScanInput<'static> {
        static EMPTY: std::sync::LazyLock<crate::storage_scan::ScanState> =
            std::sync::LazyLock::new(Default::default);
        ScanInput {
            scan: &EMPTY,
            ctx: None,
        }
    }

    fn report_for(d: DiskSample) -> (DiskSample, HealthReport) {
        let mut s = Stream::new();
        s.sample.disk = Some(d.clone());
        let r = s.at(0).clone();
        (d, r)
    }

    #[test]
    fn no_disk_is_none() {
        let (_, r) = report_for(disk(210 * GB, 200 * GB));
        assert_eq!(build(None, &r, &none(), no_scan()), None);
    }

    /// AC-1: Ok with a forecast.
    #[test]
    fn ok_copies_everything() {
        let (d, mut r) = report_for(disk(210 * GB, 200 * GB));
        r.forecast = Some(Forecast {
            days: 12,
            decline_per_day: 1,
        });
        let dto = build(Some(&d), &r, &none(), no_scan()).unwrap();
        assert_eq!(
            dto,
            StorageDto {
                capacity: d.capacity,
                available: 210 * GB,
                real_free: 200 * GB,
                forecast_days: Some(12),
                level: StorageLevelDto::Ok,
                by_real_free: false,
                access: AccessDto {
                    fda: FdaState::Unknown,
                    ..AccessDto::default()
                },
                scan: StorageScanDto::default(),
            }
        );
    }

    #[test]
    #[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
    fn critical_by_real_free() {
        let (d, r) = report_for(disk(400 * GB, 3 * GB));
        let dto = build(Some(&d), &r, &none(), no_scan()).unwrap();
        assert_eq!(dto.level, StorageLevelDto::Critical);
        assert!(dto.by_real_free);
        assert_eq!(dto.forecast_days, None, "gated while Critical");
    }

    #[test]
    #[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
    fn critical_by_available_is_not_real_free() {
        let (d, r) = report_for(disk(9 * GB, 9 * GB));
        let dto = build(Some(&d), &r, &none(), no_scan()).unwrap();
        assert_eq!(dto.level, StorageLevelDto::Critical);
        assert!(!dto.by_real_free);
    }

    #[test]
    #[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
    fn low_level() {
        let (d, r) = report_for(disk(20 * GB, 15 * GB));
        assert_eq!(
            build(Some(&d), &r, &none(), no_scan()).unwrap().level,
            StorageLevelDto::Low
        );
    }

    /// A forced Critical report keeps the real storage dimension.
    #[test]
    fn forced_level_keeps_real_storage() {
        let (d, r) = report_for(disk(210 * GB, 200 * GB));
        let forced = r.forced(Level::Critical, None);
        let dto = build(Some(&d), &forced, &none(), no_scan()).unwrap();
        assert_eq!(dto.level, StorageLevelDto::Ok);
        assert!(!dto.by_real_free);
    }

    #[test]
    #[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
    fn json_keys_and_words() {
        let (d, r) = report_for(disk(400 * GB, 3 * GB));
        let v = serde_json::to_value(build(Some(&d), &r, &none(), no_scan()).unwrap()).unwrap();
        let Value::Object(map) = &v else {
            panic!("not an object")
        };
        let mut keys: Vec<&str> = map.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "access",
                "available",
                "byRealFree",
                "capacity",
                "forecastDays",
                "level",
                "realFree",
                "scan"
            ]
        );
        assert_eq!(v["level"], "critical");
        assert_eq!(v["forecastDays"], Value::Null);
        assert_eq!(v["byRealFree"], json!(true));
        for (level, word) in [
            (StorageLevel::Ok, "ok"),
            (StorageLevel::Low, "low"),
            (StorageLevel::Critical, "critical"),
        ] {
            assert_eq!(
                serde_json::to_value(StorageLevelDto::from(level)).unwrap(),
                word
            );
        }
    }
}
