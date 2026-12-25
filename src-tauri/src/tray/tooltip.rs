//! PURE: the tooltip as each system can show it (SPEC-0033 §3.2). The text
//! itself comes from `view`.

/// Shortens the text for Windows, whose field holds 127 UTF-16 units.
// SPEC-0033 fills this. Until then the text stays as it is.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn fit_tooltip(text: &str, _max_utf16: usize) -> String {
    text.to_owned()
}

/// Title and description for Linux: the first line, then the rest.
// SPEC-0033 fills this: also the characters that KDE reads as rich text.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn split_tooltip(text: &str) -> (String, String) {
    match text.split_once('\n') {
        Some((first, rest)) => (first.to_owned(), rest.to_owned()),
        None => (text.to_owned(), String::new()),
    }
}
