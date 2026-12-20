//! AC-10 and AC-11: golden strings in both locales, modes, and `diff`.

use std::time::Instant;

use super::*;
use crate::health::thresholds::{STORAGE_CRITICAL_AVAILABLE, STORAGE_LOW_AVAILABLE};
use crate::processes::AppUsage;
use crate::sampler::{PressureLevel, ThermalState};
use crate::tray::provisional::tests::{GB, disk, ok_sample};

const GIB: u64 = 1 << 30;
const PT: Locale = Locale::PtBr;
const EN: Locale = Locale::En;

fn catalog() -> &'static Catalog {
    Catalog::embedded()
}

fn snapshot(name: &str, memory_bytes: u64) -> ProcessSnapshot {
    ProcessSnapshot {
        at: Instant::now(),
        apps: vec![AppUsage {
            key: "com.google.chrome".into(),
            name: name.into(),
            bundle_id: None,
            bundle_path: None,
            pids: vec![1],
            memory_bytes,
            cpu_pct: 3.0,
            own_row: false,
        }],
        system_bucket_bytes: 0,
        readable_count: 1,
        unreadable_count: 0,
    }
}

/// UX spec §2: Chrome at 6.1 GiB, 38 GB free, pressure Warn.
fn strained() -> (Sample, ProcessSnapshot) {
    let mut s = ok_sample();
    s.memory.pressure = PressureLevel::Warn;
    s.disk = Some(disk(38 * GB + GB / 2, 30 * GB));
    (s, snapshot("Google Chrome", 61 * GIB / 10))
}

fn view(s: &Sample, p: Option<&ProcessSnapshot>, mode: DisplayMode, locale: Locale) -> TrayView {
    tray_view(s, p, None, mode, locale, catalog())
}

#[test]
fn ux_example_strained() {
    let (s, p) = strained();
    let pt = view(&s, Some(&p), DisplayMode::A, PT);
    assert_eq!(
        pt.tooltip,
        "Breathbar — Pesado\nPouca memória: Google Chrome usa 6,1 GB\nDisco: 38 GB livres\nClique para ver detalhes"
    );
    assert_eq!(pt.a11y_label, "Breathbar: Pesado — pouca memória");
    assert_eq!(
        (pt.level, pt.glyph, pt.disk_badge),
        (Level::Strained, Glyph::Strained, false)
    );
    assert_eq!(pt.title, None);
    let en = view(&s, Some(&p), DisplayMode::A, EN);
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
    let pt = view(&s, None, DisplayMode::B, PT);
    assert_eq!(
        pt.tooltip,
        "Breathbar — Tudo certo\nMemória ok · Processador 12%\nDisco: 210 GB livres"
    );
    assert_eq!(pt.a11y_label, "Breathbar: Tudo certo");
    assert_eq!(
        (pt.level, pt.glyph, pt.disk_badge, pt.title),
        (Level::Ok, Glyph::Ok, false, None)
    );
    let en = view(&s, None, DisplayMode::B, EN);
    assert_eq!(
        en.tooltip,
        "Breathbar — All good\nMemory OK · Processor 12%\nDisk: 210 GB free"
    );
    assert_eq!(en.a11y_label, "Breathbar: All good");
}

#[test]
fn mode_b_titles() {
    let (s, p) = strained();
    assert_eq!(
        view(&s, Some(&p), DisplayMode::B, PT).title.as_deref(),
        Some("Pesado")
    );
    assert_eq!(
        view(&s, Some(&p), DisplayMode::B, EN).title.as_deref(),
        Some("Under strain")
    );
    let mut c = s.clone();
    c.memory.pressure = PressureLevel::Critical;
    assert_eq!(
        view(&c, Some(&p), DisplayMode::B, PT).title.as_deref(),
        Some("Crítico")
    );
    assert_eq!(
        view(&c, Some(&p), DisplayMode::B, EN).title.as_deref(),
        Some("Critical")
    );
    // Disk reason: 14 GB available.
    let d = Sample {
        disk: Some(disk(14 * GB + GB / 3, 12 * GB)),
        ..ok_sample()
    };
    let pt = view(&d, Some(&p), DisplayMode::B, PT);
    assert_eq!(pt.title.as_deref(), Some("Disco 14 GB"));
    assert_eq!(
        view(&d, Some(&p), DisplayMode::B, EN).title.as_deref(),
        Some("Disk 14 GB")
    );
    assert_eq!((pt.glyph, pt.disk_badge), (Glyph::Strained, true));
    assert_eq!(
        pt.tooltip,
        "Breathbar — Pesado\nDisco quase cheio\nDisco: 14 GB livres\nClique para ver detalhes"
    );
    assert_eq!(pt.a11y_label, "Breathbar: Pesado — disco quase cheio");
    assert_eq!(view(&d, Some(&p), DisplayMode::A, PT).title, None);
}

#[test]
fn real_free_case() {
    let s = Sample {
        disk: Some(disk(400 * GB, 3 * GB)),
        ..ok_sample()
    };
    let pt = view(&s, None, DisplayMode::B, PT);
    assert_eq!(
        (pt.level, pt.glyph, pt.disk_badge),
        (Level::Critical, Glyph::Critical, true)
    );
    assert_eq!(pt.title.as_deref(), Some("Disco 3,0 GB"));
    assert_eq!(
        pt.tooltip,
        "Breathbar — Crítico\nDisco cheio\nDisco: 3,0 GB realmente livres\nClique para ver detalhes"
    );
    assert_eq!(pt.a11y_label, "Breathbar: Crítico — disco cheio");
    let en = view(&s, None, DisplayMode::B, EN);
    assert_eq!(en.title.as_deref(), Some("Disk 3.0 GB"));
    assert_eq!(
        en.tooltip,
        "Breathbar — Critical\nDisk full\nDisk: only 3.0 GB actually free\nClick for details"
    );
    // real_free above available: the normal wording and Finder's number.
    let s = Sample {
        disk: Some(disk(4 * GB, 4 * GB + GB / 2)),
        ..ok_sample()
    };
    let pt = view(&s, None, DisplayMode::B, PT);
    assert_eq!(pt.title.as_deref(), Some("Disco 4,0 GB"));
    assert!(
        pt.tooltip.contains("\nDisco: 4,0 GB livres\n"),
        "{}",
        pt.tooltip
    );
}

#[test]
fn hot_reason() {
    let s = Sample {
        thermal: ThermalState::Serious,
        ..ok_sample()
    };
    let pt = view(&s, None, DisplayMode::B, PT);
    assert_eq!(
        pt.tooltip.lines().nth(1),
        Some("O Mac está quente e reduziu a velocidade")
    );
    assert_eq!(pt.a11y_label, "Breathbar: Pesado — Mac quente");
    let en = view(&s, None, DisplayMode::B, EN);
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
    assert_eq!(fit_title("Thirteen char").chars().count(), TITLE_MAX);
    // The reachable worst cases, produced by tray_view itself.
    let p = snapshot("x", GIB);
    for (available, real_free) in [
        (STORAGE_LOW_AVAILABLE - 1, 20 * GB),
        (STORAGE_CRITICAL_AVAILABLE - 1, 8 * GB),
        (400 * GB, 5 * GB - 1),
    ] {
        let s = Sample {
            disk: Some(disk(available, real_free)),
            ..ok_sample()
        };
        for locale in [PT, EN] {
            let title = view(&s, Some(&p), DisplayMode::B, locale).title.unwrap();
            assert!(
                title.chars().count() <= TITLE_MAX && !title.contains('…'),
                "{title}"
            );
        }
    }
}

#[test]
fn long_app_name_is_cut() {
    let name = "A".repeat(40);
    let (s, _) = strained();
    let p = snapshot(&name, GIB);
    let v = view(&s, Some(&p), DisplayMode::A, EN);
    let expected = format!("Low memory: {}… uses 1.0 GB", "A".repeat(32));
    assert_eq!(v.tooltip.lines().nth(1), Some(expected.as_str()));
    assert_eq!(fit_name(&"B".repeat(32)), "B".repeat(32));
}

#[test]
fn no_processes_and_no_disk() {
    let (mut s, _) = strained();
    let pt = view(&s, None, DisplayMode::A, PT);
    assert_eq!(pt.tooltip.lines().nth(1), Some("Pouca memória"));
    let empty = ProcessSnapshot {
        apps: vec![],
        ..snapshot("x", 1)
    };
    assert_eq!(
        view(&s, Some(&empty), DisplayMode::A, EN)
            .tooltip
            .lines()
            .nth(1),
        Some("Low memory")
    );
    s.disk = None;
    let pt = view(&s, None, DisplayMode::A, PT);
    assert_eq!(
        pt.tooltip,
        "Breathbar — Pesado\nPouca memória\nClique para ver detalhes"
    );
    let ok = Sample {
        disk: None,
        ..ok_sample()
    };
    assert_eq!(
        view(&ok, None, DisplayMode::A, EN).tooltip.lines().count(),
        2
    );
}

#[test]
fn forced_levels() {
    let s = ok_sample();
    let p = snapshot("Google Chrome", 61 * GIB / 10);
    let v = tray_view(
        &s,
        Some(&p),
        Some(Level::Critical),
        DisplayMode::B,
        PT,
        catalog(),
    );
    assert_eq!((v.level, v.glyph), (Level::Critical, Glyph::Critical));
    assert_eq!(v.title.as_deref(), Some("Crítico"));
    assert_eq!(
        v.tooltip.lines().nth(1),
        Some("Pouca memória: Google Chrome usa 6,1 GB")
    );
    // Forced OK on a disk-low Mac: template glyph with the badge, real disk line.
    let low = Sample {
        disk: Some(disk(14 * GB, 12 * GB)),
        ..ok_sample()
    };
    let v = tray_view(&low, None, Some(Level::Ok), DisplayMode::B, EN, catalog());
    assert_eq!(
        (v.level, v.glyph, v.disk_badge, v.title),
        (Level::Ok, Glyph::Ok, true, None)
    );
    assert!(v.tooltip.ends_with("\nDisk: 14 GB free"), "{}", v.tooltip);
}

#[test]
fn tooltips_have_at_most_four_lines() {
    let (s, p) = strained();
    for locale in [PT, EN] {
        for forced in [
            None,
            Some(Level::Ok),
            Some(Level::Strained),
            Some(Level::Critical),
        ] {
            let v = tray_view(&s, Some(&p), forced, DisplayMode::B, locale, catalog());
            assert!(v.tooltip.lines().count() <= 4, "{}", v.tooltip);
        }
    }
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
    let (s, p) = strained();
    let a = view(&s, Some(&p), DisplayMode::B, PT);
    assert_eq!(diff(Some(&a), &a), None);

    let all = diff(None, &a).unwrap();
    assert_eq!(all.icon, Some((Glyph::Strained, false)));
    assert_eq!(all.title, Some(Some("Pesado".into())));
    assert_eq!(all.tooltip.as_deref(), Some(a.tooltip.as_str()));
    assert_eq!(all.label.as_deref(), Some(a.a11y_label.as_str()));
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
    assert_eq!(d.fields(), "tooltip");

    let mut c = a.clone();
    c.title = None;
    let d = diff(Some(&a), &c).unwrap();
    assert_eq!(d.title, Some(None));
    assert_eq!(d.label.as_deref(), Some(a.a11y_label.as_str()));
    assert_eq!((d.icon, d.tooltip.is_some()), (None, false));

    let mut e = a.clone();
    e.disk_badge = true;
    assert_eq!(diff(Some(&a), &e).unwrap().fields(), "icon");
}

#[test]
fn ok_tooltip_follows_cpu_only() {
    let mut s = ok_sample();
    let a = view(&s, None, DisplayMode::A, EN);
    s.cpu.total_pct = 40.0;
    let b = view(&s, None, DisplayMode::A, EN);
    assert_eq!(diff(Some(&a), &b).unwrap().fields(), "tooltip");
}
