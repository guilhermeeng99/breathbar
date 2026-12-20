//! AC-4: the rolling cap and the decision order.

use super::*;
use crate::notify::ledger::Ledger;
use crate::notify::thresholds::{CAP, CAP_WINDOW, CRITICAL_SUSTAIN};

#[test]
fn the_fourth_delivery_in_24_hours_is_capped() {
    let mut s = Script::new();
    for (i, key) in ["a", "b", "c"].iter().enumerate() {
        let t = i as u64 * 60;
        assert_eq!(s.at(t, &runaways(&[key], W0)), one("deliver runaway"));
    }
    assert_eq!(s.policy.ledger().sent.len(), CAP);
    let r = s.step(600, &runaways(&["d"], W0));
    assert_eq!(summary(&r), one("cap runaway"));
    assert!(!r.ledger_changed);
    // 24 h after the first one, a slot is free.
    assert_eq!(
        s.at(CAP_WINDOW - 1, &runaways(&["e"], W0)),
        one("cap runaway")
    );
    assert_eq!(
        s.at(CAP_WINDOW, &runaways(&["f"], W0)),
        one("deliver runaway")
    );
}

#[test]
fn one_slot_left_goes_to_storage_critical_first() {
    let now = W0;
    let ledger = Ledger {
        sent: vec![now - 100, now - 50],
        ..Ledger::default()
    };
    let mut s = Script::with_ledger(ledger);
    let sustain = CRITICAL_SUSTAIN.as_secs();
    // Memory live for the sustain period, then everything fires in one step.
    s.run(0, sustain - 5, &memory(Level::Critical, false));
    let mut r = memory(Level::Critical, false);
    let full = storage(StorageLevel::Critical, 6 * GB);
    r.dims.storage = full.dims.storage;
    r.reasons.extend(full.reasons);
    let hot = runaways(&["x", "y"], W0);
    r.cpu_hot_apps = hot.cpu_hot_apps;
    r.runaways = hot.runaways;
    assert_eq!(
        s.at(sustain, &r),
        [
            "deliver storageCritical",
            "cap critical",
            "cap runaway",
            "cap runaway"
        ]
    );
}

#[test]
fn ledger_changed_is_false_when_nothing_persisted_changes() {
    let mut s = Script::new();
    for t in [0, 5, 10] {
        assert!(!s.step(t, &memory(Level::Critical, false)).ledger_changed);
    }
    assert!(!s.step(15, &hot(&["a"])).ledger_changed);
}
