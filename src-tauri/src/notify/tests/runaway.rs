//! AC-3: runaway per key.

use super::*;
use crate::health::causes::{Culprit, CulpritKey};
use crate::notify::Event;
use crate::notify::thresholds::{COOLDOWN_RUNAWAY, RUNAWAY_REARM};

const REARM: u64 = RUNAWAY_REARM.as_secs();
const YES: &str = "exe:/usr/bin/yes";
const NODE: &str = "own:node";

#[test]
fn enters_once_with_minutes_since_the_streak_start() {
    let mut s = Script::new();
    // The streak started 5 min 59 s before this wall time.
    let since = s.wall(0) - 359;
    let r = s.step(0, &runaways(&[YES], since));
    assert_eq!(summary(&r), one("deliver runaway"));
    assert!(matches!(
        &r.outcomes[0],
        Outcome::Deliver(Event::Runaway { key, minutes: 5, name }) if key == YES && name == "name of exe:/usr/bin/yes"
    ));
    assert!(r.ledger_changed);
    assert_eq!(s.run(5, 3600, &runaways(&[YES], since)), none());
}

#[test]
fn rearm_needs_600_s_out_of_the_hot_list() {
    let mut s = Script::new();
    assert_eq!(s.at(0, &runaways(&[YES], W0)), one("deliver runaway"));
    // Out of cpu_hot_apps for 599 s, back and runaway again: nothing.
    s.run(5, 5 + REARM - 5, &ok());
    assert_eq!(s.at(5 + REARM - 1, &hot(&[YES])), none());
    assert_eq!(s.run(REARM + 5, REARM + 600, &runaways(&[YES], W0)), none());
    // Out for 600 s: re-armed; the next entry fires (cooldown: 4 h).
    let t = REARM + 605;
    s.run(t, t + REARM, &ok());
    assert_eq!(
        s.at(t + REARM + 5, &runaways(&[YES], W0)),
        one("cooldown runaway")
    );
    s.run(t + REARM + 10, t + 2 * REARM + 10, &ok());
    s.offset = COOLDOWN_RUNAWAY;
    assert_eq!(
        s.at(t + 2 * REARM + 15, &runaways(&[YES], W0)),
        one("deliver runaway")
    );
}

#[test]
fn two_keys_are_independent_and_ordered_by_key() {
    let mut s = Script::new();
    assert_eq!(s.at(0, &runaways(&[YES], W0)), one("deliver runaway"));
    let both = s.step(5, &runaways(&[NODE, YES], W0));
    assert_eq!(summary(&both), one("deliver runaway"));
    assert!(matches!(
        &both.outcomes[0],
        Outcome::Deliver(Event::Runaway { key, .. }) if key == NODE
    ));
    let mut s = Script::new();
    let r = s.step(0, &runaways(&[YES, NODE], W0));
    let keys: Vec<&str> = r
        .outcomes
        .iter()
        .map(|o| match o {
            Outcome::Deliver(Event::Runaway { key, .. }) => key.as_str(),
            _ => "",
        })
        .collect();
    // Sorted by key: "exe:…" < "own:…".
    assert_eq!(keys, [YES, NODE]);
}

#[test]
fn a_muted_key_is_dropped_and_its_arm_consumed() {
    let mut s = Script::new();
    s.muted = vec![YES.to_owned()];
    let r = s.step(0, &runaways(&[YES], W0));
    assert_eq!(summary(&r), one("muted runaway"));
    assert!(!r.ledger_changed);
    s.muted.clear();
    assert_eq!(s.run(5, 600, &runaways(&[YES], W0)), none());
}

#[test]
fn a_runaway_ranked_out_of_reasons_still_fires() {
    let mut r = runaways(&[YES], W0);
    // Four higher reasons; the runaway is not among the three kept.
    for (kind, dim) in [
        (ReasonKind::MemoryPressure, Dimension::Memory),
        (ReasonKind::Swapping, Dimension::Memory),
        (ReasonKind::DiskFull, Dimension::Storage),
        (ReasonKind::Hot, Dimension::Thermal),
    ] {
        r.reasons
            .push(Reason::plain(kind, Severity::Critical, dim, W0));
    }
    r.reasons.truncate(3);
    let culprit = Culprit {
        key: CulpritKey::App(YES.into()),
        name: "yes".into(),
        memory_bytes: 0,
        cpu_pct: 0.0,
        cause: None,
    };
    assert!(!r.reasons.iter().any(|x| x.culprits.contains(&culprit)));
    let mut s = Script::new();
    assert!(s.at(0, &r).contains(&"deliver runaway".to_owned()));
}
