//! What a request covers on Windows and Linux (SPEC-0032 §3.9): every process of
//! the row. There a window can belong to a helper (Steam's do), and a process
//! joins or leaves a row with its window. So "closed" means that all of them are
//! gone, and nothing is touched that is not in the row any more. PURE but for
//! the two locks. macOS never gets here: its rows have `RowInfo.whole = None`.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use super::machine::{EXPIRE, Entry};
use super::os::{ProcOs, ProcState};
use super::plan::{Plan, Target};
use super::{QuitError, QuitTracker, RowInfo};
use crate::processes::{AppUsage, ProcessSnapshot};
use crate::state::{self, SharedAppState};

/// `RowInfo.targets` are then the processes that the request knows and that are
/// still in the row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WholeRow {
    /// The pids whose windows may be asked. After the app text: those that had a
    /// window when it was read. A window that came since may be another app's.
    pub windows: HashSet<i32>,
    /// The pids of the app itself: they had a window, or no other process of the
    /// row started them. The rest works for them, or was only started by them.
    pub itself: HashSet<i32>,
    /// The other processes that the request knows. They ended, or they are in
    /// another row now, or in none.
    pub left: Vec<Target>,
}

impl WholeRow {
    pub fn askable(&self, alive: &[Target]) -> Vec<i32> {
        let pids = alive.iter().map(|t| t.pid);
        pids.filter(|pid| self.windows.contains(pid)).collect()
    }

    /// What a first request starts. It is done when all that it knows is gone,
    /// also what is not ours to end. `follow` takes out what is in another row.
    pub fn entry(self, here: Vec<Target>, now: Instant) -> Entry {
        let targets = [here, self.left].concat();
        let watched = targets.iter().map(|t| t.pid).collect();
        Entry {
            whole_row: Some(self.itself),
            ..Entry::new(targets, watched, now)
        }
    }

    /// Something of the request may still run, only not in this row.
    pub fn left_runs(&self, os: &impl ProcOs) -> bool {
        let mut left = self.left.iter();
        left.any(|t| os.state(t.pid, t.start_secs) != ProcState::Gone)
    }
}

/// `row_info` for a page that says which snapshot the person read: the row as
/// that one showed it. Without a known `seq` there is no telling what was read,
/// so nothing may be touched. A force needs none: the first request bounds it.
pub fn row_info_at(
    shared: &SharedAppState,
    tracker: &QuitTracker,
    key: &str,
    force: bool,
    seq: Option<u64>,
) -> Result<RowInfo, QuitError> {
    let now = state::lock(shared).processes.clone();
    let (known, asks_app) = if force {
        let entries = &mut tracker.lock().entries;
        if let Some(now) = &now {
            follow(entries, now);
        }
        let first = entries.get(key).map(|e| e.targets.clone());
        let first = first.unwrap_or_default();
        (first.into_iter().map(|t| (t, false)).collect(), false)
    } else {
        let Some(shown) = seq.and_then(|seq| tracker.shown_at(seq, key)) else {
            log::info!("quit: the request names no snapshot the panel still has");
            return Err(QuitError::NoApp);
        };
        let Some(shown) = shown else {
            log::info!("quit: nobody knows what the row showed");
            return Err(QuitError::Failed);
        };
        (shown.row, shown.asks_app)
    };
    let row = now.iter().flat_map(|now| &now.apps).find(|a| a.key == key);
    Ok(row_info(key, row, known, asks_app))
}

/// `known`: the processes of the request, and whether each had a window. `row`:
/// what the row is now, `None` when there is no such row.
fn row_info(
    key: &str,
    row: Option<&AppUsage>,
    known: Vec<(Target, bool)>,
    asks_app: bool,
) -> RowInfo {
    let pids: HashSet<i32> = known.iter().map(|(t, _)| t.pid).collect();
    let started_here = |t: &Target| t.ppid.is_some_and(|ppid| pids.contains(&ppid));
    let itself = known
        .iter()
        .filter(|(t, window)| *window || !started_here(t));
    let itself = itself.map(|(t, _)| t.pid).collect();
    let here = |t: &Target| {
        let mut procs = row.iter().flat_map(|row| &row.processes);
        // The start time rules out a reused pid.
        procs.any(|p| (p.pid, p.start_secs) == (t.pid, t.start_secs))
    };
    let (still, left): (Vec<_>, Vec<_>) = known.into_iter().partition(|(t, _)| here(t));
    let may_ask = still.iter().filter(|(_, window)| *window || !asks_app);
    let windows = may_ask.map(|(t, _)| t.pid).collect();
    let targets: Vec<Target> = still.into_iter().map(|(t, _)| t).collect();
    RowInfo {
        key: key.to_owned(),
        own_row: row.is_some_and(|row| row.own_row),
        bundle_path: row.and_then(|row| row.bundle_path.clone()),
        shown: Some(targets.iter().map(|t| t.pid).collect()),
        targets,
        gui_predicted: asks_app,
        whole: Some(WholeRow {
            windows,
            itself,
            left: left.into_iter().map(|(t, _)| t).collect(),
        }),
    }
}

/// The plan of a first request. `gui`: the pids that have a window. A row with a
/// window is asked and nothing of it is ended, also after a list: that is gentler
/// than the list said. What has no window, or does not close, is then "still
/// running", and the second question is about it.
pub fn plan(targets: &[Target], gui: &HashSet<i32>, asks_app: bool) -> Plan {
    let all: Vec<i32> = targets.iter().map(|t| t.pid).collect();
    let ends = gui.is_empty() && !asks_app;
    Plan {
        sigterm: if ends { all.clone() } else { Vec::new() },
        watched: all,
        ..Plan::default()
    }
}

/// Lets go of what has a place in another row since, for good: a game that its
/// starter's row had until its window opened. The app itself can move too (Word,
/// behind Outlook, once its window is closed). It still runs, so it stays in the
/// request, whatever became of the processes that worked for it.
pub fn follow(entries: &mut HashMap<String, Entry>, now: &ProcessSnapshot) {
    if !entries.values().any(open) {
        return;
    }
    let mut rows: HashMap<(i32, u64), &str> = HashMap::new();
    for app in &now.apps {
        let procs = app.processes.iter();
        rows.extend(procs.map(|p| ((p.pid, p.start_secs), app.key.as_str())));
    }
    for (key, entry) in entries.iter_mut().filter(|(_, e)| open(e)) {
        let elsewhere = |t: &Target| rows.get(&(t.pid, t.start_secs)).is_some_and(|r| r != key);
        let itself = entry.whole_row.as_ref();
        let stays = |t: &Target| itself.is_some_and(|pids| pids.contains(&t.pid));
        entry.targets.retain(|t| stays(t) || !elsewhere(t));
    }
}

/// The rows of the requests that are not done. The panel says "has closed" about a
/// row that left it, but such a row can be too small for the panel now, or part of
/// another one.
pub fn running(entries: &HashMap<String, Entry>) -> Vec<String> {
    let open = entries.iter().filter(|(_, e)| open(e));
    let mut keys: Vec<String> = open.map(|(key, _)| key.clone()).collect();
    keys.sort();
    keys
}

/// Its phase is over because of the time alone. Such a request stays while
/// something of it runs: without it the panel would say "has closed".
pub fn expired(entry: &Entry, now: Instant) -> bool {
    let last = entry.forced_at.unwrap_or(entry.sent_at);
    open(entry) && now.saturating_duration_since(last) >= EXPIRE
}

fn open(entry: &Entry) -> bool {
    entry.whole_row.is_some() && entry.done_at.is_none()
}
