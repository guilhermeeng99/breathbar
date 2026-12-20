//! What the status item shows (SPEC-0006 §3.6): a pure function from the latest
//! sample and the health report (SPEC-0007 §3.10) to a `TrayView`, and the
//! per-property `diff`.

use serde::{Deserialize, Serialize};

use super::metric::{Title, TrayDisplay, compact_title, metric_title, shown_free};
use crate::health::rules::by_real_free;
use crate::health::{
    CauseId, Certainty, Culprit, CulpritKey, HealthReport, Level, Reason, ReasonKind, StorageLevel,
};
use crate::i18n::format::{format_disk, format_memory, format_percent};
use crate::i18n::{Catalog, Locale};
use crate::sampler::Sample;

/// The menu bar display mode, a setting since SPEC-0013 (FR-3):
/// `"a"` | `"b"` | `"c"` | `"d"` (C and D: SPEC-0017).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayMode {
    /// Icon only (the default, FR-3).
    #[default]
    A,
    /// Icon and a word when something is heavy.
    B,
    /// Icon and one number (`TrayMetric`).
    C,
    /// Icon and a compact text, `CPU 12% · Mem 40% · 210 GB`.
    D,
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
    /// `None` = no title (mode A, OK in mode B, C/Disk without a disk reading).
    pub title: Option<Title>,
    /// At most 4 lines joined with '\n'.
    pub tooltip: String,
    pub a11y_label: String,
    pub disk_badge: bool,
}

#[cfg(test)]
impl TrayView {
    pub fn title_text(&self) -> Option<&str> {
        self.title.as_ref().map(|t| t.text.as_str())
    }
}

/// Only the properties that changed. `title: Some(None)` clears the title.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayDiff {
    pub icon: Option<(Glyph, bool)>,
    pub title: Option<Option<Title>>,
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
    "tray.tooltip.diskForecast",
    "tray.tooltip.diskForecastOne",
    "tray.reason.memory",
    "tray.reason.memoryTopApp",
    "tray.reason.diskLow",
    "tray.reason.diskFull",
    "tray.reason.hot",
    "tray.reason.cpuBusy",
    "tray.reason.cpuBusyTopApp",
    "tray.reason.runaway",
    "tray.short.memory",
    "tray.short.cpu",
    "tray.short.diskLow",
    "tray.short.diskFull",
    "tray.short.hot",
    "tray.a11y.ok",
    "tray.a11y.issue",
    "tray.compact.cpu",
    "tray.compact.memory",
    "cause.spotlight",
    "cause.photos",
    "cause.icloud",
    "cause.timeMachine",
    "cause.macosUpdate",
    "cause.temporary",
    "cause.probable",
    "app.system",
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

/// The display name of a culprit: the cause label (§3.10), `app.system` for
/// System, else the app name cut to `APP_NAME_MAX`.
pub fn culprit_name(c: &Culprit, locale: Locale, catalog: &Catalog) -> String {
    let t = |key: &str, vars: &[(&str, &str)]| catalog.t(locale, key, vars);
    if let Some(cause) = c.cause {
        let label = t(cause_key(cause.id), &[]);
        let label = match cause.certainty {
            Certainty::Measured => label,
            Certainty::Probable => t("cause.probable", &[("label", &label)]),
        };
        return t("cause.temporary", &[("label", &label)]);
    }
    match c.key {
        CulpritKey::System => t("app.system", &[]),
        CulpritKey::App(_) => fit_name(&c.name),
    }
}

fn cause_key(id: CauseId) -> &'static str {
    match id {
        CauseId::Spotlight => "cause.spotlight",
        CauseId::Photos => "cause.photos",
        CauseId::ICloud => "cause.icloud",
        CauseId::TimeMachine => "cause.timeMachine",
        CauseId::MacosUpdate => "cause.macosUpdate",
    }
}

/// Tooltip line 2 and the a11y short key for the top reason; `None` for the
/// Info kinds (unreachable from the engine and `forced`, §3.10).
fn reason_line(r: &Reason, locale: Locale, catalog: &Catalog) -> Option<(String, &'static str)> {
    let t = |key: &str, vars: &[(&str, &str)]| catalog.t(locale, key, vars);
    let first = r.culprits.first();
    let name = first.map(|c| culprit_name(c, locale, catalog));
    Some(match r.kind {
        ReasonKind::MemoryPressure | ReasonKind::SwapGrowth | ReasonKind::Swapping => {
            let line = match (first, &name) {
                (Some(c), Some(app)) => {
                    let size = format_memory(c.memory_bytes, locale);
                    t("tray.reason.memoryTopApp", &[("app", app), ("size", &size)])
                }
                _ => t("tray.reason.memory", &[]),
            };
            (line, "tray.short.memory")
        }
        ReasonKind::CpuBusy => {
            let line = match &name {
                Some(app) => t("tray.reason.cpuBusyTopApp", &[("app", app)]),
                None => t("tray.reason.cpuBusy", &[]),
            };
            (line, "tray.short.cpu")
        }
        ReasonKind::CpuRunaway { .. } => {
            let line = match &name {
                Some(app) => t("tray.reason.runaway", &[("app", app)]),
                None => t("tray.reason.cpuBusy", &[]),
            };
            (line, "tray.short.cpu")
        }
        ReasonKind::Hot => (t("tray.reason.hot", &[]), "tray.short.hot"),
        ReasonKind::DiskLow => (t("tray.reason.diskLow", &[]), "tray.short.diskLow"),
        ReasonKind::DiskFull => (t("tray.reason.diskFull", &[]), "tray.short.diskFull"),
        ReasonKind::Warm
        | ReasonKind::LowPower
        | ReasonKind::LongUptime
        | ReasonKind::DiskForecast => {
            return None;
        }
    })
}

/// What the status item shows for `report` (already forced, if forced).
pub fn tray_view(
    sample: &Sample,
    report: &HealthReport,
    display: TrayDisplay,
    locale: Locale,
    catalog: &Catalog,
) -> TrayView {
    let t = |key: &str, vars: &[(&str, &str)]| catalog.t(locale, key, vars);
    let level = report.verdict;
    let storage = report.dims.storage.level;
    let disk_badge = storage != StorageLevel::Ok;
    // Shown free space: `real_free` in the real-free case (§3.5), else Finder's number.
    let disk = sample
        .disk
        .as_ref()
        .zip(shown_free(sample, report))
        .map(|(d, free)| (format_disk(free, locale), by_real_free(storage, d)));
    // C and D show their numbers at every level, OK included (UX §1).
    let numbers = match display.mode {
        DisplayMode::A | DisplayMode::B => None,
        DisplayMode::C => Some(metric_title(sample, report, display.metric, locale)),
        DisplayMode::D => Some(Some(compact_title(sample, report, locale, catalog))),
    };
    let verdict = t(level_key(level), &[]);
    let heading = t("tray.tooltip.heading", &[("verdict", &verdict)]);
    let disk_line = disk
        .as_ref()
        .map(|(free, real)| match (*real, report.forecast) {
            (true, _) => t("tray.tooltip.diskRealFree", &[("free", free)]),
            (false, Some(f)) if f.days == 1 => t("tray.tooltip.diskForecastOne", &[("free", free)]),
            (false, Some(f)) => t(
                "tray.tooltip.diskForecast",
                &[("free", free), ("days", &f.days.to_string())],
            ),
            (false, None) => t("tray.tooltip.disk", &[("free", free)]),
        });

    let Some(top) = report.reasons.first().filter(|_| level != Level::Ok) else {
        let cpu = format_percent(sample.cpu.total_pct);
        let lines = [
            Some(heading),
            Some(t("tray.tooltip.okLine", &[("cpu", &cpu)])),
            disk_line,
        ];
        return TrayView {
            level,
            glyph: Glyph::Ok,
            title: numbers.flatten(),
            tooltip: join(lines),
            a11y_label: t("tray.a11y.ok", &[("verdict", &verdict)]),
            disk_badge,
        };
    };

    let line = reason_line(top, locale, catalog);
    let title = match display.mode {
        DisplayMode::B => Some(Title::plain(match (&top.kind, &disk) {
            (ReasonKind::DiskLow | ReasonKind::DiskFull, Some((free, _))) => {
                fit_title(&t("tray.title.disk", &[("free", free)]))
            }
            _ => fit_title(&verdict),
        })),
        DisplayMode::A | DisplayMode::C | DisplayMode::D => numbers.flatten(),
    };
    let a11y_label = match &line {
        Some((_, short)) => t(
            "tray.a11y.issue",
            &[("verdict", &verdict), ("reason", &t(short, &[]))],
        ),
        None => t("tray.a11y.ok", &[("verdict", &verdict)]),
    };
    let lines = [
        Some(heading),
        line.map(|(l, _)| l),
        disk_line,
        Some(t("tray.tooltip.click", &[])),
    ];
    TrayView {
        level,
        glyph: glyph_of(level),
        title,
        tooltip: join(lines),
        a11y_label,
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
