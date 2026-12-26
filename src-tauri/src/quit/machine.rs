//! The quit state machine (SPEC-0014 §3.5). PURE: the clock and the count of
//! live `watched` pids come in as arguments.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use super::plan::{Target, descends_from};

/// FR-31 "~5 s": `Quitting` → `StillRunning`.
pub const FORCE_AFTER: Duration = Duration::from_secs(5);
/// `Forcing` → `Failed`.
pub const FORCE_GRACE: Duration = Duration::from_secs(5);
/// AppKit force-terminate → `SIGKILL` of a GUI pid still alive (§3.4).
pub const ESCALATE_AFTER: Duration = Duration::from_secs(3);
/// How long a finished quit stays `Done` (the process snapshot lags).
pub const DONE_HOLD: Duration = Duration::from_secs(10);
/// `StillRunning`/`Failed` entries expire this long after their last action.
pub const EXPIRE: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuitPhase {
    Quitting,
    StillRunning,
    Forcing,
    Failed,
    Done,
}

/// One quit in progress, per row key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Every live target of the row at graceful time.
    pub targets: Vec<Target>,
    /// The pids that decide "still running" and bound the force.
    pub watched: Vec<i32>,
    pub sent_at: Instant,
    pub forced_at: Option<Instant>,
    pub done_at: Option<Instant>,
    /// Windows and Linux only: `targets` follow the row, but these pids are the
    /// app itself and stay (SPEC-0032 §3.9).
    pub whole_row: Option<HashSet<i32>>,
}

impl Entry {
    pub fn new(targets: Vec<Target>, watched: Vec<i32>, now: Instant) -> Self {
        Self {
            targets,
            watched,
            sent_at: now,
            forced_at: None,
            done_at: None,
            whole_row: None,
        }
    }

    /// The `watched` targets, with their start times.
    pub fn watched_targets(&self) -> impl Iterator<Item = &Target> {
        self.targets
            .iter()
            .filter(|t| self.watched.contains(&t.pid))
    }

    /// Force targets (§3.5): `watched` plus their descendants among
    /// `targets`; never a pid outside the entry.
    pub fn force_targets(&self) -> Vec<Target> {
        let roots: HashSet<i32> = self.watched.iter().copied().collect();
        self.targets
            .iter()
            .filter(|t| roots.contains(&t.pid) || descends_from(t, &self.targets, &roots))
            .copied()
            .collect()
    }
}

/// The entry's phase; `None` = remove it. `alive` counts live `watched` pids.
/// Sets `done_at` the first time nothing is alive.
pub fn phase(entry: &mut Entry, alive: usize, now: Instant) -> Option<QuitPhase> {
    let since = |t: Instant| now.saturating_duration_since(t);
    if let Some(t) = entry.done_at {
        return (since(t) < DONE_HOLD).then_some(QuitPhase::Done);
    }
    if alive == 0 {
        entry.done_at = Some(now);
        return Some(QuitPhase::Done);
    }
    let (phase, last) = match entry.forced_at {
        Some(t) if since(t) < FORCE_GRACE => (QuitPhase::Forcing, t),
        Some(t) => (QuitPhase::Failed, t),
        None if since(entry.sent_at) < FORCE_AFTER => (QuitPhase::Quitting, entry.sent_at),
        None => (QuitPhase::StillRunning, entry.sent_at),
    };
    let expired =
        matches!(phase, QuitPhase::StillRunning | QuitPhase::Failed) && since(last) >= EXPIRE;
    (!expired).then_some(phase)
}

/// What a request does given the key's current phase (§3.5 guards).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Act on the OS.
    Proceed,
    /// `Ok(gone)` without acting.
    Gone,
    /// `Ok(sent)` without acting (idempotent graceful repeat).
    Sent,
    /// `Err(tooEarly)`: force before `StillRunning`/`Failed`.
    TooEarly,
}

pub fn decide(phase: Option<QuitPhase>, force: bool) -> Decision {
    use QuitPhase::*;
    match (phase, force) {
        (Some(Done), _) => Decision::Gone,
        (Some(StillRunning | Failed), true) => Decision::Proceed,
        (_, true) => Decision::TooEarly,
        (Some(Quitting | Forcing), false) => Decision::Sent,
        (_, false) => Decision::Proceed,
    }
}
