//! Status item colours (PURE): the glyph palette (SPEC-0006 §3.8) and the
//! title text colours of modes C and D (SPEC-0017 §3.4), with their WCAG
//! contrast tests. `title_style.rs` turns the title colours into `NSColor`s.

use super::metric::Tone;

pub type Rgb = (u8, u8, u8);

/// Amber of the Under strain glyphs: ≥ 3:1 against light and dark menu bars.
#[cfg(test)]
pub const AMBER: Rgb = (0xC2, 0x6A, 0x00);
/// Red of the Critical glyphs: ≥ 3:1 against light and dark menu bars.
#[cfg(test)]
pub const RED: Rgb = (0xE5, 0x48, 0x4D);

/// Title text colours, `(light bar, dark bar)`. Text needs 4.5:1 (WCAG
/// 1.4.3), which no single colour reaches on both bars, so the colour follows
/// the bar's appearance.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const fn title_colours(tone: Tone) -> (Rgb, Rgb) {
    match tone {
        Tone::Strained => ((0x8F, 0x4E, 0x00), (0xFF, 0xB3, 0x40)),
        Tone::Critical => ((0xB3, 0x26, 0x1E), (0xFF, 0x8F, 0x8A)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reference bars: macOS light and dark menu bar backgrounds.
    const LIGHT_BAR: Rgb = (0xEC, 0xEC, 0xEC);
    const DARK_BAR: Rgb = (0x33, 0x33, 0x33);

    fn luminance((r, g, b): Rgb) -> f64 {
        let lin = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    }

    fn contrast(a: Rgb, b: Rgb) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn glyph_colours_have_three_to_one_on_light_and_dark_bars() {
        for colour in [AMBER, RED] {
            for bar in [LIGHT_BAR, DARK_BAR] {
                let c = contrast(colour, bar);
                assert!(c >= 3.0, "{colour:?} on {bar:?}: {c:.2}");
            }
        }
    }

    /// SPEC-0017 AC-4.
    #[test]
    fn title_colours_have_four_and_a_half_to_one_on_their_bar() {
        for tone in [Tone::Strained, Tone::Critical] {
            let (light, dark) = title_colours(tone);
            let on_light = contrast(light, LIGHT_BAR);
            let on_dark = contrast(dark, DARK_BAR);
            assert!(on_light >= 4.5, "{tone:?} light: {on_light:.2}");
            assert!(on_dark >= 4.5, "{tone:?} dark: {on_dark:.2}");
        }
        // The spec's measured ratios, to two decimals.
        let (s_light, s_dark) = title_colours(Tone::Strained);
        assert_eq!(format!("{:.2}", contrast(s_light, LIGHT_BAR)), "5.46");
        assert_eq!(format!("{:.2}", contrast(s_dark, DARK_BAR)), "7.08");
    }

    #[test]
    fn no_single_colour_would_do() {
        // The glyph colours fall short of 4.5:1 on at least one bar, which is
        // why the title colours are per appearance.
        for colour in [AMBER, RED] {
            let worst = contrast(colour, LIGHT_BAR).min(contrast(colour, DARK_BAR));
            assert!(worst < 4.5, "{colour:?}: {worst:.2}");
        }
    }
}
