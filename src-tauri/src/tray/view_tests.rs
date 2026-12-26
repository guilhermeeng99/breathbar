//! SPEC-0006 AC-10/AC-11, SPEC-0007 AC-16 and SPEC-0008 AC-13: golden
//! strings in both locales, modes, and `diff`.

use std::time::Instant;

use super::*;
use crate::health::causes::{Cause, app_culprit};
use crate::health::forecast::Forecast;
use crate::health::tests::{GB, Stream, app, disk, ok_sample, snapshot};
use crate::health::thresholds::{STORAGE_CRITICAL_AVAILABLE, STORAGE_LOW_AVAILABLE};
use crate::health::{DimState, Dimension, Dims, Severity};
use crate::tray::metric::TrayMetric;

const GIB: u64 = 1 << 30;
const PT: Locale = Locale::PtBr;
const EN: Locale = Locale::En;

fn catalog() -> &'static Catalog {
    Catalog::embedded()
}

fn dim<L>(level: L) -> DimState<L> {
    DimState {
        level,
        since: Instant::now(),
        since_wall: 0,
        clearing: false,
    }
}

/// A hand-built report; `memory` follows the verdict unless a reason says otherwise.
fn report(verdict: Level, storage: StorageLevel, reasons: Vec<Reason>) -> HealthReport {
    HealthReport {
        verdict,
        since: 0,
        dims: Dims {
            memory: dim(Level::Ok),
            cpu: dim(Level::Ok),
            thermal: dim(Level::Ok),
            storage: dim(storage),
        },
        reasons,
        cpu_hot_apps: Vec::new(),
        forecast: None,
        runaways: Vec::new(),
        leading: Default::default(),
    }
}

fn reason(kind: ReasonKind, severity: Severity, culprits: Vec<Culprit>) -> Reason {
    let dimension = match kind {
        ReasonKind::DiskLow | ReasonKind::DiskFull => Dimension::Storage,
        ReasonKind::Hot => Dimension::Thermal,
        ReasonKind::CpuBusy | ReasonKind::CpuRunaway { .. } => Dimension::Cpu,
        _ => Dimension::Memory,
    };
    Reason::plain(kind, severity, dimension, 0).with_culprits(culprits)
}

fn chrome(bytes: u64) -> Culprit {
    app_culprit(&app("com.google.chrome", "Google Chrome", 1, bytes, 3.0))
}

fn memory(severity: Severity, culprit: Option<Culprit>) -> HealthReport {
    let level = if severity == Severity::Critical {
        Level::Critical
    } else {
        Level::Strained
    };
    let r = reason(
        ReasonKind::MemoryPressure,
        severity,
        culprit.into_iter().collect(),
    );
    report(level, StorageLevel::Ok, vec![r])
}

/// UX spec §2: Chrome at 6.1 GiB, 38 GB free, memory Strained.
fn strained() -> (Sample, HealthReport) {
    let s = Sample {
        disk: Some(disk(38 * GB + GB / 2, 30 * GB)),
        ..ok_sample()
    };
    (s, memory(Severity::Strained, Some(chrome(61 * GIB / 10))))
}

fn view(s: &Sample, r: &HealthReport, mode: DisplayMode, locale: Locale) -> TrayView {
    let display = TrayDisplay {
        mode,
        metric: TrayMetric::Memory,
    };
    tray_view(s, r, display, locale, catalog())
}

fn ok_report() -> HealthReport {
    report(Level::Ok, StorageLevel::Ok, vec![])
}

#[test]
fn ux_example_strained() {
    let (s, r) = strained();
    let pt = view(&s, &r, DisplayMode::A, PT);
    assert_eq!(
        pt.tooltip,
        "Breathbar — Pesado\nPouca memória: Google Chrome usa 6,1 GB\nDisco: 38 GB livres\nClique para ver detalhes"
    );
    assert_eq!(pt.a11y_label, "Breathbar: Pesado — pouca memória");
    assert_eq!(
        (pt.level, pt.glyph, pt.disk_badge, pt.title),
        (Level::Strained, Glyph::Strained, false, None)
    );
    let en = view(&s, &r, DisplayMode::A, EN);
    assert_eq!(
        en.tooltip,
        "Breathbar — Under strain\nLow memory: Google Chrome uses 6.1 GB\nDisk: 38 GB free\nClick for details"
    );
    assert_eq!(en.a11y_label, "Breathbar: Under strain — low memory");
}

#[test]
fn ux_example_ok() {
    let mut s = ok_sample();
    s.cpu.total_pct = 11.6;
    let pt = view(&s, &ok_report(), DisplayMode::B, PT);
    assert_eq!(
        pt.tooltip,
        "Breathbar — Tudo certo\nMemória ok · Processador 12%\nDisco: 210 GB livres"
    );
    assert_eq!(pt.a11y_label, "Breathbar: Tudo certo");
    assert_eq!(
        (pt.level, pt.glyph, pt.disk_badge, pt.title),
        (Level::Ok, Glyph::Ok, false, None)
    );
    let en = view(&s, &ok_report(), DisplayMode::B, EN);
    assert_eq!(
        en.tooltip,
        "Breathbar — All good\nMemory OK · Processor 12%\nDisk: 210 GB free"
    );
}

fn disk_low(available: u64, real_free: u64) -> (Sample, HealthReport) {
    let s = Sample {
        disk: Some(disk(available, real_free)),
        ..ok_sample()
    };
    let r = report(
        Level::Strained,
        StorageLevel::Low,
        vec![reason(ReasonKind::DiskLow, Severity::Strained, vec![])],
    );
    (s, r)
}

#[test]
fn mode_b_titles() {
    let (s, r) = strained();
    assert_eq!(
        view(&s, &r, DisplayMode::B, PT).title_text(),
        Some("Pesado")
    );
    assert_eq!(
        view(&s, &r, DisplayMode::B, EN).title_text(),
        Some("Under strain")
    );
    let c = memory(Severity::Critical, Some(chrome(GIB)));
    assert_eq!(
        view(&s, &c, DisplayMode::B, PT).title_text(),
        Some("Crítico")
    );
    assert_eq!(
        view(&s, &c, DisplayMode::B, EN).title_text(),
        Some("Critical")
    );
    let (d, r) = disk_low(14 * GB + GB / 3, 12 * GB);
    let pt = view(&d, &r, DisplayMode::B, PT);
    assert_eq!(pt.title_text(), Some("Disco 14 GB"));
    assert_eq!(
        view(&d, &r, DisplayMode::B, EN).title_text(),
        Some("Disk 14 GB")
    );
    assert_eq!((pt.glyph, pt.disk_badge), (Glyph::Strained, true));
    assert_eq!(
        pt.tooltip,
        "Breathbar — Pesado\nDisco quase cheio\nDisco: 14 GB livres\nClique para ver detalhes"
    );
    assert_eq!(pt.a11y_label, "Breathbar: Pesado — disco quase cheio");
    assert_eq!(view(&d, &r, DisplayMode::A, PT).title, None);
}

fn disk_full(available: u64, real_free: u64) -> (Sample, HealthReport) {
    let s = Sample {
        disk: Some(disk(available, real_free)),
        ..ok_sample()
    };
    let mut full = reason(ReasonKind::DiskFull, Severity::Critical, vec![]);
    full.by_real_free = by_real_free(StorageLevel::Critical, s.disk.as_ref().unwrap());
    (
        s,
        report(Level::Critical, StorageLevel::Critical, vec![full]),
    )
}

#[test]
#[cfg_attr(target_os = "linux", ignore = "other bands: linux_bands")]
fn real_free_case() {
    let (s, r) = disk_full(400 * GB, 3 * GB);
    let pt = view(&s, &r, DisplayMode::B, PT);
    assert_eq!(
        (pt.level, pt.glyph, pt.disk_badge),
        (Level::Critical, Glyph::Critical, true)
    );
    assert_eq!(pt.title_text(), Some("Disco 3,0 GB"));
    assert_eq!(
        pt.tooltip,
        "Breathbar — Crítico\nDisco cheio\nDisco: 3,0 GB realmente livres\nClique para ver detalhes"
    );
    assert_eq!(pt.a11y_label, "Breathbar: Crítico — disco cheio");
    let en = view(&s, &r, DisplayMode::B, EN);
    assert_eq!(en.title_text(), Some("Disk 3.0 GB"));
    assert_eq!(
        en.tooltip,
        "Breathbar — Critical\nDisk full\nDisk: only 3.0 GB actually free\nClick for details"
    );
    // Available below 10 GB: the normal wording and Finder's number.
    let (s, r) = disk_full(4 * GB, 4 * GB + GB / 2);
    let pt = view(&s, &r, DisplayMode::B, PT);
    assert_eq!(pt.title_text(), Some("Disco 4,0 GB"));
    assert!(
        pt.tooltip.contains("\nDisco: 4,0 GB livres\n"),
        "{}",
        pt.tooltip
    );
}

#[test]
fn hot_reason() {
    let r = report(
        Level::Strained,
        StorageLevel::Ok,
        vec![reason(ReasonKind::Hot, Severity::Strained, vec![])],
    );
    let pt = view(&ok_sample(), &r, DisplayMode::B, PT);
    assert_eq!(
        pt.tooltip.lines().nth(1),
        Some("O Mac está quente e reduziu a velocidade")
    );
    assert_eq!(pt.a11y_label, "Breathbar: Pesado — Mac quente");
    let en = view(&ok_sample(), &r, DisplayMode::B, EN);
    assert_eq!(en.a11y_label, "Breathbar: Under strain — Mac is hot");
}

#[test]
fn title_limits() {
    for title in [
        "Under strain",
        "Disco 24 GB",
        "Disco 9,9 GB",
        "Disco 4,9 GB",
        "Disco 999 GB",
        "Disco 9,9 TB",
    ] {
        assert!(title.chars().count() <= TITLE_MAX, "{title}");
        assert_eq!(fit_title(title), title);
    }
    assert_eq!(fit_title("Thirteen char"), "Thirteen ch…");
    for (s, r) in [
        disk_low(STORAGE_LOW_AVAILABLE - 1, 20 * GB),
        disk_full(STORAGE_CRITICAL_AVAILABLE - 1, 8 * GB),
        disk_full(400 * GB, 5 * GB - 1),
    ] {
        for locale in [PT, EN] {
            let title = view(&s, &r, DisplayMode::B, locale).title.unwrap().text;
            assert!(
                title.chars().count() <= TITLE_MAX && !title.contains('…'),
                "{title}"
            );
        }
    }
}

#[test]
fn long_app_name_is_cut() {
    let (s, _) = strained();
    let long = app_culprit(&app("x.y", &"A".repeat(40), 1, GIB, 0.0));
    let v = view(
        &s,
        &memory(Severity::Strained, Some(long)),
        DisplayMode::A,
        EN,
    );
    let expected = format!("Low memory: {}… uses 1.0 GB", "A".repeat(32));
    assert_eq!(v.tooltip.lines().nth(1), Some(expected.as_str()));
    assert_eq!(fit_name(&"B".repeat(32)), "B".repeat(32));
}

#[test]
fn no_culprit_and_no_disk() {
    let (mut s, _) = strained();
    let r = memory(Severity::Strained, None);
    assert_eq!(
        view(&s, &r, DisplayMode::A, PT).tooltip.lines().nth(1),
        Some("Pouca memória")
    );
    s.disk = None;
    assert_eq!(
        view(&s, &r, DisplayMode::A, PT).tooltip,
        "Breathbar — Pesado\nPouca memória\nClique para ver detalhes"
    );
    let ok = Sample {
        disk: None,
        ..ok_sample()
    };
    assert_eq!(
        view(&ok, &ok_report(), DisplayMode::A, EN)
            .tooltip
            .lines()
            .count(),
        2
    );
}

#[test]
fn starting_view_is_plain() {
    let v = starting_view(PT, catalog());
    assert_eq!((v.glyph, v.disk_badge, v.title), (Glyph::Ok, false, None));
    assert_eq!(
        (v.tooltip.as_str(), v.a11y_label.as_str()),
        ("Breathbar", "Breathbar")
    );
}

#[test]
fn diff_rules() {
    let (s, r) = strained();
    let a = view(&s, &r, DisplayMode::B, PT);
    assert_eq!(diff(Some(&a), &a), None);
    let all = diff(None, &a).unwrap();
    assert_eq!(all.icon, Some((Glyph::Strained, false)));
    assert_eq!(all.title, Some(Some(Title::plain("Pesado".into()))));
    assert_eq!(all.fields(), "icon,title,tooltip,label");
    let mut b = a.clone();
    b.tooltip.push('!');
    let d = diff(Some(&a), &b).unwrap();
    assert_eq!(
        d,
        TrayDiff {
            tooltip: Some(b.tooltip.clone()),
            ..TrayDiff::default()
        }
    );
    let mut c = a.clone();
    c.title = None;
    let d = diff(Some(&a), &c).unwrap();
    assert_eq!(d.title, Some(None));
    assert_eq!(d.label.as_deref(), Some(a.a11y_label.as_str()));
    let mut e = a.clone();
    e.disk_badge = true;
    assert_eq!(diff(Some(&a), &e).unwrap().fields(), "icon");
}

#[test]
fn ok_tooltip_follows_cpu_only() {
    let mut s = ok_sample();
    let a = view(&s, &ok_report(), DisplayMode::A, EN);
    s.cpu.total_pct = 40.0;
    let b = view(&s, &ok_report(), DisplayMode::A, EN);
    assert_eq!(diff(Some(&a), &b).unwrap().fields(), "tooltip");
}

#[path = "view_health_tests.rs"]
mod health_reasons;

#[path = "view_modes_tests.rs"]
mod modes;
