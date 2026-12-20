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
    let value = if pct.is_nan() {
        0.0
    } else {
        pct.clamp(0.0, 100.0).round()
    };
    format!("{}%", value as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PT: Locale = Locale::PtBr;
    const EN: Locale = Locale::En;

    #[test]
    fn disk_table() {
        let cases: &[(u64, &str, &str)] = &[
            (0, "0 MB", "0 MB"),
            (999_999_999, "999 MB", "999 MB"),
            (GB, "1,0 GB", "1.0 GB"),
            (10 * GB - 1, "9,9 GB", "9.9 GB"),
            (10 * GB, "10 GB", "10 GB"),
            (25 * GB - 1, "24 GB", "24 GB"),
            (TB - 1, "999 GB", "999 GB"),
            (TB, "1,0 TB", "1.0 TB"),
            (1_300 * GB - 1, "1,2 TB", "1.2 TB"),
            (850 * MB, "850 MB", "850 MB"),
            (38 * GB + 900 * MB, "38 GB", "38 GB"),
        ];
        for &(bytes, pt, en) in cases {
            assert_eq!(format_disk(bytes, PT), pt, "{bytes} pt-BR");
            assert_eq!(format_disk(bytes, EN), en, "{bytes} en");
        }
    }

    #[test]
    fn memory_table() {
        let cases: &[(u64, &str, &str)] = &[
            (350 * MIB, "350 MB", "350 MB"),
            (999 * MIB + MIB * 4 / 10, "999 MB", "999 MB"),
            (999 * MIB + MIB * 6 / 10, "1,0 GB", "1.0 GB"),
            (61 * GIB / 10, "6,1 GB", "6.1 GB"),
            (16 * GIB, "16,0 GB", "16.0 GB"),
            (0, "0 MB", "0 MB"),
        ];
        for &(bytes, pt, en) in cases {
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
        assert_eq!(format_percent(11.5), "12%");
        assert_eq!(format_percent(-3.0), "0%");
        assert_eq!(format_percent(140.0), "100%");
        assert_eq!(format_percent(f32::NAN), "0%");
        assert_eq!(format_percent(0.4), "0%");
    }
}
