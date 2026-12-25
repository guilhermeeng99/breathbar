//! SPEC-0035 §3.4: the same events with the words of Windows and Linux. Runs on
//! every system.

use serde_json::Value;

use super::*;
use crate::i18n::{Catalog, Locale, OS_TEXTS};
use crate::notify::Event;
use crate::notify::text::render;

const PT_JSON: &str = include_str!("../../../../locales/pt-BR.json");
const EN_JSON: &str = include_str!("../../../../locales/en.json");

/// `own` over `base`, key by key.
fn merge(base: &mut Value, own: &Value) {
    match (base, own) {
        (Value::Object(base), Value::Object(own)) => {
            for (key, value) in own {
                merge(base.entry(key.clone()).or_insert(Value::Null), value);
            }
        }
        (base, own) => *base = own.clone(),
    }
}

/// The catalog that `os` sees, with no texts of its own left: the same on every
/// system that runs the test.
fn seen_on(os: Option<&str>) -> Catalog {
    let flat = |json: &str| {
        let mut all: Value = serde_json::from_str(json).unwrap();
        let own = os.map(|os| all[os].take());
        let base = all.as_object_mut().unwrap();
        base.remove("windows");
        base.remove("linux");
        if let Some(own) = own {
            merge(&mut all, &own);
        }
        all.to_string()
    };
    Catalog::from_json(&flat(PT_JSON), &flat(EN_JSON)).unwrap()
}

fn full(shown_free: u64) -> Event {
    Event::StorageCritical {
        shown_free,
        by_real_free: false,
    }
}

fn runaway() -> Event {
    Event::Runaway {
        key: "exe:/x/node".into(),
        name: "node".into(),
        minutes: 7,
    }
}

/// Each event with the texts of the table: title, body.
fn check(os: &str, locale: Locale, rows: [(Event, &str, &str); 4]) {
    let catalog = seen_on(Some(os));
    for (event, title, body) in rows {
        let (got_title, got_body) = render(&event, locale, &catalog);
        assert_eq!(got_title, title, "{os} {locale:?}");
        assert_eq!(got_body, body, "{os} {locale:?}");
    }
}

#[test]
fn windows_says_pc() {
    let generic = || Event::Critical { reason: None };
    check(
        "windows",
        Locale::En,
        [
            (
                full(6_000_000_000),
                "Disk full",
                "Only 6.0 GB left. Your PC may freeze and cannot update.",
            ),
            (
                full(0),
                "Disk full",
                "Your PC may freeze and cannot update.",
            ),
            (
                generic(),
                "Your PC is overloaded",
                "Your PC has no room to spare, so everything may slow down.",
            ),
            (
                runaway(),
                "node is weighing on your PC",
                "node has been using the processor in the background for 7 min.",
            ),
        ],
    );
    check(
        "windows",
        Locale::PtBr,
        [
            (
                full(6_000_000_000),
                "Disco cheio",
                "Restam só 6,0 GB. O PC pode travar e não consegue se atualizar.",
            ),
            (
                full(0),
                "Disco cheio",
                "O PC pode travar e não consegue se atualizar.",
            ),
            (
                generic(),
                "Seu PC está sobrecarregado",
                "O PC está sem folga e tudo pode ficar lento.",
            ),
            (
                runaway(),
                "node está pesando",
                "node usa o processador em segundo plano há 7 min.",
            ),
        ],
    );
}

#[test]
fn linux_says_computer() {
    let generic = || Event::Critical { reason: None };
    check(
        "linux",
        Locale::En,
        [
            (
                full(6_000_000_000),
                "Disk full",
                "Only 6.0 GB left. Programs may stop working or fail to save.",
            ),
            (
                full(0),
                "Disk full",
                "Programs may stop working or fail to save.",
            ),
            (
                generic(),
                "Your computer is overloaded",
                "Your computer has no room to spare, so everything may slow down.",
            ),
            (
                runaway(),
                "node is weighing on your computer",
                "node has been using the processor in the background for 7 min.",
            ),
        ],
    );
    check(
        "linux",
        Locale::PtBr,
        [
            (
                full(6_000_000_000),
                "Disco cheio",
                "Restam só 6,0 GB. Programas podem parar de funcionar ou não conseguir salvar.",
            ),
            (
                full(0),
                "Disco cheio",
                "Programas podem parar de funcionar ou não conseguir salvar.",
            ),
            (
                generic(),
                "Seu computador está sobrecarregado",
                "O computador está sem folga e tudo pode ficar lento.",
            ),
            (
                runaway(),
                "node está pesando",
                "node usa o processador em segundo plano há 7 min.",
            ),
        ],
    );
}

/// The system that runs the test shows exactly the texts checked above, and no
/// notification off macOS names a Mac, also with a reason. Heat is missing on
/// purpose: only macOS measures it.
#[test]
fn every_event_uses_the_words_of_its_system() {
    let mut events = vec![
        Event::StorageLow {
            shown_free: 18_400_000_000,
        },
        full(6_000_000_000),
        full(0),
        runaway(),
        Event::Critical { reason: None },
    ];
    let mut reason = memory(Level::Critical, false).reasons.remove(0);
    for value in [0, GB] {
        reason.value = Some(value);
        let reason = Some(reason.clone());
        events.push(Event::Critical { reason });
    }
    let here = seen_on(OS_TEXTS);
    let others = ["windows", "linux"].map(|os| seen_on(Some(os)));
    for locale in [Locale::PtBr, Locale::En] {
        for event in &events {
            let shown = render(event, locale, Catalog::embedded());
            assert_eq!(shown, render(event, locale, &here), "{event}");
            for catalog in &others {
                let (title, body) = render(event, locale, catalog);
                let text = format!("{title} {body}");
                let mut words = text.split(|c: char| !c.is_alphanumeric());
                assert!(!words.any(|word| word == "Mac"), "{text}");
                assert!(!text.contains("notify."), "a missing key: {text}");
            }
        }
    }
}
