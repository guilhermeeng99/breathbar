//! Titles of display modes C and D (SPEC-0017 §3.2, §3.3). PURE: the value of
//! each metric, figure-space padding for a stable width, and the colour runs
//! of each title (one per dimension that is not OK).

use serde::{Deserialize, Serialize};

use super::view::{DisplayMode, fit_title};
use crate::health::rules;
use crate::health::{HealthReport, Level, StorageLevel};
use crate::i18n::format::{format_disk, percent_value};
use crate::i18n::{Catalog, Locale};
use crate::sampler::Sample;

/// The number mode C shows (`"memory"` | `"cpu"` | `"disk"`), a setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrayMetric {
    /// Memory pressure, not RAM used (UX §1).
    #[default]
    Memory,
    Cpu,
    Disk,
}

/// What the status item title is built from. `metric` is kept in every mode,
/// so C → A → C brings back the last metric; it only matters in C.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrayDisplay {
    pub mode: DisplayMode,
    pub metric: TrayMetric,
}

/// The colour of a run of title text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Strained,
    Critical,
}

/// `start` and `len` count UTF-16 units, as AppKit's `NSRange` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TitleRun {
    pub start: usize,
    pub len: usize,
    pub tone: Tone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Title {
    pub text: String,
    pub runs: Vec<TitleRun>,
}

impl Title {
    /// A title without colour runs (mode B).
    pub fn plain(text: String) -> Self {
        Title {
            text,
            runs: Vec::new(),
        }
    }
}

/// U+2007 FIGURE SPACE: as wide as one digit in a tabular-digit font.
pub const FIGURE_SPACE: char = '\u{2007}';
/// Separator of mode D's segments: U+00B7 with a space on each side.
pub const SEPARATOR: &str = " · ";

/// `7%` → `"\u{2007}7%"`; two digits and `100%` unchanged.
pub fn tab_percent(n: u8) -> String {
    if n < 10 {
        format!("{FIGURE_SPACE}{n}%")
    } else {
        format!("{n}%")
    }
}

/// `format_disk` with its number part left-padded to 3 characters.
pub fn tab_disk(bytes: u64, locale: Locale) -> String {
    let text = format_disk(bytes, locale);
    let (number, unit) = text.split_once(' ').unwrap_or((text.as_str(), ""));
    let pad = 3usize.saturating_sub(number.chars().count());
    let mut out: String = std::iter::repeat_n(FIGURE_SPACE, pad).collect();
    out.push_str(number);
    out.push(' ');
    out.push_str(unit);
    out
}

/// The free bytes every disk text shows (mode B title, tooltip disk line,
/// C/D value): `real_free` in the real-free case, else Finder's number.
/// `None` before the first disk reading.
pub fn shown_free(sample: &Sample, report: &HealthReport) -> Option<u64> {
    let storage = report.dims.storage.level;
    sample.disk.as_ref().map(|d| rules::shown_free(storage, d))
}

/// Colour per the metric's own dimension, never the verdict.
pub fn tone_for(level: Level) -> Option<Tone> {
    match level {
        Level::Ok => None,
        Level::Strained => Some(Tone::Strained),
        Level::Critical => Some(Tone::Critical),
    }
}

fn storage_tone(level: StorageLevel) -> Option<Tone> {
    match level {
        StorageLevel::Ok => None,
        StorageLevel::Low => Some(Tone::Strained),
        StorageLevel::Critical => Some(Tone::Critical),
    }
}

/// The padded value of a metric and its tone; `None` for a disk not read yet.
fn value(
    sample: &Sample,
    report: &HealthReport,
    metric: TrayMetric,
    locale: Locale,
) -> Option<(String, Option<Tone>)> {
    let dims = &report.dims;
    Some(match metric {
        TrayMetric::Memory => (
            tab_percent(sample.memory.pressure_pct.min(100)),
            tone_for(dims.memory.level),
        ),
        TrayMetric::Cpu => (
            tab_percent(percent_value(sample.cpu.total_pct)),
            tone_for(dims.cpu.level),
        ),
        TrayMetric::Disk => (
            tab_disk(shown_free(sample, report)?, locale),
            storage_tone(dims.storage.level),
        ),
    })
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Mode C: the value alone, one run over it when its dimension is not OK.
pub fn metric_title(
    sample: &Sample,
    report: &HealthReport,
    metric: TrayMetric,
    locale: Locale,
) -> Option<Title> {
    let (text, tone) = value(sample, report, metric, locale)?;
    let text = fit_title(&text);
    let runs = tone
        .map(|tone| TitleRun {
            start: 0,
            len: utf16_len(&text),
            tone,
        })
        .into_iter()
        .collect();
    Some(Title { text, runs })
}

/// Mode D: `CPU 12% · Mem 40% · 210 GB`, one run per segment whose dimension
/// is not OK; separators are never coloured. Never cut (UX §1).
pub fn compact_title(
    sample: &Sample,
    report: &HealthReport,
    locale: Locale,
    catalog: &Catalog,
) -> Title {
    let segment = |key: &str, metric: TrayMetric| {
        value(sample, report, metric, locale)
            .map(|(v, tone)| (catalog.t(locale, key, &[("value", &v)]), tone))
    };
    let segments = [
        segment("tray.compact.cpu", TrayMetric::Cpu),
        segment("tray.compact.memory", TrayMetric::Memory),
        value(sample, report, TrayMetric::Disk, locale),
    ];
    let mut title = Title::plain(String::new());
    for (text, tone) in segments.into_iter().flatten() {
        if !title.text.is_empty() {
            title.text.push_str(SEPARATOR);
        }
        let start = utf16_len(&title.text);
        title.text.push_str(&text);
        if let Some(tone) = tone {
            title.runs.push(TitleRun {
                start,
                len: utf16_len(&text),
                tone,
            });
        }
    }
    title
}

#[cfg(test)]
#[path = "metric_tests.rs"]
mod tests;
