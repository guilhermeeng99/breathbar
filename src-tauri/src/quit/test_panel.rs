//! Test support: one row through the real path, from the process data to the
//! panel's snapshot, the tracker's record and the command, over `FakeOs`.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use super::os::{ProcState, Signal};
use super::tests::{FakeOs, ctx, t};
use super::whole_row::row_info_at;
use super::{Executed, QuitError, QuitPhase, QuitSource, QuitTracker};
use super::{execute, row_info, view_with};
use crate::health::tests::{app, ok_sample, snapshot};
use crate::panel_dto::PanelSnapshot;
use crate::panel_dto::apps::{self, AppRowDto, AppsDto, TopAppsDto};
use crate::processes::{AppUsage, ProcUsage};
use crate::state::{AppState, SharedAppState};

/// A process run from a terminal; its start time is the one `t` uses.
pub fn proc_(pid: i32, ppid: i32, main_exe: bool) -> ProcUsage {
    ProcUsage {
        pid,
        name: if main_exe { "Python" } else { "git" }.into(),
        memory_bytes: 1,
        cpu_pct: 0.0,
        start_secs: t(pid, true, None).start_secs,
        via_host: true,
        ppid: Some(ppid),
        main_exe,
    }
}

/// A program that the row under test once started.
pub const OTHER: &str = "exe:c:\\games\\game\\game.exe";

pub struct Panel {
    pub os: FakeOs,
    pub tracker: QuitTracker,
    key: String,
    state: SharedAppState,
    seq: Cell<u64>,
}

impl Panel {
    /// `key` starting with `own:` = a terminal child; else a bundle's row.
    pub fn new(key: &str, processes: Vec<ProcUsage>) -> Self {
        let panel = Self {
            os: FakeOs::default(),
            tracker: QuitTracker::default(),
            key: key.into(),
            state: Mutex::new(AppState::default()),
            seq: Cell::new(0),
        };
        // Never in a row: nothing may ever signal it.
        panel
            .os
            .procs
            .borrow_mut()
            .insert(77, (1_077, ProcState::Alive));
        panel.sample(processes);
        panel
    }

    /// New process data in `AppState`; the panel has not seen it yet. Empty =
    /// the row is gone.
    pub fn sample(&self, processes: Vec<ProcUsage>) {
        self.sample_with(processes, Vec::new());
    }

    /// `other`: the processes of a second row, `OTHER`.
    pub fn sample_with(&self, processes: Vec<ProcUsage>, other: Vec<ProcUsage>) {
        for p in processes.iter().chain(&other) {
            let mut procs = self.os.procs.borrow_mut();
            procs.insert(p.pid, (p.start_secs, ProcState::Alive));
        }
        let rows = [(self.key.as_str(), processes), (OTHER, other)];
        let rows = rows.into_iter().filter(|(_, procs)| !procs.is_empty());
        let rows = rows.map(|(key, procs)| Self::row(key, procs)).collect();
        let mut state = crate::state::lock(&self.state);
        state.processes = Some(snapshot(Instant::now(), rows));
    }

    fn row(key: &str, processes: Vec<ProcUsage>) -> AppUsage {
        let mut row = app(key, "Python", 0, 1, 0.0);
        if !row.own_row {
            row.bundle_path = Some(PathBuf::from("/opt/homebrew/x/Python.app"));
        }
        row.pids = processes.iter().map(|p| p.pid).collect();
        row.processes = processes;
        row
    }

    /// The panel gets the current data; the row it shows, if any.
    pub fn show(&self, now: Instant) -> Option<AppRowDto> {
        let mut rows = self.show_all(now).rows.into_iter();
        rows.find(|row| row.key == self.key)
    }

    pub fn show_all(&self, now: Instant) -> TopAppsDto {
        let source = QuitSource {
            tracker: self.tracker.clone(),
            deny: ctx(),
        };
        let apps = {
            let state = crate::state::lock(&self.state);
            let procs = state.processes.as_ref();
            let quit = source.inputs_with(&self.os, procs, now);
            apps::build(&ok_sample(), procs, false, &quit)
        };
        self.seq.set(self.seq.get() + 1);
        let base: PanelSnapshot =
            serde_json::from_str(crate::panel_dto::FIXTURES[0].1).expect("fixture");
        let snap = PanelSnapshot {
            seq: self.seq.get(),
            apps,
            ..base
        };
        self.tracker.record_shown(&snap);
        match snap.apps {
            AppsDto::Ready(top) => top,
            other => panic!("{other:?}"),
        }
    }

    /// `quit::run`, without Tauri.
    pub fn quit(&self, force: bool, now: Instant) -> Result<Executed, QuitError> {
        let row = row_info(&self.state, &self.tracker, &self.key);
        execute(&self.os, &self.tracker, row, &ctx(), force, now)
    }

    /// `quit::run` off macOS: the request names the snapshot that was on screen.
    pub fn quit_at(
        &self,
        seq: Option<u64>,
        force: bool,
        now: Instant,
    ) -> Result<Executed, QuitError> {
        let row = row_info_at(&self.state, &self.tracker, &self.key, force, seq);
        let row = row.map(Some);
        row.and_then(|row| execute(&self.os, &self.tracker, row, &ctx(), force, now))
    }

    /// The `seq` of the last snapshot that the panel got.
    pub fn seq(&self) -> Option<u64> {
        Some(self.seq.get())
    }

    pub fn phase(&self, now: Instant) -> Option<QuitPhase> {
        view_with(&self.tracker, &self.os, now)
            .get(&self.key)
            .copied()
    }

    pub fn kills(&self) -> Vec<(i32, Signal)> {
        self.os.kills.borrow().clone()
    }
}
