//! The storage sub-DTO (SPEC-0009 §3.1), extended by SPEC-0012 §3.2 with
//! `level` and `byRealFree`. PURE.

use serde::{Deserialize, Serialize};

use crate::health::{HealthReport, StorageLevel, by_real_free};
use crate::sampler::DiskSample;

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
pub fn build(disk: Option<&DiskSample>, report: &HealthReport) -> Option<StorageDto> {
    let level = report.dims.storage.level;
    disk.map(|d| StorageDto {
        capacity: d.capacity,
        available: d.available,
        real_free: d.real_free,
        forecast_days: report.forecast.map(|f| f.days),
        level: level.into(),
        by_real_free: by_real_free(level, d),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::health::Level;
    use crate::health::forecast::Forecast;
    use crate::health::tests::{GB, Stream, disk};

    fn report_for(d: DiskSample) -> (DiskSample, HealthReport) {
        let mut s = Stream::new();
        s.sample.disk = Some(d.clone());
        let r = s.at(0).clone();
        (d, r)
    }

    #[test]
    fn no_disk_is_none() {
        let (_, r) = report_for(disk(210 * GB, 200 * GB));
        assert_eq!(build(None, &r), None);
    }

    /// AC-1: Ok with a forecast.
    #[test]
    fn ok_copies_everything() {
        let (d, mut r) = report_for(disk(210 * GB, 200 * GB));
        r.forecast = Some(Forecast {
            days: 12,
            decline_per_day: 1,
        });
        let dto = build(Some(&d), &r).unwrap();
        assert_eq!(
            dto,
            StorageDto {
                capacity: d.capacity,
                available: 210 * GB,
                real_free: 200 * GB,
                forecast_days: Some(12),
                level: StorageLevelDto::Ok,
                by_real_free: false,
            }
        );
    }

    #[test]
    fn critical_by_real_free() {
        let (d, r) = report_for(disk(400 * GB, 3 * GB));
        let dto = build(Some(&d), &r).unwrap();
        assert_eq!(dto.level, StorageLevelDto::Critical);
        assert!(dto.by_real_free);
        assert_eq!(dto.forecast_days, None, "gated while Critical");
    }

    #[test]
    fn critical_by_available_is_not_real_free() {
        let (d, r) = report_for(disk(9 * GB, 9 * GB));
        let dto = build(Some(&d), &r).unwrap();
        assert_eq!(dto.level, StorageLevelDto::Critical);
        assert!(!dto.by_real_free);
    }

    #[test]
    fn low_level() {
        let (d, r) = report_for(disk(20 * GB, 15 * GB));
        assert_eq!(build(Some(&d), &r).unwrap().level, StorageLevelDto::Low);
    }

    /// A forced Critical report keeps the real storage dimension.
    #[test]
    fn forced_level_keeps_real_storage() {
        let (d, r) = report_for(disk(210 * GB, 200 * GB));
        let forced = r.forced(Level::Critical, None);
        let dto = build(Some(&d), &forced).unwrap();
        assert_eq!(dto.level, StorageLevelDto::Ok);
        assert!(!dto.by_real_free);
    }

    #[test]
    fn json_keys_and_words() {
        let (d, r) = report_for(disk(400 * GB, 3 * GB));
        let v = serde_json::to_value(build(Some(&d), &r).unwrap()).unwrap();
        let Value::Object(map) = &v else {
            panic!("not an object")
        };
        let mut keys: Vec<&str> = map.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "available",
                "byRealFree",
                "capacity",
                "forecastDays",
                "level",
                "realFree"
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
