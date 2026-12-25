//! PURE meters of the Windows and Linux collectors (SPEC-0031 §3.3 to §3.7):
//! swap-outs that count only while memory is full, the CPU share between two
//! reads, and the end of a sleep.

use std::time::Duration;

use super::maths::MIN_TICKS_PER_CORE;
use crate::health::thresholds::{ENOUGH_AVAILABLE, MAX_SNAPSHOT_GAP, SWAPOUT_MIN_LOAD_PCT};

/// Whether swap-outs are a sign of too little memory now: both systems also
/// write old pages while there is room, and 20% of a large computer is room.
pub fn swapouts_count(load_pct: u8, available: u64) -> bool {
    load_pct >= SWAPOUT_MIN_LOAD_PCT && available <= ENOUGH_AVAILABLE
}

/// Its own total of the swapped-out bytes: the growth of the system's counter
/// while the memory is full.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SwapoutMeter {
    baseline: Option<u64>,
    total: u64,
}

impl SwapoutMeter {
    /// Adds the growth of `raw` when `counts`, and returns the total. A first,
    /// missing or backward read only moves the baseline.
    pub fn add(&mut self, raw: Option<u64>, counts: bool) -> u64 {
        let grown = match (self.baseline, raw) {
            (Some(before), Some(now)) => now.saturating_sub(before),
            _ => 0,
        };
        self.baseline = raw;
        if counts {
            self.total = self.total.saturating_add(grown);
        }
        self.total
    }

    /// After a sleep the next read is a first one.
    pub fn rebaseline(&mut self) {
        self.baseline = None;
    }
}

/// The columns of a CPU row.
const IDLE: usize = 2;

/// The CPU share between two reads, with the rules of `CpuReader`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CpuMeter {
    /// Ticks of 10 ms per row: user, system, idle, nice.
    baseline: Option<Vec<[u64; 4]>>,
    last_pct: Option<f32>,
}

impl CpuMeter {
    pub fn rebaseline(&mut self, rows: Vec<[u64; 4]>) {
        self.baseline = Some(rows);
    }

    /// 0..=100 of all cores since the baseline; the last value (0.0 if there
    /// is none) when too little time passed or the number of rows changed.
    pub fn read(&mut self, rows: Vec<[u64; 4]>) -> f32 {
        let last = self.last_pct.unwrap_or(0.0);
        if let Some(prev) = self.baseline.as_ref().filter(|p| p.len() == rows.len()) {
            let (mut busy, mut total) = (0u64, 0u64);
            for (p, c) in prev.iter().zip(&rows) {
                for i in 0..4 {
                    // `iowait` of Linux may go back: that column counts as 0.
                    let ticks = c[i].saturating_sub(p[i]);
                    total = total.saturating_add(ticks);
                    if i != IDLE {
                        busy = busy.saturating_add(ticks);
                    }
                }
            }
            if total < MIN_TICKS_PER_CORE * rows.len() as u64 || total == 0 {
                // Keep the baseline, so the next read covers a real interval.
                return last;
            }
            self.last_pct = Some((busy as f64 / total as f64 * 100.0) as f32);
        }
        self.baseline = Some(rows);
        self.last_pct.unwrap_or(0.0)
    }
}

/// A sleep shorter than this breaks no rule: the engine accepts 10 s between
/// samples. The clocks behind it move in steps of up to 16 ms.
const MIN_SLEEP: Duration = Duration::from_secs(5);

/// Notices that the computer slept: neither system tells a program without a
/// window or a D-Bus listener.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SleepWatch {
    /// What `system::time_asleep` answered last.
    asleep: Option<Duration>,
}

impl SleepWatch {
    /// True when the time asleep grew since the last call, or when the worker
    /// woke much later than it asked for (`overdue`): in Modern Standby, or for
    /// a frozen process, the clocks may agree. The first call sets the baseline.
    pub fn slept(&mut self, asleep: Option<Duration>, overdue: Duration) -> bool {
        let grown = match (self.asleep, asleep) {
            (Some(before), Some(now)) => now.saturating_sub(before),
            _ => Duration::ZERO,
        };
        self.asleep = asleep;
        grown >= MIN_SLEEP || overdue > MAX_SNAPSHOT_GAP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AC-4: both limits, on both sides.
    #[test]
    fn when_swapouts_count() {
        const GB: u64 = 1_000_000_000;
        // (load, available, counts)
        for (load, available, want) in [
            (79, 1_680_000_000, false), // 8 GB
            (80, 1_600_000_000, true),
            (80, 3_200_000_000, true), // 16 GB
            (87, 4 * GB, true),        // 32 GB
            (87, 4 * GB + 1, false),
            (81, 12 * GB, false), // 64 GB
            (94, 4 * GB, true),
            (80, 25 * GB, false), // 128 GB
            (100, 0, true),
        ] {
            assert_eq!(swapouts_count(load, available), want, "{load} {available}");
        }
    }

    /// AC-4: what must not count never comes back as a jump.
    #[test]
    fn swapouts() {
        let mut m = SwapoutMeter::default();
        assert_eq!(m.add(Some(9_000), true), 0, "a first read is no growth");
        assert_eq!(m.add(Some(9_500), true), 500);
        assert_eq!(m.add(Some(60_000), false), 500, "enough is left");
        assert_eq!(m.add(Some(60_000), true), 500, "it does not come later");
        assert_eq!(m.add(Some(60_100), true), 600);
        assert_eq!(m.add(Some(40), true), 600, "the counter went back");
        assert_eq!(m.add(Some(50), true), 610);
        assert_eq!(m.add(None, true), 610, "a failed read");
        assert_eq!(m.add(Some(5_000), true), 610, "and what came meanwhile");
        assert_eq!(m.add(Some(5_001), true), 611);
        m.rebaseline();
        assert_eq!(m.add(Some(9_999), true), 611, "a sleep");
        m.add(Some(0), true);
        assert_eq!(m.add(Some(u64::MAX), true), u64::MAX, "no wrap");
    }

    /// AC-4, with the rules of `cpu::CpuReader`.
    #[test]
    fn cpu() {
        let mut m = CpuMeter::default();
        // No baseline yet: no value, and this read becomes it.
        assert_eq!(m.read(vec![[100, 50, 800, 0], [0, 0, 0, 0]]), 0.0);
        // Busy 30 + 10 + 10 and 10 + 10; idle 50 and 80.
        let row = vec![[130, 60, 850, 10], [10, 10, 80, 0]];
        assert_eq!(m.read(row), 35.0);
        // 49 ticks per core: the value and the baseline stay …
        assert_eq!(m.read(vec![[179, 60, 850, 10], [59, 10, 80, 0]]), 35.0);
        // … so the next read covers both parts: all of it busy.
        assert_eq!(m.read(vec![[180, 60, 850, 10], [60, 10, 80, 0]]), 100.0);
        // Another number of cores: the value stays, the baseline is new.
        assert_eq!(m.read(vec![[1_000, 0, 0, 0]]), 100.0);
        assert_eq!(m.read(vec![[1_025, 0, 75, 0]]), 25.0);
        // Idle time went back by 40 ticks: 0, not a huge number.
        assert_eq!(m.read(vec![[1_125, 0, 35, 0]]), 100.0);
        assert_eq!(m.read(vec![[1_125, 0, 135, 0]]), 0.0);
        // Nothing readable is no measure.
        assert_eq!(m.read(Vec::new()), 0.0);
        assert_eq!(m.read(Vec::new()), 0.0);
        // A wake: only what came after it counts.
        m.rebaseline(vec![[0, 0, 0, 0]]);
        assert_eq!(m.read(vec![[25, 25, 50, 0]]), 50.0);
    }

    /// AC-6.
    #[test]
    fn sleep() {
        let secs = Duration::from_secs;
        let ms = Duration::from_millis;
        let on_time = ms(3);
        let mut w = SleepWatch::default();
        assert!(!w.slept(Some(secs(80_000)), on_time), "only the baseline");
        assert!(!w.slept(Some(secs(80_000)), on_time));
        assert!(!w.slept(Some(secs(80_000) + ms(4_999)), on_time));
        assert!(w.slept(Some(secs(80_005) + ms(4_999)), on_time), "5 s more");
        assert!(!w.slept(Some(secs(80_010)), on_time), "told only once");
        assert!(!w.slept(Some(secs(80_000)), on_time), "the clock went back");
        // Many small steps are no sleep.
        for i in 1..100 {
            assert!(!w.slept(Some(secs(80_000) + ms(16 * i)), on_time));
        }
        // The second rule needs no clock.
        for asleep in [None, Some(secs(80_002))] {
            assert!(!w.slept(asleep, secs(60)));
            assert!(w.slept(asleep, secs(60) + ms(1)));
        }
        // An unknown time gives no sleep, and the next one is a first.
        assert!(!w.slept(None, on_time));
        assert!(!w.slept(Some(secs(90_000)), on_time));
    }
}
