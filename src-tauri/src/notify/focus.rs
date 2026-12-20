//! Whether Breathbar is the active app (SPEC-0015 §3.6), without AppKit: one
//! bit per tracked normal window, set by its `Focused(true)` and cleared by
//! `Focused(false)` and `Destroyed`. Written from window events (main
//! thread), read by the sampler thread.

use std::sync::atomic::{AtomicU8, Ordering};

use tauri::WindowEvent;

/// The normal windows whose focus makes Breathbar the active app: SPEC-0016's
/// `app_windows::LABELS` (onboarding and Settings).
pub const TRACKED: &[&str] = &crate::app_windows::LABELS;

/// A bitmask over a list of labels (at most 8).
pub struct FocusMask(AtomicU8);

impl FocusMask {
    pub const fn new() -> Self {
        FocusMask(AtomicU8::new(0))
    }

    /// Applies one window event; labels not in `tracked` are ignored.
    pub fn on_event(&self, tracked: &[&str], label: &str, event: &WindowEvent) {
        let Some(i) = tracked.iter().position(|l| *l == label) else {
            return;
        };
        let bit = 1u8 << i;
        match event {
            WindowEvent::Focused(true) => {
                self.0.fetch_or(bit, Ordering::Relaxed);
            }
            WindowEvent::Focused(false) | WindowEvent::Destroyed => {
                self.0.fetch_and(!bit, Ordering::Relaxed);
            }
            _ => {}
        }
    }

    /// Any tracked window focused.
    pub fn any(&self) -> bool {
        self.0.load(Ordering::Relaxed) != 0
    }
}

static MASK: FocusMask = FocusMask::new();

/// A tracked window is focused: a notification now would get no banner.
pub fn app_active() -> bool {
    MASK.any()
}

/// Hooked into the tracked windows' `on_window_event`.
pub fn on_window_event(label: &str, event: &WindowEvent) {
    MASK.on_event(TRACKED, label, event);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_focus_sets_and_clears() {
        let m = FocusMask::new();
        assert!(!m.any());
        m.on_event(TRACKED, "settings", &WindowEvent::Focused(true));
        assert!(m.any());
        m.on_event(TRACKED, "settings", &WindowEvent::Focused(false));
        assert!(!m.any());
        m.on_event(TRACKED, "settings", &WindowEvent::Focused(true));
        m.on_event(TRACKED, "settings", &WindowEvent::Destroyed);
        assert!(!m.any());
    }

    #[test]
    fn other_labels_never_change_it() {
        let m = FocusMask::new();
        for label in ["main", "panel"] {
            m.on_event(TRACKED, label, &WindowEvent::Focused(true));
        }
        assert!(!m.any());
        m.on_event(TRACKED, "settings", &WindowEvent::Focused(true));
        m.on_event(TRACKED, "main", &WindowEvent::Focused(false));
        m.on_event(TRACKED, "main", &WindowEvent::Destroyed);
        assert!(m.any());
    }

    /// The SPEC-0016 list: focus moving from onboarding to Settings never
    /// reads false in between.
    #[test]
    fn two_windows_keep_one_bit_each() {
        let tracked = ["onboarding", "settings"];
        let m = FocusMask::new();
        m.on_event(&tracked, "onboarding", &WindowEvent::Focused(true));
        assert!(m.any());
        m.on_event(&tracked, "settings", &WindowEvent::Focused(true));
        m.on_event(&tracked, "onboarding", &WindowEvent::Focused(false));
        assert!(m.any());
        m.on_event(&tracked, "settings", &WindowEvent::Destroyed);
        assert!(!m.any());
    }

    /// The onboarding window is tracked too (SPEC-0015 §3.6 with SPEC-0016).
    #[test]
    fn onboarding_focus_counts() {
        assert_eq!(TRACKED, crate::app_windows::LABELS);
        let m = FocusMask::new();
        m.on_event(TRACKED, "onboarding", &WindowEvent::Focused(true));
        assert!(m.any());
        m.on_event(TRACKED, "onboarding", &WindowEvent::Destroyed);
        assert!(!m.any());
    }

    #[test]
    fn the_global_follows_the_settings_window() {
        on_window_event("settings", &WindowEvent::Focused(true));
        assert!(app_active());
        on_window_event("settings", &WindowEvent::Destroyed);
        assert!(!app_active());
    }
}
