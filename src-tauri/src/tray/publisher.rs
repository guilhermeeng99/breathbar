//! SPEC-0004's `Publisher`, implemented for the tray (SPEC-0006/0007) and,
//! while the panel is open, the panel feed (SPEC-0009 §3.2).

use std::path::PathBuf;
use std::time::Instant;

use tauri::{AppHandle, Manager};

use super::{ForcedLevel, render};
use crate::forecast_io;
use crate::health::HealthEngine;
use crate::health::engine::log_step;
use crate::health::forecast::{DiskForecaster, DiskHistory, WallTime};
use crate::panel;
use crate::panel_feed::{self, PanelFixture};
use crate::sampler::{self, Publisher};
use crate::state::{self, AppState, SharedAppState};

/// Owns the health engine and SPEC-0008's forecaster; each tick runs
/// observe → save → step → record → render → panel emit (SPEC-0007 §3.10,
/// SPEC-0009 §3.2). Logs no sample line (the sampler worker does).
pub struct TrayPublisher {
    app: AppHandle,
    engine: HealthEngine,
    forecaster: DiskForecaster,
    /// `None` = no saving this run (SPEC-0008 §3.6).
    history_path: Option<PathBuf>,
    elevated: Option<bool>,
}

impl TrayPublisher {
    pub fn new(app: AppHandle, history: DiskHistory, history_path: Option<PathBuf>) -> Self {
        Self {
            app,
            engine: HealthEngine::new(),
            forecaster: DiskForecaster::new(history),
            history_path,
            elevated: None,
        }
    }
}

impl Publisher for TrayPublisher {
    fn publish(&mut self, state: &AppState) -> bool {
        let report = state.latest.as_ref().map(|s| {
            // SPEC-0008 §3.2: None when the local date is unknown.
            let wt = (s.wall != 0)
                .then(|| forecast_io::local_day(s.wall))
                .flatten()
                .map(|day| WallTime { unix: s.wall, day });
            let fs = self.forecaster.observe(s.disk.as_ref(), wt);
            if fs.history_changed
                && let Some(p) = &self.history_path
            {
                forecast_io::save_logged(p, self.forecaster.history());
            }
            let started = Instant::now();
            let report = self.engine.step(
                s,
                state.processes.as_ref(),
                fs.forecast.as_ref(),
                started,
                sampler::system::now_unix(),
            );
            log_step(&report, started.elapsed());
            report
        });
        // Read before the AppState lock: never nested (SPEC-0004 §3.3).
        let fixture = self
            .app
            .try_state::<PanelFixture>()
            .is_some_and(|f| f.0.is_some());
        let visible = report.is_some() && !fixture && panel::is_visible(&self.app);
        let seq = report.as_ref().zip(state.latest.as_ref()).map(|(r, s)| {
            // Brief lock; no AppKit while held. The report's own inputs go
            // with it, so `get_snapshot` never pairs it with a newer sample.
            panel_feed::record(
                &mut state::lock(&self.app.state::<SharedAppState>()),
                r,
                s,
                state.processes.as_ref(),
            )
        });
        let elevate = render(&self.app, state, report.as_ref()).elevate_processes;
        if self.elevated != Some(elevate) {
            log::info!(
                "tray: process elevation {}",
                if elevate { "on" } else { "off" }
            );
            self.elevated = Some(elevate);
        }
        if let (Some(r), Some(seq)) = (&report, seq) {
            let forced = self.app.try_state::<ForcedLevel>().and_then(|f| f.0);
            panel_feed::emit_live(visible, fixture, forced, state, r, seq, &self.app);
        }
        elevate
    }
}
