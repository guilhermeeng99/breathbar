//! Offscreen checks of the attributed title (SPEC-0017 §3.4, code review
//! fix): every character carries a foreground colour, so the uncoloured parts
//! of a mixed D title follow the appearance instead of drawing black.

use std::cell::Cell;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColor, NSColorSpace,
    NSForegroundColorAttributeName,
};
use objc2_foundation::NSMutableAttributedString;

use super::attributed;
use crate::tray::metric::{Title, TitleRun, Tone};

/// A D title with only the memory segment strained (the AC-9 mixed case).
fn mixed() -> Title {
    let text = "CPU 8% · Mem 72% · Disk 20 GB".to_string();
    let start = "CPU 8% · ".encode_utf16().count();
    Title {
        text,
        runs: vec![TitleRun {
            start,
            len: "Mem 72%".encode_utf16().count(),
            tone: Tone::Strained,
        }],
    }
}

fn colour_at(text: &NSMutableAttributedString, i: usize) -> Option<Retained<NSColor>> {
    // SAFETY: an AppKit `extern` key; `i` is inside the string; a null range
    // pointer is allowed.
    let value = unsafe {
        text.attribute_atIndex_effectiveRange(
            NSForegroundColorAttributeName,
            i,
            std::ptr::null_mut(),
        )
    }?;
    value.downcast::<NSColor>().ok()
}

/// `colour` resolved to sRGB components under the named appearance.
fn resolve(colour: &NSColor, dark: bool) -> (f64, f64, f64) {
    // SAFETY: immutable `extern` constants exported by AppKit.
    let name = unsafe {
        if dark {
            NSAppearanceNameDarkAqua
        } else {
            NSAppearanceNameAqua
        }
    };
    let appearance = NSAppearance::appearanceNamed(name).expect("system appearance");
    let out = Cell::new((0.0, 0.0, 0.0));
    let block = RcBlock::new(|| {
        let c = colour
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB conversion");
        out.set((c.redComponent(), c.greenComponent(), c.blueComponent()));
    });
    appearance.performAsCurrentDrawingAppearance(&block);
    out.get()
}

fn luminance((r, g, b): (f64, f64, f64)) -> f64 {
    let lin = |v: f64| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

#[test]
fn every_character_of_a_mixed_title_has_a_colour() {
    let title = mixed();
    let text = attributed(&title, None);
    let run = title.runs[0];
    for i in 0..title.text.encode_utf16().count() {
        let colour = colour_at(&text, i).unwrap_or_else(|| panic!("no colour at {i}"));
        let in_run = (run.start..run.start + run.len).contains(&i);
        assert_eq!(
            *colour == *NSColor::controlTextColor(),
            !in_run,
            "index {i}: base colour outside the run only"
        );
    }
}

#[test]
fn uncoloured_parts_stay_readable_under_dark_aqua() {
    let title = mixed();
    let text = attributed(&title, None);
    // The ' · ' separator after "CPU 8%" and the OK CPU segment.
    for i in [0, "CPU 8% ".encode_utf16().count()] {
        let colour = colour_at(&text, i).expect("colour");
        // Against a near-black dark menu bar (luminance ~0): WCAG 4.5:1 needs
        // the text at luminance >= 0.175.
        let dark = luminance(resolve(&colour, true));
        assert!((dark + 0.05) / 0.05 >= 4.5, "index {i}: dark {dark}");
        // And it is still dark text on a light bar.
        let light = luminance(resolve(&colour, false));
        assert!((1.05) / (light + 0.05) >= 4.5, "index {i}: light {light}");
    }
}
