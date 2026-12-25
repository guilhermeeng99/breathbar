//! PURE: place and size of the panel on Windows and Linux (SPEC-0033 §3.5), in
//! physical pixels with y growing downwards. The sizes in points are those of
//! `panel_geometry`.

#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code)] // SPEC-0033 reads it
pub struct PxRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// One monitor: all of it, and what the bars leave free.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code)] // SPEC-0033 reads it
pub struct Area {
    pub monitor: PxRect,
    pub work: PxRect,
    pub scale: f64,
}

/// The side of the monitor where the bar with the icon is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // SPEC-0033 finds it
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code)] // SPEC-0033 reads it
pub struct Place {
    pub area: Area,
    pub edge: Edge,
    pub anchor: Option<PxRect>,
}

/// The window's position and size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // SPEC-0033 applies it
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// The pointer as an anchor, if it can be where the icon is.
// SPEC-0033 fills this.
#[allow(dead_code)]
pub fn pointer_anchor(_p: (f64, f64), _areas: &[Area]) -> Option<PxRect> {
    None
}

/// `None` only when there is no monitor.
// SPEC-0033 fills this, and adds `frame(&Place, card_h) -> Frame`.
#[allow(dead_code)]
pub fn place(_anchor: Option<PxRect>, _areas: &[Area], _primary: usize) -> Option<Place> {
    None
}
