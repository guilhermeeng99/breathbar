//! What Rust remembers between quit requests (SPEC-0014 §3.5): the quits in
//! progress, the rows with no app, and what the panel last showed.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use super::deny::DenyContext;
use super::machine::Entry;
use super::os::{ProcOs, SysProcs};
use super::{QuitInputs, view_with};
use crate::panel_dto::PanelSnapshot;
use crate::panel_dto::apps::AppsDto;

/// Snapshots that a request can refer to with their `seq` (SPEC-0032 §3.9).
const KEPT: usize = 4;

/// What one row's confirmation says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The app text; else it lists every process.
    pub asks_app: bool,
    /// `(pid, start_secs)` of every process it names.
    pub procs: HashSet<(i32, u64)>,
}

#[derive(Debug, Default)]
pub(super) struct Tracked {
    /// One entry per key being quit.
    pub entries: HashMap<String, Entry>,
    /// Rows for which AppKit had no app to ask, last time.
    pub no_app: HashSet<String>,
    /// The rows of the last snapshots that went to the panel, by `seq`, the
    /// newest last.
    shown: VecDeque<(u64, HashMap<String, Shown>)>,
}

/// Managed state. Never locked while `AppState` is locked.
#[derive(Clone, Debug, Default)]
pub struct QuitTracker(Arc<Mutex<Tracked>>);

impl QuitTracker {
    pub(super) fn lock(&self) -> MutexGuard<'_, Tracked> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// What the panel shows for `key` now; `None` = the row is not there.
    pub fn shown(&self, key: &str) -> Option<Shown> {
        self.lock().shown.back()?.1.get(key).cloned()
    }

    /// What the snapshot `seq` showed for `key`. The outer `None`: that snapshot
    /// is too old, or never went to the panel (SPEC-0032 §3.9).
    pub fn shown_at(&self, seq: u64, key: &str) -> Option<Option<Shown>> {
        let t = self.lock();
        let (_, rows) = t.shown.iter().find(|(s, _)| *s == seq)?;
        Some(rows.get(key).cloned())
    }

    /// Call it once `snap` has gone to the panel, never before: from here on a
    /// request may signal the processes it names, and only those. Ignores an
    /// equal or lower `seq`, as the panel does (`panel-store.accept`).
    pub fn record_shown(&self, snap: &PanelSnapshot) {
        let mut t = self.lock();
        if snap.seq <= t.shown.back().map_or(0, |(seq, _)| *seq) {
            return;
        }
        let rows = match &snap.apps {
            AppsDto::Ready(top) => top
                .rows
                .iter()
                .map(|r| {
                    let shown = Shown {
                        asks_app: r.quit_asks_app,
                        procs: r.quit_shown.iter().copied().collect(),
                    };
                    (r.key.clone(), shown)
                })
                .collect(),
            AppsDto::Pending | AppsDto::Unavailable => HashMap::new(),
        };
        if t.shown.len() == KEPT {
            t.shown.pop_front();
        }
        t.shown.push_back((snap.seq, rows));
    }
}

/// The quit side of the panel feed: the inputs of a snapshot come from it, and
/// it learns what the panel shows (`tracker.record_shown`).
pub struct QuitSource {
    pub tracker: QuitTracker,
    pub deny: DenyContext,
}

impl QuitSource {
    /// Refreshes the tracker: only for a snapshot of the shown panel (NFR-1).
    pub fn inputs(&self, now: Instant) -> QuitInputs {
        self.inputs_with(&SysProcs, now)
    }

    pub fn inputs_with(&self, os: &impl ProcOs, now: Instant) -> QuitInputs {
        QuitInputs {
            phases: view_with(&self.tracker, os, now),
            no_app: self.tracker.lock().no_app.clone(),
            deny: self.deny.clone(),
        }
    }
}

#[cfg(test)]
impl QuitSource {
    /// A fresh tracker, and `QuitInputs::test`'s deny context.
    pub fn test() -> Self {
        Self {
            tracker: QuitTracker::default(),
            deny: QuitInputs::test().deny,
        }
    }
}
