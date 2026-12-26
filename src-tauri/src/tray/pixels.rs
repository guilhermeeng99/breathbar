//! PURE: colour and size of the glyphs where the system does not do it
//! (SPEC-0033 §3.2). Pixels are straight RGBA, as in the PNG files.

use super::palette::Rgb;

/// The glyph on a dark taskbar of Windows, and on a light one.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub const WHITE: Rgb = (0xFF, 0xFF, 0xFF);
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub const BLACK: Rgb = (0, 0, 0);
/// On Linux no app can read the colour of the bar: this grey shows on all.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub const GREY: Rgb = (0x80, 0x80, 0x80);

/// The icon's side on Windows for the scale of the main monitor: 16 pixels at
/// 100 %, never more than the image has.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn icon_side(scale: f64, image: u32) -> u32 {
    (16.0 * scale).round().clamp(16.0, f64::from(image.max(16))) as u32
}

/// The same alpha in one colour.
pub fn tint(rgba: &[u8], (r, g, b): Rgb) -> Vec<u8> {
    let (pixels, _) = rgba.as_chunks::<4>();
    pixels.iter().flat_map(|px| [r, g, b, px[3]]).collect()
}

/// How much of source pixel `i` target pixel `t` covers, for a side of `from`
/// pixels made `to` pixels long.
fn overlap(i: u32, t: u32, from: u32, to: u32) -> f64 {
    let ratio = f64::from(from) / f64::from(to);
    let (start, end) = (f64::from(t) * ratio, f64::from(t + 1) * ratio);
    (end.min(f64::from(i + 1)) - start.max(f64::from(i))).max(0.0)
}

/// A square image made smaller by area average. The colours count by their
/// alpha, so the edges get no dark fringe from invisible pixels. An image that
/// is not `from` pixels square, or not larger than `to`, comes back as it is.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn shrink(rgba: &[u8], from: u32, to: u32) -> Vec<u8> {
    let (pixels, _) = rgba.as_chunks::<4>();
    if to == 0 || to >= from || pixels.len() != from as usize * from as usize {
        return rgba.to_vec();
    }
    // The source pixels under each target pixel, the same for both axes.
    let spans: Vec<Vec<(u32, f64)>> = (0..to)
        .map(|t| {
            (0..from)
                .map(|i| (i, overlap(i, t, from, to)))
                .filter(|(_, part)| *part > 0.0)
                .collect()
        })
        .collect();
    let mut out = Vec::with_capacity(to as usize * to as usize * 4);
    for rows in &spans {
        for columns in &spans {
            let (mut sum, mut alpha, mut area) = ([0.0; 3], 0.0, 0.0);
            for (y, part_y) in rows {
                for (x, part_x) in columns {
                    let px = pixels[(y * from + x) as usize];
                    let part = part_x * part_y;
                    let weight = part * f64::from(px[3]);
                    for (total, value) in sum.iter_mut().zip(px) {
                        *total += weight * f64::from(value);
                    }
                    alpha += weight;
                    area += part;
                }
            }
            let colour = |total: f64| {
                if alpha > 0.0 {
                    (total / alpha).round() as u8
                } else {
                    0
                }
            };
            out.extend(sum.map(colour));
            out.push((alpha / area).round() as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tray::glyph;
    use crate::tray::palette::{AMBER, RED};
    use crate::tray::view::Glyph;

    fn flat(side: usize, px: [u8; 4]) -> Vec<u8> {
        px.repeat(side * side)
    }

    fn contrast(a: Rgb, b: Rgb) -> f64 {
        let luminance = |(r, g, b): Rgb| {
            let lin = |c: u8| {
                let c = f64::from(c) / 255.0;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
        };
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn a_flat_colour_stays() {
        for px in [[0xC2, 0x6A, 0x00, 0xFF], [0x80, 0x80, 0x80, 0x40]] {
            for to in 1..44 {
                assert_eq!(shrink(&flat(44, px), 44, to), flat(to as usize, px), "{to}");
            }
        }
    }

    #[test]
    fn invisible_pixels_give_no_colour() {
        // One white pixel beside three black ones with no alpha.
        let mut image = flat(2, [0, 0, 0, 0]);
        image[..4].copy_from_slice(&[255, 255, 255, 255]);
        assert_eq!(shrink(&image, 2, 1), [255, 255, 255, 64]);
        assert_eq!(shrink(&flat(2, [9, 9, 9, 0]), 2, 1), [0, 0, 0, 0]);
    }

    #[test]
    fn a_part_of_a_pixel_counts_as_a_part() {
        // 3 → 2: each target covers one pixel and a half on each axis.
        let mut image = flat(3, [0, 0, 0, 255]);
        for y in 0..3 {
            image[y * 12..y * 12 + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
        let small = shrink(&image, 3, 2);
        assert_eq!(small[..4], [170, 170, 170, 255], "two thirds white");
        assert_eq!(small[4..8], [0, 0, 0, 255]);
    }

    #[test]
    fn an_image_that_does_not_fit_stays() {
        let image = flat(44, [1, 2, 3, 4]);
        for to in [0, 44, 60] {
            assert_eq!(shrink(&image, 44, to), image, "{to}");
        }
        assert_eq!(shrink(&image, 43, 16), image);
    }

    #[test]
    fn the_side_follows_the_scale() {
        for (scale, side) in [
            (1.0, 16),
            (1.25, 20),
            (1.5, 24),
            (1.75, 28),
            (2.0, 32),
            (2.75, 44),
            (3.5, 44),
            (0.5, 16),
        ] {
            assert_eq!(icon_side(scale, 44), side, "{scale}");
        }
    }

    #[test]
    fn a_tint_keeps_the_shape() {
        let (image, template) = glyph::image(Glyph::Ok, true);
        assert!(template);
        let tinted = tint(image.rgba(), GREY);
        assert_eq!(tinted.len(), image.rgba().len());
        for (new, old) in tinted.chunks(4).zip(image.rgba().chunks(4)) {
            assert_eq!(new, [0x80, 0x80, 0x80, old[3]]);
        }
    }

    #[test]
    fn glyphs_have_contrast_on_known_bars() {
        // Windows 10 and 11, dark and light; KDE Breeze, GNOME, Ubuntu,
        // Cinnamon, Xfce and Adwaita bars on Linux.
        let windows_dark = [(0x10, 0x10, 0x10), (0x1C, 0x1C, 0x1C), (0x20, 0x20, 0x20)];
        let windows_light = [(0xEE, 0xEE, 0xEE), (0xF3, 0xF3, 0xF3), (0xE4, 0xE4, 0xE4)];
        let linux = [
            (0x31, 0x36, 0x3B),
            (0x2A, 0x2E, 0x32),
            (0xEF, 0xF0, 0xF1),
            (0x00, 0x00, 0x00),
            (0x13, 0x13, 0x13),
            (0x1D, 0x1D, 0x1D),
            (0x2F, 0x2F, 0x2F),
            (0xF6, 0xF5, 0xF4),
            (0xFF, 0xFF, 0xFF),
        ];
        let check = |colour: Rgb, bars: &[Rgb]| {
            for bar in bars {
                let c = contrast(colour, *bar);
                assert!(c >= 3.0, "{colour:?} on {bar:?}: {c:.2}");
            }
        };
        check(WHITE, &windows_dark);
        check(BLACK, &windows_light);
        check(GREY, &linux);
        for colour in [AMBER, RED] {
            check(colour, &windows_dark);
            check(colour, &windows_light);
            check(colour, &linux);
        }
    }
}
