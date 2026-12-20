//! SPEC-0017 AC-5 (tooltip, label and glyph equal in every mode) and AC-6
//! (`diff` on titles with runs). A child of `view_tests`, sharing its builders.

use super::*;
use crate::tray::metric::{Tone, TrayDisplay, TrayMetric};

const METRICS: [TrayMetric; 3] = [TrayMetric::Memory, TrayMetric::Cpu, TrayMetric::Disk];

/// A, B, C with each metric, and D.
fn displays() -> Vec<TrayDisplay> {
    let mut out = vec![
        TrayDisplay {
            mode: DisplayMode::A,
            metric: TrayMetric::Memory,
        },
        TrayDisplay {
            mode: DisplayMode::B,
            metric: TrayMetric::Memory,
        },
    ];
    out.extend(METRICS.map(|metric| TrayDisplay {
        mode: DisplayMode::C,
        metric,
    }));
    out.push(TrayDisplay {
        mode: DisplayMode::D,
        metric: TrayMetric::Cpu,
    });
    out
}

/// `strained()` with the memory dimension held at Strained, as the engine does.
fn strained_memory() -> (Sample, HealthReport) {
    let (s, mut r) = strained();
    r.dims.memory = dim(Level::Strained);
    (s, r)
}

#[test]
fn tooltip_label_and_glyph_are_the_same_in_every_mode() {
    let (low_s, low_r) = disk_low(14 * GB, 12 * GB);
    let (full_s, full_r) = disk_full(400 * GB, 3 * GB);
    let cases = [
        (ok_sample(), ok_report()),
        strained_memory(),
        (low_s, low_r),
        (full_s, full_r),
    ];
    for (s, r) in &cases {
        for locale in [PT, EN] {
            let views: Vec<TrayView> = displays()
                .into_iter()
                .map(|d| tray_view(s, r, d, locale, catalog()))
                .collect();
            let first = &views[0];
            for v in &views[1..] {
                assert_eq!(v.tooltip, first.tooltip);
                assert_eq!(v.a11y_label, first.a11y_label);
                assert_eq!((v.glyph, v.disk_badge), (first.glyph, first.disk_badge));
                assert_eq!(v.level, first.level);
            }
        }
    }
}

#[test]
fn c_and_d_show_numbers_at_every_level() {
    let c = |metric| TrayDisplay {
        mode: DisplayMode::C,
        metric,
    };
    let d = TrayDisplay {
        mode: DisplayMode::D,
        metric: TrayMetric::Memory,
    };
    let s = ok_sample();
    let ok = tray_view(&s, &ok_report(), c(TrayMetric::Memory), PT, catalog());
    assert_eq!(ok.title, Some(Title::plain("30%".into())));
    let ok_d = tray_view(&s, &ok_report(), d, EN, catalog());
    assert_eq!(ok_d.title_text(), Some("CPU 12% · Mem 30% · 210 GB"));

    let (s, r) = strained_memory();
    let mem = tray_view(&s, &r, c(TrayMetric::Memory), PT, catalog());
    let title = mem.title.expect("a number");
    assert_eq!((title.text.as_str(), title.runs.len()), ("30%", 1));
    assert_eq!(title.runs[0].tone, Tone::Strained);
    let cpu = tray_view(&s, &r, c(TrayMetric::Cpu), PT, catalog());
    assert_eq!(cpu.title, Some(Title::plain("12%".into())));
    let compact = tray_view(&s, &r, d, PT, catalog()).title.expect("D");
    assert_eq!(compact.runs.len(), 1, "only Mem is coloured");
    assert_eq!(compact.runs[0].start, "CPU 12% · ".encode_utf16().count());

    let no_disk = Sample {
        disk: None,
        ..ok_sample()
    };
    let v = tray_view(&no_disk, &ok_report(), c(TrayMetric::Disk), EN, catalog());
    assert_eq!(v.title, None);
}

#[test]
fn diff_sees_a_colour_only_change() {
    let (s, r) = strained_memory();
    let display = TrayDisplay {
        mode: DisplayMode::C,
        metric: TrayMetric::Memory,
    };
    let coloured = tray_view(&s, &r, display, PT, catalog());
    let mut plain = coloured.clone();
    plain.title = plain.title.map(|t| Title::plain(t.text));
    let d = diff(Some(&plain), &coloured).expect("the runs changed");
    assert_eq!(d.title, Some(coloured.title.clone()));
    assert_eq!(d.fields(), "title,label");
    assert_eq!(diff(Some(&coloured), &coloured), None);
}
