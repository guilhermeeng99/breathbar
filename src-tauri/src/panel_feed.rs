//! The panel feed (SPEC-0009 §3.2, §3.4): `health:update` while the panel is
//! open, `get_snapshot`, and the debug-only fixture mode. The decisions are
//! pure functions over a `SnapshotSink`, so tests use a fake emitter.

use std::path::Path;
use std::time::Instant;

use tauri::{AppHandle, Emitter, Manager};

use crate::health::{HealthReport, Level};
use crate::panel::WINDOW_LABEL;
use crate::panel_dto::{self, PanelSnapshot};
use crate::processes::ProcessSnapshot;
use crate::quit::{self, QuitInputs};
use crate::sampler::Sample;
use crate::state::{self, AppState, PanelSource, SharedAppState};
use crate::tray::{ForcedLevel, shown_report};

/// Managed: `BREATHBAR_PANEL_FIXTURE` (debug builds), read once in `setup`.
/// `Some` replaces every snapshot and turns emission off.
pub struct PanelFixture(pub Option<PanelSnapshot>);

/// Where `health:update` goes. `AppHandle` emits to the panel window only.
pub trait SnapshotSink {
    fn send(&self, snapshot: &PanelSnapshot) -> Result<(), String>;
}

impl SnapshotSink for AppHandle {
    fn send(&self, snapshot: &PanelSnapshot) -> Result<(), String> {
        self.emit_to(WINDOW_LABEL, "health:update", snapshot)
            .map_err(|e| e.to_string())
    }
}

/// Writes the report, the sample and processes it was computed from, and
/// bumps `panel_seq`, in the caller's (brief) lock. Returns the new `seq`.
pub fn record(
    state: &mut AppState,
    report: &HealthReport,
    sample: &Sample,
    processes: Option<&ProcessSnapshot>,
) -> u64 {
    state.health = Some(report.clone());
    state.panel_source = Some(PanelSource {
        sample: sample.clone(),
        processes: processes.cloned(),
    });
    state.panel_seq += 1;
    state.panel_seq
}

/// The quit inputs for one snapshot: refreshes the tracker (SPEC-0014 §3.5).
/// Only for a shown panel: `get_snapshot` and the visible emit path.
fn quit_inputs(app: &AppHandle) -> QuitInputs {
    QuitInputs {
        phases: quit::tracker(app)
            .map(|t| quit::view(&t, Instant::now()))
            .unwrap_or_default(),
        deny: quit::deny_context(app),
    }
}

/// Builds and sends one snapshot when the panel is `visible` and no fixture
/// is set. Otherwise nothing is built (NFR-1), and `quit` is never called.
/// Returns whether it sent.
#[allow(clippy::too_many_arguments)]
pub fn emit_live(
    visible: bool,
    fixture_mode: bool,
    forced: Option<Level>,
    state: &AppState,
    report: &HealthReport,
    seq: u64,
    quit: impl FnOnce() -> QuitInputs,
    sink: &impl SnapshotSink,
) -> bool {
    if !visible || fixture_mode {
        return false;
    }
    let Some(sample) = &state.latest else {
        return false;
    };
    let procs = state.processes.as_ref();
    let shown = shown_report(forced, report, procs);
    let quit = quit();
    let snap = panel_dto::build(
        sample,
        procs,
        state.processes_unavailable,
        &shown,
        seq,
        &quit,
        &state.access,
    );
    match sink.send(&snap) {
        Ok(()) => {
            log::debug!("panel: health:update seq={seq} apps={}", snap.app_rows());
            true
        }
        Err(e) => {
            log::error!("panel: health:update failed: {e}");
            false
        }
    }
}

/// `get_snapshot`'s answer from an unlocked clone: the fixture (with
/// `seq = 1`) when set, else `None` until the first report exists.
pub fn snapshot_for(
    fixture: Option<&PanelSnapshot>,
    forced: Option<Level>,
    state: &AppState,
    quit: impl FnOnce() -> QuitInputs,
) -> Option<PanelSnapshot> {
    if let Some(f) = fixture {
        return Some(PanelSnapshot {
            seq: 1,
            ..f.clone()
        });
    }
    // Not `latest`/`processes`: the sampler writes those before the report
    // for them exists, so they may be one tick ahead of `health`.
    let (source, report) = (state.panel_source.as_ref()?, state.health.as_ref()?);
    let procs = source.processes.as_ref();
    let shown = shown_report(forced, report, procs);
    Some(panel_dto::build(
        &source.sample,
        procs,
        state.processes_unavailable,
        &shown,
        state.panel_seq,
        &quit(),
        &state.access,
    ))
}

/// The command's body: one brief lock to clone, then build unlocked.
pub fn get_snapshot(app: &AppHandle, shared: &SharedAppState) -> Option<PanelSnapshot> {
    let fixture = app.try_state::<PanelFixture>();
    let forced = app.try_state::<ForcedLevel>().and_then(|f| f.0);
    let fixture = fixture.as_ref().and_then(|f| f.0.as_ref());
    if fixture.is_some() {
        return snapshot_for(fixture, forced, &AppState::default(), || quit_inputs(app));
    }
    let state = {
        let guard = state::lock(shared);
        AppState {
            health: guard.health.clone(),
            panel_seq: guard.panel_seq,
            panel_source: guard.panel_source.clone(),
            processes_unavailable: guard.processes_unavailable,
            access: guard.access.clone(),
            ..AppState::default()
        }
    };
    // Outside the AppState lock (SPEC-0014 §3.5).
    snapshot_for(None, forced, &state, || quit_inputs(app))
}

/// The visible `health:update` path (publisher): same inputs as `get_snapshot`.
pub fn emit_for(
    app: &AppHandle,
    visible: bool,
    fixture: bool,
    forced: Option<Level>,
    state: &AppState,
    report: &HealthReport,
    seq: u64,
) -> bool {
    emit_live(
        visible,
        fixture,
        forced,
        state,
        report,
        seq,
        || quit_inputs(app),
        app,
    )
}

/// Publishes the current data again with a new `seq` (SPEC-0019 §3.4: the
/// access state changed). Nothing before the first report; emitted only while
/// the panel is visible and no fixture is set (NFR-1), like a sampler tick.
pub fn republish(app: &AppHandle) {
    let fixture = app
        .try_state::<PanelFixture>()
        .is_some_and(|f| f.0.is_some());
    let visible = !fixture && crate::panel::is_visible(app);
    let Some((state, report, seq)) = bump_seq(&mut state::lock(&app.state::<SharedAppState>()))
    else {
        return;
    };
    let forced = app.try_state::<ForcedLevel>().and_then(|f| f.0);
    emit_for(app, visible, fixture, forced, &state, &report, seq);
}

/// `republish`'s locked part: bumps `panel_seq` and returns what the emit
/// builds from (the published report's own sample and processes), or `None`
/// before the first report.
pub fn bump_seq(state: &mut AppState) -> Option<(AppState, HealthReport, u64)> {
    let report = state.health.clone()?;
    let source = state.panel_source.clone()?;
    state.panel_seq += 1;
    let view = AppState {
        latest: Some(source.sample),
        processes: source.processes,
        processes_unavailable: state.processes_unavailable,
        access: state.access.clone(),
        ..AppState::default()
    };
    Some((view, report, state.panel_seq))
}

/// Parses a fixture file into a snapshot.
pub fn read_fixture(path: &Path) -> Result<PanelSnapshot, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// `BREATHBAR_PANEL_FIXTURE=/abs/path.json` in debug builds; release builds
/// ignore it. An unreadable or invalid file is logged and ignored.
pub fn fixture_from_env(forced: Option<Level>) -> PanelFixture {
    #[cfg(debug_assertions)]
    {
        let Some(value) = std::env::var_os("BREATHBAR_PANEL_FIXTURE") else {
            return PanelFixture(None);
        };
        let path = Path::new(&value);
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        match read_fixture(path) {
            Ok(snap) => {
                log::info!("panel: fixture mode {name}");
                if forced.is_some() {
                    log::warn!(
                        "panel: BREATHBAR_FORCE_LEVEL ignored for the panel (BREATHBAR_PANEL_FIXTURE wins)"
                    );
                }
                PanelFixture(Some(snap))
            }
            Err(e) => {
                log::error!("panel: fixture {name} ignored: {e}");
                PanelFixture(None)
            }
        }
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = forced;
        PanelFixture(None)
    }
}

#[cfg(test)]
#[path = "panel_feed_tests.rs"]
mod tests;
