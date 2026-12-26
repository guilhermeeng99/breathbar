//! PURE: when the memory level of Windows and Linux is worth a line in the log,
//! and what it saw since the line before (SPEC-0031 §3.2). The testers send
//! these lines, and the numbers of `health::thresholds` are corrected with them.

use std::time::{Duration, Instant};

use super::PressureLevel;

/// At most one line per this period.
const PERIOD: Duration = Duration::from_secs(600);

/// One memory read. The last two fields differ per system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub level: PressureLevel,
    pub available: u64,
    /// The system's own counter, in bytes.
    pub raw_swapouts: Option<u64>,
    /// What `SwapoutMeter` made of it.
    pub counted_swapouts: u64,
    /// Windows: the load, twice. Linux: PSI `some` and `full`.
    pub strain: (f32, f32),
    /// Windows: the commit left. Linux: `SwapFree`.
    pub room: u64,
}

/// The extremes since the last line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub worst: PressureLevel,
    pub lowest_available: u64,
    pub raw_swapouts: u64,
    pub counted_swapouts: u64,
    pub highest_strain: (f32, f32),
    pub lowest_room: u64,
}

#[derive(Debug, Default)]
pub struct Calibration {
    span: Option<Span>,
    before: Option<Reading>,
    last_line: Option<Instant>,
}

fn severity(level: PressureLevel) -> u8 {
    match level {
        PressureLevel::Normal => 0,
        PressureLevel::Warn => 1,
        PressureLevel::Critical => 2,
    }
}

impl Calibration {
    /// `Some` when a line is due: the level was not Normal or the raw counter
    /// grew, at any time since the last line. A quiet computer writes nothing.
    pub fn add(&mut self, r: Reading, now: Instant) -> Option<Span> {
        let before = self.before.replace(r);
        let raw = match (before.and_then(|b| b.raw_swapouts), r.raw_swapouts) {
            (Some(old), Some(new)) => new.saturating_sub(old),
            _ => 0,
        };
        let counted = before.map_or(0, |b| r.counted_swapouts.saturating_sub(b.counted_swapouts));
        let s = self.span.get_or_insert(Span {
            worst: r.level,
            lowest_available: r.available,
            raw_swapouts: 0,
            counted_swapouts: 0,
            highest_strain: r.strain,
            lowest_room: r.room,
        });
        if severity(r.level) > severity(s.worst) {
            s.worst = r.level;
        }
        s.lowest_available = s.lowest_available.min(r.available);
        s.raw_swapouts = s.raw_swapouts.saturating_add(raw);
        s.counted_swapouts = s.counted_swapouts.saturating_add(counted);
        s.highest_strain.0 = s.highest_strain.0.max(r.strain.0);
        s.highest_strain.1 = s.highest_strain.1.max(r.strain.1);
        s.lowest_room = s.lowest_room.min(r.room);

        let worth = s.worst != PressureLevel::Normal || s.raw_swapouts > 0;
        let too_soon = self
            .last_line
            .is_some_and(|t| now.saturating_duration_since(t) < PERIOD);
        if !worth || too_soon {
            return None;
        }
        self.last_line = Some(now);
        self.span.take()
    }
}

/// Decimal megabytes, the unit of the thresholds.
pub fn mb(bytes: u64) -> u64 {
    bytes / 1_000_000
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet() -> Reading {
        Reading {
            level: PressureLevel::Normal,
            available: 4_000,
            raw_swapouts: Some(100),
            counted_swapouts: 0,
            strain: (0.0, 0.0),
            room: 9_000,
        }
    }

    #[test]
    fn a_quiet_computer_writes_nothing() {
        let start = Instant::now();
        let mut c = Calibration::default();
        for i in 0..1_000 {
            assert_eq!(c.add(quiet(), start + Duration::from_secs(5 * i)), None);
        }
    }

    #[test]
    fn one_line_per_period_with_the_extremes() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut c = Calibration::default();
        assert_eq!(c.add(quiet(), at(0)), None);
        // The first line comes at once, so that a short test has one.
        let warn = Reading {
            level: PressureLevel::Warn,
            available: 900,
            raw_swapouts: Some(150),
            counted_swapouts: 30,
            strain: (12.0, 1.0),
            room: 700,
        };
        let span = c.add(warn, at(5)).unwrap();
        assert_eq!(
            span,
            Span {
                worst: PressureLevel::Warn,
                lowest_available: 900,
                raw_swapouts: 50,
                counted_swapouts: 30,
                highest_strain: (12.0, 1.0),
                lowest_room: 700,
            }
        );
        // Later ones wait, and tell about all that came meanwhile.
        let critical = Reading {
            level: PressureLevel::Critical,
            available: 300,
            strain: (3.0, 11.0),
            ..warn
        };
        assert_eq!(c.add(critical, at(10)), None);
        let after = Reading {
            raw_swapouts: Some(160),
            counted_swapouts: 30,
            ..quiet()
        };
        assert_eq!(c.add(after, at(604)), None);
        let span = c.add(after, at(605)).unwrap();
        assert_eq!(span.worst, PressureLevel::Critical);
        assert_eq!((span.lowest_available, span.lowest_room), (300, 700));
        assert_eq!((span.raw_swapouts, span.counted_swapouts), (10, 0));
        assert_eq!(span.highest_strain, (3.0, 11.0));
        // Quiet again: no line, whatever the time.
        assert_eq!(c.add(after, at(5_000)), None);
        assert_eq!(mb(1_999_999), 1);
    }

    /// Swap-outs that do not count are the ones to see in the log.
    #[test]
    fn raw_growth_alone_is_worth_a_line() {
        let start = Instant::now();
        let mut c = Calibration::default();
        c.add(quiet(), start);
        let grown = Reading {
            raw_swapouts: Some(101),
            ..quiet()
        };
        let span = c.add(grown, start + Duration::from_secs(5)).unwrap();
        assert_eq!(span.worst, PressureLevel::Normal);
        assert_eq!((span.raw_swapouts, span.counted_swapouts), (1, 0));
        // A missing or a backward read is no growth.
        let mut c = Calibration::default();
        for raw in [None, Some(500), None, Some(40)] {
            let r = Reading {
                raw_swapouts: raw,
                ..quiet()
            };
            assert_eq!(c.add(r, start), None);
        }
    }
}
