//! Pure panel positioning maths (SPEC-0002 §3.4–§3.5). No AppKit here, so every
//! rule is unit-tested. Coordinates are AppKit global points: origin at the
//! bottom-left of the primary screen, y grows upwards.

use std::time::Duration;
#[cfg(any(test, target_os = "macos"))]
use std::time::Instant;

/// Card width (pt).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // SPEC-0033 uses it
pub const CARD_W: f64 = 360.0;
/// Arrow height above the card (pt).
pub const ARROW_H: f64 = 8.0;
/// Transparent margin for the CSS shadow: left, right and bottom (pt).
pub const SHADOW: f64 = 16.0;
/// Gap between the bottom of the menu bar and the arrow tip (pt).
#[cfg(any(test, target_os = "macos"))]
pub const GAP: f64 = 4.0;
/// Minimum distance between the card and the screen edges (pt).
#[cfg(any(test, target_os = "macos"))]
pub const EDGE: f64 = 8.0;
/// Minimum card height (pt).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // SPEC-0033 uses it
pub const MIN_CARD_H: f64 = 120.0;
/// The arrow tip stays this far from the card's corners (pt).
#[cfg(any(test, target_os = "macos"))]
pub const ARROW_INSET: f64 = 16.0;
/// Window width: card plus shadow margins.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // SPEC-0033 uses it
pub const WINDOW_W: f64 = CARD_W + 2.0 * SHADOW;
/// Card height assumed before the frontend reports one (config height 240 − A − S).
pub const INITIAL_CARD_H: f64 = 240.0 - ARROW_H - SHADOW;
/// A click on the icon within this time after a click-outside hide is the click
/// that caused the hide, so it must not reopen the panel.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // SPEC-0033 uses it
pub const RESIGN_GUARD: Duration = Duration::from_millis(300);

#[cfg(any(test, target_os = "macos"))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[cfg(any(test, target_os = "macos"))]
impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
    pub fn min_x(&self) -> f64 {
        self.x
    }
    pub fn max_x(&self) -> f64 {
        self.x + self.w
    }
    pub fn mid_x(&self) -> f64 {
        self.x + self.w / 2.0
    }
    pub fn min_y(&self) -> f64 {
        self.y
    }
    pub fn max_y(&self) -> f64 {
        self.y + self.h
    }
    pub fn mid_y(&self) -> f64 {
        self.y + self.h / 2.0
    }
    /// Half-open containment `[min, max)`, like `NSPointInRect`.
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.min_x() && px < self.max_x() && py >= self.min_y() && py < self.max_y()
    }
    /// Containment for the mouse location, like `NSMouseInRect` in y-up
    /// coordinates: `y` in `(min, max]`, because `mouseLocation` reports
    /// `y == frame.max_y` on a screen's top row.
    pub fn contains_mouse(&self, px: f64, py: f64) -> bool {
        px >= self.min_x() && px < self.max_x() && py > self.min_y() && py <= self.max_y()
    }
}

/// What the geometry needs to know about one `NSScreen`.
#[cfg(any(test, target_os = "macos"))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub frame: Rect,
    pub visible: Rect,
    /// Widths of `auxiliaryTopLeftArea` / `auxiliaryTopRightArea`; both > 0 only
    /// on a screen with a notch.
    pub aux_left_w: f64,
    pub aux_right_w: f64,
}

#[cfg(any(test, target_os = "macos"))]
impl Screen {
    /// The notch gap `(min_x, max_x)` in global x, if this screen has a notch.
    /// Uses only the widths, so it does not depend on the coordinate space of
    /// the auxiliary rects (not documented by Apple).
    pub fn notch_gap(&self) -> Option<(f64, f64)> {
        (self.aux_left_w > 0.0 && self.aux_right_w > 0.0).then(|| {
            (
                self.frame.min_x() + self.aux_left_w,
                self.frame.max_x() - self.aux_right_w,
            )
        })
    }
}

/// Where the panel is anchored: under the icon, or at the top-right corner of a
/// screen when the icon cannot be found or is hidden.
#[cfg(any(test, target_os = "macos"))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Anchor {
    Icon(Rect),
    Synthetic,
}

/// The anchor plus the `visibleFrame` of the screen it was resolved on.
#[cfg(any(test, target_os = "macos"))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub anchor: Anchor,
    pub visible: Rect,
}

/// Window frame (AppKit coordinates) and the arrow tip's x offset from the
/// card's left border edge (`None`: no arrow).
#[cfg(any(test, target_os = "macos"))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub frame: Rect,
    pub arrow_x: Option<f64>,
}

/// True when the icon's frame is unusable: off every screen, or parked in a
/// notch gap (hypothesis checked by SPEC-0002 AC-11).
#[cfg(any(test, target_os = "macos"))]
pub fn is_hidden(icon: &Rect, screens: &[Screen]) -> bool {
    let (cx, cy) = (icon.mid_x(), icon.mid_y());
    match screens.iter().find(|s| s.frame.contains(cx, cy)) {
        None => true,
        Some(screen) => screen
            .notch_gap()
            .is_some_and(|(lo, hi)| cx > lo && cx < hi),
    }
}

/// Resolves the placement from the icon frame (if readable), the screens and
/// the pointer location. `None` only when there are no screens at all.
#[cfg(any(test, target_os = "macos"))]
pub fn place(icon: Option<Rect>, screens: &[Screen], pointer: (f64, f64)) -> Option<Placement> {
    if let Some(icon) = icon.filter(|i| !is_hidden(i, screens)) {
        let screen = screens
            .iter()
            .find(|s| s.frame.contains(icon.mid_x(), icon.mid_y()))?;
        return Some(Placement {
            anchor: Anchor::Icon(icon),
            visible: screen.visible,
        });
    }
    let screen = screens
        .iter()
        .find(|s| s.frame.contains_mouse(pointer.0, pointer.1))
        .or_else(|| screens.first())?;
    Some(Placement {
        anchor: Anchor::Synthetic,
        visible: screen.visible,
    })
}

/// Computes the window frame for a placement and a card height. Never panics:
/// on screens smaller than the panel, the card is centred and the height capped.
#[cfg(any(test, target_os = "macos"))]
pub fn layout(placement: &Placement, card_h: f64) -> Layout {
    let vf = placement.visible;

    let max_h = (0.8 * vf.h).max(0.0);
    let min_h = (ARROW_H + MIN_CARD_H + SHADOW).min(max_h);
    let height = (ARROW_H + card_h + SHADOW).max(min_h).min(max_h);

    let lo_x = vf.min_x() + EDGE;
    let hi_x = vf.max_x() - EDGE - CARD_W;
    let clamp_card = |want: f64| {
        if hi_x >= lo_x {
            want.max(lo_x).min(hi_x)
        } else {
            vf.mid_x() - CARD_W / 2.0
        }
    };

    let (card_x, top, arrow_x) = match placement.anchor {
        Anchor::Icon(icon) => {
            let card_x = clamp_card(icon.mid_x() - CARD_W / 2.0);
            let top = icon.min_y().min(vf.max_y()) - GAP;
            // Constant bounds (16 ≤ 344), so clamp cannot panic here.
            let arrow = (icon.mid_x() - card_x).clamp(ARROW_INSET, CARD_W - ARROW_INSET);
            (card_x, top, Some(arrow))
        }
        Anchor::Synthetic => (clamp_card(f64::INFINITY), vf.max_y() - GAP, None),
    };

    Layout {
        frame: Rect::new(card_x - SHADOW, top - height, WINDOW_W, height),
        arrow_x,
    }
}

/// Whether a click on the icon may open the panel (SPEC-0002 §3.4).
#[cfg(any(test, target_os = "macos"))]
pub fn should_show(now: Instant, last_resign_hide: Option<Instant>) -> bool {
    match last_resign_hide {
        None => true,
        Some(at) => now.saturating_duration_since(at) >= RESIGN_GUARD,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1710×1107 MacBook screen at the origin, menu bar 25 pt, no notch.
    fn laptop() -> Screen {
        Screen {
            frame: Rect::new(0.0, 0.0, 1710.0, 1107.0),
            visible: Rect::new(0.0, 0.0, 1710.0, 1082.0),
            aux_left_w: 0.0,
            aux_right_w: 0.0,
        }
    }

    fn notched(origin_x: f64) -> Screen {
        Screen {
            frame: Rect::new(origin_x, 0.0, 1710.0, 1107.0),
            visible: Rect::new(origin_x, 0.0, 1710.0, 1074.0),
            aux_left_w: 762.5,
            aux_right_w: 762.5,
        }
    }

    /// Status item button frame: 30 pt wide, sitting in the menu bar.
    fn icon_at(mid_x: f64, screen: &Screen) -> Rect {
        Rect::new(mid_x - 15.0, screen.visible.max_y(), 30.0, 24.0)
    }

    fn icon_layout(mid_x: f64, card_h: f64) -> Layout {
        let s = laptop();
        let p = place(Some(icon_at(mid_x, &s)), &[s], (0.0, 0.0)).unwrap();
        layout(&p, card_h)
    }

    #[test]
    fn should_show_respects_the_guard() {
        let t0 = Instant::now();
        assert!(should_show(t0, None));
        assert!(!should_show(t0 + Duration::from_millis(100), Some(t0)));
        assert!(should_show(t0 + Duration::from_millis(300), Some(t0)));
        // A clock that goes "backwards" never panics and keeps the guard.
        assert!(!should_show(t0, Some(t0 + Duration::from_millis(50))));
    }

    #[test]
    fn centred_under_the_icon() {
        let l = icon_layout(800.0, 200.0);
        assert_eq!(l.frame.w, WINDOW_W);
        assert_eq!(l.frame.x + SHADOW + CARD_W / 2.0, 800.0);
        assert_eq!(l.arrow_x, Some(CARD_W / 2.0));
        // Arrow tip 4 pt below the menu bar.
        assert_eq!(l.frame.max_y(), 1082.0 - GAP);
    }

    #[test]
    fn clamped_at_the_right_edge_keeps_the_arrow_on_the_icon() {
        let l = icon_layout(1690.0, 200.0);
        let card_x = l.frame.x + SHADOW;
        assert_eq!(card_x + CARD_W, 1710.0 - EDGE);
        assert_eq!(l.arrow_x, Some(CARD_W - ARROW_INSET));
        let tip = card_x + l.arrow_x.unwrap();
        let icon = icon_at(1690.0, &laptop());
        assert!(
            tip >= icon.min_x() && tip <= icon.max_x(),
            "tip {tip} off the icon"
        );

        // Clamped, but not so far that the arrow hits its inset: tip exactly on the icon.
        let l = icon_layout(1600.0, 200.0);
        assert_eq!(l.frame.x + SHADOW + l.arrow_x.unwrap(), 1600.0);
    }

    #[test]
    fn clamped_at_the_left_edge() {
        let l = icon_layout(20.0, 200.0);
        assert_eq!(l.frame.x + SHADOW, EDGE);
        assert_eq!(l.arrow_x, Some(ARROW_INSET));
    }

    #[test]
    fn height_min_max_and_normal_keep_the_top_edge() {
        for (card_h, expected) in [
            (10.0, ARROW_H + MIN_CARD_H + SHADOW),
            (200.0, ARROW_H + 200.0 + SHADOW),
            (5000.0, 0.8 * 1082.0),
        ] {
            let l = icon_layout(800.0, card_h);
            assert_eq!(l.frame.h, expected, "card_h {card_h}");
            assert_eq!(l.frame.max_y(), 1082.0 - GAP, "top edge moved for {card_h}");
        }
    }

    #[test]
    fn tiny_screen_does_not_panic() {
        let p = Placement {
            anchor: Anchor::Icon(Rect::new(100.0, 150.0, 30.0, 24.0)),
            visible: Rect::new(0.0, 0.0, 300.0, 150.0),
        };
        let l = layout(&p, 400.0);
        assert_eq!(l.frame.h, 0.8 * 150.0);
        // Card centred on the screen when the screen is narrower than the card.
        assert_eq!(l.frame.x + SHADOW + CARD_W / 2.0, 150.0);
    }

    #[test]
    fn synthetic_anchor_is_top_right_without_arrow() {
        let s = laptop();
        let p = place(None, &[s], (500.0, 500.0)).unwrap();
        assert_eq!(p.anchor, Anchor::Synthetic);
        let l = layout(&p, 200.0);
        assert_eq!(l.arrow_x, None);
        assert_eq!(l.frame.x + SHADOW + CARD_W, 1710.0 - EDGE);
        assert_eq!(l.frame.max_y(), 1082.0 - GAP);
    }

    #[test]
    fn synthetic_anchor_uses_the_pointer_screen_not_its_neighbour() {
        let left = laptop();
        let right = Screen {
            frame: Rect::new(1710.0, 0.0, 2560.0, 1440.0),
            visible: Rect::new(1710.0, 0.0, 2560.0, 1415.0),
            aux_left_w: 0.0,
            aux_right_w: 0.0,
        };
        // Pointer on the second screen: that screen wins, not the first one.
        let p = place(None, &[left, right], (2000.0, 100.0)).unwrap();
        assert_eq!(p.visible, right.visible);
        let l = layout(&p, 200.0);
        assert!(l.frame.x + SHADOW >= right.visible.min_x() + EDGE);
        assert_eq!(l.frame.x + SHADOW + CARD_W, right.visible.max_x() - EDGE);

        // Pointer on the top row of the second screen (mouseLocation y == max_y).
        let p = place(None, &[left, right], (2000.0, 1440.0)).unwrap();
        assert_eq!(p.visible, right.visible);
    }

    #[test]
    fn icon_on_a_secondary_screen_with_non_zero_origin() {
        let primary = laptop();
        let external = Screen {
            frame: Rect::new(-2560.0, 200.0, 2560.0, 1440.0),
            visible: Rect::new(-2560.0, 200.0, 2560.0, 1415.0),
            aux_left_w: 0.0,
            aux_right_w: 0.0,
        };
        let icon = icon_at(-300.0, &external);
        let p = place(Some(icon), &[primary, external], (0.0, 0.0)).unwrap();
        assert_eq!(p.visible, external.visible);
        let l = layout(&p, 200.0);
        assert_eq!(l.frame.x + SHADOW + CARD_W / 2.0, -300.0);
        assert_eq!(l.frame.max_y(), 200.0 + 1415.0 - GAP);
    }

    #[test]
    fn hidden_icon_off_screen_or_in_the_notch_gap() {
        let s = notched(0.0);
        let off = Rect::new(-500.0, 2000.0, 30.0, 24.0);
        assert!(is_hidden(&off, &[s]));
        assert!(is_hidden(&icon_at(855.0, &s), &[s])); // centre of the notch
        assert!(!is_hidden(&icon_at(1500.0, &s), &[s])); // right of the notch
        assert!(!is_hidden(&icon_at(855.0, &laptop()), &[laptop()])); // no notch

        // Notched built-in display placed to the right of an external primary.
        let moved = notched(2560.0);
        assert!(is_hidden(&icon_at(2560.0 + 855.0, &moved), &[moved]));
        assert!(!is_hidden(&icon_at(2560.0 + 1500.0, &moved), &[moved]));
    }

    #[test]
    fn hidden_icon_falls_back_to_the_synthetic_anchor() {
        let s = notched(0.0);
        let p = place(Some(icon_at(855.0, &s)), &[s], (100.0, 100.0)).unwrap();
        assert_eq!(p.anchor, Anchor::Synthetic);
    }

    #[test]
    fn half_open_containment() {
        let r = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert!(r.contains(0.0, 0.0));
        assert!(!r.contains(10.0, 5.0));
    }

    #[test]
    fn no_screens_means_no_placement() {
        assert_eq!(place(None, &[], (0.0, 0.0)), None);
    }
}
