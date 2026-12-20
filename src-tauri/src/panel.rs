//! The menu bar panel (SPEC-0002 §3.3–§3.6): the `main` window converted into a
//! non-activating `NSPanel`, positioned under the status item, shown and hidden
//! by Rust. All AppKit calls run on the main thread.

use std::sync::Mutex;
use std::time::Instant;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSEvent, NSScreen};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_nspanel::{CollectionBehavior, ManagerExt, PanelLevel, StyleMask, WebviewWindowExt};

use crate::panel_geometry::{self as geo, Placement, Rect, Screen};
use crate::sampler::{self, Msg};
use crate::{app_windows, tray};

/// Label of the window that becomes the panel (tauri.conf.json).
pub const WINDOW_LABEL: &str = "main";

/// The macro brings its own AppKit imports, so it lives in a module of its own.
/// Its syntax needs the explicit `-> ()`.
#[allow(clippy::unused_unit)]
mod ns {
    tauri_nspanel::tauri_panel! {
        panel!(BreathbarPanel {
            config: {
                can_become_key_window: true,
                is_floating_panel: true
            }
        })

        panel_event!(BreathbarPanelEvents {
            window_did_resign_key(notification: &NSNotification) -> ()
        })
    }

    /// Calls `on_resign` when the panel stops being the key window (a click
    /// outside it). The delegate is retained by the panel.
    pub(super) fn on_resign_key(
        panel: &tauri_nspanel::PanelHandle<tauri::Wry>,
        on_resign: impl Fn() + 'static,
    ) {
        let events = BreathbarPanelEvents::new();
        events.window_did_resign_key(move |_| on_resign());
        panel.set_event_handler(Some(events.as_ref()));
    }
}
use ns::BreathbarPanel;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HideReason {
    /// A click on the icon while the panel is open.
    Toggle,
    /// Esc in the panel.
    Escape,
    /// The panel lost key status: a click outside it.
    ResignedKey,
    /// Another app was opened for the user (SPEC-0012 §3.8): it takes
    /// activation itself, so the app is not hidden and the click guard is not
    /// armed.
    Handoff,
    /// The gear or Cmd-, opened Settings (SPEC-0013 §3.7): hiding the app
    /// would hide the Settings window too.
    OpenSettings,
}

impl HideReason {
    /// Whether hiding the panel also hands activation back (`NSApp.hide`).
    /// Never while the Settings or onboarding window exists (SPEC-0016 §3.8):
    /// it would be hidden with the app.
    pub fn hides_app(self, window_open: bool) -> bool {
        !matches!(self, Self::ResignedKey | Self::Handoff | Self::OpenSettings) && !window_open
    }
}

/// What Rust knows about the panel. Never held across an AppKit call: hiding
/// the key panel makes it resign key synchronously, which re-enters `hide`.
#[derive(Debug)]
pub struct PanelState {
    visible: bool,
    last_resign_hide: Option<Instant>,
    card_h: f64,
    placement: Option<Placement>,
}

impl Default for PanelState {
    fn default() -> Self {
        Self {
            visible: false,
            last_resign_hide: None,
            card_h: geo::INITIAL_CARD_H,
            placement: None,
        }
    }
}

impl PanelState {
    /// Marks the panel hidden. Returns `false` when it already was, so a nested
    /// `hide(ResignedKey)` from inside `orderOut:` changes nothing.
    pub fn begin_hide(&mut self, reason: HideReason, now: Instant) -> bool {
        if !self.visible {
            return false;
        }
        self.visible = false;
        if reason == HideReason::ResignedKey {
            self.last_resign_hide = Some(now);
        }
        true
    }

    pub fn mark_shown(&mut self, placement: Placement) {
        self.visible = true;
        self.placement = Some(placement);
    }
}

type SharedState = Mutex<PanelState>;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WillShow {
    arrow_x: Option<f64>,
}

/// Runs `f` on the main thread: inline when already there, queued otherwise.
fn on_main(app: &AppHandle, f: impl FnOnce(&AppHandle, MainThreadMarker) + Send + 'static) {
    if let Some(mtm) = MainThreadMarker::new() {
        f(app, mtm);
        return;
    }
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || match MainThreadMarker::new() {
        Some(mtm) => f(&handle, mtm),
        None => log::error!("panel: run_on_main_thread did not run on the main thread"),
    });
    if let Err(error) = queued {
        log::error!("panel: could not reach the main thread: {error}");
    }
}

fn with_state<T>(app: &AppHandle, f: impl FnOnce(&mut PanelState) -> T) -> T {
    let state = app.state::<SharedState>();
    let mut guard = state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    f(&mut guard)
}

/// Whether the panel is open (SPEC-0009 §3.2). Takes only the panel's own
/// lock, never while the `AppState` lock is held.
pub fn is_visible(app: &AppHandle) -> bool {
    with_state(app, |s| s.visible)
}

/// Converts the `main` window into the panel. Called once from `setup`.
pub fn init(app: &AppHandle) -> tauri::Result<()> {
    app.manage(SharedState::default());

    let window = app
        .get_webview_window(WINDOW_LABEL)
        .ok_or_else(|| tauri::Error::WindowNotFound)?;
    let panel = window.to_panel::<BreathbarPanel>()?;

    panel.set_level(PanelLevel::MainMenu.value() + 1);
    panel.set_collection_behavior(
        CollectionBehavior::new()
            .can_join_all_spaces()
            .full_screen_auxiliary()
            .ignores_cycle()
            .into(),
    );
    // OR the bit into the current mask; replacing the mask is what AppKit rejects.
    if let Err(error) = panel.add_style_mask(StyleMask::empty().nonactivating_panel().into()) {
        log::error!("panel: could not make the panel non-activating: {error}");
    }
    panel.set_has_shadow(false);
    panel.set_opaque(false);

    let handle = app.clone();
    ns::on_resign_key(&panel, move || hide(&handle, HideReason::ResignedKey));
    Ok(())
}

fn rect(r: NSRect) -> Rect {
    Rect::new(r.origin.x, r.origin.y, r.size.width, r.size.height)
}

fn screens(mtm: MainThreadMarker) -> Vec<Screen> {
    NSScreen::screens(mtm)
        .iter()
        .map(|s| Screen {
            frame: rect(s.frame()),
            visible: rect(s.visibleFrame()),
            aux_left_w: s.auxiliaryTopLeftArea().size.width,
            aux_right_w: s.auxiliaryTopRightArea().size.width,
        })
        .collect()
}

fn apply_frame(app: &AppHandle, frame: Rect) {
    match app.get_webview_panel(WINDOW_LABEL) {
        Ok(panel) => panel.as_panel().setFrame_display(
            NSRect::new(
                NSPoint::new(frame.x, frame.y),
                NSSize::new(frame.w, frame.h),
            ),
            true,
        ),
        Err(error) => log::error!("panel: not found when setting its frame: {error:?}"),
    }
}

/// Shows the panel under the status item (or at the top-right corner when the
/// icon cannot be found). Never hides.
pub fn show(app: &AppHandle) {
    on_main(app, |app, mtm| {
        let icon = tray::icon_frame(app);
        let pointer = NSEvent::mouseLocation();
        let all = screens(mtm);
        let Some(placement) = geo::place(icon, &all, (pointer.x, pointer.y)) else {
            log::error!("panel: no screens to show the panel on");
            return;
        };
        log::debug!("panel: icon frame {icon:?}, placement {placement:?}");
        let card_h = with_state(app, |s| s.card_h);
        let layout = geo::layout(&placement, card_h);

        // The arrow moves while the panel is still hidden (SPEC-0002 §3.4).
        let _ = app.emit_to(
            WINDOW_LABEL,
            "panel:will-show",
            WillShow {
                arrow_x: layout.arrow_x,
            },
        );
        apply_frame(app, layout.frame);
        // SPEC-0022 §3.4: the updater's panel rule (unbounded send, never blocks).
        crate::updater::notify(app, crate::updater::machine::Msg::PanelWillShow);

        let Ok(panel) = app.get_webview_panel(WINDOW_LABEL) else {
            log::error!("panel: not found when showing it");
            return;
        };
        // hide() may have hidden the app to give activation back; unhide it
        // without activating, or the panel would not appear.
        let ns_app = NSApplication::sharedApplication(mtm);
        if ns_app.isHidden() {
            ns_app.unhideWithoutActivation();
        }
        panel.show_and_make_key();
        // The webview's focus only makes it first responder; WebviewWindow::set_focus
        // would activate the app and take focus from the user's app.
        if let Some(window) = app.get_webview_window(WINDOW_LABEL)
            && let Err(error) = AsRef::<tauri::Webview>::as_ref(&window).set_focus()
        {
            log::warn!("panel: could not focus the web content: {error}");
        }
        with_state(app, |s| s.mark_shown(placement));
        sampler::notify(app, Msg::PanelShown);
        let _ = app.emit_to(WINDOW_LABEL, "panel:shown", ());
        // SPEC-0019 §3.4: re-probe Full Disk Access in the background.
        crate::privacy::refresh(app, crate::privacy::Trigger::PanelShown);
    });
}

/// Hides the panel. Idempotent; the state lock is released before AppKit runs.
pub fn hide(app: &AppHandle, reason: HideReason) {
    log::debug!("panel: hide requested ({reason:?})");
    if !with_state(app, |s| s.begin_hide(reason, Instant::now())) {
        return;
    }
    sampler::notify(app, Msg::PanelHidden);
    on_main(app, move |app, mtm| {
        match app.get_webview_panel(WINDOW_LABEL) {
            Ok(panel) => panel.hide(), // orderOut:, never close()
            Err(error) => log::error!("panel: not found when hiding it: {error:?}"),
        }
        // Reopen (Finder, Spotlight) activates the app; give activation back to
        // the previous app. A click outside already activated the clicked app.
        let ns_app = NSApplication::sharedApplication(mtm);
        if reason.hides_app(app_windows::any_open(app)) && ns_app.isActive() {
            ns_app.hide(None);
        }
        let _ = app.emit_to(WINDOW_LABEL, "panel:hidden", ());
    });
}

/// A click on the status item.
pub fn toggle(app: &AppHandle) {
    let (visible, last_resign_hide) = with_state(app, |s| (s.visible, s.last_resign_hide));
    log::debug!("panel: toggle (visible {visible}, last resign hide {last_resign_hide:?})");
    if visible {
        hide(app, HideReason::Toggle);
    } else if geo::should_show(Instant::now(), last_resign_hide) {
        show(app);
    }
    // Otherwise this click is the one that just closed the panel by making it
    // resign key: leave it closed.
}

/// The app was opened again from Finder or Spotlight (FR-66).
pub fn reopen(app: &AppHandle) {
    show(app);
}

/// Stores the card's height and, if the panel is open, resizes it with the top
/// edge fixed.
pub fn set_card_height(app: &AppHandle, height: f64) {
    if !height.is_finite() || height <= 0.0 {
        log::warn!("panel: ignoring invalid card height {height}");
        return;
    }
    let refresh = with_state(app, |s| {
        s.card_h = height;
        s.visible.then_some(s.placement).flatten()
    });
    if let Some(placement) = refresh {
        let frame = geo::layout(&placement, height).frame;
        on_main(app, move |app, _| apply_frame(app, frame));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel_geometry::Anchor;

    fn shown() -> PanelState {
        let mut s = PanelState::default();
        s.mark_shown(Placement {
            anchor: Anchor::Synthetic,
            visible: Rect::new(0.0, 0.0, 1000.0, 800.0),
        });
        s
    }

    #[test]
    fn nested_resign_after_escape_changes_nothing() {
        let mut s = shown();
        let now = Instant::now();
        assert!(s.begin_hide(HideReason::Escape, now));
        // orderOut: makes the panel resign key, which calls hide again.
        assert!(!s.begin_hide(HideReason::ResignedKey, now));
        assert_eq!(s.last_resign_hide, None, "Esc must not arm the click guard");
        assert!(!s.visible);
    }

    #[test]
    fn click_outside_arms_the_guard() {
        let mut s = shown();
        let now = Instant::now();
        assert!(s.begin_hide(HideReason::ResignedKey, now));
        assert_eq!(s.last_resign_hide, Some(now));
    }

    /// SPEC-0012 AC-8.
    #[test]
    fn handoff_neither_arms_the_guard_nor_hides_the_app() {
        let mut s = shown();
        assert!(s.begin_hide(HideReason::Handoff, Instant::now()));
        assert_eq!(s.last_resign_hide, None);
        assert!(!HideReason::Handoff.hides_app(false));
        assert!(!HideReason::ResignedKey.hides_app(false));
        assert!(HideReason::Escape.hides_app(false) && HideReason::Toggle.hides_app(false));
    }

    /// SPEC-0013 AC-17, SPEC-0016 AC-5: never hide the app for these
    /// reasons, nor for any reason while Settings or onboarding is open.
    #[test]
    fn hide_the_app_predicate() {
        use HideReason::*;
        for reason in [ResignedKey, OpenSettings, Handoff] {
            assert!(!reason.hides_app(false), "{reason:?}");
        }
        for reason in [Toggle, Escape, ResignedKey, Handoff, OpenSettings] {
            assert!(!reason.hides_app(true), "{reason:?} with a window open");
        }
        assert!(Escape.hides_app(false) && Toggle.hides_app(false));
    }

    #[test]
    fn hiding_a_hidden_panel_is_a_no_op() {
        let mut s = PanelState::default();
        assert!(!s.begin_hide(HideReason::Toggle, Instant::now()));
    }
}
