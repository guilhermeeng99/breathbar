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
        for key in crate::tray::view::KEYS {
            let text = catalog.t(locale, key, &[]);
            assert_ne!(&text, key, "{key} missing in {locale:?}");
        }
    }
    assert_eq!(catalog.missing_logged(), 0);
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
