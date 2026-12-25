//! PURE: the languages of a Linux session from its locale variables
//! (SPEC-0030 §3.5).

/// Most preferred first, as `pt-BR`. The locale is the first non-empty of
/// `LC_ALL`, `LC_MESSAGES` and `LANG`; `LANGUAGE` holds what comes before it.
/// Empty for the plain locales `C` and `POSIX`: programs then speak English.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn languages_from_env(get: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| get(name).filter(|v| !v.is_empty()))
        .map(|v| tag(&v))
        .filter(|tag| !matches!(tag.as_str(), "" | "C" | "POSIX"));
    let Some(locale) = locale else {
        return Vec::new();
    };
    let list = get("LANGUAGE").unwrap_or_default();
    list.split(':')
        .map(tag)
        .filter(|tag| !tag.is_empty())
        .chain([locale])
        .collect()
}

/// `pt_BR.UTF-8@euro` → `pt-BR`.
fn tag(entry: &str) -> String {
    let end = entry.find(['.', '@']).unwrap_or(entry.len());
    entry[..end].replace('_', "-")
}

#[cfg(test)]
mod tests {
    use super::super::{Locale, pick_locale};
    use super::languages_from_env;

    fn languages(vars: &[(&str, &str)]) -> Vec<String> {
        languages_from_env(|name| {
            let found = vars.iter().find(|(n, _)| *n == name);
            found.map(|(_, value)| (*value).to_owned())
        })
    }

    /// AC-9.
    #[test]
    fn languages_from_env_cases() {
        type Case = (
            &'static [(&'static str, &'static str)],
            &'static [&'static str],
        );
        let cases: &[Case] = &[
            (&[("LANG", "pt_BR.UTF-8")], &["pt-BR"]),
            (
                &[
                    ("LANG", "en_US.UTF-8"),
                    ("LC_MESSAGES", "de_DE"),
                    ("LC_ALL", "fr_FR@euro"),
                ],
                &["fr-FR"],
            ),
            (
                &[("LANG", "en_US.UTF-8"), ("LC_MESSAGES", "de_DE.UTF-8")],
                &["de-DE"],
            ),
            // An empty variable counts as not set.
            (&[("LC_ALL", ""), ("LANG", "pt_BR")], &["pt-BR"]),
            (
                &[("LANG", "en_US.UTF-8"), ("LANGUAGE", "pt_BR:pt:en")],
                &["pt-BR", "pt", "en", "en-US"],
            ),
            (&[("LANG", "pt_BR"), ("LANGUAGE", "::")], &["pt-BR"]),
            // The plain locales switch every translation off.
            (&[("LANG", "C"), ("LANGUAGE", "pt_BR")], &[]),
            (&[("LANG", "C.UTF-8")], &[]),
            (&[("LC_ALL", "POSIX"), ("LANG", "pt_BR.UTF-8")], &[]),
            (&[("LANGUAGE", "pt_BR")], &[]),
            (&[], &[]),
        ];
        for (vars, want) in cases {
            assert_eq!(languages(vars), *want, "{vars:?}");
        }
    }

    #[test]
    fn the_first_language_picks_the_locale() {
        let pick = |vars| pick_locale(&languages(vars));
        assert_eq!(pick(&[("LANG", "pt_BR.UTF-8")]), Locale::PtBr);
        assert_eq!(pick(&[("LANG", "pt_PT")]), Locale::PtBr);
        let both = [("LANG", "en_US.UTF-8"), ("LANGUAGE", "pt_BR:en")];
        assert_eq!(pick(&both), Locale::PtBr);
        assert_eq!(pick(&[("LANG", "C.UTF-8")]), Locale::En);
        assert_eq!(pick(&[]), Locale::En);
    }
}
