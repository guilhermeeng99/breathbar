//! SPEC-0008 AC-1, AC-3…AC-9, AC-11: day maths, history, trend, forecaster.

use super::history::{HistoryError, Point};
use super::trend::{Trend, project, trend};
use super::*;
use crate::health::thresholds::{FORECAST_RETENTION_DAYS, FORECAST_TARGET_AVAILABLE};

const GB: u64 = 1_000 * 1_000 * 1_000;
const CAP: u64 = 494 * GB;

fn d(y: i32, m: u32, day: u32) -> LocalDay {
    LocalDay::from_ymd(y, m, day).unwrap()
}

/// Day `day` at `hour` (UTC-like; the pure code never looks at the zone).
fn wt(day: LocalDay, hour: u64) -> WallTime {
    WallTime {
        unix: day.0 as u64 * 86_400 + hour * 3600,
        day,
    }
}

fn disk(available: u64) -> DiskSample {
    DiskSample {
        capacity: CAP,
        available,
        real_free: available,
    }
}

fn point(day: LocalDay, hour: u64, available: u64) -> Point {
    Point {
        day,
        unix: wt(day, hour).unix,
        available,
    }
}

// --- AC-1 ---

#[test]
fn local_day_known_values() {
    assert_eq!(d(1970, 1, 1), LocalDay(0));
    assert_eq!(d(2000, 2, 29), LocalDay(11_016));
    assert_eq!(d(2026, 12, 20), LocalDay(20_807));
    assert_eq!(d(2100, 3, 1), LocalDay(47_541));
}

#[test]
fn local_day_round_trips() {
    let (first, last) = (d(1900, 1, 1), d(2200, 12, 31));
    for n in first.0..=last.0 {
        let day = LocalDay(n);
        let (y, m, dd) = day.ymd();
        assert_eq!(LocalDay::from_ymd(y, m, dd), Some(day));
        assert_eq!(LocalDay::parse(&day.format()), Some(day));
    }
}

#[test]
fn local_day_rejects_invalid() {
    assert_eq!(LocalDay::from_ymd(2100, 2, 29), None);
    assert_eq!(LocalDay::from_ymd(2026, 13, 1), None);
    assert_eq!(LocalDay::from_ymd(2026, 1, 0), None);
    for s in [
        "2026-1-5",
        "2026-12-20T00:00",
        "",
        "2026-12-2a",
        "+026-12-20",
    ] {
        assert_eq!(LocalDay::parse(s), None, "{s}");
    }
    assert_eq!(d(2026, 12, 20).format(), "2026-12-20");
}

// --- AC-3 … AC-6 ---

#[test]
fn record_one_point_per_day() {
    let day = d(2026, 12, 20);
    let mut f = DiskForecaster::new(DiskHistory::default());
    assert!(
        f.observe(Some(&disk(50 * GB)), Some(wt(day, 9)))
            .history_changed
    );
    for h in 10..20 {
        assert!(
            !f.observe(Some(&disk(h * GB)), Some(wt(day, h)))
                .history_changed
        );
    }
    assert_eq!(f.history().points(), &[point(day, 9, 50 * GB)]);
    // No disk or no wall: nothing recorded, no forecast.
    let next = LocalDay(day.0 + 1);
    let none = ForecastStep {
        forecast: None,
        history_changed: false,
    };
    assert_eq!(f.observe(None, Some(wt(next, 1))), none);
    assert_eq!(f.observe(Some(&disk(GB)), None), none);
    assert_eq!(f.history().points().len(), 1);
    assert!(
        f.observe(Some(&disk(49 * GB)), Some(wt(next, 2)))
            .history_changed
    );
    assert_eq!(f.history().points()[1], point(next, 2, 49 * GB));
}

#[test]
fn record_retention_and_gaps() {
    let d0 = d(2026, 11, 1);
    let mut h = DiskHistory::default();
    let mut recorded = Vec::new();
    for i in (0..=40).filter(|i| i % 3 != 1) {
        let day = LocalDay(d0.0 + i);
        assert!(h.record(wt(day, 8), CAP, 100 * GB));
        assert!(
            !h.record(wt(day, 9), CAP, 100 * GB),
            "second sample of the day"
        );
        recorded.push(day);
    }
    let today = LocalDay(d0.0 + 40);
    let kept: Vec<LocalDay> = h.points().iter().map(|p| p.day).collect();
    let expected: Vec<LocalDay> = recorded
        .into_iter()
        .filter(|day| day.0 > today.0 - FORECAST_RETENTION_DAYS)
        .collect();
    assert_eq!(kept, expected, "only days > today − 30, gaps stay gaps");
}

#[test]
fn record_clock_changes() {
    let d0 = d(2026, 12, 1);
    let points: Vec<Point> = (0..=5)
        .map(|i| point(LocalDay(d0.0 + i), 10, 50 * GB))
        .collect();
    // Back to D+2: D+3…D+5 go; D+2 is present but its unix (10:00) is after 08:00.
    let mut h = DiskHistory::from_parts(Some(CAP), points.clone());
    assert!(h.record(wt(LocalDay(d0.0 + 2), 8), CAP, GB));
    let days: Vec<i32> = h.points().iter().map(|p| p.day.0 - d0.0).collect();
    assert_eq!(days, vec![0, 1, 2]);
    assert_eq!(h.points()[2], point(LocalDay(d0.0 + 2), 8, GB));
    // Same day, later hour: nothing removed or appended.
    let mut h = DiskHistory::from_parts(Some(CAP), points.clone());
    assert!(!h.record(wt(LocalDay(d0.0 + 5), 11), CAP, GB));
    // Forward jump to D+20: appended, in-retention points kept.
    let mut h = DiskHistory::from_parts(Some(CAP), points);
    assert!(h.record(wt(LocalDay(d0.0 + 20), 9), CAP, GB));
    assert_eq!(h.points().len(), 7);
}

#[test]
fn record_capacity_change() {
    let day = d(2026, 12, 20);
    let points = vec![point(LocalDay(day.0 - 1), 9, 40 * GB)];
    let mut h = DiskHistory::from_parts(Some(CAP), points.clone());
    h.record(wt(day, 9), CAP + GB, 39 * GB);
    assert_eq!(h.points().len(), 2, "≤ 1 GB keeps the history");
    let mut h = DiskHistory::from_parts(Some(CAP), points);
    h.record(wt(day, 9), CAP + GB + 1, 39 * GB);
    assert_eq!(h.points(), &[point(day, 9, 39 * GB)]);
    assert_eq!(h.capacity(), Some(CAP + GB + 1));
}

// --- AC-7, AC-8 ---

fn daily(start: LocalDay, values_gb: &[f64]) -> Vec<Point> {
    values_gb
        .iter()
        .enumerate()
        .map(|(i, v)| point(LocalDay(start.0 + i as i32), 9, (v * GB as f64) as u64))
        .collect()
}

fn last_day(points: &[Point]) -> LocalDay {
    points.last().unwrap().day
}

#[test]
#[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
fn trend_vectors() {
    let s = d(2026, 12, 1);
    // (a)
    let a = daily(s, &[38.0, 36.0, 34.0, 32.0, 30.0, 28.0, 26.0]);
    let t = trend(&a, last_day(&a)).unwrap();
    assert!((t.slope_per_day + 2.0 * GB as f64).abs() < 1.0);
    assert_eq!(project(t, 26 * GB).unwrap().days, 8);
    // (b) uneven hours on 40 − 1.5·t GB.
    let hours = [9u64, 23, 8, 14, 7, 22, 10, 9];
    let b: Vec<Point> = hours
        .iter()
        .enumerate()
        .map(|(i, &h)| {
            let w = wt(LocalDay(s.0 + i as i32), h);
            let t_days = (w.unix - wt(s, 0).unix) as f64 / 86_400.0;
            Point {
                day: w.day,
                unix: w.unix,
                available: ((40.0 - 1.5 * t_days) * GB as f64).round() as u64,
            }
        })
        .collect();
    let t = trend(&b, last_day(&b)).unwrap();
    let rel = (t.slope_per_day + 1.5 * GB as f64).abs() / (1.5 * GB as f64);
    assert!(rel < 1e-9, "relative error {rel}");
    // (c) the jump at 66 restarts the fit.
    let c = daily(
        s,
        &[30.0, 28.0, 26.0, 66.0, 64.0, 62.0, 60.0, 58.0, 56.0, 54.0],
    );
    let t = trend(&c, last_day(&c)).unwrap();
    assert_eq!(t.points, 7);
    assert!((t.slope_per_day + 2.0 * GB as f64).abs() < 1.0);
    assert_eq!(project(t, 54 * GB), None, "22 days is beyond 14");
    assert_eq!(project(t, 36 * GB).unwrap().days, 13);
    // (d) a 20 GB step down is kept.
    let mut v = vec![60.0; 7];
    v.extend([40.0; 7]);
    let dd = daily(s, &v);
    let t = trend(&dd, last_day(&dd)).unwrap();
    assert!((t.slope_per_day / GB as f64 + 2.1538).abs() < 1e-3);
    assert_eq!(project(t, 40 * GB).unwrap().days, 14);
    // (e) slow decline and rising: none.
    let slow = daily(s, &[50.0, 49.95, 49.9, 49.85, 49.8, 49.75, 49.7]);
    let t = trend(&slow, last_day(&slow)).unwrap();
    assert_eq!(project(t, FORECAST_TARGET_AVAILABLE + GB / 10), None);
    let rising = daily(s, &[20.0, 21.0, 22.0, 23.0, 24.0, 25.0, 26.0]);
    let t = trend(&rising, last_day(&rising)).unwrap();
    assert_eq!(project(t, 26 * GB), None);
    // (f) only 6 points inside the window.
    let mut f = vec![point(LocalDay(s.0 - 20), 9, 80 * GB)];
    f.extend(daily(s, &[38.0, 36.0, 34.0, 32.0, 30.0, 28.0]));
    assert_eq!(trend(&f, last_day(&f)), None);
}

#[test]
fn projection_boundaries() {
    let per_day = 10.0 * GB as f64;
    let t = Trend {
        slope_per_day: -per_day,
        points: 7,
    };
    let at = |d: f64| FORECAST_TARGET_AVAILABLE + (d * per_day) as u64;
    assert_eq!(project(t, at(13.9)).unwrap().days, 14);
    assert_eq!(project(t, at(14.1)), None);
    assert_eq!(project(t, at(0.3)).unwrap().days, 1);
    assert_eq!(project(t, FORECAST_TARGET_AVAILABLE), None);
    let odd = Trend {
        slope_per_day: -123_456_789.6,
        points: 7,
    };
    let f = project(odd, FORECAST_TARGET_AVAILABLE + 2 * GB / 10).unwrap();
    assert_eq!((f.days, f.decline_per_day), (2, 123_456_790));
}

// --- AC-9 ---

#[test]
fn json_round_trip_and_errors() {
    let day = d(2026, 12, 20);
    let h = DiskHistory::from_parts(
        Some(CAP),
        vec![
            point(LocalDay(day.0 - 1), 9, 15 * GB),
            point(day, 9, 14 * GB),
        ],
    );
    assert_eq!(DiskHistory::from_json(&h.to_json()), Ok(h.clone()));
    let v2 = h.to_json().replace("\"version\": 1", "\"version\": 2");
    assert_eq!(DiskHistory::from_json(&v2), Err(HistoryError::Version(2)));
    let bad_day = h.to_json().replace("2026-12-20", "2026-13-01");
    assert_eq!(
        DiskHistory::from_json(&bad_day),
        Err(HistoryError::Day("2026-13-01".into()))
    );
    let repeated = h.to_json().replace("2026-12-19", "2026-12-20");
    assert_eq!(DiskHistory::from_json(&repeated), Err(HistoryError::Order));
    let json = h.to_json();
    assert!(matches!(
        DiskHistory::from_json(&json[..json.len() / 2]),
        Err(HistoryError::Json(_))
    ));
    // 35 valid points load, the next record trims them to ≤ 30.
    let points: Vec<Point> = (0..35)
        .map(|i| point(LocalDay(day.0 - 35 + i), 9, 50 * GB))
        .collect();
    let long = DiskHistory::from_parts(Some(CAP), points);
    let mut loaded = DiskHistory::from_json(&long.to_json()).unwrap();
    assert_eq!(loaded.points().len(), 35);
    loaded.record(wt(day, 9), CAP, 50 * GB);
    assert!(loaded.points().len() <= 30);
}

// --- AC-11 ---

#[test]
fn forecaster_stream() {
    let start = d(2026, 12, 1);
    let mut f = DiskForecaster::new(DiskHistory::default());
    let (mut saves, mut recomputes) = (0, 0);
    for day_i in 0..20 {
        let day = LocalDay(start.0 + day_i);
        let (saves_before, recomputes_before) = (saves, recomputes);
        for step in 0..100u64 {
            let w = WallTime {
                unix: wt(day, 0).unix + 60 + step * 600,
                day,
            };
            let available = 60 * GB - (day_i as u64) * 2 * GB - step * 1_000_000;
            let before = f.trend_day;
            let s = f.observe(Some(&disk(available)), Some(w));
            saves += usize::from(s.history_changed);
            recomputes += usize::from(f.trend_day != before);
            let expected = trend(f.history().points(), day).and_then(|t| project(t, available));
            assert_eq!(s.forecast, expected);
        }
        assert_eq!(
            (saves - saves_before, recomputes - recomputes_before),
            (1, 1)
        );
    }
}
