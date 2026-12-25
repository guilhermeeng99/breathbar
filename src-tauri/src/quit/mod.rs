//! Quit and force quit (SPEC-0014, FR-30…FR-32). The WebView sends only a row
//! key and `force`; pids come from Rust's own snapshot and are re-checked
//! (owner, start time, deny-list) at the moment of acting.

pub mod deny;
#[cfg(any(test, target_os = "linux"))]
mod deny_linux;
#[cfg(any(test, target_os = "windows"))]
mod deny_windows;
pub mod machine;
#[cfg_attr(target_os = "windows", path = "os_windows.rs")]
#[cfg_attr(target_os = "linux", path = "os_linux.rs")]
pub mod os;
mod os_types;
pub mod plan;
#[cfg(any(test, not(target_os = "macos")))]
mod state_rules;
pub mod tracker;
mod whole_row;

#[cfg(all(test, any(target_os = "windows", target_os = "linux")))]
#[cfg_attr(target_os = "windows", path = "live_ci_windows.rs")]
#[cfg_attr(target_os = "linux", path = "live_ci_linux.rs")]
mod live_ci;
#[cfg(all(test, target_os = "macos"))]
mod live_tests;
#[cfg(test)]
mod test_panel;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_command;
#[cfg(test)]
mod tests_no_app;
#[cfg(test)]
mod tests_other_systems;
#[cfg(test)]
mod tests_shown;
#[cfg(test)]
mod tests_whole_row;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use self::deny::DenyContext;
pub use self::machine::QuitPhase;
use self::machine::{Decision, Entry};
use self::os::{AppOs, GuiJob, KillResult, ProcOs, ProcState, QuitOs, Signal, SysProcs};
use self::plan::Target;
pub use self::tracker::{QuitSource, QuitTracker};
use self::whole_row::{WholeRow, row_info_at};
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

/// What `panel_dto::build` needs from this module (§3.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuitInputs {
    pub phases: HashMap<String, QuitPhase>,
    /// Rows for which AppKit had no app to ask, last time (§3.5).
    pub no_app: HashSet<String>,
    /// Requests of Windows and Linux that are not done (SPEC-0032 §3.9).
    pub running: Vec<String>,
    pub deny: DenyContext,
}

#[cfg(test)]
impl QuitInputs {
    /// No quit in progress; Breathbar's own key, and a pid no test row uses.
    pub fn test() -> Self {
        Self {
            phases: HashMap::new(),
            no_app: HashSet::new(),
            running: Vec::new(),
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
    /// Next to the app copy every process of the row, else only `shown`.
    pub targets: Vec<Target>,
    /// The pids the confirmation named; `None` = the row is not in the panel.
    pub shown: Option<HashSet<i32>>,
    /// The confirmation showed the app copy.
    pub gui_predicted: bool,
    /// Windows and Linux only (SPEC-0032 §3.9).
    pub whole: Option<WholeRow>,
}

impl RowInfo {
    fn pids(&self) -> Vec<i32> {
        self.targets.iter().map(|t| t.pid).collect()
    }
}

/// Brief `AppState` lock: copy the row with `key`, if any. `AppState` can be
/// newer than the panel, so what the user was shown comes from the tracker's
/// record: a process that joined the row since is no target (§3.5).
pub fn row_info(shared: &SharedAppState, tracker: &QuitTracker, key: &str) -> Option<RowInfo> {
    let shown = tracker.shown(key);
    let guard = state::lock(shared);
    let a = guard
        .processes
        .as_ref()?
        .apps
        .iter()
        .find(|a| a.key == key)?;
    let gui_predicted = shown.as_ref().is_some_and(|s| s.asks_app);
    // Named then and still in the row; the start time rules out a reused pid.
    let named: Option<HashSet<i32>> = shown.map(|s| {
        let still = a.processes.iter();
        still
            .filter(|p| s.procs.contains(&(p.pid, p.start_secs)))
            .map(|p| p.pid)
            .collect()
    });
    let is_named = |pid| named.as_ref().is_some_and(|n| n.contains(&pid));
    Some(RowInfo {
        key: a.key.clone(),
        own_row: a.own_row,
        bundle_path: a.bundle_path.clone(),
        targets: a
            .processes
            .iter()
            .filter(|p| gui_predicted || is_named(p.pid))
            .map(Target::from)
            .collect(),
        shown: named,
        gui_predicted,
        whole: None,
    })
}

fn still_running<'a>(os: &impl ProcOs, entry: &'a Entry) -> impl Iterator<Item = &'a Target> {
    entry
        .watched_targets()
        .filter(|t| match os.state(t.pid, t.start_secs) {
            ProcState::Alive => true,
            // Off macOS also a call that failed: then nobody knows that it is gone.
            ProcState::NotOwned => entry.whole_row.is_some(),
            ProcState::Gone => false,
        })
}

fn alive_watched(os: &impl ProcOs, entry: &Entry) -> usize {
    still_running(os, entry).count()
}

/// Refreshes every entry (a few `proc_pidinfo` calls), drops finished and
/// expired ones and returns the phases. Called only while the panel is shown
/// (`QuitSource::inputs`): NFR-1.
pub fn view_with(
    tracker: &QuitTracker,
    os: &impl ProcOs,
    now: Instant,
) -> HashMap<String, QuitPhase> {
    let mut phases = HashMap::new();
    tracker.lock().entries.retain(|key, entry| {
        if whole_row::expired(entry, now) {
            return still_running(os, entry).next().is_some();
        }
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
        let expired = map
            .get(&row.key)
            .is_some_and(|e| whole_row::expired(e, now));
        let entry = map.get_mut(&row.key).filter(|_| !expired);
        let phase = entry.and_then(|e| {
            let alive = if e.done_at.is_some() {
                0
            } else {
                alive_watched(os, e)
            };
            machine::phase(e, alive, now)
        });
        if phase.is_none() && !(expired && force) {
            map.remove(&row.key);
        }
        match machine::decide(phase, force) {
            Decision::Gone => return Ok(Executed::idle(QuitOutcome::Gone)),
            Decision::Sent => return Ok(Executed::idle(QuitOutcome::Sent)),
            Decision::TooEarly => return Err(QuitError::TooEarly),
            Decision::Proceed => map.get(&row.key).cloned(),
        }
    };
    let shown = match row.shown {
        Some(shown) => shown,
        // The entry bounds a force.
        None if force => HashSet::new(),
        None => {
            log::info!("quit: the row left the panel");
            return Err(QuitError::Failed);
        }
    };
    let candidates = match (&entry, force) {
        (Some(e), true) if row.whole.is_none() => e.force_targets(),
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
        } else if row.whole.is_some_and(|w| w.left_runs(os)) {
            log::info!("quit: what still runs is not in this row any more");
            Err(QuitError::Failed)
        } else {
            Ok(Executed::idle(QuitOutcome::Gone))
        };
    }
    // Step 4: the main-thread job, only for rows that can have GUI members.
    let gui_out = match (&row.bundle_path, row.own_row) {
        // Off macOS a force asks nobody: every target is ended directly.
        _ if force && row.whole.is_some() => os::GuiOutcome::default(),
        (Some(bundle), false) => os
            .gui(GuiJob {
                key: row.key.clone(),
                bundle_path: bundle.clone(),
                pids: match &row.whole {
                    None => alive.iter().map(|t| t.pid).collect(),
                    Some(w) => w.askable(&alive),
                },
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
    } else if row.whole.is_some() {
        whole_row::plan(&alive, &gui, row.gui_predicted)
    } else {
        plan::graceful(&alive, &gui, &shown, row.gui_predicted)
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
        let entry = match row.whole {
            None => Entry::new(alive, plan.watched, now),
            Some(whole) => whole.entry(row.targets, now),
        };
        map.insert(row.key, entry);
    }
    Ok(Executed {
        outcome: QuitOutcome::Sent,
        escalate: plan.escalate,
    })
}

/// `quit_app`'s body: copy the row, then act off the async runtime. `seq`: the
/// snapshot on screen; macOS sends none and acts on the last one, as before.
pub async fn run(
    app: AppHandle,
    state: &SharedAppState,
    tracker: &QuitTracker,
    key: String,
    force: bool,
    seq: Option<u64>,
) -> Result<QuitOutcome, QuitError> {
    let row = if cfg!(target_os = "macos") {
        Ok(row_info(state, tracker, &key))
    } else {
        row_info_at(state, tracker, &key, force, seq).map(Some)
    };
    let tracker = tracker.clone();
    let deny = deny_context(&app);
    #[cfg(target_os = "macos")]
    let os = AppOs { app };
    #[cfg(not(target_os = "macos"))]
    let os = AppOs::new(app);
    tauri::async_runtime::spawn_blocking(move || {
        let done = row.and_then(|row| execute(&os, &tracker, row, &deny, force, Instant::now()));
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
