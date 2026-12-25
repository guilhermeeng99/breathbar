//! PURE: what a click on the tray icon does, and when a loss of focus closes
//! the panel (SPEC-0033 §3.3, §3.4).

use std::time::Instant;

/// What the left button did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // Linux sends only `Up`
pub enum Press {
    Down,
    Up,
    Double,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // SPEC-0033 decides
pub enum Outcome {
    Show,
    Hide,
    Ignore,
}

/// The clicks so far: a press takes the focus from the panel and hides it
/// before the release arrives.
#[derive(Clone, Copy, Debug, Default)]
#[allow(dead_code)] // SPEC-0033 calls it from `panel::on_left`
pub struct Clicks {
    was_open: Option<bool>,
}

impl Clicks {
    // SPEC-0033 fills this.
    #[allow(dead_code)]
    pub fn on_left(
        &mut self,
        _press: Press,
        _open: bool,
        _last_focus_hide: Option<Instant>,
        _now: Instant,
    ) -> Outcome {
        self.was_open = None;
        Outcome::Ignore
    }
}

/// Whether the panel had the focus since it was shown.
#[derive(Clone, Copy, Debug, Default)]
#[allow(dead_code)] // SPEC-0033 calls it from the window's events
pub struct Focus {
    had: bool,
}

impl Focus {
    // SPEC-0033 fills this.
    #[allow(dead_code)]
    pub fn on_shown(&mut self) {
        self.had = false;
    }

    /// Whether this change closes the panel.
    // SPEC-0033 fills this.
    #[allow(dead_code)]
    pub fn on_change(&mut self, _focused: bool) -> bool {
        false
    }
}
