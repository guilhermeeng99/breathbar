//! PURE: place and size of the panel on Windows and Linux (SPEC-0033 §3.5), in
//! physical pixels with y growing downwards. The sizes in points are those of
//! `panel_geometry`.

use crate::panel_geometry::{ARROW_H, MIN_CARD_H, SHADOW, WINDOW_W};

/// The panel takes at most this part of the work area's height.
const MAX_SHARE: f64 = 0.8;
/// A pointer farther than this from the bar's side is not on the icon: about
/// twice a normal bar, in logical pixels.
const NEAR_BAR: f64 = 96.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PxRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl PxRect {
    fn right(&self) -> f64 {
        self.x + self.w
    }

    fn bottom(&self) -> f64 {
        self.y + self.h
    }

    fn centre(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    fn contains(&self, (x, y): (f64, f64)) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

/// One monitor: all of it, and what the bars leave free.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub monitor: PxRect,
    pub work: PxRect,
    /// Physical pixels per pixel of the page.
    pub scale: f64,
}

impl Area {
    fn has_bar(&self, edge: Edge) -> bool {
        let (m, w) = (&self.monitor, &self.work);
        let taken = match edge {
            Edge::Top => w.y - m.y,
            Edge::Bottom => m.bottom() - w.bottom(),
            Edge::Left => w.x - m.x,
            Edge::Right => m.right() - w.right(),
        };
        taken >= 1.0
    }

    fn distance(&self, edge: Edge, (x, y): (f64, f64)) -> f64 {
        match edge {
            Edge::Top => y - self.monitor.y,
            Edge::Bottom => self.monitor.bottom() - y,
            Edge::Left => x - self.monitor.x,
            Edge::Right => self.monitor.right() - x,
        }
    }

    /// The side of the bar that holds `point`: the nearest one with a bar, or
    /// the nearest of all when the bar hides itself.
    fn edge_near(&self, point: (f64, f64)) -> Edge {
        let nearest = |edges: &mut dyn Iterator<Item = Edge>| {
            // `min_by` keeps the first of two equal ones: the order of `EDGES`.
            edges.min_by(|a, b| {
                self.distance(*a, point)
                    .total_cmp(&self.distance(*b, point))
            })
        };
        nearest(&mut EDGES.into_iter().filter(|e| self.has_bar(*e)))
            .or_else(|| nearest(&mut EDGES.into_iter()))
            .unwrap_or(Edge::Bottom)
    }
}

/// The side of the monitor where the bar with the icon is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

/// In the order that wins: Ubuntu's top bar holds the icon, not its dock.
const EDGES: [Edge; 4] = [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub area: Area,
    pub edge: Edge,
    pub anchor: Option<PxRect>,
}

/// The window's position and size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Frame {
    /// In pixels of the page, as GTK counts: whole numbers. The size is rounded
    /// up, for the reason in `height`, and the place down, so that a panel above
    /// a bar still ends there.
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    pub fn in_points(self, scale: f64) -> Frame {
        let down = |n: i32| (f64::from(n) / scale).floor() as i32;
        let up = |n: i32| (f64::from(n) / scale).ceil() as i32;
        Frame {
            x: down(self.x),
            y: down(self.y),
            w: up(self.w),
            h: up(self.h),
        }
    }
}

/// The pointer as an anchor, if it can be where the icon is. Wayland reports
/// (0, 0) for a pointer it does not tell.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn pointer_anchor(p: (f64, f64), areas: &[Area]) -> Option<PxRect> {
    if p == (0.0, 0.0) {
        return None;
    }
    let area = areas.iter().find(|a| a.monitor.contains(p))?;
    let near = area.distance(area.edge_near(p), p) <= NEAR_BAR * area.scale;
    near.then_some(PxRect {
        x: p.0,
        y: p.1,
        w: 1.0,
        h: 1.0,
    })
}

/// `None` only when there is no monitor. An empty anchor, or one on no monitor,
/// counts as none: the panel then goes to the end of the main monitor's bar.
pub fn place(anchor: Option<PxRect>, areas: &[Area], primary: usize) -> Option<Place> {
    let found = anchor.filter(|a| a.w > 0.0 && a.h > 0.0).and_then(|a| {
        let area = areas.iter().find(|m| m.monitor.contains(a.centre()))?;
        Some(Place {
            area: *area,
            edge: area.edge_near(a.centre()),
            anchor: Some(a),
        })
    });
    found.or_else(|| {
        let area = areas.get(primary).or_else(|| areas.first())?;
        let bar = EDGES.into_iter().find(|e| area.has_bar(*e));
        Some(Place {
            area: *area,
            edge: bar.unwrap_or(Edge::Bottom),
            anchor: None,
        })
    })
}

/// `value` between `low` and `high`; `low` wins when nothing fits.
fn keep(value: f64, low: f64, high: f64) -> f64 {
    value.min(high).max(low)
}

/// The height in pixels, rounded up: half a pixel less brings a scroll bar,
/// which narrows the page and resizes the panel in a loop.
fn height(area: &Area, logical: f64) -> f64 {
    let least = ((ARROW_H + MIN_CARD_H + SHADOW) * area.scale).ceil();
    let most = (area.work.h * MAX_SHARE).floor().max(1.0);
    (logical * area.scale).ceil().max(least).min(most)
}

/// Where the window goes for a card of `card_h`. The edge next to the bar does
/// not depend on the height, so the panel grows away from the bar.
pub fn frame(place: &Place, card_h: f64) -> Frame {
    let Place { area, edge, anchor } = place;
    let work = &area.work;
    let w = (WINDOW_W * area.scale).ceil();
    let h = height(area, ARROW_H + card_h + SHADOW);
    // A bar that hides itself takes no room: the panel stops at the icon.
    let icon = anchor.filter(|_| !area.has_bar(*edge));
    let (x, y) = match edge {
        Edge::Top | Edge::Bottom => {
            let x = anchor.map_or(work.right() - w, |a| a.centre().0 - w / 2.0);
            let y = match edge {
                Edge::Top => icon.map_or(work.y, |a| a.bottom()),
                _ => icon.map_or(work.bottom(), |a| a.y) - h,
            };
            (x, y)
        }
        Edge::Left | Edge::Right => {
            // The card ends where the icon ends, above the shadow's margin.
            let bottom = anchor.map_or(work.bottom(), |a| a.bottom() + SHADOW * area.scale);
            let x = match edge {
                Edge::Left => icon.map_or(work.x, |a| a.right()),
                _ => icon.map_or(work.right(), |a| a.x) - w,
            };
            // Kept inside before the height counts, so that edge stays too.
            (x, bottom.min(work.bottom()) - h)
        }
    };
    Frame {
        x: keep(x, work.x, work.right() - w).round() as i32,
        y: keep(y, work.y, work.bottom() - h).round() as i32,
        w: w as i32,
        h: h as i32,
    }
}

/// The normal window that replaces the panel on a desktop without a tray
/// (§3.6), in the middle of the work area. The card fills it: no margins.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn window_frame(area: &Area, card_h: f64) -> Frame {
    let work = &area.work;
    let w = (WINDOW_W * area.scale).ceil();
    let h = height(area, card_h);
    let (x, y) = work.centre();
    Frame {
        x: keep(x - w / 2.0, work.x, work.right() - w).round() as i32,
        y: keep(y - h / 2.0, work.y, work.bottom() - h).round() as i32,
        w: w as i32,
        h: h as i32,
    }
}

#[cfg(test)]
#[path = "panel_geometry_desktop_tests.rs"]
mod tests;
