//! PURE runaway rule R6 (SPEC-0007 §3.6): a background app at ≥ 90% of a core
//! for 5 min, never frontmost. Evaluated on snapshot times; between snapshots
//! the last evaluation carries over.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use super::causes::{Culprit, app_culprit};
use super::rules::{Eval, RuleState, Transition};
use super::thresholds::{EXIT_HOLD, MAX_SNAPSHOT_GAP, RUNAWAY_CORE_PCT, RUNAWAY_FOR};
use super::window::Sustained;
use crate::processes::ProcessSnapshot;
use crate::processes::hosts::is_dev_host;

struct Entry {
    streak: Sustained,
    rule: RuleState,
    eval: Eval,
    /// From the latest snapshot that had the app.
    culprit: Culprit,
}

pub struct Runaway {
    apps: HashMap<String, Entry>,
    /// Pids frontmost since the previous snapshot (§3.6).
    front: HashSet<i32>,
    last_at: Option<Instant>,
    /// Set at start and by a reset; the next snapshot becomes `reset_at`.
    reset_pending: bool,
    /// `snap_reset_at`: the first snapshot after the last reset.
    reset_at: Option<Instant>,
    hot: Vec<String>,
}

impl Default for Runaway {
    /// At start the next snapshot is `snap_reset_at` (§3.3).
    fn default() -> Self {
        Self {
            apps: HashMap::new(),
            front: HashSet::new(),
            last_at: None,
            reset_pending: true,
            reset_at: None,
            hot: Vec::new(),
        }
    }
}

impl Runaway {
    pub fn add_front(&mut self, pids: &[i32]) {
        self.front.extend(pids.iter().copied());
    }

    /// Epoch change: the streaks and the frontmost set are cleared.
    pub fn reset(&mut self) {
        for e in self.apps.values_mut() {
            e.streak.reset();
        }
        self.front.clear();
        self.reset_pending = true;
    }

    /// True when `snap` is newer than the last snapshot seen.
    pub fn is_new(&self, snap: &ProcessSnapshot) -> bool {
        self.last_at.is_none_or(|l| snap.at > l)
    }

    /// One new snapshot. Returns the gap when it reset the streaks.
    pub fn observe(&mut self, snap: &ProcessSnapshot) -> Option<Duration> {
        let gap = self
            .last_at
            .map(|l| snap.at.saturating_duration_since(l))
            .filter(|g| *g > MAX_SNAPSHOT_GAP);
        if gap.is_some() {
            for e in self.apps.values_mut() {
                e.streak.reset();
            }
            self.reset_pending = true;
        }
        if self.reset_pending {
            self.reset_at = Some(snap.at);
            self.reset_pending = false;
        }
        let in_front = |pids: &[i32]| pids.iter().any(|p| self.front.contains(p));
        // D10: an own row counts as frontmost when any terminal/IDE host was.
        // Computed lazily: only a hot own row needs it.
        let mut host_front: Option<bool> = None;
        let cpus = snap.logical_cpus as f32;
        let mut seen: HashSet<&str> = HashSet::new();
        let mut hot = Vec::new();
        let mut updates = Vec::new();
        for app in &snap.apps {
            let is_hot = app.cpu_pct * cpus >= RUNAWAY_CORE_PCT;
            let cond = is_hot
                && !if app.own_row {
                    *host_front.get_or_insert_with(|| {
                        snap.apps.iter().any(|a| {
                            a.bundle_id.as_deref().is_some_and(is_dev_host) && in_front(&a.pids)
                        })
                    })
                } else {
                    in_front(&app.pids)
                };
            if is_hot {
                hot.push(app.key.clone());
            }
            // Entries are few (0–2): skip hashing every row when there are none.
            if cond || (!self.apps.is_empty() && self.apps.contains_key(&app.key)) {
                seen.insert(&app.key);
                updates.push((app, cond));
            }
        }
        for (app, cond) in updates {
            let reset_at = self.reset_at;
            let e = self.apps.entry(app.key.clone()).or_insert_with(|| Entry {
                streak: Sustained::default(),
                rule: RuleState::default(),
                eval: Eval::Clear,
                culprit: app_culprit(app),
            });
            e.streak.update(snap.at, cond, MAX_SNAPSHOT_GAP);
            e.culprit = app_culprit(app);
            e.eval = eval(&e.streak, cond, reset_at);
        }
        for (key, e) in self.apps.iter_mut() {
            if !seen.contains(key.as_str()) {
                e.streak.update(snap.at, false, MAX_SNAPSHOT_GAP);
                e.eval = Eval::Clear;
            }
        }
        hot.sort();
        self.hot = hot;
        self.front.clear();
        self.last_at = Some(snap.at);
        gap
    }

    /// Applies the carried evaluations; returns (on?, app name) transitions.
    pub fn update_rules(
        &mut self,
        now: Instant,
        wall_of: impl Fn(Instant) -> u64,
    ) -> Vec<(bool, String)> {
        let mut changes = Vec::new();
        for e in self.apps.values_mut() {
            match e.rule.update(e.eval, now, &wall_of, EXIT_HOLD) {
                Transition::Entered => changes.push((true, e.culprit.name.clone())),
                Transition::Left => changes.push((false, e.culprit.name.clone())),
                Transition::None => {}
            }
        }
        self.apps
            .retain(|_, e| e.streak.start().is_some() || e.rule.is_active());
        changes
    }

    /// Active rules: (app key, since_wall, culprit).
    pub fn active(&self) -> impl Iterator<Item = (&str, u64, &Culprit)> {
        self.apps.iter().filter_map(|(k, e)| {
            e.rule
                .since()
                .map(|(_, wall)| (k.as_str(), wall, &e.culprit))
        })
    }

    pub fn any_active(&self) -> bool {
        self.apps.values().any(|e| e.rule.is_active())
    }

    /// Every active rule is in its exit hold (true when none is active).
    pub fn all_clearing(&self) -> bool {
        self.apps
            .values()
            .filter(|e| e.rule.is_active())
            .all(|e| e.rule.clearing())
    }

    pub fn hot_apps(&self) -> &[String] {
        &self.hot
    }
}

/// §3.6: Holds after `RUNAWAY_FOR`; Unknown while re-covering since a reset
/// (D7); else Clear.
fn eval(streak: &Sustained, cond: bool, reset_at: Option<Instant>) -> Eval {
    match (streak.held(), streak.start()) {
        (Some(held), Some(start)) if held >= RUNAWAY_FOR => Eval::Holds { cond_start: start },
        (Some(_), Some(start)) if cond && Some(start) == reset_at => Eval::Unknown,
        _ => Eval::Clear,
    }
}
