//! Per-locale number and byte formatting (SPEC-0006 §3.3). Integer maths only,
//! so results are exact and boundaries testable. Disk: decimal units like
//! Finder, rounded down. Memory: binary units like Activity Monitor, labelled
//! GB/MB, rounded to nearest (decision D6).

use super::Locale;

const KB: u64 = 1_000;
const MB: u64 = KB * KB;
const GB: u64 = MB * KB;
const TB: u64 = GB * KB;
const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;

fn separator(locale: Locale) -> char {
    match locale {
        Locale::PtBr => ',',
        Locale::En => '.',
    }
}

/// `tenths` as "W,T" (pt-BR) or "W.T" (en).
fn one_decimal(tenths: u64, locale: Locale) -> String {
    format!("{}{}{}", tenths / 10, separator(locale), tenths % 10)
}

/// Free or available disk space, decimal units, rounded down.
pub fn format_disk(bytes: u64, locale: Locale) -> String {
    if bytes >= TB {
        format!("{} TB", one_decimal(bytes / (TB / 10), locale))
    } else if bytes >= 10 * GB {
        format!("{} GB", bytes / GB)
    } else if bytes >= GB {
        format!("{} GB", one_decimal(bytes / (GB / 10), locale))
    } else {
        format!("{} MB", bytes / MB)
    }
}

/// Per-app memory, binary units labelled GB/MB, rounded to nearest. A value
/// that rounds to 1000 MB or more is shown in GB.
pub fn format_memory(bytes: u64, locale: Locale) -> String {
    let mib = (u128::from(bytes) + u128::from(MIB / 2)) / u128::from(MIB);
    if mib < 1000 {
        return format!("{mib} MB");
    }
    let tenths = (u128::from(bytes) * 10 + u128::from(GIB / 2)) / u128::from(GIB);
    let tenths = u64::try_from(tenths).unwrap_or(u64::MAX);
    format!("{} GB", one_decimal(tenths, locale))
}

/// CPU share, rounded and clamped to 0–100; NaN → 0%. Same in both locales.
pub fn format_percent(pct: f32) -> String {
    format!("{}%", percent_value(pct))
}

/// The number `format_percent` shows (also the mode C/D value, SPEC-0017).
pub fn percent_value(pct: f32) -> u8 {
    let value = if pct.is_nan() {
        0.0
    } else {
        pct.clamp(0.0, 100.0).round()
    };
    // Clamped to 0..=100 first, so the cast cannot truncate.
    value as u8
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    const PT: Locale = Locale::PtBr;
    const EN: Locale = Locale::En;

    /// SPEC-0006 AC-6 cases, shared with `src/lib/format.ts` (SPEC-0009 AC-4).
    fn vectors(name: &str) -> Vec<Value> {
        let all: Value =
            serde_json::from_str(include_str!("../../../src/lib/format-vectors.json")).unwrap();
        all[name].as_array().expect(name).clone()
    }

    fn byte_cases(name: &str) -> Vec<(u64, String, String)> {
        let cases: Vec<_> = vectors(name)
            .iter()
            .map(|c| {
                (
                    c[0].as_u64().expect("integer bytes"),
                    c[1].as_str().unwrap().to_owned(),
                    c[2].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        assert!(cases.len() >= 5, "{name}: too few vectors");
        cases
    }

    #[test]
    fn disk_table() {
        for (bytes, pt, en) in byte_cases("disk") {
            assert_eq!(format_disk(bytes, PT), pt, "{bytes} pt-BR");
            assert_eq!(format_disk(bytes, EN), en, "{bytes} en");
        }
    }

    #[test]
    fn memory_table() {
        for (bytes, pt, en) in byte_cases("memory") {
            assert_eq!(format_memory(bytes, PT), pt, "{bytes} pt-BR");
            assert_eq!(format_memory(bytes, EN), en, "{bytes} en");
        }
    }

    #[test]
    fn memory_does_not_overflow() {
        assert!(format_memory(u64::MAX, EN).ends_with(" GB"));
    }

    #[test]
    fn percent_table() {
        let cases = vectors("percent");
        assert!(cases.iter().any(|c| c[0].is_null()), "a NaN case");
        for c in cases {
            // JSON has no NaN: null stands for it.
            let pct = c[0].as_f64().map_or(f32::NAN, |v| v as f32);
            assert_eq!(format_percent(pct), c[1].as_str().unwrap(), "{c}");
        }
    }
}
