//! PURE state of the panel (SPEC-0002 §3.3–§3.6): why it hides, and what Rust
//! remembers about it. The window calls are in `panel`. `P` is where the panel
//! was put: `Placement` for the macOS panel.

use std::time::Instant;

use crate::panel_geometry as geo;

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

#[cfg(any(test, target_os = "macos"))]
impl HideReason {
    /// Whether hiding the panel also hands activation back (`NSApp.hide`).
    /// Never while the Settings window exists (SPEC-0013 §3.7): it would be
    /// hidden with the app.
    pub fn hides_app(self, window_open: bool) -> bool {
        !matches!(self, Self::ResignedKey | Self::Handoff | Self::OpenSettings) && !window_open
    }
}

/// What Rust knows about the panel. Never held across an AppKit call: hiding
/// the key panel makes it resign key synchronously, which re-enters `hide`.
#[derive(Debug)]
pub struct PanelState<P> {
    pub visible: bool,
    pub last_resign_hide: Option<Instant>,
    pub card_h: f64,
    pub placement: Option<P>,
}

impl<P> Default for PanelState<P> {
    fn default() -> Self {
        Self {
            visible: false,
            last_resign_hide: None,
            card_h: geo::INITIAL_CARD_H,
            placement: None,
        }
    }
}

impl<P> PanelState<P> {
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

    pub fn mark_shown(&mut self, placement: P) {
        self.visible = true;
        self.placement = Some(placement);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel_geometry::{Anchor, Placement, Rect};

    fn shown() -> PanelState<Placement> {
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

    /// SPEC-0013 AC-17: never hide the app for these reasons, nor for any
    /// reason while Settings is open.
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
        let mut s = PanelState::<Placement>::default();
        assert!(!s.begin_hide(HideReason::Toggle, Instant::now()));
    }
}
