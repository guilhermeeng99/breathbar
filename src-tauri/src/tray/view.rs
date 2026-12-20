//! What the status item shows (SPEC-0006 §3.6): a pure function from the latest
//! sample and process snapshot to a `TrayView`, and the per-property `diff`.

use super::provisional::{
    ReasonKind, provisional_level, provisional_storage, real_free_case, with_forced,
};
use crate::health::Level;
use crate::i18n::format::{format_disk, format_memory, format_percent};
use crate::i18n::{Catalog, Locale};
use crate::processes::ProcessSnapshot;
use crate::sampler::Sample;

/// Display modes before settings exist (FR-3). C and D: SPEC-0017.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayMode {
    A,
    B,
}

/// Asset family; `Ok` is the template glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Ok,
    Strained,
    Critical,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayView {
    pub level: Level,
    pub glyph: Glyph,
    /// `None` = no title (mode A, or OK in mode B).
    pub title: Option<String>,
    /// At most 4 lines joined with '\n'.
    pub tooltip: String,
    pub a11y_label: String,
    pub disk_badge: bool,
}

/// Only the properties that changed. `title: Some(None)` clears the title.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayDiff {
    pub icon: Option<(Glyph, bool)>,
    pub title: Option<Option<String>>,
    pub tooltip: Option<String>,
    pub label: Option<String>,
}

impl TrayDiff {
    /// Field names for the `tray: apply …` debug line.
    pub fn fields(&self) -> String {
        let names = [
            (self.icon.is_some(), "icon"),
            (self.title.is_some(), "title"),
            (self.tooltip.is_some(), "tooltip"),
            (self.label.is_some(), "label"),
        ];
        let set: Vec<&str> = names
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, n)| *n)
            .collect();
        set.join(",")
    }
}

/// Every catalog key the tray uses (AC-1).
#[cfg(test)]
pub const KEYS: &[&str] = &[
    "app.name",
    "tray.level.ok",
    "tray.level.strained",
    "tray.level.critical",
    "tray.title.disk",
    "tray.tooltip.heading",
    "tray.tooltip.okLine",
    "tray.tooltip.disk",
    "tray.tooltip.diskRealFree",
    "tray.tooltip.click",
    "tray.reason.memory",
    "tray.reason.memoryTopApp",
    "tray.reason.diskLow",
    "tray.reason.diskFull",
    "tray.reason.hot",
    "tray.short.memory",
    "tray.short.diskLow",
    "tray.short.diskFull",
    "tray.short.hot",
    "tray.a11y.ok",
    "tray.a11y.issue",
];

/// UX spec §1: at most 12 characters of title.
pub const TITLE_MAX: usize = 12;
/// App names in the tooltip are cut to this many characters plus `…`.
pub const APP_NAME_MAX: usize = 32;

/// Cuts `text` to `max - 1` characters plus `…` when it has more than `max`.
pub fn fit(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max - 1).collect();
    out.push('…');
    out
}

pub fn fit_title(text: &str) -> String {
    fit(text, TITLE_MAX)
}

/// App names longer than `APP_NAME_MAX` keep `APP_NAME_MAX` characters plus `…`.
pub fn fit_name(name: &str) -> String {
    if name.chars().count() <= APP_NAME_MAX {
        return name.to_owned();
    }
    let mut out: String = name.chars().take(APP_NAME_MAX).collect();
    out.push('…');
    out
}

fn level_key(level: Level) -> &'static str {
    match level {
        Level::Ok => "tray.level.ok",
        Level::Strained => "tray.level.strained",
        Level::Critical => "tray.level.critical",
    }
}

fn glyph_of(level: Level) -> Glyph {
    match level {
        Level::Ok => Glyph::Ok,
        Level::Strained => Glyph::Strained,
        Level::Critical => Glyph::Critical,
    }
}

/// Shown before the first sample: OK glyph, no title, "Breathbar".
pub fn starting_view(locale: Locale, catalog: &Catalog) -> TrayView {
    let name = catalog.t(locale, "app.name", &[]);
    TrayView {
        level: Level::Ok,
        glyph: Glyph::Ok,
        title: None,
        tooltip: name.clone(),
        a11y_label: name,
        disk_badge: false,
    }
}

pub fn tray_view(
    sample: &Sample,
    processes: Option<&ProcessSnapshot>,
    forced: Option<Level>,
    mode: DisplayMode,
    locale: Locale,
    catalog: &Catalog,
) -> TrayView {
    let t = |key: &str, vars: &[(&str, &str)]| catalog.t(locale, key, vars);
    let (level, reason) = with_forced(provisional_level(sample), forced);
    let disk_badge = provisional_storage(sample.disk.as_ref()).is_some();
    // Shown free space: `real_free` in the real-free case (§3.6), else Finder's number.
    let disk = sample.disk.as_ref().map(|d| {
        let real = real_free_case(d);
        let free = format_disk(if real { d.real_free } else { d.available }, locale);
        (free, real)
    });
    let verdict = t(level_key(level), &[]);
    let heading = t("tray.tooltip.heading", &[("verdict", &verdict)]);
    let disk_line = disk.as_ref().map(|(free, real)| {
        let key = if *real {
            "tray.tooltip.diskRealFree"
        } else {
            "tray.tooltip.disk"
        };
        t(key, &[("free", free)])
    });

    let Some(reason) = reason.filter(|_| level != Level::Ok) else {
        let cpu = format_percent(sample.cpu.total_pct);
        let lines = [
            Some(heading),
            Some(t("tray.tooltip.okLine", &[("cpu", &cpu)])),
            disk_line,
        ];
        return TrayView {
            level,
            glyph: Glyph::Ok,
            title: None,
            tooltip: join(lines),
            a11y_label: t("tray.a11y.ok", &[("verdict", &verdict)]),
            disk_badge,
        };
    };

    let reason_line = match reason {
        ReasonKind::MemoryPressure => match processes.and_then(|p| p.apps.first()) {
            Some(app) => {
                let name = fit_name(&app.name);
                let size = format_memory(app.memory_bytes, locale);
                t(
                    "tray.reason.memoryTopApp",
                    &[("app", &name), ("size", &size)],
                )
            }
            None => t("tray.reason.memory", &[]),
        },
        ReasonKind::DiskLow => t("tray.reason.diskLow", &[]),
        ReasonKind::DiskFull => t("tray.reason.diskFull", &[]),
        ReasonKind::Hot => t("tray.reason.hot", &[]),
    };
    let short = match reason {
        ReasonKind::MemoryPressure => "tray.short.memory",
        ReasonKind::DiskLow => "tray.short.diskLow",
        ReasonKind::DiskFull => "tray.short.diskFull",
        ReasonKind::Hot => "tray.short.hot",
    };
    let title = match mode {
        DisplayMode::A => None,
        DisplayMode::B => Some(match (reason, &disk) {
            (ReasonKind::DiskLow | ReasonKind::DiskFull, Some((free, _))) => {
                fit_title(&t("tray.title.disk", &[("free", free)]))
            }
            _ => fit_title(&verdict),
        }),
    };
    let lines = [
        Some(heading),
        Some(reason_line),
        disk_line,
        Some(t("tray.tooltip.click", &[])),
    ];
    TrayView {
        level,
        glyph: glyph_of(level),
        title,
        tooltip: join(lines),
        a11y_label: t(
            "tray.a11y.issue",
            &[("verdict", &verdict), ("reason", &t(short, &[]))],
        ),
        disk_badge,
    }
}

fn join<const N: usize>(lines: [Option<String>; N]) -> String {
    lines.into_iter().flatten().collect::<Vec<_>>().join("\n")
}

/// The properties of `next` that differ from `prev` (all of them when `prev` is
/// `None`). The label is re-sent whenever the title changed, because AppKit may
/// derive a button's label from its title.
pub fn diff(prev: Option<&TrayView>, next: &TrayView) -> Option<TrayDiff> {
    let icon = prev.is_none_or(|p| (p.glyph, p.disk_badge) != (next.glyph, next.disk_badge));
    let title = prev.is_none_or(|p| p.title != next.title);
    let tooltip = prev.is_none_or(|p| p.tooltip != next.tooltip);
    let label = title || prev.is_none_or(|p| p.a11y_label != next.a11y_label);
    let d = TrayDiff {
        icon: icon.then_some((next.glyph, next.disk_badge)),
        title: title.then(|| next.title.clone()),
        tooltip: tooltip.then(|| next.tooltip.clone()),
        label: label.then(|| next.a11y_label.clone()),
    };
    (d != TrayDiff::default()).then_some(d)
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
