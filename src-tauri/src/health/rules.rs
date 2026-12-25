//! PURE rule state (SPEC-0007 §3.5, §3.6): per-rule hysteresis and the storage
//! band machine.

use std::time::{Duration, Instant};

use super::StorageLevel;
#[cfg(not(target_os = "macos"))]
use super::thresholds::ENOUGH_AVAILABLE;
use super::thresholds::{
    STORAGE_CRITICAL_AVAILABLE, STORAGE_CRITICAL_EXIT_AVAILABLE, STORAGE_CRITICAL_EXIT_REAL_FREE,
    STORAGE_CRITICAL_REAL_FREE, STORAGE_LOW_AVAILABLE, STORAGE_LOW_EXIT_AVAILABLE,
    SWAP_GROWTH_MIN_PRESSURE_PCT,
};
use crate::sampler::{DiskSample, MemorySample};

/// One evaluation of a rule's condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eval {
    /// The condition holds; it started at `cond_start`.
    Holds {
        cond_start: Instant,
    },
    Clear,
    /// The window is not covered yet (D7), or an active runaway is hot again
    /// but not for long enough to count (§3.6): change nothing.
    Unknown,
}

/// Hysteresis for one windowed rule (R1–R6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RuleState {
    /// `Some((since, since_wall))` while active.
    active: Option<(Instant, u64)>,
    clear_since: Option<Instant>,
}

/// What an `update` changed, for logging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    None,
    Entered,
    Left,
}

impl RuleState {
    pub fn update(
        &mut self,
        eval: Eval,
        now: Instant,
        wall_of: impl Fn(Instant) -> u64,
        hold: Duration,
    ) -> Transition {
        match (eval, self.active) {
            (Eval::Holds { cond_start }, None) => {
                self.active = Some((cond_start, wall_of(cond_start)));
                self.clear_since = None;
                Transition::Entered
            }
            (Eval::Holds { .. }, Some(_)) => {
                self.clear_since = None;
                Transition::None
            }
            (Eval::Clear, Some(_)) => {
                let since = *self.clear_since.get_or_insert(now);
                if now.saturating_duration_since(since) >= hold {
                    *self = Self::default();
                    Transition::Left
                } else {
                    Transition::None
                }
            }
            (Eval::Clear, None) | (Eval::Unknown, _) => Transition::None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// Active and kept only by the exit hold: the condition is not holding
    /// (SPEC-0015 §3.2). `Unknown` leaves `clear_since`, so this, as it was.
    pub fn clearing(&self) -> bool {
        self.active.is_some() && self.clear_since.is_some()
    }

    /// `(since, since_wall)` while active.
    pub fn since(&self) -> Option<(Instant, u64)> {
        self.active
    }
}

/// Whether growth of the swap is a sign of too little memory now (R3).
pub fn swap_growth_counts(m: &MemorySample) -> bool {
    // There `used` is all that is not available (SPEC-0031 §3.3).
    #[cfg(not(target_os = "macos"))]
    if m.total.saturating_sub(m.used) > ENOUGH_AVAILABLE {
        return false;
    }
    m.pressure_pct >= SWAP_GROWTH_MIN_PRESSURE_PCT
}

/// The storage band machine (§3.5): no time hold; the bands give hysteresis.
/// `None` disk keeps the state.
pub fn storage_next(from: StorageLevel, disk: Option<&DiskSample>) -> StorageLevel {
    let Some(d) = disk else { return from };
    let critical =
        d.available < STORAGE_CRITICAL_AVAILABLE || d.real_free < STORAGE_CRITICAL_REAL_FREE;
    match from {
        StorageLevel::Ok if critical => StorageLevel::Critical,
        StorageLevel::Ok if d.available < STORAGE_LOW_AVAILABLE => StorageLevel::Low,
        StorageLevel::Ok => StorageLevel::Ok,
        StorageLevel::Low if critical => StorageLevel::Critical,
        StorageLevel::Low if d.available >= STORAGE_LOW_EXIT_AVAILABLE => StorageLevel::Ok,
        StorageLevel::Low => StorageLevel::Low,
        StorageLevel::Critical
            if d.available >= STORAGE_CRITICAL_EXIT_AVAILABLE
                && d.real_free >= STORAGE_CRITICAL_EXIT_REAL_FREE =>
        {
            if d.available >= STORAGE_LOW_EXIT_AVAILABLE {
                StorageLevel::Ok
            } else {
                StorageLevel::Low
            }
        }
        StorageLevel::Critical => StorageLevel::Critical,
    }
}

/// `DiskFull.by_real_free`: Critical while available alone would not be, and
/// real free space is what keeps it there (below the 7 GB exit value). In the
/// 10–15 GB exit zone with `real_free` ≥ 7 GB the available wording is used.
/// The tray then shows `real_free` with its own wording (SPEC-0006 §3.6).
pub fn by_real_free(storage: StorageLevel, disk: &DiskSample) -> bool {
    storage == StorageLevel::Critical
        && disk.available >= STORAGE_CRITICAL_AVAILABLE
        && disk.real_free < STORAGE_CRITICAL_EXIT_REAL_FREE
}

/// The "shown free" bytes of a disk reason.
pub fn shown_free(storage: StorageLevel, disk: &DiskSample) -> u64 {
    if by_real_free(storage, disk) {
        disk.real_free
    } else {
        disk.available
    }
}
