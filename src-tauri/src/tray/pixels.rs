//! PURE: colour and size of the glyphs where the system does not do it
//! (SPEC-0033 §3.2). Pixels are straight RGBA, as in the PNG files.

use super::palette::Rgb;

/// The same alpha in one colour.
// SPEC-0033 fills this. Until then the glyph keeps its own colour.
#[allow(dead_code)]
pub fn tint(rgba: &[u8], _colour: Rgb) -> Vec<u8> {
    rgba.to_vec()
}

/// A square image made smaller by area average, weighted by alpha.
// SPEC-0033 fills this. An empty image is no icon.
#[allow(dead_code)]
pub fn shrink(_rgba: &[u8], _from: u32, _to: u32) -> Vec<u8> {
    Vec::new()
}
