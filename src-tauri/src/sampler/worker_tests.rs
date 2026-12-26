//! AC-11: `execute` with a fake publisher, a fake process runner and the real
//! `Scheduler` and collectors (they read this Mac).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use super::*;
use crate::sampler::schedule::JobSet;
use crate::state::AppState;

#[derive(Default)]
struct Seen {
    published: Vec<AppState>,
    /// What the state held when the publisher ran (locked by the publisher).
    stored_before_publish: Vec<Option<Sample>>,
    process_used: Vec<u64>,
    /// `readable_count` of `AppState.processes` when the publisher ran.
    processes_before_publish: Vec<Option<usize>>,
    /// What `FakeProcs::refresh` returns next; `None` once empty.
    queued: VecDeque<Option<ProcessSnapshot>>,
}

struct FakePublisher {
    state: Arc<SharedAppState>,
    seen: Arc<Mutex<Seen>>,
    elevate: bool,
}

impl Publisher for FakePublisher {
    fn publish(&mut self, snapshot: &AppState) -> bool {
        // try_lock: a lock still held by the worker would fail here instead of
        // deadlocking the test.
        let guard = self
            .state
            .try_lock()
            .expect("publish runs with no lock held");
        let mut seen = self.seen.lock().unwrap();
        seen.stored_before_publish.push(guard.latest.clone());
        let stored = guard.processes.as_ref().map(|p| p.readable_count);
        seen.processes_before_publish.push(stored);
        seen.published.push(snapshot.clone());
        self.elevate
    }
}

struct FakeProcs(Arc<Mutex<Seen>>);

impl ProcessRunner for FakeProcs {
    fn refresh(&mut self, used_bytes: u64) -> Option<ProcessSnapshot> {
        let mut seen = self.0.lock().unwrap();
        seen.process_used.push(used_bytes);
        seen.queued.pop_front().flatten()
    }
}

type TestWorker = Worker<FakePublisher, FakeProcs>;

fn worker(elevate: bool) -> (TestWorker, Arc<SharedAppState>, Arc<Mutex<Seen>>) {
    let state = Arc::new(SharedAppState::default());
    let seen = Arc::new(Mutex::new(Seen::default()));
    let publisher = FakePublisher {
        state: Arc::clone(&state),
        seen: Arc::clone(&seen),
        elevate,
    };
    let w = Worker::new(publisher, FakeProcs(Arc::clone(&seen)), Instant::now());
    (w, state, seen)
}

fn plan(jobs: &[Job]) -> Plan {
    Plan {
        run: JobSet::of(jobs),
        ..Plan::default()
    }
}

#[test]
fn start_publishes_nothing_and_first_tick_stores_before_publishing() {
    let (mut w, state, seen) = worker(false);
    let start = w.sched.handle(Event::Start, Instant::now());
    w.execute(Event::Start, start, Duration::ZERO, &state);
    assert!(seen.lock().unwrap().published.is_empty());
    std::thread::sleep(Duration::from_millis(50));
    w.execute(Event::Due, plan(&Job::ALL), Duration::ZERO, &state);

    let seen = seen.lock().unwrap();
    assert_eq!(seen.published.len(), 1);
    let published = seen.published[0].latest.clone().expect("a sample");
    assert_eq!(seen.stored_before_publish[0].as_ref(), Some(&published));
    assert!(published.disk.is_some(), "both disk reads ran");
    // Fast ran in this plan: Processes got this plan's `used`.
    assert_eq!(seen.process_used, vec![published.memory.used]);
}

#[test]
fn elevate_is_fed_back_to_the_scheduler() {
    let (mut w, state, _) = worker(true);
    assert!(!w.sched.elevated());
    w.execute(Event::Due, plan(&[Job::Fast]), Duration::ZERO, &state);
    assert!(w.sched.elevated());
}

#[test]
fn processes_without_fast_uses_the_latest_sample() {
    let (mut w, state, seen) = worker(false);
    w.execute(Event::Due, plan(&[Job::Fast]), Duration::ZERO, &state);
    let latest_used = state::lock(&state).latest.as_ref().unwrap().memory.used;
    w.execute(Event::Due, plan(&[Job::Processes]), Duration::ZERO, &state);
    assert_eq!(seen.lock().unwrap().process_used, vec![latest_used]);
}

fn marked_snapshot(readable_count: usize) -> ProcessSnapshot {
    ProcessSnapshot {
        at: Instant::now(),
        apps: Vec::new(),
        system_bucket_bytes: 0,
        readable_count,
        unreadable_count: 0,
        logical_cpus: 10,
        present_system: Vec::new(),
    }
}

#[test]
fn a_refused_refresh_keeps_the_previous_snapshot() {
    let (mut w, state, seen) = worker(false);
    seen.lock().unwrap().queued = VecDeque::from([Some(marked_snapshot(7)), None]);
    w.execute(Event::Due, plan(&Job::ALL), Duration::ZERO, &state);
    w.execute(Event::Due, plan(&Job::ALL), Duration::ZERO, &state);
    let seen = seen.lock().unwrap();
    assert_eq!(seen.process_used.len(), 2);
    // Stored under the sample's lock, before the publisher ran, both times.
    assert_eq!(seen.processes_before_publish, vec![Some(7), Some(7)]);
    let published: Vec<_> = seen
        .published
        .iter()
        .map(|s| s.processes.as_ref().map(|p| p.readable_count))
        .collect();
    assert_eq!(published, vec![Some(7), Some(7)]);
}

#[test]
fn processes_before_any_memory_sample_is_skipped() {
    let (mut w, state, seen) = worker(false);
    w.execute(Event::Due, plan(&[Job::Processes]), Duration::ZERO, &state);
    let seen = seen.lock().unwrap();
    assert!(seen.process_used.is_empty());
    assert!(seen.published.is_empty(), "no Sample before Fast succeeded");
}

#[test]
fn disk_only_wake_keeps_the_fast_time() {
    let (mut w, state, seen) = worker(false);
    w.execute(Event::Due, plan(&[Job::Fast]), Duration::ZERO, &state);
    w.execute(Event::Due, plan(&[Job::DiskFree]), Duration::ZERO, &state);
    let seen = seen.lock().unwrap();
    assert_eq!(seen.published.len(), 2);
    let a = seen.published[0].latest.as_ref().unwrap();
    let b = seen.published[1].latest.as_ref().unwrap();
    assert_eq!(a.at, b.at);
    // Elsewhere one read fills the whole disk sample (SPEC-0031 §3.6).
    #[cfg(target_os = "macos")]
    assert_eq!(b.disk, None, "None until both disk reads succeeded");
}

#[test]
fn sample_line_has_the_documented_fields() {
    let (mut w, state, _) = worker(false);
    w.execute(Event::Due, plan(&Job::ALL), Duration::ZERO, &state);
    let line = sample_line(state::lock(&state).latest.as_ref().unwrap());
    for key in [
        "pressure=",
        "pressure_pct=",
        "used=",
        "app=",
        "wired=",
        "compressed=",
        "swap_used=",
        "swapouts_per_sec=",
        "cpu=",
        "thermal=",
        "low_power=",
        "available=",
        "real_free=",
        "uptime=",
    ] {
        assert!(line.contains(key), "{key} missing in {line}");
    }
}

/// SPEC-0007 §3.9: epoch 0 from start, +1 per later rebaseline, carried in
/// disk-only republishes; front pids drained into the fast sample.
#[test]
fn epoch_and_front_pids() {
    let (w, state, seen) = worker(false);
    let front = Arc::new(super::frontmost::FrontSource::default());
    let mut w = w.with_front(Arc::clone(&front));
    let rebaseline = Plan {
        rebaseline: true,
        ..Plan::default()
    };
    w.execute(Event::Start, rebaseline, Duration::ZERO, &state);
    front.lock().unwrap().push(42);
    w.execute(Event::Due, plan(&[Job::Fast]), Duration::ZERO, &state);
    w.execute(Event::DidWake, rebaseline, Duration::ZERO, &state);
    w.execute(Event::Due, plan(&[Job::DiskFree]), Duration::ZERO, &state);
    w.execute(Event::Due, plan(&[Job::Fast]), Duration::ZERO, &state);
    let seen = seen.lock().unwrap();
    let samples: Vec<(u32, Vec<i32>)> = seen
        .published
        .iter()
        .map(|s| {
            let s = s.latest.as_ref().unwrap();
            (s.epoch, s.front_pids.clone())
        })
        .collect();
    // Windows looks for itself which app is in front: a real pid can be there too.
    #[cfg(target_os = "windows")]
    {
        let epochs: Vec<u32> = samples.iter().map(|(epoch, _)| *epoch).collect();
        assert_eq!(epochs, [0, 1, 1]);
        assert!(samples[0].1.contains(&42), "{samples:?}");
        assert_eq!(samples[1].1, samples[0].1, "a republish keeps the pids");
    }
    #[cfg(not(target_os = "windows"))]
    assert_eq!(
        samples,
        vec![(0, vec![42]), (1, vec![42]), (1, vec![42])],
        "republish keeps the fast sample's pids; current pid stays"
    );
}

/// SPEC-0031 AC-6: a wake raises the epoch before the next sample, and drops only
/// the timer that waited over the sleep.
#[cfg(not(target_os = "macos"))]
#[test]
fn a_wake_raises_the_epoch() {
    let (mut w, state, seen) = worker(false);
    w.step(Event::Start, Duration::ZERO, &state);
    w.execute(Event::Due, plan(&[Job::Fast]), Duration::ZERO, &state);
    assert!(w.after_sleep(Event::Due, &state));
    assert_eq!(seen.lock().unwrap().published.len(), 1, "no sample yet");
    w.execute(Event::Due, plan(&[Job::Fast]), Duration::ZERO, &state);
    assert!(!w.after_sleep(Event::PanelShown, &state), "it still runs");
    w.execute(Event::Due, plan(&[Job::Fast]), Duration::ZERO, &state);
    let seen = seen.lock().unwrap();
    let samples = seen.published.iter().map(|s| s.latest.as_ref().unwrap());
    let seen: Vec<_> = samples
        .map(|s| (s.epoch, s.memory.swapouts_per_sec))
        .collect();
    assert_eq!(
        seen,
        [(0, 0.0), (1, 0.0), (2, 0.0)],
        "and the rates restart"
    );
}

/// SPEC-0030 §3.4: macOS always knows which app is in front.
#[cfg(target_os = "macos")]
#[test]
fn front_is_always_known_on_macos() {
    let (w, state, seen) = worker(false);
    let front = Arc::new(super::frontmost::FrontSource::default());
    let mut w = w.with_front(Arc::clone(&front));
    w.execute(Event::Due, plan(&[Job::Fast]), Duration::ZERO, &state);
    front.lock().unwrap().push(42);
    w.execute(Event::Due, plan(&[Job::Fast]), Duration::ZERO, &state);
    let seen = seen.lock().unwrap();
    assert_eq!(seen.published.len(), 2);
    for s in &seen.published {
        assert!(s.latest.as_ref().unwrap().front_known);
    }
}

/// SPEC-0004 rule 10: only a paused worker asks about the display.
#[test]
fn a_timeout_in_a_dark_wake_is_not_a_resume() {
    assert_eq!(timeout_event(true, || true), Event::DarkWake);
    assert_eq!(timeout_event(true, || false), Event::Due);
    let asked = std::cell::Cell::new(false);
    let ask = || {
        asked.set(true);
        true
    };
    assert_eq!(timeout_event(false, ask), Event::Due);
    assert!(!asked.get(), "no display call on a normal tick");
}
