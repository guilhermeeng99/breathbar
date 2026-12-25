//! PURE time windows (SPEC-0007 §3.3): `Sustained` streaks for "held for N
//! seconds" and the memory ring for the two swap rules. Time is data time
//! (`Sample.at`, `ProcessSnapshot.at`), never the publish time.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::thresholds::{MEM_RING_CAP, SWAP_GROWTH_WINDOW, SWAPOUT_WINDOW};

/// A streak of consecutive data points that meet a condition with no gap
/// above the limit. "Holds for N" ⇔ `held() ≥ N` (D2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sustained {
    start: Option<Instant>,
    last: Option<Instant>,
}

impl Sustained {
    /// `at` = the data time, strictly increasing.
    pub fn update(&mut self, at: Instant, holds: bool, max_gap: Duration) {
        if !holds {
            self.reset();
            return;
        }
        let broken = match (self.start, self.last) {
            (Some(_), Some(last)) => at.saturating_duration_since(last) > max_gap,
            _ => true,
        };
        if broken {
            self.start = Some(at);
        }
        self.last = Some(at);
    }

    /// `Some(last − start)` while the streak is alive.
    pub fn held(&self) -> Option<Duration> {
        Some(self.last?.saturating_duration_since(self.start?))
    }

    pub fn start(&self) -> Option<Instant> {
        self.start
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemPoint {
    pub at: Instant,
    pub swap_used: u64,
    pub swapouts_total: u64,
}

/// Points for the swap rules: one anchor at or before `latest − 600 s` and
/// everything newer.
#[derive(Clone, Debug, Default)]
pub struct MemRing {
    points: VecDeque<MemPoint>,
}

impl MemRing {
    /// Pushes and prunes. Returns true when the cap dropped the oldest point.
    pub fn push(&mut self, p: MemPoint) -> bool {
        self.points.push_back(p);
        if let Some(cutoff) = p.at.checked_sub(SWAP_GROWTH_WINDOW) {
            while self.points.len() >= 2 && self.points[1].at <= cutoff {
                self.points.pop_front();
            }
        }
        if self.points.len() > MEM_RING_CAP {
            self.points.pop_front();
            return true;
        }
        false
    }

    pub fn clear(&mut self) {
        self.points.clear();
    }

    /// An anchor at or before `latest − window` exists.
    pub fn covers(&self, window: Duration) -> bool {
        match (self.points.front(), self.points.back()) {
            (Some(first), Some(last)) => last
                .at
                .checked_sub(window)
                .is_some_and(|cutoff| first.at <= cutoff),
            _ => false,
        }
    }

    /// `swap_used(latest) − min(swap_used over the window)`, saturating;
    /// `None` when not covered.
    pub fn swap_growth(&self) -> Option<u64> {
        if !self.covers(SWAP_GROWTH_WINDOW) {
            return None;
        }
        let latest = self.points.back()?.swap_used;
        let min = self.points.iter().map(|p| p.swap_used).min()?;
        Some(latest.saturating_sub(min))
    }

    /// Δ`swapouts_total` against the oldest point inside the last 120 s; no
    /// coverage needed (D4). A counter that went backwards gives 0.
    pub fn swapouts_delta(&self) -> u64 {
        let Some(last) = self.points.back() else {
            return 0;
        };
        let cutoff = last.at.checked_sub(SWAPOUT_WINDOW);
        let oldest = self
            .points
            .iter()
            .find(|p| cutoff.is_none_or(|c| p.at >= c))
            .unwrap_or(last);
        last.swapouts_total.saturating_sub(oldest.swapouts_total)
    }
}
