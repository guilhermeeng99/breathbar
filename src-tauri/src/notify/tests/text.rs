//! AC-7: notification text in both locales (pt-BR = UX §7). The texts below are
//! those of macOS.

#[cfg(target_os = "macos")]
use super::*;
#[cfg(target_os = "macos")]
use crate::health::causes::{Culprit, CulpritKey};
use crate::i18n::{Catalog, Locale};
#[cfg(target_os = "macos")]
use crate::notify::Event;
#[cfg(target_os = "macos")]
use crate::notify::text::render;

const PT: Locale = Locale::PtBr;
const EN: Locale = Locale::En;

#[cfg(target_os = "macos")]
fn r(e: &Event, locale: Locale) -> (String, String) {
    render(e, locale, Catalog::embedded())
}

#[cfg(target_os = "macos")]
fn pair(a: &str, b: &str) -> (String, String) {
    (a.to_owned(), b.to_owned())
}

#[cfg(target_os = "macos")]
fn chrome() -> Culprit {
    Culprit {
        key: CulpritKey::App("bundle:/Applications/Google Chrome.app".into()),
        name: "Google Chrome".into(),
        memory_bytes: 6 * GB,
        cpu_pct: 0.0,
        cause: None,
    }
}

#[cfg(target_os = "macos")]
fn critical(kind: ReasonKind, dim: Dimension, value: Option<u64>, culprit: bool) -> Event {
    let mut reason = Reason::plain(kind, Severity::Critical, dim, W0);
    reason.value = value;
    if culprit {
        reason = reason.with_culprits(vec![chrome()]);
    }
    Event::Critical {
        reason: Some(reason),
    }
}

#[cfg(target_os = "macos")]
#[test]
fn storage_texts_with_and_without_a_value() {
    let low = Event::StorageLow {
        shown_free: 18_400_000_000,
    };
    assert_eq!(
        r(&low, PT),
        pair(
            "Disco quase cheio",
            "Restam 18 GB livres. Veja o que está ocupando espaço."
        )
    );
    assert_eq!(
        r(&low, EN),
        pair(
            "Disk almost full",
            "18 GB left. See what is taking up space."
        )
    );
    let full = Event::StorageCritical {
        shown_free: 6_000_000_000,
        by_real_free: false,
    };
    assert_eq!(
        r(&full, PT),
        pair(
            "Disco cheio",
            "Restam só 6,0 GB. O Mac pode travar e não consegue se atualizar."
        )
    );
    assert_eq!(
        r(&full, EN),
        pair(
            "Disk full",
            "Only 6.0 GB left. Your Mac may freeze and cannot update."
        )
    );
    let none = Event::StorageLow { shown_free: 0 };
    assert_eq!(r(&none, PT).1, "Veja o que está ocupando espaço.");
    let none = Event::StorageCritical {
        shown_free: 0,
        by_real_free: true,
    };
    assert_eq!(r(&none, EN).1, "Your Mac may freeze and cannot update.");
}

#[cfg(target_os = "macos")]
#[test]
fn critical_bodies_reuse_the_card_sentences() {
    let c = Catalog::embedded();
    let sentence = |locale, key: &str| c.t(locale, key, &[]);
    let swap = critical(ReasonKind::Swapping, Dimension::Memory, None, true);
    assert_eq!(
        r(&swap, PT),
        (
            "Seu Mac está sobrecarregado".to_owned(),
            format!(
                "{} Quem mais usa: Google Chrome.",
                sentence(PT, "verdict.sentence.swap")
            )
        )
    );
    assert_eq!(
        r(&swap, EN).1,
        format!(
            "{} Using the most: Google Chrome.",
            sentence(EN, "verdict.sentence.swap")
        )
    );
    assert_eq!(r(&swap, EN).0, "Your Mac is overloaded");
    let pressure = critical(
        ReasonKind::MemoryPressure,
        Dimension::Memory,
        Some(0),
        false,
    );
    assert_eq!(r(&pressure, PT).1, sentence(PT, "verdict.sentence.memory"));
    let swapping = critical(
        ReasonKind::MemoryPressure,
        Dimension::Memory,
        Some(GB),
        false,
    );
    assert_eq!(r(&swapping, PT).1, sentence(PT, "verdict.sentence.swap"));
    let growth = critical(ReasonKind::SwapGrowth, Dimension::Memory, Some(GB), false);
    assert_eq!(r(&growth, EN).1, sentence(EN, "verdict.sentence.swap"));
    let hot = critical(ReasonKind::Hot, Dimension::Thermal, None, false);
    assert_eq!(r(&hot, EN).1, sentence(EN, "verdict.sentence.hotCritical"));
    let generic = Event::Critical { reason: None };
    assert_eq!(
        r(&generic, PT).1,
        "O Mac está sem folga e tudo pode ficar lento."
    );
    assert_eq!(
        r(&generic, EN).1,
        "Your Mac has no room to spare, so everything may slow down."
    );
}

#[cfg(target_os = "macos")]
#[test]
fn runaway_texts_and_the_name_cut() {
    let yes = Event::Runaway {
        key: "exe:/usr/bin/yes".into(),
        name: "yes".into(),
        minutes: 7,
    };
    assert_eq!(
        r(&yes, PT),
        pair(
            "yes está pesando",
            "yes usa o processador em segundo plano há 7 min."
        )
    );
    assert_eq!(
        r(&yes, EN),
        pair(
            "yes is weighing on your Mac",
            "yes has been using the processor in the background for 7 min."
        )
    );
    let long = Event::Runaway {
        key: "exe:/x".into(),
        name: "A".repeat(40),
        minutes: 5,
    };
    let cut = format!("{}…", "A".repeat(32));
    assert_eq!(r(&long, PT).0, format!("{cut} está pesando"));
}

/// A macOS background task is named by what it does, as in the tray and panel.
#[cfg(target_os = "macos")]
#[test]
fn runaway_names_the_known_cause() {
    let photos = Event::Runaway {
        key: "exe:/System/Library/PrivateFrameworks/MediaAnalysis.framework/mediaanalysisd".into(),
        name: "mediaanalysisd".into(),
        minutes: 6,
    };
    assert_eq!(
        r(&photos, PT).0,
        "Fotos analisando a biblioteca (temporário) está pesando"
    );
    let (title, body) = r(&photos, EN);
    assert_eq!(
        title,
        "Photos analysing the library (temporary) is weighing on your Mac"
    );
    assert!(!body.contains("mediaanalysisd"), "{body}");
}

#[test]
fn every_key_resolves_in_both_locales() {
    let c = Catalog::embedded();
    for locale in [PT, EN] {
        for key in crate::notify::KEYS {
            assert_ne!(c.t(locale, key, &[]), *key, "{key} in {locale:?}");
        }
    }
}
