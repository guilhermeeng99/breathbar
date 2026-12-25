//! SPEC-0015 AC-13a: `delivery_mode`.

use std::path::PathBuf;

use super::*;

fn real() -> Option<PathBuf> {
    Some(PathBuf::from("/real/notify-state.json"))
}

fn scratch() -> Option<PathBuf> {
    Some(PathBuf::from("/scratch/notify-state.json"))
}

fn choice(mode: DeliveryMode, path: Option<PathBuf>, warn: bool) -> ModeChoice {
    ModeChoice {
        mode,
        path,
        live_without_state: warn,
    }
}

#[test]
fn release_is_live_at_the_real_path() {
    let c = delivery_mode(false, false, false, None, real());
    assert_eq!(c, choice(DeliveryMode::Live, real(), false));
}

#[test]
fn tauri_dev_is_a_dry_run_in_memory() {
    let c = delivery_mode(true, true, true, None, real());
    assert_eq!(c, choice(DeliveryMode::DryRun, None, false));
    let c = delivery_mode(true, true, true, scratch(), real());
    assert_eq!(c.mode, DeliveryMode::DryRun);
}

#[test]
fn debug_bundles_need_both_variables() {
    // Nothing set: dry run, ledger in memory, never the real file.
    let c = delivery_mode(true, false, false, None, real());
    assert_eq!(c, choice(DeliveryMode::DryRun, None, false));
    // LIVE=1 only: dry run plus the warning.
    let c = delivery_mode(true, false, true, None, real());
    assert_eq!(c, choice(DeliveryMode::DryRun, None, true));
    // Both: live at the given path.
    let c = delivery_mode(true, false, true, scratch(), real());
    assert_eq!(c, choice(DeliveryMode::Live, scratch(), false));
    // A state path only: dry run at that path.
    let c = delivery_mode(true, false, false, scratch(), real());
    assert_eq!(c, choice(DeliveryMode::DryRun, scratch(), false));
}

/// A notifier in memory, and the outcomes of one tick `t` seconds after `base`
/// with memory at Critical.
struct Asleep {
    notifier: Notifier,
    base: Instant,
}

impl Asleep {
    fn new() -> Self {
        Asleep {
            notifier: Notifier {
                policy: NotifyPolicy::new(Default::default()),
                path: None,
                mode: DeliveryMode::DryRun,
                epoch: None,
            },
            base: Instant::now(),
        }
    }

    fn critical_at(&mut self, t: u64) -> usize {
        let report = crate::notify::tests::memory(crate::health::Level::Critical, false);
        let result = self.notifier.policy.step(&NotifyInput {
            report: &report,
            storage_known: true,
            panel_visible: false,
            app_active: false,
            enabled: true,
            muted: &[],
            now: self.base + std::time::Duration::from_secs(t),
            wall: 1_797_760_800 + t,
        });
        result.outcomes.len()
    }
}

/// SPEC-0035 §3.1: the first epoch only starts the count.
#[test]
fn a_new_epoch_is_noted_once() {
    let mut s = Asleep::new();
    for epoch in [0, 0, 3] {
        s.notifier.note_epoch(epoch);
        assert_eq!(s.notifier.epoch, Some(epoch));
    }
}

/// SPEC-0035 AC-4: `Critical` has to last 120 s after a sleep, not since before it.
#[test]
fn a_new_epoch_restarts_the_streaks() {
    let mut s = Asleep::new();
    s.notifier.note_epoch(3);
    assert_eq!(s.critical_at(0), 0);
    s.notifier.note_epoch(3);
    assert_eq!(s.critical_at(115), 0);
    // An hour of sleep that the clock counted.
    s.notifier.note_epoch(4);
    assert_eq!(s.critical_at(3600), 0);
    s.notifier.note_epoch(4);
    assert_eq!(s.critical_at(3715), 0);
    assert_eq!(s.critical_at(3720), 1);
}

#[test]
fn the_first_epoch_changes_nothing() {
    let mut s = Asleep::new();
    assert_eq!(s.critical_at(0), 0);
    s.notifier.note_epoch(7);
    assert_eq!(s.notifier.epoch, Some(7));
    s.notifier.note_epoch(7);
    assert_eq!(s.critical_at(120), 1);
}
