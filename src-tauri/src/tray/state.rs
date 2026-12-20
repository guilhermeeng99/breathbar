//! The tray's managed state (SPEC-0006 §3.7, SPEC-0013 §3.4): display mode
//! and metric (SPEC-0017), locale, the last view handed to the main thread and an `epoch` that drops
//! diffs computed before a settings change. The pure parts (`step`,
//! `accept_diff`, `set_prefs`) are tested without AppKit.

use std::sync::{Mutex, MutexGuard};

use super::glyph;
use super::metric::TrayDisplay;
use super::view::{Glyph, TrayDiff, TrayView, diff, starting_view};
use crate::health::Level;
use crate::i18n::{Catalog, Locale};

/// What `render` computes and `apply` checks, all under one lock.
#[derive(Debug)]
pub struct TrayInner {
    pub display: TrayDisplay,
    pub locale: Locale,
    /// +1 per `set_prefs`; a diff from an older epoch is dropped.
    pub epoch: u64,
    /// The last view handed to the main thread.
    pub last: Option<TrayView>,
}

/// A diff and the epoch it was computed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostedDiff {
    pub epoch: u64,
    pub diff: TrayDiff,
}

/// What one `step` produced.
#[derive(Debug)]
pub struct Step {
    pub level: Level,
    pub old_level: Option<Level>,
    pub posted: Option<PostedDiff>,
}

impl TrayInner {
    pub fn new(display: TrayDisplay, locale: Locale, catalog: &Catalog) -> Self {
        TrayInner {
            display,
            locale,
            epoch: 0,
            last: Some(starting_view(locale, catalog)),
        }
    }

    /// Builds the next view with the current display and locale, diffs it
    /// against `last` and stores it. PURE (the caller holds the lock).
    pub fn step(&mut self, build: impl FnOnce(TrayDisplay, Locale) -> TrayView) -> Step {
        let next = build(self.display, self.locale);
        let level = next.level;
        let old_level = self.last.as_ref().map(|v| v.level);
        let changes = diff(self.last.as_ref(), &next);
        if changes.is_some() {
            self.last = Some(next);
        }
        Step {
            level,
            old_level,
            posted: changes.map(|diff| PostedDiff {
                epoch: self.epoch,
                diff,
            }),
        }
    }

    /// A settings change (SPEC-0013 §3.4): new prefs, a new epoch, and no last
    /// view, so the next `step` re-sends every property. A metric change is
    /// a prefs change (SPEC-0017 §3.1).
    pub fn set_prefs(&mut self, display: TrayDisplay, locale: Locale) {
        self.display = display;
        self.locale = locale;
        self.epoch += 1;
        self.last = None;
    }
}

/// Whether a posted diff may still be applied: only one from the current
/// epoch. A stale one leaves `last` alone (SPEC-0013 §3.4).
pub fn accept_diff(inner: &TrayInner, posted: &PostedDiff) -> bool {
    posted.epoch == inner.epoch
}

/// Managed state, read by `render` (sampler or command thread) and `apply`
/// (main thread). The lock never covers AppKit or a post to the main thread.
pub struct TrayState {
    inner: Mutex<TrayInner>,
    /// `BREATHBAR_FORCE_LEVEL` (§3.10).
    pub(super) forced: Option<Level>,
    /// `BREATHBAR_GLYPH_PREVIEW` (debug builds): replaces only the image.
    pub(super) preview: Option<(Glyph, bool)>,
}

impl TrayState {
    /// Reads the overrides once (`setup`, SPEC-0006 §3.10). `display` and
    /// `locale` come from the settings (SPEC-0013 §3.4).
    pub fn from_env(display: TrayDisplay, locale: Locale) -> Self {
        let var = |name: &str| std::env::var(name).ok();
        let forced = parse_forced(var("BREATHBAR_FORCE_LEVEL").as_deref());
        if let Some(level) = forced {
            log::info!("tray: level forced to {level:?} by BREATHBAR_FORCE_LEVEL");
        }
        #[cfg(debug_assertions)]
        let preview = var("BREATHBAR_GLYPH_PREVIEW").and_then(|v| {
            let parsed = glyph::parse_preview(&v);
            match parsed {
                Some(p) => log::info!("tray: glyph preview {p:?} (BREATHBAR_GLYPH_PREVIEW)"),
                None => log::warn!("tray: BREATHBAR_GLYPH_PREVIEW={v:?} ignored"),
            }
            parsed
        });
        #[cfg(not(debug_assertions))]
        let preview = None;
        TrayState {
            inner: Mutex::new(TrayInner::new(display, locale, Catalog::embedded())),
            forced,
            preview,
        }
    }

    /// `BREATHBAR_FORCE_LEVEL`, for `ForcedLevel` (SPEC-0009 §3.2).
    pub fn forced(&self) -> Option<Level> {
        self.forced
    }

    /// Poison-tolerant lock.
    pub(super) fn lock(&self) -> MutexGuard<'_, TrayInner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(super) fn set_last(&self, view: Option<TrayView>) {
        self.lock().last = view;
    }
}

/// `BREATHBAR_FORCE_LEVEL=ok|strained|critical` (any case); other values warn.
pub fn parse_forced(value: Option<&str>) -> Option<Level> {
    let v = value?;
    match v.to_ascii_lowercase().as_str() {
        "ok" => Some(Level::Ok),
        "strained" => Some(Level::Strained),
        "critical" => Some(Level::Critical),
        _ => {
            log::warn!("tray: BREATHBAR_FORCE_LEVEL={v:?} ignored");
            None
        }
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
