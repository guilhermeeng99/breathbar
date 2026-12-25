//! PURE rules of the Windows collectors (SPEC-0031 §3.3, §3.5). The numbers are in
//! `health::thresholds::windows`.

use super::PressureLevel;
use super::front_tracker::Front;
use crate::health::thresholds::windows::{
    CRITICAL_AVAILABLE, CRITICAL_COMMIT_LEFT, WARN_AVAILABLE_MAX, WARN_AVAILABLE_MIN,
    WARN_AVAILABLE_PCT, WARN_COMMIT_LEFT_MAX, WARN_COMMIT_LEFT_PCT,
};

/// Bytes, as `GlobalMemoryStatusEx` gives them. "Commit" is what Windows has
/// promised to programs: memory and page file together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub total: u64,
    pub available: u64,
    pub commit_limit: u64,
    pub commit_left: u64,
}

/// The memory level. Windows gives none with a documented meaning.
pub fn level(m: &Memory) -> PressureLevel {
    if m.available < CRITICAL_AVAILABLE || m.commit_left < CRITICAL_COMMIT_LEFT {
        return PressureLevel::Critical;
    }
    let share = |of: u64, pct: u64| of.saturating_mul(pct) / 100;
    let warn_available =
        share(m.total, WARN_AVAILABLE_PCT).clamp(WARN_AVAILABLE_MIN, WARN_AVAILABLE_MAX);
    let warn_commit = share(m.commit_limit, WARN_COMMIT_LEFT_PCT).min(WARN_COMMIT_LEFT_MAX);
    if m.available < warn_available || m.commit_left < warn_commit {
        PressureLevel::Warn
    } else {
        PressureLevel::Normal
    }
}

/// `SessionFlags` of a session that nobody locked.
pub const SESSION_UNLOCKED: i32 = 1;

/// What the window in front says, with the `SessionFlags` of the session (`None`:
/// Windows did not tell). On the lock screen it is the window of the lock screen,
/// while the user's app works on: then no app may be called a background app.
pub fn front_in_session(front: Front, session_flags: Option<i32>) -> Front {
    match session_flags {
        Some(SESSION_UNLOCKED) => front,
        _ => Front::CannotSay,
    }
}

/// `GetSystemTimes` counts in steps of 100 ns: this many are a tick of 10 ms.
const UNITS_PER_TICK: u64 = 100_000;

/// One row for the whole computer: user, system, idle, nice. The times of
/// `GetSystemTimes` are sums over the processors, and kernel time includes idle
/// time. Divided by the processors, 50 ticks are 0.5 s, as in a row per core.
pub fn cpu_row(idle: u64, kernel: u64, user: u64, processors: u64) -> [u64; 4] {
    let ticks = |units: u64| units / UNITS_PER_TICK / processors.max(1);
    [
        ticks(user),
        ticks(kernel.saturating_sub(idle)),
        ticks(idle),
        0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1_000_000;
    const GIB: u64 = 1 << 30;

    /// Plenty of everything but what a case changes.
    fn memory(total: u64) -> Memory {
        Memory {
            total,
            available: total / 2,
            commit_limit: total + total / 8,
            commit_left: total / 2,
        }
    }

    /// AC-2: both sides of the lines for available memory.
    #[test]
    fn available_limits() {
        // (total, the Warn line in MB): 10%, not below 600 MB, not above 1,000.
        for (total, warn) in [
            (4_000 * MB, 600),
            (8_000 * MB, 800),
            (16_000 * MB, 1_000),
            (64_000 * MB, 1_000),
            (4 * GIB, 600),
            (16 * GIB, 1_000),
            (64 * GIB, 1_000),
        ] {
            let at = |available| {
                level(&Memory {
                    available,
                    ..memory(total)
                })
            };
            let warn = warn * MB;
            assert_eq!(at(warn), PressureLevel::Normal, "{total}");
            assert_eq!(at(warn - 1), PressureLevel::Warn, "{total}");
            assert_eq!(at(400 * MB), PressureLevel::Warn, "{total}");
            assert_eq!(at(400 * MB - 1), PressureLevel::Critical, "{total}");
            assert_eq!(at(0), PressureLevel::Critical, "{total}");
        }
        // 859 MB on 8 GiB.
        let at = |available| {
            level(&Memory {
                available,
                ..memory(8 * GIB)
            })
        };
        assert_eq!(at(8 * GIB / 10), PressureLevel::Normal);
        assert_eq!(at(8 * GIB / 10 - 1), PressureLevel::Warn);
    }

    /// AC-2: both sides of the lines for what programs can still reserve.
    #[test]
    fn commit_limits() {
        // (limit, the Warn line in MB): 5%, not above 1,000 MB.
        for (limit, warn) in [
            (4_500 * MB, 225),
            (9_000 * MB, 450),
            (18_000 * MB, 900),
            (20_000 * MB, 1_000),
            (72_000 * MB, 1_000),
        ] {
            let at = |commit_left| {
                level(&Memory {
                    commit_limit: limit,
                    commit_left,
                    ..memory(16 * GIB)
                })
            };
            let warn = warn * MB;
            assert_eq!(at(warn), PressureLevel::Normal, "{limit}");
            assert_eq!(at(warn - 1), PressureLevel::Warn, "{limit}");
            assert_eq!(at(200 * MB), PressureLevel::Warn, "{limit}");
            assert_eq!(at(200 * MB - 1), PressureLevel::Critical, "{limit}");
        }
        // A 4 GB PC with no page file has a line at 200 MB: Warn has no room there.
        let small = Memory {
            commit_limit: 4_000 * MB,
            commit_left: 200 * MB,
            ..memory(4_000 * MB)
        };
        assert_eq!(level(&small), PressureLevel::Normal);
        // The two PCs of the criterion.
        let gib = |x: f64| (x * GIB as f64) as u64;
        let sixteen = Memory {
            total: 16 * GIB,
            available: gib(4.5),
            commit_limit: gib(17.8),
            commit_left: gib(1.7),
        };
        assert_eq!(level(&sixteen), PressureLevel::Normal);
        let eight = Memory {
            total: 8 * GIB,
            available: gib(4.0),
            commit_limit: gib(7.8),
            commit_left: gib(0.3),
        };
        assert_eq!(level(&eight), PressureLevel::Warn);
        // Any one of the two is enough, and the worse one wins.
        let both = Memory {
            available: 700 * MB,
            commit_left: 100 * MB,
            ..memory(16 * GIB)
        };
        assert_eq!(level(&both), PressureLevel::Critical);
    }

    /// SPEC-0031 §3.8: on the lock screen the window in front is no answer.
    #[test]
    fn locked_session() {
        use Front::{CannotSay, Nobody, Pid};
        for front in [Pid(7), Nobody, CannotSay] {
            assert_eq!(front_in_session(front, Some(1)), front, "unlocked");
            // Locked, "unknown" as Windows writes it, and a failed call.
            for flags in [Some(0), Some(-1), None] {
                assert_eq!(front_in_session(front, flags), CannotSay, "{flags:?}");
            }
        }
    }

    /// AC-4: kernel time holds idle time, and 50 ticks are 0.5 s of the PC.
    #[test]
    fn cpu_row() {
        const SECOND: u64 = 10_000_000;
        // 8 processors for 10 s: 80 s in all, 60 of them idle, 5 kernel, 15 user.
        let row = super::cpu_row(60 * SECOND, 65 * SECOND, 15 * SECOND, 8);
        assert_eq!(row, [187, 62, 750, 0]);
        // Half a second, all idle, on 4 processors.
        assert_eq!(super::cpu_row(2 * SECOND, 2 * SECOND, 0, 4), [0, 0, 50, 0]);
        // Read a moment apart, idle can be ahead of kernel: no wrap.
        assert_eq!(super::cpu_row(SECOND, SECOND - 1, 0, 1), [0, 0, 100, 0]);
        assert_eq!(super::cpu_row(SECOND, SECOND, 0, 0), [0, 0, 100, 0]);
    }
}
