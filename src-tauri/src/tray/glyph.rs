//! The six status item images (SPEC-0006 §3.8, FR-2, NFR-5). Sources:
//! `icons/source/tray/*.svg`, rendered to 44×44 RGBA PNGs with
//! `bun tauri icon <svg> --png 44`. Placeholders until owner question Q2.
//! Colours and their contrast test: `palette.rs` (SPEC-0017).

use tauri::image::Image;

use super::view::Glyph;

const OK: Image<'static> = tauri::include_image!("icons/tray/tray-template.png");
const OK_DISK: Image<'static> = tauri::include_image!("icons/tray/tray-template-disk.png");
const STRAINED: Image<'static> = tauri::include_image!("icons/tray/tray-strained.png");
const STRAINED_DISK: Image<'static> = tauri::include_image!("icons/tray/tray-strained-disk.png");
const CRITICAL: Image<'static> = tauri::include_image!("icons/tray/tray-critical.png");
const CRITICAL_DISK: Image<'static> = tauri::include_image!("icons/tray/tray-critical-disk.png");

/// The image for a glyph and badge, and whether it is a template image.
pub fn image(glyph: Glyph, disk_badge: bool) -> (Image<'static>, bool) {
    match (glyph, disk_badge) {
        (Glyph::Ok, false) => (OK, true),
        (Glyph::Ok, true) => (OK_DISK, true),
        (Glyph::Strained, false) => (STRAINED, false),
        (Glyph::Strained, true) => (STRAINED_DISK, false),
        (Glyph::Critical, false) => (CRITICAL, false),
        (Glyph::Critical, true) => (CRITICAL_DISK, false),
    }
}

/// `BREATHBAR_GLYPH_PREVIEW` values (debug builds, §3.10).
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub fn parse_preview(value: &str) -> Option<(Glyph, bool)> {
    Some(match value {
        "ok" => (Glyph::Ok, false),
        "ok-disk" => (Glyph::Ok, true),
        "strained" => (Glyph::Strained, false),
        "strained-disk" => (Glyph::Strained, true),
        "critical" => (Glyph::Critical, false),
        "critical-disk" => (Glyph::Critical, true),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tray::palette::{AMBER, RED, Rgb};

    fn hex((r, g, b): (u8, u8, u8)) -> String {
        format!("#{r:02X}{g:02X}{b:02X}")
    }

    fn colours_in(svg: &str) -> Vec<String> {
        svg.match_indices('#')
            .filter_map(|(i, _)| {
                let digits: String = svg[i + 1..]
                    .chars()
                    .take_while(char::is_ascii_hexdigit)
                    .collect();
                matches!(digits.len(), 3 | 6).then(|| format!("#{}", digits.to_ascii_uppercase()))
            })
            .collect()
    }

    #[test]
    fn svgs_use_only_the_palette() {
        // Black and white appear only in template glyphs and in the badge gap masks.
        let neutral = ["#000", "#000000", "#FFFFFF"];
        let svgs: [(&str, Option<Rgb>); 6] = [
            (
                include_str!("../../icons/source/tray/tray-template.svg"),
                None,
            ),
            (
                include_str!("../../icons/source/tray/tray-template-disk.svg"),
                None,
            ),
            (
                include_str!("../../icons/source/tray/tray-strained.svg"),
                Some(AMBER),
            ),
            (
                include_str!("../../icons/source/tray/tray-strained-disk.svg"),
                Some(AMBER),
            ),
            (
                include_str!("../../icons/source/tray/tray-critical.svg"),
                Some(RED),
            ),
            (
                include_str!("../../icons/source/tray/tray-critical-disk.svg"),
                Some(RED),
            ),
        ];
        for (svg, colour) in svgs {
            let found = colours_in(svg);
            assert!(!found.is_empty());
            for c in &found {
                let ok = neutral.contains(&c.as_str()) || colour.is_some_and(|k| *c == hex(k));
                assert!(ok, "unexpected colour {c}");
            }
            if let Some(k) = colour {
                assert!(found.contains(&hex(k)), "missing {}", hex(k));
            }
        }
    }

    fn opaque_mask(image: &Image<'_>) -> Vec<bool> {
        image
            .rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|px| px[3] > 128)
            .collect()
    }

    #[test]
    fn assets_are_44_px_rgba() {
        for glyph in [Glyph::Ok, Glyph::Strained, Glyph::Critical] {
            for badge in [false, true] {
                let (img, _) = image(glyph, badge);
                assert_eq!((img.width(), img.height()), (44, 44), "{glyph:?} {badge}");
                assert_eq!(img.rgba().len(), 44 * 44 * 4);
            }
        }
    }

    #[test]
    fn level_shapes_differ_without_colour() {
        let masks: Vec<Vec<bool>> = [Glyph::Ok, Glyph::Strained, Glyph::Critical]
            .iter()
            .map(|g| opaque_mask(&image(*g, false).0))
            .collect();
        for i in 0..3 {
            for j in i + 1..3 {
                let differ = masks[i]
                    .iter()
                    .zip(&masks[j])
                    .filter(|(a, b)| a != b)
                    .count();
                assert!(differ >= 40, "glyphs {i} and {j} differ in {differ} px");
            }
        }
    }

    #[test]
    fn template_flag_and_preview_values() {
        assert!(image(Glyph::Ok, true).1);
        assert!(!image(Glyph::Strained, false).1);
        assert!(!image(Glyph::Critical, true).1);
        assert_eq!(
            parse_preview("strained-disk"),
            Some((Glyph::Strained, true))
        );
        assert_eq!(parse_preview("ok"), Some((Glyph::Ok, false)));
        assert_eq!(parse_preview("Critical"), None);
    }
}
