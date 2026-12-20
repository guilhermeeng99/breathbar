//! AppKit side of the C and D titles (SPEC-0017 §3.4): the monospaced-digit
//! font set once on the status button, appearance-aware colours, and the
//! attributed title. Main thread only.
//!
//! The attributed title relies on tray-icon not rewriting the title on its
//! own: in 0.27.0 it does so only in `set_title` (which `apply` calls first)
//! and when `set_visible(true)` re-creates the item, which Breathbar never
//! calls. A tray-icon bump must re-check both.

use std::cell::OnceCell;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSButton, NSColor, NSFont,
    NSFontAttributeName, NSFontWeightRegular, NSForegroundColorAttributeName,
};
use objc2_foundation::{NSArray, NSMutableAttributedString, NSRange, NSString};

use super::metric::{Title, Tone};
use super::palette::{Rgb, title_colours};

/// The status button's font: the system font at its usual size (13 pt) with
/// tabular digits, so `8%` and `42%` take the same width per digit.
pub fn set_font(button: &NSButton) {
    // SAFETY: an immutable `extern` constant exported by AppKit.
    let regular = unsafe { NSFontWeightRegular };
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(NSFont::systemFontSize(), regular);
    button.setFont(Some(&font));
}

/// Applies the colour runs of `title` over the plain title already set by
/// `tray.set_title` (same characters and font, so the same width).
pub fn set_attributed_title(button: &NSButton, title: &Title) {
    let text = attributed(title, button.font().as_deref());
    button.setAttributedTitle(&text);
}

/// The attributed title: `font` and the normal text colour over the whole
/// string, then each run's tone colour on top. Without the base colour the
/// uncoloured characters (D's OK segments and separators) would draw in
/// NSAttributedString's default black, unreadable on a dark menu bar.
fn attributed(title: &Title, font: Option<&NSFont>) -> Retained<NSMutableAttributedString> {
    let text = NSMutableAttributedString::from_nsstring(&NSString::from_str(&title.text));
    let whole = NSRange::new(0, title.text.encode_utf16().count());
    let base = NSColor::controlTextColor();
    // SAFETY: the keys are AppKit's `extern` constants; the values have the
    // types those keys expect (`NSFont`, `NSColor`), and every range lies
    // inside the string (offsets are UTF-16 units of `title.text`).
    unsafe {
        if let Some(font) = font {
            let value: &AnyObject = font;
            text.addAttribute_value_range(NSFontAttributeName, value, whole);
        }
        let value: &AnyObject = &base;
        text.addAttribute_value_range(NSForegroundColorAttributeName, value, whole);
        for run in &title.runs {
            let colour = colour(run.tone);
            let value: &AnyObject = &colour;
            let range = NSRange::new(run.start, run.len);
            text.addAttribute_value_range(NSForegroundColorAttributeName, value, range);
        }
    }
    text
}

thread_local! {
    /// One dynamic colour per tone, made once on the main thread.
    static STRAINED: OnceCell<Retained<NSColor>> = const { OnceCell::new() };
    static CRITICAL: OnceCell<Retained<NSColor>> = const { OnceCell::new() };
}

fn colour(tone: Tone) -> Retained<NSColor> {
    let cell = match tone {
        Tone::Strained => &STRAINED,
        Tone::Critical => &CRITICAL,
    };
    cell.with(|c| c.get_or_init(|| dynamic(tone)).clone())
}

fn srgb((r, g, b): Rgb) -> Retained<NSColor> {
    let c = |v: u8| f64::from(v) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(c(r), c(g), c(b), 1.0)
}

/// A colour that is `light` on an Aqua-like bar and `dark` on a DarkAqua-like
/// one (vibrant and high-contrast variants match the nearest of the two).
fn dynamic(tone: Tone) -> Retained<NSColor> {
    let (light, dark) = title_colours(tone);
    // Leaked on purpose: the provider returns these pointers to AppKit at +0,
    // so the colours must live for the whole run and are never freed.
    let leak = |c: Retained<NSColor>| NonNull::new(Retained::into_raw(c)).expect("non-null");
    let (light, dark) = (leak(srgb(light)), leak(srgb(dark)));
    let provider = RcBlock::new(
        move |appearance: NonNull<NSAppearance>| -> NonNull<NSColor> {
            // SAFETY: AppKit passes a valid appearance for the duration of the call.
            let appearance = unsafe { appearance.as_ref() };
            // SAFETY: immutable `extern` constants exported by AppKit.
            let names = unsafe { [NSAppearanceNameAqua, NSAppearanceNameDarkAqua] };
            let best = appearance.bestMatchFromAppearancesWithNames(&NSArray::from_slice(&names));
            // SAFETY: as above.
            let is_dark = best.is_some_and(|n| *n == *unsafe { NSAppearanceNameDarkAqua });
            if is_dark { dark } else { light }
        },
    );
    // SAFETY: the block has the signature AppKit expects and returns a
    // pointer to a colour that is never freed (leaked above).
    unsafe { NSColor::colorWithName_dynamicProvider(None, &provider) }
}

#[cfg(test)]
#[path = "title_style_tests.rs"]
mod tests;
