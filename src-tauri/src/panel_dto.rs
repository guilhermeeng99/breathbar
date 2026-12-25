//! The panel's data (SPEC-0009 §3.1): one `PanelSnapshot` envelope, PURE.
//! Each section owns one sub-DTO file and extends it additively:
//! `health` (SPEC-0010), `apps` (SPEC-0011), `storage` (SPEC-0012, with
//! SPEC-0020's `storage_scan`). `usage` is SPEC-0025's. The envelope's six
//! fields are fixed.

pub mod apps;
pub mod health;
pub mod storage;
pub mod storage_scan;
pub mod usage;

use serde::{Deserialize, Serialize};

use self::apps::AppsDto;
use self::health::HealthReportDto;
use self::storage::StorageDto;
use self::storage_scan::ScanInput;
use self::usage::UsageDto;
use crate::health::HealthReport;
use crate::privacy::AccessState;
use crate::processes::ProcessSnapshot;
use crate::quit::QuitInputs;
use crate::sampler::Sample;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelSnapshot {
    /// `AppState.panel_seq` at publish; strictly increasing (§3.2).
    pub seq: u64,
    /// `Sample.wall` of the data.
    pub at_unix: u64,
    /// Never null: no report → no snapshot.
    pub health: HealthReportDto,
    pub apps: AppsDto,
    /// `None` while `Sample.disk` is `None`.
    pub storage: Option<StorageDto>,
    /// Memory and CPU "used / total" for the card headers (SPEC-0025).
    pub usage: UsageDto,
}

/// Pure. `report` is the shown report (`tray::shown_report`, §3.2);
/// `processes_unavailable` is `AppState`'s flag (SPEC-0011 §3.3); `quit` the
/// tracker's phases and the deny context (SPEC-0014 §3.2); `access` the
/// access state (SPEC-0019 §3.6); `scan` the scanner state and the current
/// access context (SPEC-0020 §3.2).
#[allow(clippy::too_many_arguments)]
pub fn build(
    sample: &Sample,
    processes: Option<&ProcessSnapshot>,
    processes_unavailable: bool,
    report: &HealthReport,
    seq: u64,
    quit: &QuitInputs,
    access: &AccessState,
    scan: ScanInput<'_>,
) -> PanelSnapshot {
    PanelSnapshot {
        seq,
        at_unix: sample.wall,
        health: HealthReportDto::from_report(report),
        apps: apps::build(sample, processes, processes_unavailable, quit),
        storage: storage::build(sample.disk.as_ref(), report, access, scan),
        usage: usage::build(sample, report),
    }
}

impl PanelSnapshot {
    /// Rows in `apps` (0 while pending), for the debug log.
    pub fn app_rows(&self) -> usize {
        match &self.apps {
            AppsDto::Ready(a) => a.rows.len(),
            AppsDto::Pending | AppsDto::Unavailable => 0,
        }
    }
}

/// The fixtures shared with Vitest and the debug fixture mode (§3.4).
#[cfg(test)]
pub const FIXTURES: [(&str, &str); 12] = [
    (
        "snapshot-ok",
        include_str!("../../src/test/fixtures/snapshot-ok.json"),
    ),
    (
        "snapshot-strained",
        include_str!("../../src/test/fixtures/snapshot-strained.json"),
    ),
    (
        "snapshot-critical-long",
        include_str!("../../src/test/fixtures/snapshot-critical-long.json"),
    ),
    (
        "snapshot-no-storage",
        include_str!("../../src/test/fixtures/snapshot-no-storage.json"),
    ),
    (
        "snapshot-apps-cpu",
        include_str!("../../src/test/fixtures/snapshot-apps-cpu.json"),
    ),
    (
        "snapshot-storage-realfree",
        include_str!("../../src/test/fixtures/snapshot-storage-realfree.json"),
    ),
    (
        "snapshot-quit",
        include_str!("../../src/test/fixtures/snapshot-quit.json"),
    ),
    (
        "snapshot-access",
        include_str!("../../src/test/fixtures/snapshot-access.json"),
    ),
    (
        "snapshot-scan-never",
        include_str!("../../src/test/fixtures/snapshot-scan-never.json"),
    ),
    (
        "snapshot-scan-running",
        include_str!("../../src/test/fixtures/snapshot-scan-running.json"),
    ),
    (
        "snapshot-scan-ready",
        include_str!("../../src/test/fixtures/snapshot-scan-ready.json"),
    ),
    (
        "snapshot-scan-failed",
        include_str!("../../src/test/fixtures/snapshot-scan-failed.json"),
    ),
];

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use serde_json::{Value, json};

    use super::*;
    use crate::health::forecast::Forecast;
    use crate::health::tests::{Stream, app, snapshot};

    const MB_TEST: u64 = 1 << 20;

    fn no_scan() -> ScanInput<'static> {
        static EMPTY: std::sync::LazyLock<crate::storage_scan::ScanState> =
            std::sync::LazyLock::new(Default::default);
        ScanInput {
            scan: &EMPTY,
            ctx: None,
        }
    }

    fn ok_report() -> (Stream, HealthReport) {
        let mut s = Stream::new();
        let r = s.at(0).clone();
        (s, r)
    }

    /// 30 apps in memory order; the CPU top 20 holds apps 0..15 and 20..25.
    fn thirty_apps() -> ProcessSnapshot {
        let apps = (0..30u64)
            .map(|i| {
                let cpu = match i {
                    0..15 => 10.0 + i as f32,
                    20..25 => 50.0 + i as f32,
                    _ => 0.0,
                };
                app(
                    &format!("com.test.app{i:02}"),
                    &format!("App {i}"),
                    i as i32 + 100,
                    (100 - i) * MB_TEST,
                    cpu,
                )
            })
            .collect();
        let mut p = snapshot(Instant::now(), apps);
        p.system_bucket_bytes = 7 * MB_TEST;
        p
    }

    /// AC-1: keys, verdict words, pending apps, storage null.
    #[test]
    fn json_shape() {
        let (s, r) = ok_report();
        let mut sample = s.sample.clone();
        let v = serde_json::to_value(build(
            &sample,
            None,
            false,
            &r,
            3,
            &QuitInputs::test(),
            &AccessState::default(),
            no_scan(),
        ))
        .unwrap();
        assert_eq!(v["seq"], 3);
        assert_eq!(v["atUnix"], sample.wall);
        assert_eq!(v["health"]["verdict"], "ok");
        assert!(v["health"]["sinceUnix"].is_u64());
        assert_eq!(v["apps"], json!({"status": "pending"}));
        let storage = &v["storage"];
        for key in [
            "capacity",
            "available",
            "realFree",
            "forecastDays",
            "level",
            "byRealFree",
        ] {
            assert!(storage.get(key).is_some(), "storage.{key}");
        }
        assert_eq!(storage["forecastDays"], Value::Null);

        sample.disk = None;
        let v = serde_json::to_value(build(
            &sample,
            None,
            false,
            &r,
            3,
            &QuitInputs::test(),
            &AccessState::default(),
            no_scan(),
        ))
        .unwrap();
        assert_eq!(v["storage"], Value::Null);
    }

    #[test]
    fn verdict_words() {
        let (_, r) = ok_report();
        for (level, word) in [
            (crate::health::Level::Ok, "ok"),
            (crate::health::Level::Strained, "strained"),
            (crate::health::Level::Critical, "critical"),
        ] {
            let shown = r.forced(level, None);
            let v = serde_json::to_value(HealthReportDto::from_report(&shown)).unwrap();
            assert_eq!(v["verdict"], word);
        }
    }

    /// AC-1: the union of both top 20s, deduplicated, in memory order.
    #[test]
    fn rows_are_the_union_in_memory_order() {
        let (s, r) = ok_report();
        let p = thirty_apps();
        let snap = build(
            &s.sample,
            Some(&p),
            false,
            &r,
            1,
            &QuitInputs::test(),
            &AccessState::default(),
            no_scan(),
        );
        let v = serde_json::to_value(&snap).unwrap();
        assert_eq!(v["apps"]["status"], "ready");
        assert_eq!(v["apps"]["systemBucketBytes"], 7 * MB_TEST);
        let rows = v["apps"]["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 25);
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(row["key"], format!("com.test.app{i:02}"));
            assert!(row.get("memoryBytes").is_some() && row.get("cpuPct").is_some());
        }
        assert_eq!(snap.app_rows(), 25);
    }

    #[test]
    fn forecast_days_follow_the_report() {
        let (s, mut r) = ok_report();
        r.forecast = Some(Forecast {
            days: 12,
            decline_per_day: 1,
        });
        let snap = build(
            &s.sample,
            None,
            false,
            &r,
            1,
            &QuitInputs::test(),
            &AccessState::default(),
            no_scan(),
        );
        assert_eq!(snap.storage.unwrap().forecast_days, Some(12));
    }

    /// AC-2: every fixture deserialises and serialises back to equal JSON.
    #[test]
    fn fixtures_round_trip() {
        for (name, src) in FIXTURES {
            let snap: PanelSnapshot =
                serde_json::from_str(src).unwrap_or_else(|e| panic!("{name}: {e}"));
            let back: Value = serde_json::from_str(&serde_json::to_string(&snap).unwrap()).unwrap();
            let original: Value = serde_json::from_str(src).unwrap();
            assert_eq!(back, original, "{name}");
        }
    }
}
