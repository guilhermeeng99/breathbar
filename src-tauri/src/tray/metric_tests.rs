//! SPEC-0017 AC-1 (padding), AC-2 (`metric_title`) and AC-3 (`compact_title`).

use std::time::Instant;

use super::*;
use crate::health::tests::{GB, disk, ok_sample};
use crate::health::thresholds::STORAGE_CRITICAL_AVAILABLE;
use crate::health::{DimState, Dims};
use crate::tray::view::TITLE_MAX;

const PT: Locale = Locale::PtBr;
const EN: Locale = Locale::En;
const FS: char = FIGURE_SPACE;

fn dim<L>(level: L) -> DimState<L> {
    DimState {
        level,
        since: Instant::now(),
        since_wall: 0,
        clearing: false,
    }
}

/// A report with the given dimension levels (the verdict is not used here).
fn report(memory: Level, cpu: Level, storage: StorageLevel) -> HealthReport {
    HealthReport {
        verdict: memory.max(cpu),
        since: 0,
        dims: Dims {
            memory: dim(memory),
            cpu: dim(cpu),
            thermal: dim(Level::Ok),
            storage: dim(storage),
        },
        reasons: Vec::new(),
        cpu_hot_apps: Vec::new(),
        forecast: None,
        runaways: Vec::new(),
        leading: Default::default(),
    }
}

fn ok() -> HealthReport {
    report(Level::Ok, Level::Ok, StorageLevel::Ok)
}

fn run(len: usize, tone: Tone) -> Vec<TitleRun> {
    vec![TitleRun {
        start: 0,
        len,
        tone,
    }]
}

// --- AC-1 ---

#[test]
fn tab_percent_pads_to_two_digits() {
    assert_eq!(tab_percent(0), format!("{FS}0%"));
    assert_eq!(tab_percent(9), format!("{FS}9%"));
    assert_eq!(tab_percent(10), "10%");
    assert_eq!(tab_percent(99), "99%");
    assert_eq!(tab_percent(100), "100%");
}

#[test]
fn tab_disk_pads_the_number_to_three_characters() {
    for locale in [PT, EN] {
        assert_eq!(tab_disk(0, locale), format!("{FS}{FS}0 MB"));
        assert_eq!(tab_disk(24_999_999_999, locale), format!("{FS}24 GB"));
        assert_eq!(tab_disk(210 * GB, locale), "210 GB");
    }
    assert_eq!(tab_disk(8_499_999_999, PT), "8,4 GB");
    assert_eq!(tab_disk(8_499_999_999, EN), "8.4 GB");
    assert_eq!(tab_disk(1_200 * GB, PT), "1,2 TB");
    assert_eq!(tab_disk(1_200 * GB, EN), "1.2 TB");
}

#[test]
fn every_c_title_fits_without_a_cut() {
    let mut s = ok_sample();
    for locale in [PT, EN] {
        for pct in [0u8, 7, 42, 99, 100] {
            s.memory.pressure_pct = pct;
            s.cpu.total_pct = f32::from(pct);
            for metric in [TrayMetric::Memory, TrayMetric::Cpu] {
                let t = metric_title(&s, &ok(), metric, locale).unwrap().text;
                assert!(t.chars().count() <= TITLE_MAX && !t.contains('…'), "{t}");
            }
        }
        for bytes in [0, 999_999_999, 9 * GB, 99 * GB, 999 * GB, 99_000 * GB] {
            s.disk = Some(disk(bytes, bytes));
            let t = metric_title(&s, &ok(), TrayMetric::Disk, locale)
                .unwrap()
                .text;
            assert!(t.chars().count() <= TITLE_MAX && !t.contains('…'), "{t}");
        }
    }
}

// --- AC-2 ---

#[test]
fn metric_title_table() {
    let s = ok_sample(); // pressure 30%, CPU 12%, 210 GB available
    let levels = [
        (Level::Ok, StorageLevel::Ok, None),
        (Level::Strained, StorageLevel::Low, Some(Tone::Strained)),
        (
            Level::Critical,
            StorageLevel::Critical,
            Some(Tone::Critical),
        ),
    ];
    for (level, storage, tone) in levels {
        let runs = |len| tone.map_or(Vec::new(), |t| run(len, t));
        let memory = report(level, Level::Ok, StorageLevel::Ok);
        let m = metric_title(&s, &memory, TrayMetric::Memory, EN).unwrap();
        assert_eq!(
            m,
            Title {
                text: "30%".into(),
                runs: runs(3)
            },
            "{level:?}"
        );
        let cpu = report(Level::Ok, level, StorageLevel::Ok);
        let c = metric_title(&s, &cpu, TrayMetric::Cpu, EN).unwrap();
        assert_eq!(
            c,
            Title {
                text: "12%".into(),
                runs: runs(3)
            },
            "{level:?}"
        );
        // Storage Critical at 210 GB is not a real case; the colour follows
        // the dimension level all the same.
        let st = report(Level::Ok, Level::Ok, storage);
        let d = metric_title(&s, &st, TrayMetric::Disk, PT).unwrap();
        assert_eq!(
            d,
            Title {
                text: "210 GB".into(),
                runs: runs(6)
            },
            "{storage:?}"
        );
    }
}

#[test]
fn colour_follows_the_metric_own_dimension() {
    let s = ok_sample();
    let full = report(Level::Ok, Level::Ok, StorageLevel::Critical);
    assert!(
        metric_title(&s, &full, TrayMetric::Cpu, EN)
            .unwrap()
            .runs
            .is_empty()
    );
    assert!(
        metric_title(&s, &full, TrayMetric::Memory, EN)
            .unwrap()
            .runs
            .is_empty()
    );
    let busy = report(Level::Ok, Level::Critical, StorageLevel::Ok);
    assert!(
        metric_title(&s, &busy, TrayMetric::Memory, EN)
            .unwrap()
            .runs
            .is_empty()
    );
}

#[test]
fn colour_follows_the_held_level_not_the_value() {
    let mut s = ok_sample();
    s.memory.pressure_pct = 35;
    let held = report(Level::Strained, Level::Ok, StorageLevel::Ok);
    let t = metric_title(&s, &held, TrayMetric::Memory, PT).unwrap();
    assert_eq!(t.text, "35%");
    assert_eq!(t.runs, run(3, Tone::Strained));
    s.memory.pressure_pct = 80;
    let plain = metric_title(&s, &ok(), TrayMetric::Memory, PT).unwrap();
    assert_eq!((plain.text.as_str(), plain.runs.len()), ("80%", 0));
}

#[test]
fn disk_without_a_reading_is_no_title() {
    let s = Sample {
        disk: None,
        ..ok_sample()
    };
    assert_eq!(metric_title(&s, &ok(), TrayMetric::Disk, EN), None);
    assert!(metric_title(&s, &ok(), TrayMetric::Cpu, EN).is_some());
}

#[test]
#[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
fn real_free_case_shows_real_free() {
    // Available above the Critical line, real free below the exit value.
    let s = Sample {
        disk: Some(disk(STORAGE_CRITICAL_AVAILABLE + 5 * GB, 3 * GB)),
        ..ok_sample()
    };
    let r = report(Level::Ok, Level::Ok, StorageLevel::Critical);
    assert_eq!(shown_free(&s, &r), Some(3 * GB));
    let t = metric_title(&s, &r, TrayMetric::Disk, PT).unwrap();
    assert_eq!(t.text, "3,0 GB");
    assert_eq!(t.runs, run(6, Tone::Critical));
    // The same bytes as the tooltip's disk line.
    let catalog = Catalog::embedded();
    let display = TrayDisplay {
        mode: DisplayMode::C,
        metric: TrayMetric::Disk,
    };
    let v = crate::tray::view::tray_view(&s, &r, display, PT, catalog);
    assert!(
        v.tooltip.contains("3,0 GB realmente livres"),
        "{}",
        v.tooltip
    );
}

// --- AC-3 ---

fn compact(s: &Sample, r: &HealthReport, locale: Locale) -> Title {
    compact_title(s, r, locale, Catalog::embedded())
}

#[test]
fn compact_goldens() {
    let s = ok_sample();
    for locale in [PT, EN] {
        let t = compact(&s, &ok(), locale);
        assert_eq!(t, Title::plain("CPU 12% · Mem 30% · 210 GB".into()));
    }
    let mut low = ok_sample();
    low.cpu.total_pct = 4.6;
    low.disk = Some(disk(8_400_000_000, 8 * GB));
    assert_eq!(
        compact(&low, &ok(), PT).text,
        format!("CPU {FS}5% · Mem 30% · 8,4 GB")
    );
    assert_eq!(
        compact(&low, &ok(), EN).text,
        format!("CPU {FS}5% · Mem 30% · 8.4 GB")
    );
}

#[test]
fn compact_without_disk_has_two_segments() {
    let s = Sample {
        disk: None,
        ..ok_sample()
    };
    let r = report(Level::Ok, Level::Strained, StorageLevel::Ok);
    let t = compact(&s, &r, EN);
    assert_eq!(t.text, "CPU 12% · Mem 30%");
    assert_eq!(t.text.matches(SEPARATOR).count(), 1);
    assert_eq!(t.runs, run(7, Tone::Strained));
}

#[test]
fn compact_runs_cover_each_segment_and_skip_separators() {
    let mut s = ok_sample();
    s.memory.pressure_pct = 78;
    s.cpu.total_pct = 7.0;
    s.disk = Some(disk(24 * GB, 20 * GB));
    let r = report(Level::Strained, Level::Ok, StorageLevel::Critical);
    let t = compact(&s, &r, PT);
    assert_eq!(t.text, format!("CPU {FS}7% · Mem 78% · {FS}24 GB"));
    assert_eq!(t.runs.len(), 2);
    let utf16: Vec<u16> = t.text.encode_utf16().collect();
    let slice = |r: &TitleRun| String::from_utf16(&utf16[r.start..r.start + r.len]).unwrap();
    assert_eq!(slice(&t.runs[0]), "Mem 78%");
    assert_eq!(t.runs[0].tone, Tone::Strained);
    assert_eq!(slice(&t.runs[1]), format!("{FS}24 GB"));
    assert_eq!(t.runs[1].tone, Tone::Critical);
    // Offsets are UTF-16 positions, computed, not assumed.
    let mem_at = t.text.find("Mem").unwrap();
    assert_eq!(t.runs[0].start, t.text[..mem_at].encode_utf16().count());
    for run in &t.runs {
        assert!(!slice(run).contains('·'));
    }
}

#[test]
fn compact_is_never_cut() {
    let mut s = ok_sample();
    s.memory.pressure_pct = 100;
    s.cpu.total_pct = 100.0;
    s.disk = Some(disk(1_200 * GB, GB));
    let t = compact(&s, &ok(), PT);
    assert_eq!(t.text, "CPU 100% · Mem 100% · 1,2 TB");
    assert!(t.text.chars().count() > TITLE_MAX && !t.text.contains('…'));
}
