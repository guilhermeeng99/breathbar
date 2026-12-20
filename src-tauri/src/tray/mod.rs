//! The status item. SPEC-0002 §3.2: glyph, tooltip, accessibility label, and
//! clicks that toggle the panel (no menu). SPEC-0006 §3.7: after every sampler
//! tick `render` computes a `TrayView` and posts only the changed properties
//! to the main thread.

pub mod glyph;
pub mod view;

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use objc2::MainThreadMarker;
use objc2_app_kit::NSAccessibility;
use objc2_foundation::NSString;
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use self::view::{DisplayMode, Glyph, TrayDiff, TrayView, diff, starting_view, tray_view};
use crate::forecast_io;
use crate::health::engine::log_step;
use crate::health::forecast::{DiskForecaster, DiskHistory, WallTime};
use crate::health::{HealthEngine, HealthReport, Level};
use crate::i18n::{Catalog, Locale};
use crate::panel;
use crate::panel_geometry::Rect;
use crate::sampler::{self, Publisher};
use crate::state::{self, AppState, SharedAppState};

pub const TRAY_ID: &str = "main";

/// FR-3: icon only. `BREATHBAR_TRAY_MODE=B` overrides it until SPEC-0013.
pub const DEFAULT_MODE: DisplayMode = DisplayMode::A;

/// Managed state, read by `render` (sampler thread) and `apply` (main thread).
pub struct TrayState {
    mode: DisplayMode,
    locale: Locale,
    /// `BREATHBAR_FORCE_LEVEL` (§3.10).
    forced: Option<Level>,
    /// `BREATHBAR_GLYPH_PREVIEW` (debug builds): replaces only the image.
    preview: Option<(Glyph, bool)>,
    /// The last view handed to the main thread.
    last: Mutex<Option<TrayView>>,
}

impl TrayState {
    /// Reads the overrides once (`setup`, §3.10).
    pub fn from_env(locale: Locale) -> Self {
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
            mode: parse_mode(var("BREATHBAR_TRAY_MODE").as_deref()),
            locale,
            forced,
            preview,
            last: Mutex::new(Some(starting_view(locale, Catalog::embedded()))),
        }
    }

    fn set_last(&self, view: Option<TrayView>) {
        *self.last.lock().unwrap_or_else(|p| p.into_inner()) = view;
    }
}

/// `BREATHBAR_TRAY_MODE`: `B` (any case) or the default; other values warn.
pub fn parse_mode(value: Option<&str>) -> DisplayMode {
    match value {
        None => DEFAULT_MODE,
        Some(v) if v.eq_ignore_ascii_case("b") => DisplayMode::B,
        Some(v) if v.eq_ignore_ascii_case("a") => DisplayMode::A,
        Some(v) => {
            log::warn!("tray: BREATHBAR_TRAY_MODE={v:?} ignored, using mode A");
            DEFAULT_MODE
        }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderOutcome {
    /// The level rendered (forced or real).
    pub level: Level,
    /// SPEC-0007 §3.10: memory, CPU or thermal not OK, never storage alone.
    pub elevate_processes: bool,
}

/// Called by the publisher after every tick with an UNLOCKED clone of
/// `AppState` and the engine's report. Never blocks: AppKit work is only
/// posted to the main thread.
pub fn render(app: &AppHandle, state: &AppState, report: Option<&HealthReport>) -> RenderOutcome {
    let Some(tray) = app.try_state::<TrayState>() else {
        log::error!("tray: render before TrayState is managed");
        return RenderOutcome {
            level: Level::Ok,
            elevate_processes: false,
        };
    };
    let catalog = Catalog::embedded();
    let (next, elevate, reason) = match (&state.latest, report) {
        (Some(s), Some(r)) => {
            let shown = match tray.forced {
                Some(level) => r.forced(level, state.processes.as_ref()),
                None => r.clone(),
            };
            let why = shown.reasons.first().map(|x| x.kind.name());
            (
                tray_view(s, &shown, tray.mode, tray.locale, catalog),
                shown.elevate_processes(),
                why,
            )
        }
        _ => (starting_view(tray.locale, catalog), false, None),
    };
    let outcome = RenderOutcome {
        level: next.level,
        elevate_processes: elevate,
    };
    let (changes, old_level) = {
        let mut last = tray.last.lock().unwrap_or_else(|p| p.into_inner());
        let old_level = last.as_ref().map(|v| v.level);
        let changes = diff(last.as_ref(), &next);
        if changes.is_some() {
            *last = Some(next);
        }
        (changes, old_level)
    };
    if let Some(changes) = changes {
        if old_level != Some(outcome.level) {
            let old = old_level.map_or("none".to_owned(), |l| format!("{l:?}"));
            log::info!(
                "tray: level {old} → {:?} ({})",
                outcome.level,
                reason.unwrap_or("none")
            );
        }
        let handle = app.clone();
        if let Err(e) = app.run_on_main_thread(move || apply(&handle, changes)) {
            log::error!("tray: could not post the update to the main thread: {e}");
            tray.set_last(None);
        }
    }
    outcome
}

/// Runs on the main thread: touches only the changed properties, in the order
/// icon, title, tooltip, label. On any failure the next tick re-applies all.
fn apply(app: &AppHandle, d: TrayDiff) {
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };
    log::debug!(
        "tray: apply {} icon={:?} title={:?} tooltip={:?} label={:?}",
        d.fields(),
        d.icon,
        d.title,
        d.tooltip,
        d.label
    );
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        log::error!("tray: status item not found");
        return state.set_last(None);
    };
    let mut ok = true;
    let mut check = |what: &str, result: tauri::Result<()>| {
        if let Err(e) = result {
            log::error!("tray: setting the {what} failed: {e}");
            ok = false;
        }
    };
    if let Some((g, badge)) = d.icon {
        if let Some(preview) = state.preview {
            log::debug!("tray: icon preview {preview:?} replaces {:?}", (g, badge));
        }
        let (g, badge) = state.preview.unwrap_or((g, badge));
        let (img, template) = glyph::image(g, badge);
        let result = if template {
            tray.set_icon_templated(Some(img))
        } else {
            tray.set_icon(Some(img))
        };
        check("icon", result);
    }
    if let Some(title) = d.title {
        check("title", tray.set_title(title.as_deref()));
    }
    if let Some(tooltip) = d.tooltip {
        check("tooltip", tray.set_tooltip(Some(tooltip)));
    }
    if let Some(label) = d.label {
        ok &= set_accessibility_label(&tray, label);
    }
    if !ok {
        state.set_last(None);
    }
}

/// SPEC-0004's `Publisher`. Owns the health engine and SPEC-0008's
/// forecaster; each tick runs observe → save → step → render (SPEC-0007
/// §3.10). Logs no sample line (the sampler worker does).
pub struct TrayPublisher {
    app: AppHandle,
    engine: HealthEngine,
    forecaster: DiskForecaster,
    /// `None` = no saving this run (SPEC-0008 §3.6).
    history_path: Option<PathBuf>,
    elevated: Option<bool>,
}

impl TrayPublisher {
    pub fn new(app: AppHandle, history: DiskHistory, history_path: Option<PathBuf>) -> Self {
        Self {
            app,
            engine: HealthEngine::new(),
            forecaster: DiskForecaster::new(history),
            history_path,
            elevated: None,
        }
    }
}

impl Publisher for TrayPublisher {
    fn publish(&mut self, state: &AppState) -> bool {
        let report = state.latest.as_ref().map(|s| {
            // SPEC-0008 §3.2: None when the local date is unknown.
            let wt = (s.wall != 0)
                .then(|| forecast_io::local_day(s.wall))
                .flatten()
                .map(|day| WallTime { unix: s.wall, day });
            let fs = self.forecaster.observe(s.disk.as_ref(), wt);
            if fs.history_changed
                && let Some(p) = &self.history_path
            {
                forecast_io::save_logged(p, self.forecaster.history());
            }
            let started = Instant::now();
            let report = self.engine.step(
                s,
                state.processes.as_ref(),
                fs.forecast.as_ref(),
                started,
                sampler::system::now_unix(),
            );
            log_step(&report, started.elapsed());
            report
        });
        if let Some(r) = &report {
            // Brief lock; no AppKit while held.
            state::lock(&self.app.state::<SharedAppState>()).health = Some(r.clone());
        }
        let elevate = render(&self.app, state, report.as_ref()).elevate_processes;
        if self.elevated != Some(elevate) {
            log::info!(
                "tray: process elevation {}",
                if elevate { "on" } else { "off" }
            );
            self.elevated = Some(elevate);
        }
        elevate
    }
}

/// Builds the status item with `starting_view` (needs `TrayState` managed).
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<TrayState>();
    let start = starting_view(state.locale, Catalog::embedded());
    let (g, badge) = state.preview.unwrap_or((start.glyph, start.disk_badge));
    let (icon, template) = glyph::image(g, badge);
    let builder = TrayIconBuilder::with_id(TRAY_ID);
    let builder = if template {
        builder.icon_templated(icon)
    } else {
        builder.icon(icon)
    };
    let tray = builder
        .tooltip(&start.tooltip)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| on_event(tray.app_handle(), event))
        .build(app)?;
    set_accessibility_label(&tray, start.a11y_label);
    Ok(())
}

fn on_event(app: &AppHandle, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button,
        button_state,
        ..
    } = &event
    {
        log::debug!("tray: click {button:?} {button_state:?}");
    }
    // One physical click is one toggle: only the button-up counts.
    if let TrayIconEvent::Click {
        button,
        button_state: MouseButtonState::Up,
        ..
    } = event
    {
        if button == MouseButton::Right {
            // tray-icon 0.27 highlights on right mouse-down and never clears it.
            clear_highlight(app);
        }
        panel::toggle(app);
    }
}

/// FR-4. Runs inline when called on the main thread (`apply`, `create`).
fn set_accessibility_label(tray: &TrayIcon, label: String) -> bool {
    let result = tray.with_inner_tray_icon(move |inner| {
        let mtm = MainThreadMarker::new()?;
        let button = inner.ns_status_item()?.button(mtm)?;
        button.setAccessibilityLabel(Some(&NSString::from_str(&label)));
        Some(())
    });
    let ok = matches!(result, Ok(Some(())));
    if !ok {
        log::warn!("tray: could not set the accessibility label");
    }
    ok
}

fn clear_highlight(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.with_inner_tray_icon(|inner| {
            let mtm = MainThreadMarker::new()?;
            inner.ns_status_item()?.button(mtm)?.highlight(false);
            Some(())
        });
    }
}

/// The status item's frame in AppKit global points, read from its button's
/// window (no scale-factor maths). `None` when it cannot be read.
pub fn icon_frame(app: &AppHandle) -> Option<Rect> {
    let tray = app.tray_by_id(TRAY_ID)?;
    tray.with_inner_tray_icon(|inner| {
        let mtm = MainThreadMarker::new()?;
        let frame = inner.ns_status_item()?.button(mtm)?.window()?.frame();
        Some(Rect::new(
            frame.origin.x,
            frame.origin.y,
            frame.size.width,
            frame.size.height,
        ))
    })
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_override() {
        assert_eq!(parse_mode(None), DisplayMode::A);
        assert_eq!(parse_mode(Some("B")), DisplayMode::B);
        assert_eq!(parse_mode(Some("b")), DisplayMode::B);
        assert_eq!(parse_mode(Some("C")), DisplayMode::A);
    }

    #[test]
    fn forced_level_override() {
        assert_eq!(parse_forced(None), None);
        assert_eq!(parse_forced(Some("Strained")), Some(Level::Strained));
        assert_eq!(parse_forced(Some("CRITICAL")), Some(Level::Critical));
        assert_eq!(parse_forced(Some("ok")), Some(Level::Ok));
        assert_eq!(parse_forced(Some("bad")), None);
    }
}
