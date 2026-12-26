//! PURE maths of the CPU and memory collectors (SPEC-0004 §3.5): the busy share
//! between two readings of the per-core tick counters, and the swap-out rate.

use std::time::Instant;

/// The columns of `Ticks`. The macOS reader copies the kernel's array as it is, so
/// they equal `libc::CPU_STATE_*` (`columns_match_libc`).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const USER: usize = 0;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const SYSTEM: usize = 1;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const IDLE: usize = 2;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const NICE: usize = 3;

/// Per-core ticks in `libc::CPU_STATE_*` order: user, system, idle, nice.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub type Ticks = Vec<[u32; 4]>;

/// Busy share of all cores between two readings, 0..=100. `None` when the core
/// count changed or no time passed.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn total_pct(prev: &[[u32; 4]], cur: &[[u32; 4]]) -> Option<f32> {
    if prev.len() != cur.len() || cur.is_empty() {
        return None;
    }
    let (mut busy, mut total) = (0u64, 0u64);
    for (p, c) in prev.iter().zip(cur) {
        let d = |i: usize| u64::from(c[i].wrapping_sub(p[i]));
        let core_busy = d(USER) + d(SYSTEM) + d(NICE);
        busy += core_busy;
        total += core_busy + d(IDLE);
    }
    if total == 0 {
        return None;
    }
    Some((busy as f64 / total as f64 * 100.0) as f32)
}

/// Ticks per core a delta must cover before it is published (~0.5 s at the
/// 100 Hz tick rate). Event-driven reads (panel shown, power/thermal changes)
/// can come milliseconds after a grid read; such tiny windows are too coarse.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const MIN_TICKS_PER_CORE: u64 = 50;

/// True when the summed tick delta between two readings covers at least
/// `MIN_TICKS_PER_CORE` per core.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn long_enough(prev: &[[u32; 4]], cur: &[[u32; 4]]) -> bool {
    if prev.len() != cur.len() || cur.is_empty() {
        return true; // total_pct rejects these; let it decide
    }
    let total: u64 = prev
        .iter()
        .zip(cur)
        .map(|(p, c)| {
            (0..4)
                .map(|i| u64::from(c[i].wrapping_sub(p[i])))
                .sum::<u64>()
        })
        .sum();
    total >= MIN_TICKS_PER_CORE * cur.len() as u64
}

/// Swapped-out bytes per second between two `(time, cumulative bytes)` points.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn swapout_rate(prev: Option<(Instant, u64)>, now: (Instant, u64)) -> f64 {
    let Some((t0, b0)) = prev else { return 0.0 };
    let dt = now.0.saturating_duration_since(t0).as_secs_f64();
    if dt <= 0.0 {
        return 0.0;
    }
    if now.1 < b0 {
        // The log line keeps the name of the module it came from.
        log::warn!(
            target: "breathbar_lib::sampler::memory",
            "sampler: swap-out counter went backwards ({b0} → {})",
            now.1
        );
        return 0.0;
    }
    (now.1 - b0) as f64 / dt
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// macOS: `read_ticks` copies the kernel's array without a change of order.
    #[cfg(target_os = "macos")]
    #[test]
    fn columns_match_libc() {
        let kernel = [
            libc::CPU_STATE_USER,
            libc::CPU_STATE_SYSTEM,
            libc::CPU_STATE_IDLE,
            libc::CPU_STATE_NICE,
        ];
        assert_eq!(kernel.map(|i| i as usize), [USER, SYSTEM, IDLE, NICE]);
        assert_eq!(libc::CPU_STATE_MAX, 4);
    }

    #[test]
    fn short_windows_are_not_long_enough() {
        let prev = vec![[0, 0, 0, 0]; 10];
        let short = vec![[2, 1, 10, 0]; 10]; // 13 ticks per core
        let long = vec![[20, 10, 30, 0]; 10]; // 60 ticks per core
        assert!(!long_enough(&prev, &short));
        assert!(long_enough(&prev, &long));
    }

    #[test]
    fn normal() {
        let prev = [[100, 50, 800, 0], [0, 0, 0, 0]];
        let cur = [[130, 60, 850, 10], [10, 10, 80, 0]];
        // busy 30+10+10 + 10+10 = 70; idle 50 + 80 = 130
        assert_eq!(total_pct(&prev, &cur), Some(35.0));
    }

    #[test]
    fn all_idle_and_all_busy() {
        let prev = [[0, 0, 0, 0]];
        assert_eq!(total_pct(&prev, &[[0, 0, 100, 0]]), Some(0.0));
        assert_eq!(total_pct(&prev, &[[60, 30, 0, 10]]), Some(100.0));
    }

    #[test]
    fn wraps_around() {
        let prev = [[u32::MAX - 9, 0, u32::MAX - 9, 0]];
        let cur = [[10, 0, 10, 0]];
        assert_eq!(total_pct(&prev, &cur), Some(50.0));
    }

    #[test]
    fn changed_core_count_or_zero_delta() {
        let a = [[1, 1, 1, 1]];
        assert_eq!(total_pct(&a, &[[1, 1, 1, 1], [0, 0, 0, 0]]), None);
        assert_eq!(total_pct(&a, &a), None);
    }

    #[test]
    fn swapout_rates() {
        let t0 = Instant::now();
        let t1 = t0 + Duration::from_secs(2);
        assert_eq!(swapout_rate(None, (t1, 100)), 0.0);
        assert_eq!(swapout_rate(Some((t0, 1000)), (t1, 5000)), 2000.0);
        assert_eq!(swapout_rate(Some((t1, 1000)), (t1, 5000)), 0.0, "dt = 0");
        assert_eq!(swapout_rate(Some((t0, 5000)), (t1, 1000)), 0.0, "backwards");
    }
}
