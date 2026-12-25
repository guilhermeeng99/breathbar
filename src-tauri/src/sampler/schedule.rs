//! The scheduler (SPEC-0004 §3.6): a pure state machine. No I/O and no clock of
//! its own; every input carries `now`, so tests drive it with synthetic times.

use std::fmt;
use std::time::{Duration, Instant};

use super::Msg;

/// Jobs closer together than this run in one wake-up.
pub const TOLERANCE: Duration = Duration::from_millis(250);
/// First tick after start and wake: lets the CPU delta cover a real interval.
const START_DELAY: Duration = Duration::from_secs(1);
/// Paused this long (awake time) without `DidWake`: resume anyway, unless the
/// display is still asleep (rule 10).
pub const PAUSE_SAFETY_NET: Duration = Duration::from_secs(30 * 60);
/// Minimum gap between event-driven fast runs (rule 8).
const COALESCE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Fast,
    DiskFree,
    DiskAvailable,
    Processes,
}

impl Job {
    /// The fixed run order: `Fast` always before `Processes`.
    pub const ALL: [Job; 4] = [Job::Fast, Job::DiskFree, Job::DiskAvailable, Job::Processes];
    const SLOW: [Job; 3] = [Job::DiskFree, Job::DiskAvailable, Job::Processes];

    fn bit(self) -> u8 {
        1 << self as u8
    }

    fn period(self, open: bool, elevated: bool) -> Duration {
        let secs = match (self, open) {
            (Job::Fast, true) | (Job::Processes, true) => 2,
            (Job::Fast, false) => 5,
            (Job::DiskFree, true) => 10,
            (Job::DiskFree, false) => 60,
            (Job::DiskAvailable, _) => 300,
            (Job::Processes, false) if elevated => 5,
            (Job::Processes, false) => 30,
        };
        Duration::from_secs(secs)
    }
}

/// A set of jobs that iterates in `Job::ALL` order.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct JobSet(u8);

impl JobSet {
    pub fn of(jobs: &[Job]) -> Self {
        let mut set = Self::default();
        jobs.iter().for_each(|&j| set.insert(j));
        set
    }
    pub fn insert(&mut self, job: Job) {
        self.0 |= job.bit();
    }
    pub fn contains(self, job: Job) -> bool {
        self.0 & job.bit() != 0
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn iter(self) -> impl Iterator<Item = Job> {
        Job::ALL.into_iter().filter(move |&j| self.contains(j))
    }
}

impl fmt::Display for JobSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<String> = self.iter().map(|j| format!("{j:?}")).collect();
        write!(f, "[{}]", names.join(","))
    }
}

impl fmt::Debug for JobSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Start,
    Due,
    /// A `Due` while paused with the display asleep: a dark wake (rule 10).
    DarkWake,
    PanelShown,
    PanelHidden,
    WillSleep,
    DidWake,
    SystemChanged,
}

impl From<Msg> for Event {
    fn from(msg: Msg) -> Self {
        match msg {
            Msg::PanelShown => Event::PanelShown,
            Msg::PanelHidden => Event::PanelHidden,
            Msg::WillSleep => Event::WillSleep,
            Msg::DidWake => Event::DidWake,
            Msg::SystemChanged => Event::SystemChanged,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub run: JobSet,
    /// Read a new CPU baseline and forget the swap-rate point first.
    pub rebaseline: bool,
    /// The rule-10 resume (no `DidWake` received).
    pub safety_net: bool,
}

impl Plan {
    fn rebaseline(safety_net: bool) -> Self {
        Self {
            run: JobSet::default(),
            rebaseline: true,
            safety_net,
        }
    }
}

#[derive(Debug)]
pub struct Scheduler {
    open: bool,
    elevated: bool,
    paused_since: Option<Instant>,
    /// Next deadline per job (index = `Job as usize`); `next[Fast]` is the grid.
    next: [Instant; 4],
    last_run: [Option<Instant>; 4],
    /// Rule-8 trailing deadline.
    extra: Option<Instant>,
    last_event_fast: Option<Instant>,
}

impl Scheduler {
    pub fn new(now: Instant) -> Self {
        Self {
            open: false,
            elevated: false,
            paused_since: None,
            next: [now + START_DELAY; 4],
            last_run: [None; 4],
            extra: None,
            last_event_fast: None,
        }
    }

    pub fn panel_open(&self) -> bool {
        self.open
    }

    pub fn paused(&self) -> bool {
        self.paused_since.is_some()
    }

    #[cfg(test)]
    pub fn elevated(&self) -> bool {
        self.elevated
    }

    pub fn handle(&mut self, event: Event, now: Instant) -> Plan {
        match event {
            Event::Start => {
                self.paused_since = None;
                self.next = [now + START_DELAY; 4];
                Plan::rebaseline(false)
            }
            Event::Due => self.due(now),
            Event::DarkWake => {
                if self.paused_since.is_some() {
                    self.paused_since = Some(now);
                }
                Plan::default()
            }
            Event::PanelShown => {
                self.open = true;
                if self.paused_since.is_some() {
                    return Plan::default();
                }
                self.next[Job::Fast as usize] = now + self.period(Job::Fast);
                for job in Job::SLOW {
                    self.next[job as usize] = self.snap(now + self.period(job));
                }
                self.last_run = [Some(now); 4];
                self.extra = None;
                Plan {
                    run: JobSet::of(&Job::ALL),
                    ..Plan::default()
                }
            }
            Event::PanelHidden => {
                self.open = false;
                if self.paused_since.is_some() {
                    return Plan::default();
                }
                let fast = self.last_run[Job::Fast as usize]
                    .map(|t| t + self.period(Job::Fast))
                    .filter(|&t| t > now)
                    .unwrap_or(now);
                self.next[Job::Fast as usize] = fast;
                for job in Job::SLOW {
                    let base = self.last_run[job as usize].unwrap_or(now);
                    self.next[job as usize] = self.snap(base + self.period(job));
                }
                Plan::default()
            }
            Event::WillSleep => {
                self.paused_since = Some(now);
                self.extra = None;
                Plan::default()
            }
            Event::DidWake => {
                self.resume(now);
                Plan::rebaseline(false)
            }
            Event::SystemChanged => {
                if self.paused_since.is_some() {
                    return Plan::default();
                }
                let recent = self
                    .last_event_fast
                    .filter(|&t| now.saturating_duration_since(t) < COALESCE);
                match recent {
                    None => {
                        // This run covers any pending trailing read.
                        self.extra = None;
                        self.last_event_fast = Some(now);
                        self.last_run[Job::Fast as usize] = Some(now);
                        Plan {
                            run: JobSet::of(&[Job::Fast]),
                            ..Plan::default()
                        }
                    }
                    Some(t) => {
                        self.extra.get_or_insert(t + COALESCE);
                        Plan::default()
                    }
                }
            }
        }
    }

    /// When the worker must wake next.
    pub fn deadline(&self) -> Instant {
        if let Some(since) = self.paused_since {
            return since + PAUSE_SAFETY_NET;
        }
        let earliest = self.next.iter().copied().min().unwrap_or(self.next[0]);
        self.extra.map_or(earliest, |e| e.min(earliest))
    }

    /// Rule 9: `RenderOutcome.elevate_processes`. No effect while open.
    pub fn set_elevated(&mut self, elevated: bool) {
        if elevated == self.elevated {
            return;
        }
        self.elevated = elevated;
        let p = Job::Processes;
        if !self.open
            && let Some(last) = self.last_run[p as usize]
        {
            self.next[p as usize] = self.snap(last + self.period(p));
        }
    }

    fn period(&self, job: Job) -> Duration {
        job.period(self.open, self.elevated)
    }

    /// The first fast deadline (current grid) at or after `t − TOLERANCE`.
    fn snap(&self, t: Instant) -> Instant {
        let grid = self.next[Job::Fast as usize];
        let target = t.checked_sub(TOLERANCE).unwrap_or(t);
        if grid >= target {
            return grid;
        }
        let period = self.period(Job::Fast).as_nanos();
        let steps = (target - grid).as_nanos().div_ceil(period);
        grid + self.period(Job::Fast) * u32::try_from(steps).unwrap_or(u32::MAX)
    }

    fn resume(&mut self, now: Instant) {
        self.paused_since = None;
        self.extra = None;
        let first = now + START_DELAY;
        self.next[Job::Fast as usize] = first;
        self.next[Job::DiskFree as usize] = first;
        self.next[Job::DiskAvailable as usize] = first;
        let p = Job::Processes as usize;
        let base = self.last_run[p].map_or(self.next[p], |t| t + self.period(Job::Processes));
        self.next[p] = self.snap(base);
    }

    fn due(&mut self, now: Instant) -> Plan {
        if let Some(since) = self.paused_since {
            if now.saturating_duration_since(since) >= PAUSE_SAFETY_NET {
                self.resume(now);
                return Plan::rebaseline(true);
            }
            return Plan::default();
        }
        let horizon = now + TOLERANCE;
        let mut run = JobSet::default();
        for job in Job::ALL {
            if self.next[job as usize] <= horizon {
                run.insert(job);
            }
        }
        if self.extra.is_some_and(|t| t <= horizon) {
            self.extra = None;
            self.last_event_fast = Some(now);
            run.insert(Job::Fast);
        }
        let f = Job::Fast as usize;
        if self.next[f] <= horizon {
            let next = self.next[f] + self.period(Job::Fast);
            // Missed ticks are never caught up: the grid moves.
            if next <= now {
                self.next[f] = now + self.period(Job::Fast);
                // The grid moved: put the slow jobs that did not run on it too,
                // so no job ever wakes the worker between fast ticks (rule 3).
                for job in Job::SLOW {
                    if !run.contains(job) {
                        self.next[job as usize] = self.snap(self.next[job as usize]);
                    }
                }
            } else {
                self.next[f] = next;
            }
        }
        for job in Job::SLOW {
            if run.contains(job) {
                let natural = self.next[job as usize] + self.period(job);
                self.next[job as usize] = self.snap(natural);
            }
        }
        for job in run.iter() {
            self.last_run[job as usize] = Some(now);
        }
        Plan {
            run,
            ..Plan::default()
        }
    }
}

#[cfg(test)]
#[path = "schedule_tests.rs"]
mod tests;
