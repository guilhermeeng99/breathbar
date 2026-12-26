//! PURE runaway rule R6 (SPEC-0007 §3.6): a background app at ≥ 90% of a core
//! for 5 min, never frontmost. Evaluated on snapshot times; between snapshots
//! the last evaluation carries over.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use super::causes::{Culprit, app_culprit};
use super::rules::{Eval, RuleState, Transition};
use super::thresholds::{
    EXIT_HOLD, MAX_SNAPSHOT_GAP, RUNAWAY_CORE_PCT, RUNAWAY_FOR, RUNAWAY_RESUME_FOR,
};
use super::window::Sustained;
use crate::processes::ProcessSnapshot;
use crate::processes::hosts::is_dev_host;

struct Entry {
    streak: Sustained,
    rule: RuleState,
    eval: Eval,
    /// The app was in front while its rule was active: the episode is over, so
    /// the short way back (`RUNAWAY_RESUME_FOR`) is closed until the rule leaves.
    fronted: bool,
    /// From the latest snapshot that had the app.
    culprit: Culprit,
}

#[derive(Default)]
pub struct Runaway {
    apps: HashMap<String, Entry>,
    /// Pids frontmost since the previous snapshot (§3.6).
    front: HashSet<i32>,
    /// A sample since then did not know which app is in front (SPEC-0031 §3.8).
    front_unknown: bool,
    last_at: Option<Instant>,
    hot: Vec<String>,
    /// The latest snapshot had a hot app that was not in front. Kept over a
    /// wake, until the next snapshot (SPEC-0029 §3.4).
    hot_background: bool,
}

impl Runaway {
    /// `known` false: every app counts as in front until the next snapshot is done.
    pub fn add_front(&mut self, pids: &[i32], known: bool) {
        self.front.extend(pids.iter().copied());
        self.front_unknown |= !known;
    }

    /// Epoch change: the streaks and the frontmost set are cleared.
    pub fn reset(&mut self) {
        for e in self.apps.values_mut() {
            e.streak.reset();
        }
        self.front.clear();
        self.front_unknown = false;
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
        }
        let in_front =
            |pids: &[i32]| self.front_unknown || pids.iter().any(|p| self.front.contains(p));
        // D10: an own row also counts as frontmost when any terminal/IDE host
        // was. Computed lazily: only a hot or tracked own row needs it.
        let mut host_front: Option<bool> = None;
        let cpus = snap.logical_cpus as f32;
        let mut seen: HashSet<&str> = HashSet::new();
        let mut hot = Vec::new();
        let mut updates = Vec::new();
        for app in &snap.apps {
            let is_hot = app.cpu_pct * cpus >= RUNAWAY_CORE_PCT;
            // Entries are few (0–2): skip hashing every row when there are none.
            let tracked = !self.apps.is_empty() && self.apps.contains_key(&app.key);
            if !is_hot && !tracked {
                continue;
            }
            if is_hot {
                hot.push(app.key.clone());
            }
            let front = in_front(&app.pids)
                || (app.own_row
                    && *host_front.get_or_insert_with(|| {
                        snap.apps.iter().any(|a| {
                            a.bundle_id.as_deref().is_some_and(is_dev_host) && in_front(&a.pids)
                        })
                    }));
            if tracked || !front {
                seen.insert(&app.key);
                updates.push((app, is_hot && !front, front));
            }
        }
        self.hot_background = updates.iter().any(|(_, cond, _)| *cond);
        for (app, cond, front) in updates {
            let e = self.apps.entry(app.key.clone()).or_insert_with(|| Entry {
                streak: Sustained::default(),
                rule: RuleState::default(),
                eval: Eval::Clear,
                fronted: false,
                culprit: app_culprit(app),
            });
            e.streak.update(snap.at, cond, MAX_SNAPSHOT_GAP);
            e.culprit = app_culprit(app);
            let active = e.rule.is_active();
            e.fronted = active && (e.fronted || front);
            e.eval = eval(&e.streak, active && !e.fronted);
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
        self.front_unknown = false;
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

    /// The active rule of `key` is in its exit hold.
    pub fn clearing(&self, key: &str) -> bool {
        self.apps.get(key).is_some_and(|e| e.rule.clearing())
    }

    pub fn hot_background(&self) -> bool {
        self.hot_background
    }

    pub fn hot_apps(&self) -> &[String] {
        &self.hot
    }
}

/// §3.6: Holds after `RUNAWAY_FOR`. An active rule whose app was not in front
/// (`resumable`) needs only `RUNAWAY_RESUME_FOR` to hold again, and a shorter
/// streak neither holds nor clears. The exit hold is shorter than `RUNAWAY_FOR`,
/// so asking for a full streak would end the rule after one quieter snapshot or
/// a wake; accepting any streak would let isolated spikes keep it forever.
fn eval(streak: &Sustained, resumable: bool) -> Eval {
    let (Some(held), Some(start)) = (streak.held(), streak.start()) else {
        return Eval::Clear;
    };
    if held >= RUNAWAY_FOR || (resumable && held >= RUNAWAY_RESUME_FOR) {
        Eval::Holds { cond_start: start }
    } else if resumable {
        Eval::Unknown
    } else {
        Eval::Clear
    }
}
