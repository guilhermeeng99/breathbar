//! Debug-only `BREATHBAR_NOTIFY_TEST=storageLow|storageCritical|critical|runaway`
//! or a comma list (SPEC-0015 §3.6): 5 s after launch, one sample of each
//! listed kind, 5 s apart, through the real delivery path, bypassing the
//! policy and the ledger. A banner shows only in `Live` mode.

use std::time::Duration;

use tauri::AppHandle;

use super::Event;
use super::deliver::{DeliveryMode, deliver};
use crate::health::causes::{Culprit, CulpritKey};
use crate::health::{Dimension, Reason, ReasonKind, Severity};

const GAP: Duration = Duration::from_secs(5);

/// PURE. The sample events for a list; unknown names are skipped (`Err`).
pub fn parse(list: &str) -> Result<Vec<Event>, String> {
    list.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|name| sample(name).ok_or_else(|| name.to_owned()))
        .collect()
}

/// Fixed values: 18 GB, 6 GB, the swap sentence with "Google Chrome", "yes"
/// for 7 min.
fn sample(name: &str) -> Option<Event> {
    Some(match name {
        "storageLow" => Event::StorageLow {
            shown_free: 18_000_000_000,
        },
        "storageCritical" => Event::StorageCritical {
            shown_free: 6_000_000_000,
            by_real_free: false,
        },
        "critical" => {
            let chrome = Culprit {
                key: CulpritKey::App("bundle:/Applications/Google Chrome.app".into()),
                name: "Google Chrome".into(),
                memory_bytes: 6_000_000_000,
                cpu_pct: 0.0,
                cause: None,
            };
            let reason = Reason::plain(
                ReasonKind::Swapping,
                Severity::Critical,
                Dimension::Memory,
                0,
            )
            .with_culprits(vec![chrome]);
            Event::Critical {
                reason: Some(reason),
            }
        }
        "runaway" => Event::Runaway {
            key: "exe:/usr/bin/yes".into(),
            name: "yes".into(),
            minutes: 7,
        },
        _ => return None,
    })
}

/// Read once in `setup`.
pub fn spawn(app: &AppHandle, mode: DeliveryMode) {
    let Ok(list) = std::env::var("BREATHBAR_NOTIFY_TEST") else {
        return;
    };
    let events = match parse(&list) {
        Ok(events) => events,
        Err(name) => {
            log::error!("notify: BREATHBAR_NOTIFY_TEST ignored (unknown kind {name:?})");
            return;
        }
    };
    log::warn!("notify: test hook active ({} notifications)", events.len());
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("notify-test".into())
        .spawn(move || {
            for event in events {
                std::thread::sleep(GAP);
                deliver(&app, mode, &event);
            }
        });
    if let Err(e) = spawned {
        log::error!("notify: test hook thread not started ({e})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_one_kind_or_a_list() {
        let names = |s: &str| parse(s).map(|v| v.iter().map(Event::name).collect::<Vec<_>>());
        assert_eq!(names("storageLow"), Ok(vec!["storageLow"]));
        assert_eq!(
            names("storageLow, critical,runaway,storageCritical"),
            Ok(vec!["storageLow", "critical", "runaway", "storageCritical"])
        );
        assert_eq!(names("storageLow,nope"), Err("nope".to_owned()));
    }
}
