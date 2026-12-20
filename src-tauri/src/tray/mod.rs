//! The status item. SPEC-0002 §3.2: glyph, tooltip, accessibility label, and
//! clicks that toggle the panel (no menu). SPEC-0006 §3.7: after every sampler
//! tick `render` computes a `TrayView` and posts only the changed properties
//! to the main thread. SPEC-0017: modes C and D, coloured title runs.

pub mod glyph;
pub mod metric;
mod palette;
mod publisher;
mod state;
mod title_style;
pub mod view;

use objc2::MainThreadMarker;
use objc2_app_kit::NSAccessibility;
use objc2_foundation::NSString;
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use self::metric::Title;
pub use self::metric::TrayDisplay;
pub use self::publisher::TrayPublisher;
pub use self::state::TrayState;
use self::state::{PostedDiff, accept_diff};
use self::view::{starting_view, tray_view};
use crate::health::{HealthReport, Level};
use crate::i18n::{Catalog, Locale};
use crate::panel;
use crate::panel_geometry::Rect;
use crate::processes::ProcessSnapshot;
use crate::state::{self as app_state, AppState, SharedAppState};

pub const TRAY_ID: &str = "main";

/// Managed copy of `BREATHBAR_FORCE_LEVEL`, immutable after `setup`, so the
/// panel feed reads it without a lock (SPEC-0009 §3.2).
#[derive(Clone, Copy, Debug)]
pub struct ForcedLevel(pub Option<Level>);

/// The report the tray and the panel show: forced or real. `processes` is the
/// clone the panel's rows come from, so forced culprits match them. PURE.
pub fn shown_report(
    forced: Option<Level>,
    report: &HealthReport,
    processes: Option<&ProcessSnapshot>,
) -> HealthReport {
    match forced {
        Some(level) => report.forced(level, processes),
        None => report.clone(),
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
    // `tray_view` is pure and takes microseconds: it runs under the lock, so a
    // settings change (`set_prefs`) and a tick are ordered (SPEC-0013 §3.4).
    let shown = match (&state.latest, report) {
        (Some(s), Some(r)) => Some((s, shown_report(tray.forced, r, state.processes.as_ref()))),
        _ => None,
    };
    let step = tray.lock().step(|display, locale| match &shown {
        Some((s, r)) => tray_view(s, r, display, locale, catalog),
        None => starting_view(locale, catalog),
    });
    let reason = shown
        .as_ref()
        .and_then(|(_, r)| r.reasons.first().map(|x| x.kind.name()));
    let outcome = RenderOutcome {
        level: step.level,
        elevate_processes: shown.as_ref().is_some_and(|(_, r)| r.elevate_processes()),
    };
    if let Some(posted) = step.posted {
        if step.old_level != Some(outcome.level) {
            let old = step
                .old_level
                .map_or("none".to_owned(), |l| format!("{l:?}"));
            log::info!(
                "tray: level {old} → {:?} ({})",
                outcome.level,
                reason.unwrap_or("none")
            );
        }
        let handle = app.clone();
        if let Err(e) = app.run_on_main_thread(move || apply(&handle, posted)) {
            log::error!("tray: could not post the update to the main thread: {e}");
            tray.set_last(None);
        }
    }
    outcome
}

/// Runs on the main thread: touches only the changed properties, in the order
/// icon, title (plain, then its colour runs), tooltip, label. On any failure
/// the next tick re-applies all.
fn apply(app: &AppHandle, posted: PostedDiff) {
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };
    // Brief lock: a diff computed before a settings change would repaint the
    // old title or language, and `last` already holds the new view.
    if !accept_diff(&state.lock(), &posted) {
        log::debug!("tray: stale diff dropped");
        return;
    }
    let d = posted.diff;
    let styled = matches!(&d.title, Some(Some(t)) if !t.runs.is_empty());
    log::debug!(
        "tray: apply {}{} icon={:?} title={:?} tooltip={:?} label={:?}",
        d.fields(),
        if styled { ",title-style" } else { "" },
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
    let probe = d.title.is_some() || d.label.is_some();
    let mut styled_ok = true;
    if let Some(title) = d.title {
        // Plain first: keeps tray-icon's stored title and click overlay in step.
        check(
            "title",
            tray.set_title(title.as_ref().map(|t| t.text.as_str())),
        );
        if let Some(t) = title.filter(|t| !t.runs.is_empty()) {
            styled_ok = style_title(&tray, t);
        }
    }
    if let Some(tooltip) = d.tooltip {
        check("tooltip", tray.set_tooltip(Some(tooltip)));
    }
    ok &= styled_ok;
    if let Some(label) = d.label {
        ok &= set_accessibility_label(&tray, label);
    }
    #[cfg(debug_assertions)]
    if probe {
        debug_probes(&tray);
    }
    #[cfg(not(debug_assertions))]
    let _ = probe;
    if !ok {
        state.set_last(None);
    }
}

/// The colour runs of a title (SPEC-0017 §3.4), over the plain title just set.
fn style_title(tray: &TrayIcon, title: Title) -> bool {
    let result = tray.with_inner_tray_icon(move |inner| {
        let mtm = MainThreadMarker::new()?;
        let button = inner.ns_status_item()?.button(mtm)?;
        title_style::set_attributed_title(&button, &title);
        Some(())
    });
    let ok = matches!(result, Ok(Some(())));
    if !ok {
        log::error!("tray: could not find the button for the title style");
    }
    ok
}

/// Debug builds only (SPEC-0017 §3.4): the status button's drawn width and
/// the label VoiceOver reads, for AC-10 and AC-11.
#[cfg(debug_assertions)]
fn debug_probes(tray: &TrayIcon) {
    let _ = tray.with_inner_tray_icon(|inner| {
        let mtm = MainThreadMarker::new()?;
        let button = inner.ns_status_item()?.button(mtm)?;
        let w = button.frame().size.width;
        log::debug!("tray: title width {w:.1}");
        let label = NSAccessibility::accessibilityLabel(&*button)
            .map_or_else(|| "<none>".to_owned(), |l| l.to_string());
        log::debug!("tray: a11y label {label}");
        Some(())
    });
}

/// A settings change (SPEC-0013 §3.4): stores the display (mode and metric)
/// and locale, starts a new epoch, and redraws now instead of at the next
/// tick. Called from a command thread, so the redraw is always queued on the
/// main thread. Its `RenderOutcome` is dropped: only the sampler feeds
/// `set_elevated`.
pub fn set_prefs(app: &AppHandle, display: TrayDisplay, locale: Locale) {
    let Some(tray) = app.try_state::<TrayState>() else {
        log::error!("tray: set_prefs before TrayState is managed");
        return;
    };
    tray.lock().set_prefs(display, locale);
    refresh(app);
}

/// Re-renders from an unlocked clone of `AppState`.
fn refresh(app: &AppHandle) {
    let clone = match app.try_state::<SharedAppState>() {
        Some(shared) => app_state::lock(&shared).clone(),
        None => AppState::default(),
    };
    let _ = render(app, &clone, clone.health.as_ref());
}

/// Builds the status item with `starting_view` (needs `TrayState` managed).
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<TrayState>();
    let locale = state.lock().locale;
    let start = starting_view(locale, Catalog::embedded());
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
    let font = tray.with_inner_tray_icon(|inner| {
        let mtm = MainThreadMarker::new()?;
        let button = inner.ns_status_item()?.button(mtm)?;
        title_style::set_font(&button);
        Some(())
    });
    if !matches!(font, Ok(Some(()))) {
        log::warn!("tray: could not set the title font");
    }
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
