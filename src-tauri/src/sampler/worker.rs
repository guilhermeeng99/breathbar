//! The sampler thread (SPEC-0004 §3.7): QoS, the loop, `execute`, the log lines
//! of §3.10 and rate-limited collector errors.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use super::cpu::CpuReader;
#[cfg(target_os = "macos")]
use super::disk::DiskUpdate;
use super::disk::{self, DiskParts};
use super::drift::DriftStats;
use super::frontmost::{self, FrontSource};
use super::memory::MemoryReader;
use super::schedule::{Event, Job, Plan, Scheduler};
use super::sysctl::CollectError;
use super::{CpuSample, DiskSample, MemorySample, Msg, Publisher, Sample, ThermalState, system};
use crate::processes::{self, ProcessSnapshot};
use crate::state::{self, SharedAppState};

/// A collector error kind is logged at most once per this period.
const ERROR_LOG_PERIOD: Duration = Duration::from_secs(600);

/// The process job, implemented by SPEC-0005's `ProcessSampler`. `None` keeps
/// the previous snapshot.
pub trait ProcessRunner {
    fn refresh(&mut self, used_bytes: u64) -> Option<ProcessSnapshot>;
}

#[cfg(not(target_os = "macos"))]
pub use super::qos::set_utility_qos;

/// Moves the calling thread to the utility QoS class. Returns the call's rc.
#[cfg(target_os = "macos")]
pub fn set_utility_qos() -> i32 {
    // SAFETY: only changes the calling thread's own QoS class.
    unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0) }
}

/// The calling thread's QoS class as its raw value.
#[cfg(all(test, target_os = "macos"))]
pub fn current_qos() -> u32 {
    let mut class: u32 = 0;
    let mut relative: libc::c_int = 0;
    // SAFETY: `qos_class_t` is a repr(u32) enum, so a u32 out-pointer has the
    // right size; reading it as u32 accepts any value the kernel writes.
    unsafe {
        libc::pthread_get_qos_class_np(libc::pthread_self(), (&raw mut class).cast(), &mut relative)
    };
    class
}

/// The values the fast job read last.
#[derive(Clone, Debug)]
struct FastParts {
    at: Instant,
    wall: u64,
    memory: MemorySample,
    cpu: CpuSample,
    thermal: ThermalState,
    low_power: bool,
    uptime_secs: u64,
    front_pids: Vec<i32>,
    front_known: bool,
}

/// Logs each (job, error kind) at most once per `ERROR_LOG_PERIOD`.
#[derive(Default)]
struct ErrorLog {
    seen: HashMap<(&'static str, &'static str), (Instant, u32)>,
}

impl ErrorLog {
    fn log(&mut self, job: &'static str, error: &CollectError) {
        let now = Instant::now();
        let entry = self
            .seen
            .entry((job, error.kind()))
            .or_insert((now, u32::MAX));
        if entry.1 != u32::MAX && now.duration_since(entry.0) < ERROR_LOG_PERIOD {
            entry.1 += 1;
            return;
        }
        let repeats = if entry.1 == u32::MAX { 0 } else { entry.1 };
        log::error!("sampler: {job} failed: {error} (repeated {repeats}×)");
        *entry = (now, 0);
    }
}

pub struct Worker<P, R> {
    pub(super) sched: Scheduler,
    memory: Option<MemoryReader>,
    cpu: CpuReader,
    disk: DiskParts,
    fast: Option<FastParts>,
    publisher: P,
    procs: R,
    errors: ErrorLog,
    drift: DriftStats,
    pending_cause: Option<&'static str>,
    /// Wake rebaselines seen; the first (`Start`) is epoch 0 (SPEC-0007 §3.9).
    rebaselines: u32,
    front: Option<Arc<FrontSource>>,
    /// SPEC-0012's debug-only `BREATHBAR_FAKE_DISK`: replaces the built disk.
    fake_disk: Option<DiskSample>,
}

impl<P: Publisher, R: ProcessRunner> Worker<P, R> {
    /// `procs` is created (and primed) before `now` is read (rule 1).
    pub fn new(publisher: P, procs: R, now: Instant) -> Self {
        Self {
            sched: Scheduler::new(now),
            memory: None,
            cpu: CpuReader::new(),
            disk: DiskParts::default(),
            fast: None,
            publisher,
            procs,
            errors: ErrorLog::default(),
            drift: DriftStats::new(now),
            pending_cause: None,
            rebaselines: 0,
            front: None,
            fake_disk: None,
        }
    }

    /// The frontmost-app source the fast job drains (SPEC-0007).
    pub fn with_front(mut self, front: Arc<FrontSource>) -> Self {
        self.front = Some(front);
        self
    }

    /// SPEC-0012 §3.10: the disk jobs still run, but samples carry `fake`.
    pub fn with_fake_disk(mut self, fake: Option<DiskSample>) -> Self {
        self.fake_disk = fake;
        self
    }

    /// 0 at start, +1 per rebaseline after the first.
    pub fn epoch(&self) -> u32 {
        self.rebaselines.saturating_sub(1)
    }

    /// Feeds one event to the scheduler and runs its plan.
    pub fn step(&mut self, event: Event, late: Duration, state: &SharedAppState) {
        let now = Instant::now();
        if event == Event::Due {
            self.drift.record(late);
        }
        let plan = self.sched.handle(event, now);
        match event {
            Event::WillSleep => log::info!("sampler: paused (will sleep)"),
            Event::DidWake => log::info!("sampler: resumed (did wake)"),
            Event::DarkWake => log::info!("sampler: still paused (display asleep)"),
            _ => {}
        }
        // Objective-C objects autoreleased by the collectors are freed every tick.
        #[cfg(target_os = "macos")]
        objc2::rc::autoreleasepool(|_| self.execute(event, plan, late, state));
        #[cfg(not(target_os = "macos"))]
        self.execute(event, plan, late, state);
        if let Some(summary) = self.drift.take_if_due(Instant::now()) {
            let open = self.sched.panel_open();
            log::info!("sampler: drift 10 min: {summary} panel_open={open}");
        }
    }

    pub fn execute(&mut self, event: Event, plan: Plan, late: Duration, state: &SharedAppState) {
        let started = Instant::now();
        if plan.rebaseline {
            self.rebaselines = self.rebaselines.saturating_add(1);
            if let Err(e) = self.cpu.rebaseline() {
                self.errors.log("Fast", &e);
            }
            if let Some(m) = &mut self.memory {
                m.rebaseline();
            }
        }
        if plan.safety_net {
            log::warn!("sampler: resumed (safety net: no didWake received)");
            self.pending_cause = Some("safety_net");
        }
        if plan.run.is_empty() {
            return;
        }
        let mut processes = None;
        for job in plan.run.iter() {
            match job {
                Job::Fast => self.run_fast(),
                // One volume, one read (SPEC-0031 §3.6).
                #[cfg(not(target_os = "macos"))]
                Job::DiskFree | Job::DiskAvailable => match super::volume::read() {
                    Ok(read) => self.disk = disk::one_volume(read),
                    Err(e) => self.errors.log("Disk", &e),
                },
                #[cfg(target_os = "macos")]
                Job::DiskFree => match disk::read_real_free() {
                    Ok(v) => self.disk = disk::merge(self.disk, DiskUpdate::RealFree(v)),
                    Err(e) => self.errors.log("DiskFree", &e),
                },
                #[cfg(target_os = "macos")]
                Job::DiskAvailable => match disk::read_available() {
                    Ok((capacity, available)) => {
                        let update = DiskUpdate::Available {
                            capacity,
                            available,
                        };
                        self.disk = disk::merge(self.disk, update);
                    }
                    Err(e) => self.errors.log("DiskAvailable", &e),
                },
                // `fast` holds this plan's MemorySample when Fast ran and
                // succeeded, else the latest sample's.
                Job::Processes => match &self.fast {
                    Some(f) => processes = self.procs.refresh(f.memory.used),
                    None => log::debug!("sampler: no memory sample yet, process job skipped"),
                },
            }
        }
        let cause = self
            .pending_cause
            .take()
            .map_or(String::new(), |c| format!(" cause={c}"));
        log::debug!(
            "sampler: ran {} on={event:?} late={}ms took={}ms{cause}",
            plan.run,
            late.as_millis(),
            started.elapsed().as_millis()
        );
        let Some(f) = self.fast.clone() else { return };
        let sample = Sample {
            at: f.at,
            wall: f.wall,
            memory: f.memory,
            cpu: f.cpu,
            disk: self.fake_disk.clone().or_else(|| self.disk.sample()),
            thermal: f.thermal,
            low_power: f.low_power,
            uptime_secs: f.uptime_secs,
            epoch: self.epoch(),
            front_pids: f.front_pids,
            front_known: f.front_known,
        };
        log::debug!("sampler: sample {}", sample_line(&sample));
        let snapshot = {
            let mut guard = state::lock(state);
            guard.latest = Some(sample);
            if processes.is_some() {
                guard.processes = processes;
            }
            guard.clone()
        };
        let elevate = self.publisher.publish(&snapshot);
        self.sched.set_elevated(elevate);
    }

    /// The wake that no message told about. True: `event` was only the timer from
    /// before the sleep, and is done.
    #[cfg(not(target_os = "macos"))]
    fn after_sleep(&mut self, event: Event, state: &SharedAppState) -> bool {
        self.step(Event::DidWake, Duration::ZERO, state);
        event == Event::Due
    }

    fn run_fast(&mut self) {
        let now = Instant::now();
        if self.memory.is_none() {
            match MemoryReader::new() {
                Ok(reader) => self.memory = Some(reader),
                Err(e) => return self.errors.log("Fast", &e),
            }
        }
        let Some(reader) = self.memory.as_mut() else {
            return;
        };
        let (memory, pressure_error) = match reader.read(now) {
            Ok(read) => read,
            Err(e) => return self.errors.log("Fast", &e),
        };
        if let Some(e) = pressure_error {
            self.errors.log("Fast", &e);
        }
        let total_pct = match self.cpu.read() {
            Ok(pct) => pct,
            Err(e) => return self.errors.log("Fast", &e),
        };
        let (sys, thermal_error) = match system::read(self.fast.as_ref().map(|f| f.thermal)) {
            Ok(read) => read,
            Err(e) => return self.errors.log("Fast", &e),
        };
        if let Some(e) = thermal_error {
            self.errors.log("Fast", &e);
        }
        // No observer there: ask before each drain (SPEC-0031 §3.8).
        #[cfg(not(target_os = "macos"))]
        if let Some(front) = &self.front {
            frontmost::poll(front);
        }
        let front_pids: Vec<i32> = self
            .front
            .as_deref()
            .map(frontmost::drain)
            .unwrap_or_default();
        self.fast = Some(FastParts {
            at: now,
            wall: system::now_unix(),
            memory,
            cpu: CpuSample { total_pct },
            thermal: sys.thermal,
            low_power: sys.low_power,
            uptime_secs: sys.uptime_secs,
            front_pids,
            front_known: self.front.as_deref().is_none_or(frontmost::known),
        });
    }
}

fn gib(bytes: u64) -> String {
    format!("{:.2}GB", bytes as f64 / (1u64 << 30) as f64)
}

fn gb(bytes: Option<u64>) -> String {
    bytes.map_or("n/a".into(), |b| format!("{:.1}GB", b as f64 / 1e9))
}

/// The `sample` log line of §3.10 (memory binary, disk decimal).
pub fn sample_line(s: &Sample) -> String {
    let m = &s.memory;
    format!(
        "pressure={:?} pressure_pct={} used={} app={} wired={} compressed={} swap_used={} \
         swapouts_per_sec={:.0} cpu={:.1}% thermal={:?} low_power={} available={} real_free={} uptime={}s",
        m.pressure,
        m.pressure_pct,
        gib(m.used),
        gib(m.app),
        gib(m.wired),
        gib(m.compressed),
        gib(m.swap_used),
        m.swapouts_per_sec,
        s.cpu.total_pct,
        s.thermal,
        s.low_power,
        gb(s.disk.as_ref().map(|d| d.available)),
        gb(s.disk.as_ref().map(|d| d.real_free)),
        s.uptime_secs
    )
}

/// A timeout is `Due`, except while paused with the display asleep: macOS wakes
/// for maintenance without `didWake`, and nobody is watching (rule 10).
fn timeout_event(paused: bool, display_asleep: impl FnOnce() -> bool) -> Event {
    if paused && display_asleep() {
        Event::DarkWake
    } else {
        Event::Due
    }
}

/// The thread body. Never returns while the app runs (a `Sender` is always alive).
pub fn run(
    app: AppHandle,
    rx: Receiver<Msg>,
    publisher: impl Publisher,
    front: Arc<FrontSource>,
    fake_disk: Option<DiskSample>,
) {
    match set_utility_qos() {
        0 => log::info!("sampler: started (qos=utility)"),
        #[cfg(target_os = "macos")]
        rc => log::error!(
            "sampler: started (qos=default, pthread_set_qos_class_self_np returned {rc})"
        ),
        #[cfg(not(target_os = "macos"))]
        rc => log::error!("sampler: started (normal priority, code {rc})"),
    }
    // SPEC-0005: created and primed before `now`, so the first `Processes` job
    // (start delay 1 s) is well past `primed_at() + 250 ms`.
    let procs = processes::start();
    let state = app.state::<SharedAppState>();
    if procs.is_none() {
        state::lock(&state).processes_unavailable = true;
    }
    let mut worker = Worker::new(publisher, procs, Instant::now())
        .with_front(front)
        .with_fake_disk(fake_disk);
    worker.step(Event::Start, Duration::ZERO, &state);
    #[cfg(not(target_os = "macos"))]
    let mut sleep = super::meters::SleepWatch::default();
    loop {
        let deadline = worker.sched.deadline();
        let wait = deadline.saturating_duration_since(Instant::now());
        let (event, late) = match rx.recv_timeout(wait) {
            Ok(msg) => (Event::from(msg), Duration::ZERO),
            Err(RecvTimeoutError::Timeout) => (
                timeout_event(worker.sched.paused(), system::display_asleep),
                Instant::now().saturating_duration_since(deadline),
            ),
            Err(RecvTimeoutError::Disconnected) => break,
        };
        // No message tells about a sleep there (SPEC-0031 §3.7): a wake is
        // handled first, and only then an event that is not the timer.
        #[cfg(not(target_os = "macos"))]
        {
            let overdue = Instant::now().saturating_duration_since(deadline);
            if sleep.slept(system::time_asleep(), overdue) && worker.after_sleep(event, &state) {
                continue;
            }
        }
        worker.step(event, late, &state);
    }
    log::warn!("sampler: channel closed, thread ends");
}

#[cfg(test)]
#[path = "worker_tests.rs"]
mod tests;
