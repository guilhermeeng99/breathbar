//! Quit and force quit (SPEC-0014, FR-30…FR-32). The WebView sends only a row
//! key and `force`; pids come from Rust's own snapshot and are re-checked
//! (owner, start time, deny-list) at the moment of acting.

pub mod deny;
pub mod machine;
pub mod os;
pub mod plan;

#[cfg(test)]
mod live_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_command;
#[cfg(test)]
mod tests_no_app;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use self::deny::DenyContext;
pub use self::machine::QuitPhase;
use self::machine::{Decision, Entry};
use self::os::{AppOs, GuiJob, KillResult, ProcOs, ProcState, QuitOs, Signal, SysProcs};
use self::plan::Target;
use crate::state::{self, SharedAppState};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum QuitOutcome {
    Sent,
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum QuitError {
    Denied,
    UnknownApp,
    NotOwned,
    TooEarly,
    /// AppKit has no app for a row that predicted one (§3.5).
    NoApp,
    Failed,
}

#[derive(Debug, Default)]
struct Tracked {
    /// One entry per key being quit.
    entries: HashMap<String, Entry>,
    /// Rows for which AppKit had no app to ask, last time (§3.5).
    no_app: HashSet<String>,
    /// `no_app` as of the last snapshot built for the panel: the rows whose
    /// confirmation lists every process.
    listed: HashSet<String>,
}

/// Managed state. Never locked while `AppState` is locked.
#[derive(Clone, Debug, Default)]
pub struct QuitTracker(Arc<Mutex<Tracked>>);

impl QuitTracker {
    fn lock(&self) -> MutexGuard<'_, Tracked> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The rows the next snapshot marks as having no app. From here on the
    /// command may signal every process of them: call it only to build that
    /// snapshot, with `view`.
    pub fn publish_no_app(&self) -> HashSet<String> {
        let mut t = self.lock();
        t.listed = t.no_app.clone();
        t.listed.clone()
    }
}

/// What `panel_dto::build` needs from this module (§3.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuitInputs {
    pub phases: HashMap<String, QuitPhase>,
    /// `QuitTracker::publish_no_app`.
    pub no_app: HashSet<String>,
    pub deny: DenyContext,
}

#[cfg(test)]
impl QuitInputs {
    /// No quit in progress; Breathbar's own key, and a pid no test row uses.
    pub fn test() -> Self {
        Self {
            phases: HashMap::new(),
            no_app: HashSet::new(),
            deny: DenyContext {
                self_key: "io.github.guilhermeeng99.breathbar".into(),
                self_pid: 99_998,
            },
        }
    }
}

/// `app.config().identifier` lower-cased and our pid (deny rule 2).
pub fn deny_context(app: &AppHandle) -> DenyContext {
    DenyContext {
        self_key: app.config().identifier.to_ascii_lowercase(),
        self_pid: std::process::id() as i32,
    }
}

/// The row as Rust's snapshot knows it (§3.6 step 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowInfo {
    pub key: String,
    pub own_row: bool,
    pub bundle_path: Option<PathBuf>,
    pub targets: Vec<Target>,
    /// `plan::shown`: the pids the confirmation listed.
    pub shown: HashSet<i32>,
    /// `plan::predicts_gui`: the confirmation showed the app copy.
    pub gui_predicted: bool,
}

impl RowInfo {
    fn pids(&self) -> Vec<i32> {
        self.targets.iter().map(|t| t.pid).collect()
    }
}

/// Brief `AppState` lock: copy the row with `key`, if any. `shown` and
/// `gui_predicted` follow the last snapshot (`listed`), not what AppKit said
/// since: the user has not seen that yet (§3.5).
pub fn row_info(shared: &SharedAppState, tracker: &QuitTracker, key: &str) -> Option<RowInfo> {
    let listed = tracker.lock().listed.contains(key);
    let guard = state::lock(shared);
    let a = guard
        .processes
        .as_ref()?
        .apps
        .iter()
        .find(|a| a.key == key)?;
    let no_app = a.own_row || listed;
    Some(RowInfo {
        key: a.key.clone(),
        own_row: a.own_row,
        bundle_path: a.bundle_path.clone(),
        targets: a.processes.iter().map(Target::from).collect(),
        shown: plan::shown(no_app, &a.processes),
        gui_predicted: plan::predicts_gui(no_app, &a.processes),
    })
}

fn alive_watched(os: &impl ProcOs, entry: &Entry) -> usize {
    entry
        .watched_targets()
        .filter(|t| os.state(t.pid, t.start_secs) == ProcState::Alive)
        .count()
}

/// Refreshes every entry (a few `proc_pidinfo` calls), drops finished and
/// expired ones and returns the phases. Called only while the panel is shown
/// (`get_snapshot`, the visible `health:update` path): NFR-1.
pub fn view(tracker: &QuitTracker, now: Instant) -> HashMap<String, QuitPhase> {
    view_with(tracker, &SysProcs, now)
}

pub fn view_with(
    tracker: &QuitTracker,
    os: &impl ProcOs,
    now: Instant,
) -> HashMap<String, QuitPhase> {
    let mut phases = HashMap::new();
    tracker.lock().entries.retain(|key, entry| {
        let alive = if entry.done_at.is_some() {
            0
        } else {
            alive_watched(os, entry)
        };
        let phase = machine::phase(entry, alive, now);
        if let Some(p) = phase {
            phases.insert(key.clone(), p);
        }
        phase.is_some()
    });
    phases
}

/// A request that went through: the answer and the GUI pids to escalate.
#[derive(Debug, PartialEq, Eq)]
pub struct Executed {
    pub outcome: QuitOutcome,
    pub escalate: Vec<Target>,
}

impl Executed {
    fn idle(outcome: QuitOutcome) -> Self {
        Self {
            outcome,
            escalate: Vec::new(),
        }
    }
}

/// The command's body (§3.6 steps 2–7) over an injectable OS and clock.
pub fn execute(
    os: &impl QuitOs,
    tracker: &QuitTracker,
    row: Option<RowInfo>,
    deny: &DenyContext,
    force: bool,
    now: Instant,
) -> Result<Executed, QuitError> {
    let row = row.ok_or(QuitError::UnknownApp)?;
    if let Some(reason) = deny::check(&row.key, row.bundle_path.as_deref(), &row.pids(), deny) {
        log::warn!("quit: denied ({reason:?})");
        return Err(QuitError::Denied);
    }
    // Force guard (§3.5), with the entry's phase as of now.
    let entry = {
        let map = &mut tracker.lock().entries;
        let phase = map.get_mut(&row.key).and_then(|e| {
            let alive = if e.done_at.is_some() {
                0
            } else {
                alive_watched(os, e)
            };
            machine::phase(e, alive, now)
        });
        if phase.is_none() {
            map.remove(&row.key);
        }
        match machine::decide(phase, force) {
            Decision::Gone => return Ok(Executed::idle(QuitOutcome::Gone)),
            Decision::Sent => return Ok(Executed::idle(QuitOutcome::Sent)),
            Decision::TooEarly => return Err(QuitError::TooEarly),
            Decision::Proceed => map.get(&row.key).cloned(),
        }
    };
    let candidates = match (&entry, force) {
        (Some(e), true) => e.force_targets(),
        _ => row.targets.clone(),
    };
    let mut alive = Vec::new();
    let mut not_owned = 0usize;
    for t in candidates {
        match os.state(t.pid, t.start_secs) {
            ProcState::Alive => alive.push(t),
            ProcState::NotOwned => not_owned += 1,
            ProcState::Gone => {}
        }
    }
    if alive.is_empty() {
        return if not_owned > 0 {
            Err(QuitError::NotOwned)
        } else {
            Ok(Executed::idle(QuitOutcome::Gone))
        };
    }
    // Step 4: the main-thread job, only for rows that can have GUI members.
    let gui_out = match (&row.bundle_path, row.own_row) {
        (Some(bundle), false) => os
            .gui(GuiJob {
                key: row.key.clone(),
                bundle_path: bundle.clone(),
                pids: alive.iter().map(|t| t.pid).collect(),
                force,
            })
            .map_err(|_| {
                log::error!("quit: main-thread job timed out");
                QuitError::Failed
            })?,
        _ => os::GuiOutcome::default(),
    };
    let gui: HashSet<i32> = gui_out.gui.iter().copied().collect();
    let plan = if force {
        plan::force(&alive, &gui)
    } else {
        plan::graceful(&alive, &gui, &row.shown, row.gui_predicted)
    };
    // §3.5: AppKit's answer decides what the next confirmation says.
    let no_app = !force && row.gui_predicted && gui.is_empty();
    if no_app {
        tracker.lock().no_app.insert(row.key.clone());
    } else if !gui.is_empty() {
        tracker.lock().no_app.remove(&row.key);
    }
    if plan.mismatch > 0 {
        log::info!("quit: extra mismatch={}", plan.mismatch);
    }
    // Step 5.
    let (mut signalled, mut gone) = (0usize, 0usize);
    let sends = plan.sigterm.iter().map(|&p| (p, Signal::Term));
    for (pid, signal) in sends.chain(plan.sigkill.iter().map(|&p| (p, Signal::Kill))) {
        match os.kill(pid, signal) {
            KillResult::Delivered => signalled += 1,
            KillResult::Gone => gone += 1,
            KillResult::NotOwned => {}
        }
    }
    log::info!(
        "quit: force={force} gui={} signalled={signalled} gone={gone}",
        gui.len()
    );
    // Step 6.
    if gui_out.acted == 0 && signalled == 0 {
        return Err(if no_app {
            QuitError::NoApp
        } else {
            QuitError::Failed
        });
    }
    let map = &mut tracker.lock().entries;
    if force {
        if let Some(e) = map.get_mut(&row.key) {
            e.forced_at = Some(now);
        }
    } else {
        map.insert(row.key, Entry::new(alive, plan.watched, now));
    }
    Ok(Executed {
        outcome: QuitOutcome::Sent,
        escalate: plan.escalate,
    })
}

/// `quit_app`'s body: copy the row, then act off the async runtime.
pub async fn run(
    app: AppHandle,
    state: &SharedAppState,
    tracker: &QuitTracker,
    key: String,
    force: bool,
) -> Result<QuitOutcome, QuitError> {
    let row = row_info(state, tracker, &key);
    let tracker = tracker.clone();
    let deny = deny_context(&app);
    let os = AppOs { app };
    tauri::async_runtime::spawn_blocking(move || {
        let done = execute(&os, &tracker, row, &deny, force, Instant::now());
        if done == Err(QuitError::NoApp) {
            // The list of processes now, not at the next sample (§3.5).
            crate::panel_feed::republish(&os.app);
        }
        let done = done?;
        if !done.escalate.is_empty() {
            spawn_escalation(done.escalate);
        }
        Ok(done.outcome)
    })
    .await
    .map_err(|e| {
        log::error!("quit: worker failed: {e}");
        QuitError::Failed
    })?
}

/// The one-shot `quit-escalate` thread (§3.4), only after a confirmed force.
fn spawn_escalation(targets: Vec<Target>) {
    let spawned = std::thread::Builder::new()
        .name("quit-escalate".into())
        .spawn(move || {
            std::thread::sleep(machine::ESCALATE_AFTER);
            let n = os::escalate(&SysProcs, &targets);
            log::info!("quit: escalated={n}");
        });
    if let Err(e) = spawned {
        log::error!("quit: escalation thread failed to start: {e}");
    }
}

/// The tracker from managed state (absent only in tests without `setup`).
pub fn tracker(app: &AppHandle) -> Option<QuitTracker> {
    app.try_state::<QuitTracker>().map(|t| t.inner().clone())
}
