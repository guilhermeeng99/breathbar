//! PURE: the tooltip as each system can show it (SPEC-0033 §3.2). The text
//! itself comes from `view`, with the verdict on its first line.

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The start of `line` in at most `max` units, ending in "…". Cut between
/// characters, never inside a surrogate pair.
fn cut(line: &str, max: usize) -> String {
    let mut room = max.saturating_sub(1);
    let start: String = line
        .chars()
        .take_while(|c| {
            let fits = c.len_utf16() <= room;
            room = room.saturating_sub(c.len_utf16());
            fits
        })
        .collect();
    format!("{}…", start.trim_end())
}

/// Shortens the text for Windows, whose field holds `max_utf16` units: first
/// without the last line, which only says "click", then with a shorter longest
/// line. The verdict stays first.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn fit_tooltip(text: &str, max_utf16: usize) -> String {
    if units(text) <= max_utf16 {
        return text.to_owned();
    }
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    if lines.len() > 2 {
        lines.pop();
    }
    // Each turn makes the longest line shorter; one turn is enough for our texts.
    loop {
        let total = lines.iter().map(|l| units(l) + 1).sum::<usize>() - 1;
        let Some(longest) = lines.iter_mut().max_by_key(|l| units(l)) else {
            return String::new();
        };
        if total <= max_utf16 {
            return lines.join("\n");
        }
        let len = units(longest);
        if len <= 1 {
            return cut(&lines.join("\n"), max_utf16);
        }
        *longest = cut(longest, (len + max_utf16).saturating_sub(total).max(1));
    }
}

/// Title and description for Linux: the first line, then the rest. KDE can read
/// a description as rich text, and app names are not ours, so the two
/// characters of a tag become others that look alike.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn split_tooltip(text: &str) -> (String, String) {
    let text = text.replace('<', "‹").replace('>', "›");
    match text.split_once('\n') {
        Some((first, rest)) => (first.to_owned(), rest.to_owned()),
        None => (text, String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Catalog, Locale};

    const MAX: usize = 127;

    /// Every tooltip that `view` can build has these lines: heading, reason
    /// with an app's name, disk, "click".
    fn tooltips(app: &str) -> Vec<(String, String)> {
        let c = Catalog::embedded();
        let mut out = Vec::new();
        for locale in [Locale::En, Locale::PtBr] {
            for level in ["ok", "strained", "critical"] {
                let level = c.t(locale, &format!("tray.level.{level}"), &[]);
                let heading = c.t(locale, "tray.tooltip.heading", &[("verdict", &level)]);
                let vars = [
                    ("app", app),
                    ("size", "12,3 GB"),
                    ("cpu", "100%"),
                    ("free", "123,4 GB"),
                    ("days", "12"),
                ];
                for reason in [
                    "tray.tooltip.okLine",
                    "tray.reason.memoryTopApp",
                    "tray.reason.swappingTopApp",
                    "tray.reason.cpuBusyTopApp",
                    "tray.reason.runaway",
                    "tray.reason.hot",
                    "tray.reason.diskFull",
                ] {
                    let lines = [
                        heading.clone(),
                        c.t(locale, reason, &vars),
                        c.t(locale, "tray.tooltip.diskForecast", &vars),
                        c.t(locale, "tray.tooltip.click", &[]),
                    ];
                    out.push((heading.clone(), lines.join("\n")));
                }
            }
        }
        out
    }

    #[test]
    fn every_verdict_fits() {
        let mut cut_lines = 0;
        for app in [
            "Chrome",
            &"Nome comprido demais ".repeat(4),
            &"é".repeat(300),
        ] {
            for (heading, text) in tooltips(app) {
                assert!(!text.contains('{'), "a missing variable: {text}");
                let fitted = fit_tooltip(&text, MAX);
                assert!(units(&fitted) <= MAX, "{}: {fitted}", units(&fitted));
                assert_eq!(fitted.lines().next(), Some(heading.as_str()));
                assert!(fitted.lines().count() >= 3, "{fitted}");
                if units(&text) <= MAX {
                    assert_eq!(fitted, text);
                }
                cut_lines += usize::from(fitted.contains('…'));
            }
        }
        assert!(cut_lines > 0, "the long names were cut");
    }

    #[test]
    fn a_text_that_fits_stays() {
        let exact = "a".repeat(MAX);
        assert_eq!(fit_tooltip(&exact, MAX), exact);
        assert_eq!(fit_tooltip("Breathbar", MAX), "Breathbar");
        assert_eq!(fit_tooltip("", MAX), "");
    }

    #[test]
    fn the_last_line_goes_first() {
        let text = format!("verdict\n{}\n{}", "r".repeat(100), "click ".repeat(6));
        let fitted = fit_tooltip(&text, MAX);
        assert_eq!(fitted, format!("verdict\n{}", "r".repeat(100)));
        // Two lines: none of them is the "click" line.
        let two = fit_tooltip(&format!("verdict\n{}", "r".repeat(200)), MAX);
        assert_eq!(two, format!("verdict\n{}…", "r".repeat(MAX - 9)));
    }

    #[test]
    fn a_surrogate_pair_is_not_cut() {
        // Two units each: with an odd number of units left, one stays free.
        for (lead, whole) in [("", 59), ("x", 58)] {
            let text = format!("verdict\n{lead}{}", "😀".repeat(100));
            let fitted = fit_tooltip(&text, MAX);
            assert!(units(&fitted) <= MAX && units(&fitted) >= MAX - 1);
            assert!(fitted.ends_with("😀…"));
            assert_eq!(fitted.matches('😀').count(), whole);
        }
    }

    #[test]
    fn hopeless_texts_still_end() {
        for max in 0..6 {
            let fitted = fit_tooltip("aaaaaaaa\nbbbbbbbb\ncccccccc\ndddddddd", max);
            assert!(units(&fitted) <= max.max(1), "{max}: {fitted:?}");
        }
    }

    #[test]
    fn markup_is_removed() {
        let (title, rest) = split_tooltip("Pesado\n<img src=\"file:///x\"> & Cia\n10 GB");
        assert_eq!(title, "Pesado");
        assert_eq!(rest, "‹img src=\"file:///x\"› & Cia\n10 GB");
        assert_eq!(
            split_tooltip("<b>Breathbar"),
            ("‹b›Breathbar".to_owned(), String::new())
        );
    }
}
