//! PURE: what a click on the tray icon does, and when a loss of focus closes
//! the panel (SPEC-0033 §3.3, §3.4).

use std::time::Instant;

use crate::panel_geometry::RESIGN_GUARD;

/// What the left button did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(target_os = "linux", allow(dead_code))] // Linux sends only `Up`
pub enum Press {
    Down,
    Up,
    Double,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Show,
    Hide,
    Ignore,
}

/// The clicks so far. The trap: a press takes the focus from the panel and
/// hides it, and the release would open it again. So the press only notes
/// whether the panel was open, and the release acts on that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clicks {
    /// Set by a press; `None` where the system sends only the release.
    was_open: Option<bool>,
    after_double: bool,
}

impl Clicks {
    /// `last_focus_hide` is when a loss of focus last hid the panel: less than
    /// `RESIGN_GUARD` ago, this click was the reason.
    pub fn on_left(
        &mut self,
        press: Press,
        open: bool,
        last_focus_hide: Option<Instant>,
        now: Instant,
    ) -> Outcome {
        let was_open =
            || open || last_focus_hide.is_some_and(|t| now.duration_since(t) < RESIGN_GUARD);
        match press {
            Press::Down => {
                *self = Clicks {
                    was_open: Some(was_open()),
                    after_double: false,
                };
                Outcome::Ignore
            }
            Press::Double => {
                *self = Clicks {
                    was_open: None,
                    after_double: true,
                };
                Outcome::Ignore
            }
            Press::Up => {
                let before = std::mem::take(self);
                if before.after_double {
                    // A double click always ends open.
                    return if open { Outcome::Ignore } else { Outcome::Show };
                }
                match (before.was_open.unwrap_or_else(was_open), open) {
                    (true, true) => Outcome::Hide,
                    (true, false) => Outcome::Ignore,
                    (false, _) => Outcome::Show,
                }
            }
        }
    }
}

/// Whether the panel had the focus since it was shown. The first event of a new
/// window can be "not focused", which must not close it while it opens.
#[derive(Clone, Copy, Debug, Default)]
pub struct Focus {
    had: bool,
}

impl Focus {
    pub fn on_shown(&mut self) {
        self.had = false;
    }

    /// Whether this change closes the panel.
    pub fn on_change(&mut self, focused: bool) -> bool {
        self.had |= focused;
        self.had && !focused
    }

    #[cfg_attr(target_os = "windows", allow(dead_code))] // Linux asks again
    pub fn had(&self) -> bool {
        self.had
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// The panel as `panel_window` keeps it, without a window.
    struct Panel {
        clicks: Clicks,
        open: bool,
        focus_hide: Option<Instant>,
        now: Instant,
        /// Every change of `open`.
        changes: Vec<bool>,
    }

    impl Panel {
        fn new(open: bool) -> Self {
            Panel {
                clicks: Clicks::default(),
                open,
                focus_hide: None,
                now: Instant::now(),
                changes: Vec::new(),
            }
        }

        fn set(&mut self, open: bool) {
            if self.open != open {
                self.open = open;
                self.changes.push(open);
            }
        }

        fn wait(&mut self, ms: u64) -> &mut Self {
            self.now += Duration::from_millis(ms);
            self
        }

        fn lose_focus(&mut self) -> &mut Self {
            if self.open {
                self.focus_hide = Some(self.now);
            }
            self.set(false);
            self
        }

        fn press(&mut self, press: Press) -> &mut Self {
            match self
                .clicks
                .on_left(press, self.open, self.focus_hide, self.now)
            {
                Outcome::Show => self.set(true),
                Outcome::Hide => self.set(false),
                Outcome::Ignore => {}
            }
            self
        }
    }

    #[test]
    fn one_click_is_one_change() {
        let mut p = Panel::new(false);
        p.press(Press::Down).wait(80).press(Press::Up);
        assert_eq!(p.changes, [true]);

        // The press takes the focus before the release, after it, or never.
        let mut p = Panel::new(true);
        p.press(Press::Down)
            .lose_focus()
            .wait(80)
            .press(Press::Up)
            .wait(500);
        assert_eq!(p.changes, [false]);
        let mut p = Panel::new(true);
        p.lose_focus()
            .wait(5)
            .press(Press::Down)
            .wait(80)
            .press(Press::Up);
        assert_eq!(p.changes, [false]);
        let mut p = Panel::new(true);
        p.press(Press::Down).wait(80).press(Press::Up);
        assert_eq!(p.changes, [false]);
        // The next click opens it again.
        p.wait(1_000).press(Press::Down).wait(80).press(Press::Up);
        assert_eq!(p.changes, [false, true]);
    }

    #[test]
    fn a_long_press_does_not_reopen() {
        let mut p = Panel::new(true);
        p.press(Press::Down)
            .lose_focus()
            .wait(5_000)
            .press(Press::Up);
        assert_eq!(p.changes, [false]);
    }

    #[test]
    fn a_double_click_ends_open() {
        for (open, loses_focus) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut p = Panel::new(open);
            for (press, wait) in [
                (Press::Down, 60),
                (Press::Up, 90),
                (Press::Double, 60),
                (Press::Up, 0),
            ] {
                p.press(press);
                if loses_focus && press != Press::Up {
                    p.lose_focus();
                }
                p.wait(wait);
            }
            assert!(p.open, "open={open} loses_focus={loses_focus}");
        }
    }

    #[test]
    fn a_click_outside_then_the_icon_opens_it() {
        let mut p = Panel::new(true);
        p.lose_focus().wait(301).press(Press::Down).press(Press::Up);
        assert_eq!(p.changes, [false, true]);
    }

    #[test]
    fn up_alone_follows_the_guard() {
        let click = |open, focus_hide_ms: Option<u64>| {
            let start = Instant::now();
            let now = start + Duration::from_secs(10);
            let hide = focus_hide_ms.map(|ms| now - Duration::from_millis(ms));
            Clicks::default().on_left(Press::Up, open, hide, now)
        };
        assert_eq!(click(false, None), Outcome::Show);
        assert_eq!(click(true, None), Outcome::Hide);
        assert_eq!(click(false, Some(299)), Outcome::Ignore);
        assert_eq!(click(false, Some(300)), Outcome::Show);
        assert_eq!(click(true, Some(100)), Outcome::Hide);
    }

    #[test]
    fn focus_must_come_first() {
        let mut f = Focus::default();
        f.on_shown();
        assert!(!f.on_change(false), "it opens without the focus");
        assert!(!f.on_change(true));
        assert!(f.had());
        assert!(f.on_change(false), "a click outside");
        f.on_shown();
        assert!(!f.had());
        assert!(!f.on_change(false), "an old event of the last time");
    }
}
