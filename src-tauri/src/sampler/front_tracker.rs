//! The pids that were in front since the last fast read (SPEC-0007 §3.9). PURE
//! but for the lock; `frontmost` fills it.

use std::sync::Mutex;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct FrontTracker {
    pub(super) current: Option<i32>,
    since_drain: Vec<i32>,
}

pub type FrontSource = Mutex<FrontTracker>;

impl FrontTracker {
    pub fn push(&mut self, pid: i32) {
        self.current = Some(pid);
        self.since_drain.push(pid);
    }

    /// The current pid plus every pid activated since the last drain, deduplicated.
    pub fn drain(&mut self) -> Vec<i32> {
        let mut pids: Vec<i32> = self.current.into_iter().collect();
        pids.append(&mut self.since_drain);
        pids.sort_unstable();
        pids.dedup();
        pids
    }
}

pub(super) fn lock(src: &FrontSource) -> std::sync::MutexGuard<'_, FrontTracker> {
    src.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn drain(src: &FrontSource) -> Vec<i32> {
    lock(src).drain()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drain_keeps_current_and_dedups() {
        let mut t = FrontTracker::default();
        assert!(t.drain().is_empty());
        t.push(7);
        t.push(3);
        t.push(7);
        assert_eq!(t.drain(), vec![3, 7]);
        assert_eq!(t.drain(), vec![7], "current stays after a drain");
    }
}
