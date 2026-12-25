//! AC-3: the feed's decisions with a fake emitter.

use std::cell::RefCell;
use std::time::Instant;

use super::*;
use crate::health::causes::CulpritKey;
use crate::health::tests::{Stream, app, snapshot};
use crate::panel_dto::health::LevelDto;
use crate::processes::ProcessSnapshot;
use crate::quit::{QuitSource, QuitTracker};

#[derive(Default)]
struct FakeSink(RefCell<Vec<PanelSnapshot>>);

impl SnapshotSink for FakeSink {
    fn send(&self, snapshot: &PanelSnapshot) -> Result<(), String> {
        self.0.borrow_mut().push(snapshot.clone());
        Ok(())
    }
}

const MB: u64 = 1 << 20;

fn procs() -> ProcessSnapshot {
    snapshot(
        Instant::now(),
        vec![
            app("com.test.big", "Big", 10, 900 * MB, 1.0),
            app("com.test.small", "Small", 11, 100 * MB, 2.0),
        ],
    )
}

/// An Ok report and a state holding its sample and the process snapshot.
fn ok_state() -> (AppState, HealthReport) {
    let mut s = Stream::new();
    let report = s.at(0).clone();
    let state = AppState {
        latest: Some(s.sample.clone()),
        processes: Some(procs()),
        ..AppState::default()
    };
    (state, report)
}

/// `record` with the state's own `latest` and `processes`, as `publish` does.
fn rec(state: &mut AppState, report: &HealthReport) -> u64 {
    let (sample, procs) = (state.latest.clone().unwrap(), state.processes.clone());
    record(state, report, &sample, procs.as_ref())
}

#[test]
fn hidden_builds_and_emits_nothing() {
    let (mut state, report) = ok_state();
    let seq = rec(&mut state, &report);
    let sink = FakeSink::default();
    // SPEC-0014 AC-15 (NFR-1): the quit tracker is not refreshed while hidden.
    let quit = || -> QuitSource { panic!("quit inputs built while hidden") };
    assert!(!emit_live(
        false, false, None, &state, &report, seq, false, quit, &sink
    ));
    assert!(sink.0.borrow().is_empty());
}

#[test]
fn visible_emits_once_with_the_published_seq() {
    let (mut state, report) = ok_state();
    rec(&mut state, &report);
    let seq = rec(&mut state, &report);
    let sink = FakeSink::default();
    assert!(emit_live(
        true,
        false,
        None,
        &state,
        &report,
        seq,
        false,
        QuitSource::test,
        &sink
    ));
    let sent = sink.0.borrow();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].seq, 2);
    assert_eq!(sent[0].health.verdict, LevelDto::Ok);
}

#[test]
fn seq_grows_by_one_per_publish() {
    let (mut state, report) = ok_state();
    let seqs: Vec<u64> = (0..3).map(|_| rec(&mut state, &report)).collect();
    assert_eq!(seqs, [1, 2, 3]);
    assert_eq!(state.health.as_ref(), Some(&report));
}

#[test]
fn fixture_mode_never_emits_and_wins_over_the_forced_level() {
    let (mut state, report) = ok_state();
    let seq = rec(&mut state, &report);
    let sink = FakeSink::default();
    assert!(!emit_live(
        true,
        true,
        Some(Level::Critical),
        &state,
        &report,
        seq,
        false,
        QuitSource::test,
        &sink
    ));
    assert!(sink.0.borrow().is_empty());

    let fixture: PanelSnapshot =
        serde_json::from_str(crate::panel_dto::FIXTURES[1].1).expect("strained fixture");
    let got = snapshot_for(
        Some(&fixture),
        Some(Level::Critical),
        &state,
        false,
        QuitSource::test,
    )
    .unwrap();
    assert_eq!(got.seq, 1);
    assert_eq!(got.health.verdict, LevelDto::Strained);
    assert_eq!(
        PanelSnapshot {
            seq: fixture.seq,
            ..got
        },
        fixture
    );
}

#[test]
fn no_report_no_snapshot() {
    let (state, _) = ok_state();
    assert_eq!(
        snapshot_for(None, None, &state, false, QuitSource::test),
        None
    );
    assert_eq!(
        snapshot_for(None, None, &AppState::default(), false, QuitSource::test),
        None
    );
}

#[test]
fn shown_report_forces_with_the_given_processes() {
    let (state, report) = ok_state();
    assert_eq!(
        shown_report(None, &report, state.processes.as_ref()),
        report
    );
    let shown = shown_report(Some(Level::Critical), &report, state.processes.as_ref());
    assert_eq!(shown.verdict, Level::Critical);
    let keys: Vec<&CulpritKey> = shown.reasons[0].culprits.iter().map(|c| &c.key).collect();
    assert!(
        keys.contains(&&CulpritKey::App("com.test.big".into())),
        "{keys:?}"
    );
}

#[test]
fn snapshot_and_event_use_the_shown_report() {
    let (mut state, report) = ok_state();
    let seq = rec(&mut state, &report);
    let got = snapshot_for(None, Some(Level::Critical), &state, false, QuitSource::test).unwrap();
    assert_eq!(got.health.verdict, LevelDto::Critical);
    assert_eq!(got.seq, seq);
    let sink = FakeSink::default();
    emit_live(
        true,
        false,
        Some(Level::Strained),
        &state,
        &report,
        seq,
        false,
        QuitSource::test,
        &sink,
    );
    assert_eq!(sink.0.borrow()[0].health.verdict, LevelDto::Strained);
}

/// Code review: the sampler writes tick N+1's `latest` and `processes`
/// before the report for it is recorded. `get_snapshot` in that gap must
/// still return report N with sample N, as the event for seq N did.
#[test]
fn snapshot_pairs_the_report_with_its_own_sample() {
    let (mut state, report) = ok_state();
    let seq = rec(&mut state, &report);
    let recorded_wall = state.latest.as_ref().unwrap().wall;
    let sink = FakeSink::default();
    emit_live(
        true,
        false,
        None,
        &state,
        &report,
        seq,
        false,
        QuitSource::test,
        &sink,
    );

    let mut newer = state.latest.clone().unwrap();
    newer.wall = recorded_wall + 2;
    state.latest = Some(newer);
    state.processes = None;

    let got = snapshot_for(None, None, &state, false, QuitSource::test).unwrap();
    assert_eq!(got.seq, seq);
    assert_eq!(got.at_unix, recorded_wall);
    assert_eq!(got, sink.0.borrow()[0]);
}

#[test]
fn invalid_fixture_file_is_an_error() {
    let dir = std::env::temp_dir().join(format!("bb-fixture-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let bad = dir.join("bad.json");
    std::fs::write(&bad, "{\"seq\": 1}").unwrap();
    assert!(read_fixture(&bad).is_err());
    assert!(read_fixture(&dir.join("missing.json")).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// SPEC-0011 §3.3: a failed process sampler reaches both paths as `unavailable`.
#[test]
fn processes_unavailable_reaches_both_paths() {
    use crate::panel_dto::apps::AppsDto;
    let (mut state, report) = ok_state();
    state.processes = None;
    state.processes_unavailable = true;
    let seq = rec(&mut state, &report);
    assert_eq!(
        snapshot_for(None, None, &state, false, QuitSource::test)
            .unwrap()
            .apps,
        AppsDto::Unavailable
    );
    let sink = FakeSink::default();
    emit_live(
        true,
        false,
        None,
        &state,
        &report,
        seq,
        false,
        QuitSource::test,
        &sink,
    );
    assert_eq!(sink.0.borrow()[0].apps, AppsDto::Unavailable);
}

/// SPEC-0019 AC-4: an access change publishes one snapshot with a higher
/// `seq` that carries the new access state; nothing before the first report.
#[test]
fn republish_bumps_seq_and_carries_access() {
    let mut empty = AppState::default();
    assert!(bump_seq(&mut empty).is_none());
    assert_eq!(empty.panel_seq, 0);

    let (mut state, report) = ok_state();
    let seq = rec(&mut state, &report);
    state.access.blocked = Some(vec![]);
    state.access.fda = crate::privacy::FdaState::Granted;
    let (view, shown, next) = bump_seq(&mut state).unwrap();
    assert_eq!(next, seq + 1);
    assert_eq!(state.panel_seq, seq + 1);
    assert_eq!(shown, report);
    let sink = FakeSink::default();
    assert!(emit_live(
        true,
        false,
        None,
        &view,
        &shown,
        next,
        false,
        QuitSource::test,
        &sink
    ));
    let sent = sink.0.borrow();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].seq, seq + 1);
    let access = &sent[0].storage.as_ref().unwrap().access;
    assert!(access.scanned);
    assert_eq!(access.fda, crate::privacy::FdaState::Granted);
}

/// SPEC-0014 AC-23: a request may signal what the panel shows, so the record
/// changes only when a snapshot went out, and never back to an older one.
#[test]
fn the_record_follows_what_was_sent() {
    struct Sink(Result<(), String>);
    impl SnapshotSink for Sink {
        fn send(&self, _: &PanelSnapshot) -> Result<(), String> {
            self.0.clone()
        }
    }
    let tracker = QuitTracker::default();
    let quit = || QuitSource {
        tracker: tracker.clone(),
        ..QuitSource::test()
    };
    let pids = || {
        let shown = tracker.shown("com.test.big")?;
        Some(shown.procs.iter().map(|p| p.0).collect::<Vec<_>>())
    };
    let (mut state, report) = ok_state();
    let seq = rec(&mut state, &report);
    let emit = |state: &AppState, sink| {
        emit_live(true, false, None, state, &report, seq, false, quit, &sink)
    };
    assert!(!emit(&state, Sink(Err("no window".into()))));
    assert_eq!(pids(), None, "not sent");
    assert!(emit(&state, Sink(Ok(()))));
    assert_eq!(pids(), Some(vec![10]));

    // The same data asked for again, then newer data, by `get_snapshot`.
    let big = |pid| vec![app("com.test.big", "Big", pid, 900 * MB, 1.0)];
    state.processes = Some(snapshot(Instant::now(), big(20)));
    let older = state.panel_source.clone();
    rec(&mut state, &report);
    snapshot_for(None, None, &state, false, quit).unwrap();
    assert_eq!(pids(), Some(vec![20]));
    // An answer built from older data arrives late: the panel ignores it.
    state.panel_source = older;
    state.panel_seq = seq;
    snapshot_for(None, None, &state, false, quit).unwrap();
    assert_eq!(pids(), Some(vec![20]));
}
