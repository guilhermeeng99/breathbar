//! PURE notification text (SPEC-0015 §3.5): title and body of each event in
//! the given locale, UX §7's strings.

use super::Event;
use crate::health::{Dimension, Reason, ReasonKind};
use crate::i18n::format::format_disk;
use crate::i18n::names::{app_display_name, display_name};
use crate::i18n::{Catalog, Locale};

/// `(title, body)`.
pub fn render(event: &Event, locale: Locale, catalog: &Catalog) -> (String, String) {
    let t = |key: &str, vars: &[(&str, &str)]| catalog.t(locale, key, vars);
    match event {
        Event::StorageLow { shown_free } => (
            t("notify.storageLow.title", &[]),
            storage_body("notify.storageLow", *shown_free, locale, catalog),
        ),
        Event::StorageCritical { shown_free, .. } => (
            t("notify.storageCritical.title", &[]),
            storage_body("notify.storageCritical", *shown_free, locale, catalog),
        ),
        Event::Critical { reason } => (
            t("notify.critical.title", &[]),
            critical_body(reason.as_ref(), locale, catalog),
        ),
        Event::Runaway { key, name, minutes } => {
            let app = app_display_name(key, name, locale, catalog);
            let minutes = minutes.to_string();
            (
                t("notify.runaway.title", &[("app", &app)]),
                t(
                    "notify.runaway.body",
                    &[("app", &app), ("minutes", &minutes)],
                ),
            )
        }
    }
}

/// `{available}` through `format_disk`; 0 (no reason value) → `bodyNoValue`.
fn storage_body(prefix: &str, shown_free: u64, locale: Locale, catalog: &Catalog) -> String {
    if shown_free == 0 {
        return catalog.t(locale, &format!("{prefix}.bodyNoValue"), &[]);
    }
    let available = format_disk(shown_free, locale);
    catalog.t(
        locale,
        &format!("{prefix}.body"),
        &[("available", &available)],
    )
}

/// SPEC-0010's card sentence for the reason, plus "Quem mais usa: {app}." for
/// a memory reason with a culprit; no reason → the generic body.
fn critical_body(reason: Option<&Reason>, locale: Locale, catalog: &Catalog) -> String {
    let t = |key: &str, vars: &[(&str, &str)]| catalog.t(locale, key, vars);
    let Some(r) = reason else {
        return t("notify.critical.generic", &[]);
    };
    let key = match r.kind {
        ReasonKind::MemoryPressure if r.value.unwrap_or(0) == 0 => "verdict.sentence.memory",
        ReasonKind::MemoryPressure | ReasonKind::SwapGrowth | ReasonKind::Swapping => {
            "verdict.sentence.swap"
        }
        ReasonKind::Hot => "verdict.sentence.hotCritical",
        _ => return t("notify.critical.generic", &[]),
    };
    let sentence = t(key, &[]);
    match r.culprits.first() {
        Some(c) if r.dimension == Dimension::Memory => {
            let app = display_name(c, locale, catalog);
            let culprit = t("notify.critical.culprit", &[("app", &app)]);
            format!("{sentence} {culprit}")
        }
        _ => sentence,
    }
}
