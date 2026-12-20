//! SPEC-0013 AC-5: `set_prefs`, the epoch and stale diffs; SPEC-0006 §3.10
//! overrides; SPEC-0017 AC-6 (a metric change is a prefs change).

use super::*;
use crate::health::tests::{Stream, ok_sample};
use crate::health::{HealthReport, Level};
use crate::tray::metric::{TrayDisplay, TrayMetric};
use crate::tray::view::{DisplayMode, tray_view};

fn strained() -> HealthReport {
    let mut s = Stream::new();
    s.at(0).forced(Level::Strained, None)
}

fn build(r: &HealthReport) -> impl FnOnce(TrayDisplay, Locale) -> TrayView + '_ {
    move |display, locale| tray_view(&ok_sample(), r, display, locale, Catalog::embedded())
}

fn mode(mode: DisplayMode) -> TrayDisplay {
    TrayDisplay {
        mode,
        metric: TrayMetric::Memory,
    }
}

/// A `TrayInner` that already showed mode B / pt-BR / Strained.
fn shown_b_pt(r: &HealthReport) -> TrayInner {
    let mut inner = TrayInner::new(mode(DisplayMode::B), Locale::PtBr, Catalog::embedded());
    let first = inner.step(build(r));
    assert_eq!(first.level, Level::Strained);
    let shown = inner.last.as_ref().expect("view stored");
    assert_eq!(
        shown.title.as_ref().map(|t| t.text.as_str()),
        Some("Pesado")
    );
    inner
}

#[test]
fn set_prefs_resets_last_and_bumps_the_epoch() {
    let r = strained();
    let mut inner = shown_b_pt(&r);
    assert_eq!(inner.epoch, 0);
    inner.set_prefs(mode(DisplayMode::A), Locale::En);
    assert_eq!(inner.epoch, 1);
    assert!(inner.last.is_none());

    let next = inner.step(build(&r)).posted.expect("a full diff");
    assert_eq!(next.epoch, 1);
    assert_eq!(next.diff.title, Some(None), "mode A clears the title");
    let english = build(&r)(mode(DisplayMode::A), Locale::En);
    let tooltip = next.diff.tooltip.expect("tooltip re-sent");
    assert_eq!(tooltip, english.tooltip);
    assert!(
        tooltip.starts_with("Breathbar — Under strain\n"),
        "{tooltip}"
    );
    assert_eq!(next.diff.label, Some(english.a11y_label));
    assert!(next.diff.icon.is_some(), "every property is re-sent");
}

#[test]
fn a_diff_from_an_older_epoch_is_dropped() {
    let r = strained();
    let mut inner = TrayInner::new(mode(DisplayMode::A), Locale::PtBr, Catalog::embedded());
    inner.last = None;
    // A sampler tick computes its diff at epoch 0 …
    let stale = inner.step(build(&r)).posted.expect("diff at epoch 0");
    assert_eq!(stale.epoch, 0);
    // … then a settings change lands before the main thread applies it.
    inner.set_prefs(mode(DisplayMode::B), Locale::En);
    let fresh = inner.step(build(&r)).posted.expect("diff at epoch 1");
    let last_before = inner.last.clone();
    assert!(!accept_diff(&inner, &stale));
    assert!(accept_diff(&inner, &fresh));
    assert_eq!(inner.last, last_before, "a dropped diff leaves last alone");
}

#[test]
fn same_view_twice_posts_nothing() {
    let r = strained();
    let mut inner = shown_b_pt(&r);
    let again = inner.step(build(&r));
    assert!(again.posted.is_none());
    assert_eq!(again.old_level, Some(Level::Strained));
}

#[test]
fn display_mode_serialises_lowercase() {
    assert_eq!(DisplayMode::default(), DisplayMode::A);
    assert_eq!(serde_json::to_string(&DisplayMode::B).unwrap(), "\"b\"");
    assert_eq!(
        serde_json::from_str::<DisplayMode>("\"a\"").unwrap(),
        DisplayMode::A
    );
    assert_eq!(
        serde_json::from_str::<DisplayMode>("\"d\"").unwrap(),
        DisplayMode::D
    );
    assert!(serde_json::from_str::<DisplayMode>("\"e\"").is_err());
    assert_eq!(serde_json::to_string(&TrayMetric::Cpu).unwrap(), "\"cpu\"");
    assert!(serde_json::from_str::<TrayMetric>("\"gpu\"").is_err());
    assert!(serde_json::from_str::<DisplayMode>("\"B\"").is_err());
}

#[test]
fn a_new_metric_resets_last_and_drops_the_old_diff() {
    let r = strained();
    let c_memory = TrayDisplay {
        mode: DisplayMode::C,
        metric: TrayMetric::Memory,
    };
    let mut inner = TrayInner::new(c_memory, Locale::En, Catalog::embedded());
    let stale = inner.step(build(&r)).posted.expect("first diff");
    let shown = inner.last.clone().and_then(|v| v.title).expect("a C title");
    assert_eq!(shown.text, "30%");
    inner.set_prefs(
        TrayDisplay {
            metric: TrayMetric::Disk,
            ..c_memory
        },
        Locale::En,
    );
    assert_eq!(inner.epoch, 1);
    assert!(inner.last.is_none());
    assert!(!accept_diff(&inner, &stale));
    let fresh = inner.step(build(&r)).posted.expect("full diff");
    assert!(accept_diff(&inner, &fresh));
    let title = fresh.diff.title.flatten().expect("disk title");
    assert_eq!(title.text, "210 GB");
}

#[test]
fn forced_level_override() {
    assert_eq!(parse_forced(None), None);
    assert_eq!(parse_forced(Some("Strained")), Some(Level::Strained));
    assert_eq!(parse_forced(Some("CRITICAL")), Some(Level::Critical));
    assert_eq!(parse_forced(Some("ok")), Some(Level::Ok));
    assert_eq!(parse_forced(Some("bad")), None);
}
