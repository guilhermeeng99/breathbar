//! AC-1, AC-2, AC-3: catalogs, lookup, placeholders and `pick_locale`.

use super::*;

#[test]
fn embedded_catalogs_parse() {
    let catalog = Catalog::embedded();
    assert_eq!(catalog.t(Locale::En, "panel.quit", &[]), "Quit Breathbar");
    assert_eq!(
        catalog.t(Locale::PtBr, "panel.quit", &[]),
        "Sair do Breathbar"
    );
}

#[test]
fn every_tray_key_resolves_in_both_locales() {
    let catalog = Catalog::from_json(
        include_str!("../../../locales/pt-BR.json"),
        include_str!("../../../locales/en.json"),
    )
    .unwrap();
    for locale in [Locale::PtBr, Locale::En] {
        for key in crate::tray::view::KEYS
            .iter()
            .chain(crate::settings::KEYS)
            .chain(crate::notify::KEYS)
            .chain(&crate::tray::MENU_KEYS)
        {
            let text = catalog.t(locale, key, &[]);
            assert_ne!(&text, key, "{key} missing in {locale:?}");
        }
    }
    assert_eq!(catalog.missing_logged(), 0);
}

/// SPEC-0031 AC-10: every cause of every system, in the texts of this one.
#[test]
fn every_cause_has_a_text_in_both_locales() {
    use crate::health::causes::{Cause, CauseId};
    use crate::health::{Certainty, Culprit, CulpritKey};
    let catalog = Catalog::from_json(
        include_str!("../../../locales/pt-BR.json"),
        include_str!("../../../locales/en.json"),
    )
    .unwrap();
    let ids = [
        CauseId::Spotlight,
        CauseId::Photos,
        CauseId::ICloud,
        CauseId::TimeMachine,
        CauseId::MacosUpdate,
        CauseId::SearchIndex,
        CauseId::Antivirus,
        CauseId::SystemUpdate,
        CauseId::Maintenance,
        CauseId::CloudSync,
        CauseId::Backup,
    ];
    let mut texts = std::collections::HashSet::new();
    for locale in [Locale::PtBr, Locale::En] {
        for id in ids {
            for certainty in [Certainty::Measured, Certainty::Probable] {
                let culprit = Culprit {
                    key: CulpritKey::System,
                    name: String::new(),
                    memory_bytes: 0,
                    cpu_pct: 0.0,
                    cause: Some(Cause { id, certainty }),
                };
                let text = names::display_name(&culprit, locale, &catalog);
                assert!(!text.contains("cause."), "{id:?} in {locale:?}: {text}");
                assert!(texts.insert(format!("{locale:?} {text}")), "{id:?} twice");
            }
        }
    }
    assert_eq!(catalog.missing_logged(), 0);
}

/// SPEC-0030 AC-4: a system's own text wins there, and only there.
#[test]
fn a_system_uses_its_own_text_then_the_base_one() {
    let json = r#"{"a":"base","b":"both","windows":{"a":"win"},"linux":{"a":"lin"}}"#;
    let catalog = Catalog::from_json(json, json).unwrap();
    for locale in [Locale::PtBr, Locale::En] {
        let text = |os, key| catalog.text(os, locale, key).map(String::as_str);
        assert_eq!(text(None, "a"), Some("base"));
        assert_eq!(text(Some("windows"), "a"), Some("win"));
        assert_eq!(text(Some("linux"), "a"), Some("lin"));
        for os in [None, Some("windows"), Some("linux")] {
            assert_eq!(text(os, "b"), Some("both"));
            assert_eq!(text(os, "c"), None);
        }
    }
    #[cfg(target_os = "macos")]
    assert_eq!(OS_TEXTS, None);
}

#[test]
fn malformed_catalogs_are_errors() {
    let good = r#"{"a":"b"}"#;
    assert!(matches!(
        Catalog::from_json("{not json", good),
        Err(CatalogError::Json(_))
    ));
    assert!(matches!(
        Catalog::from_json(good, r#"{"a":{"n":1}}"#),
        Err(CatalogError::NotAString(k)) if k == "a.n"
    ));
    assert!(matches!(
        Catalog::from_json("[]", good),
        Err(CatalogError::NotAnObject)
    ));
}

#[test]
fn pick_locale_matches_the_ts_cases() {
    let cases: &[(&[&str], Locale)] = &[
        (&["pt-BR"], Locale::PtBr),
        (&["pt-PT"], Locale::PtBr),
        (&["pt"], Locale::PtBr),
        (&["PT-br", "en"], Locale::PtBr),
        (&["en-US", "pt-BR"], Locale::En),
        (&["fr"], Locale::En),
        (&["ptx"], Locale::En),
        (&[], Locale::En),
    ];
    for (languages, expected) in cases {
        assert_eq!(pick_locale(languages), *expected, "{languages:?}");
    }
}

#[test]
fn locale_serialises_like_the_ts_type() {
    assert_eq!(serde_json::to_string(&Locale::PtBr).unwrap(), r#""pt-BR""#);
    assert_eq!(serde_json::to_string(&Locale::En).unwrap(), r#""en""#);
}

#[test]
fn missing_key_returns_the_key_and_logs_once() {
    let catalog = Catalog::from_json(r#"{"g":{"k":"v"}}"#, r#"{"g":{"k":"v"}}"#).unwrap();
    assert_eq!(
        catalog.t(Locale::En, "does.not.exist", &[]),
        "does.not.exist"
    );
    assert_eq!(
        catalog.t(Locale::En, "does.not.exist", &[]),
        "does.not.exist"
    );
    assert_eq!(catalog.missing_logged(), 1);
    // A group is missing too; the other locale is a separate pair.
    assert_eq!(catalog.t(Locale::En, "g", &[]), "g");
    assert_eq!(catalog.t(Locale::PtBr, "g", &[]), "g");
    assert_eq!(catalog.missing_logged(), 3);
    assert_eq!(catalog.t(Locale::En, "g.k", &[]), "v");
    assert_eq!(catalog.missing_logged(), 3);
}

#[test]
fn translator_interpolates() {
    let catalog = Catalog::from_json(
        r#"{"greet":"Oi {name}"}"#,
        r#"{"greet":"Hi {name}, {count} apps"}"#,
    )
    .unwrap();
    assert_eq!(
        catalog.t(Locale::En, "greet", &[("name", "Ana"), ("count", "2")]),
        "Hi Ana, 2 apps"
    );
}

#[test]
fn interpolate_ts_vectors() {
    assert_eq!(
        interpolate(
            "{app} uses {size} ({app})",
            &[("app", "Chrome"), ("size", "6,1 GB")]
        ),
        "Chrome uses 6,1 GB (Chrome)"
    );
    assert_eq!(
        interpolate("{count} apps, {missing}", &[("count", "3")]),
        "3 apps, {missing}"
    );
    assert_eq!(interpolate("{toString}", &[]), "{toString}");
    assert_eq!(interpolate("no vars", &[]), "no vars");
}

#[test]
fn interpolate_edge_cases() {
    assert_eq!(interpolate("{", &[]), "{");
    assert_eq!(interpolate("{}", &[("", "x")]), "{}");
    assert_eq!(interpolate("{a b}", &[("a", "x")]), "{a b}");
    assert_eq!(interpolate("{{a}}", &[("a", "x")]), "{x}");
    assert_eq!(interpolate("é {a}!", &[("a", "ç")]), "é ç!");
    assert_eq!(interpolate("{a", &[("a", "x")]), "{a");
}

/// UX spec §6: no technical words in tray strings (mode D's compact text is
/// the exception).
#[test]
fn tray_strings_avoid_technical_words() {
    fn walk(prefix: &str, v: &serde_json::Value, out: &mut Vec<(String, String)>) {
        match v {
            serde_json::Value::Object(m) => {
                for (k, v) in m {
                    walk(&format!("{prefix}.{k}"), v, out);
                }
            }
            serde_json::Value::String(s) => out.push((prefix.to_string(), s.clone())),
            _ => {}
        }
    }
    for (name, src) in [
        ("pt-BR", include_str!("../../../locales/pt-BR.json")),
        ("en", include_str!("../../../locales/en.json")),
    ] {
        let root: serde_json::Value = serde_json::from_str(src).unwrap();
        let mut strings = Vec::new();
        walk("tray", &root["tray"], &mut strings);
        assert!(!strings.is_empty(), "{name}: no tray strings");
        // The texts of the other systems follow the same rule.
        for os in ["windows", "linux"] {
            walk("tray", &root[os]["tray"], &mut strings);
        }
        for (key, text) in strings {
            // Mode D's "CPU"/"Mem" are technical on purpose: it is the opt-in
            // power-user mode (SPEC-0017 §3.7, UX §1).
            if key.starts_with("tray.compact.") {
                continue;
            }
            // Drop `{placeholder}` names: only the visible words count.
            let visible: String = text
                .split('{')
                .enumerate()
                .map(|(i, part)| {
                    if i == 0 {
                        part
                    } else {
                        part.split_once('}').map_or(part, |(_, rest)| rest)
                    }
                })
                .collect();
            for word in visible.split(|c: char| !c.is_alphanumeric()) {
                let lower = word.to_lowercase();
                assert!(
                    !["swap", "ram", "cpu", "purgeable"].contains(&lower.as_str()),
                    "{name} {key}: technical word {word:?} in {text:?}"
                );
            }
        }
    }
}

/// Decision D6: vision principle 4 must agree with UX spec §3.3/§6 (memory in
/// binary Activity Monitor units, disk in decimal like Finder).
#[test]
fn vision_units_match_d6() {
    let vision = include_str!("../../../docs/product/vision.md");
    let line: String = vision
        .split("4. **Human units.**")
        .nth(1)
        .expect("principle 4 present")
        .split("5. **")
        .next()
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(line.contains("Disk in decimal GB"), "{line}");
    assert!(
        line.contains("memory in Activity Monitor units (binary"),
        "{line}"
    );
}

/// SPEC-0013 §3.4: the effective locale changes at runtime.
#[test]
fn i18n_current_follows_set_current() {
    let i18n = I18n::new(Locale::PtBr);
    assert_eq!(i18n.current(), Locale::PtBr);
    i18n.set_current(Locale::En);
    assert_eq!(i18n.current(), Locale::En);
}
