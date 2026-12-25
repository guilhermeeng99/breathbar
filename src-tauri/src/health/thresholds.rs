//! The only home of health thresholds (AGENTS.md). Values must match
//! `docs/product/health-model.md`. Byte sizes are decimal (ADR-0006,
//! SPEC-0007 D5). Comparison operators are part of each rule (SPEC-0007 §3.2).

use std::time::Duration;

// --- Memory (SPEC-0007 §3.2) ---

/// Pressure ≥ Warn held **≥** this → Strained.
pub const MEM_WARN_FOR: Duration = Duration::from_secs(60);
/// Pressure = Critical held **≥** this → Critical.
pub const MEM_CRITICAL_FOR: Duration = Duration::from_secs(30);
/// Swap growth window; it must be covered.
pub const SWAP_GROWTH_WINDOW: Duration = Duration::from_secs(600);
/// Swap growth **>** this …
pub const SWAP_GROWTH_BYTES: u64 = 1_000_000_000;
/// … while `pressure_pct` **≥** this → Strained.
pub const SWAP_GROWTH_MIN_PRESSURE_PCT: u8 = 70;
/// Swap-out window (no coverage needed, D4).
pub const SWAPOUT_WINDOW: Duration = Duration::from_secs(120);
/// Δ`swapouts_total` **>** this within the window → Strained …
pub const SWAPOUT_HEAVY_BYTES: u64 = 200_000_000;
/// … and Critical while pressure ≥ Warn has been held **≥** this (SPEC-0029).
pub const SWAPOUT_CRITICAL_WARN_FOR: Duration = Duration::from_secs(30);

// --- CPU ---

/// `cpu.total_pct` **≥** this …
pub const CPU_BUSY_PCT: f32 = 85.0;
/// … held **≥** this → Strained.
pub const CPU_BUSY_FOR: Duration = Duration::from_secs(120);
/// An app's CPU in one-core units **≥** this …
pub const RUNAWAY_CORE_PCT: f32 = 90.0;
/// … held **≥** this, never frontmost → Strained.
pub const RUNAWAY_FOR: Duration = Duration::from_secs(300);
/// An active runaway holds again after being hot in the background **≥** this
/// (`RUNAWAY_FOR` is longer than `EXIT_HOLD`, so it cannot be required again).
pub const RUNAWAY_RESUME_FOR: Duration = Duration::from_secs(60);

// --- Hysteresis and windows ---

/// Memory and CPU rules leave after being clear **≥** this.
pub const EXIT_HOLD: Duration = Duration::from_secs(180);
/// A held level is "easing" once its condition has been false **≥** this
/// (SPEC-0029 §3.4): the panel says so while `EXIT_HOLD` keeps the colour.
pub const EASING_AFTER: Duration = Duration::from_secs(30);
/// A gap **>** this between fast samples breaks every streak and the ring.
pub const MAX_SAMPLE_GAP: Duration = Duration::from_secs(10);
/// The same between process snapshots (runaway).
pub const MAX_SNAPSHOT_GAP: Duration = Duration::from_secs(60);
/// Hard cap on memory-ring points.
pub const MEM_RING_CAP: usize = 1024;

// --- Storage (SPEC-0006, bands from SPEC-0007 §3.5) ---

/// Storage Low: available < 25 GB (decimal, like Finder).
#[cfg(not(target_os = "linux"))]
pub const STORAGE_LOW_AVAILABLE: u64 = 25_000_000_000;
/// Storage Critical: available < 10 GB …
#[cfg(not(target_os = "linux"))]
pub const STORAGE_CRITICAL_AVAILABLE: u64 = 10_000_000_000;
/// … or real free space < 5 GB.
#[cfg(not(target_os = "linux"))]
pub const STORAGE_CRITICAL_REAL_FREE: u64 = 5_000_000_000;
/// Low → Ok when available **≥** this.
#[cfg(not(target_os = "linux"))]
pub const STORAGE_LOW_EXIT_AVAILABLE: u64 = 30_000_000_000;
/// Critical exits when available **≥** this …
#[cfg(not(target_os = "linux"))]
pub const STORAGE_CRITICAL_EXIT_AVAILABLE: u64 = 15_000_000_000;
/// … **and** real free **≥** this.
#[cfg(not(target_os = "linux"))]
pub const STORAGE_CRITICAL_EXIT_REAL_FREE: u64 = 7_000_000_000;

/// Linux has bands of its own (SPEC-0031 §3.6).
#[cfg(target_os = "linux")]
pub use self::linux::{
    STORAGE_CRITICAL_AVAILABLE, STORAGE_CRITICAL_EXIT_AVAILABLE, STORAGE_CRITICAL_EXIT_REAL_FREE,
    STORAGE_CRITICAL_REAL_FREE, STORAGE_LOW_AVAILABLE, STORAGE_LOW_EXIT_AVAILABLE,
};

// --- Uptime and reasons ---

/// Uptime **>** this → info reason (verdict not Ok only).
pub const UPTIME_HINT_SECS: u64 = 14 * 86_400;
/// Reasons shown.
pub const MAX_REASONS: usize = 3;
/// Culprits named per memory reason.
pub const MEMORY_CULPRITS: usize = 2;
/// Culprits named per CPU-busy reason.
pub const CPU_CULPRITS: usize = 1;

// --- Disk forecast (SPEC-0008 §3.8) ---

/// The forecast projects to the Critical line.
pub const FORECAST_TARGET_AVAILABLE: u64 = STORAGE_CRITICAL_AVAILABLE;
/// Daily points kept, in calendar days.
pub const FORECAST_RETENTION_DAYS: i32 = 30;
/// The fit window, in calendar days ending today.
pub const FORECAST_WINDOW_DAYS: i32 = 14;
/// Fewer points in the window (after the jump rule) → no forecast.
pub const FORECAST_MIN_POINTS: usize = 7;
/// Projections beyond this many days → no forecast.
pub const FORECAST_HORIZON_DAYS: f64 = 14.0;
/// A decline smaller than this per day counts as flat (100 MB/day).
pub const FORECAST_MIN_DECLINE_PER_DAY: u64 = 100_000_000;
/// A rise of at least this between consecutive points restarts the trend (5 GB).
pub const FORECAST_JUMP_UP: u64 = 5_000_000_000;
/// A capacity change above this resets the history (1 GB).
pub const FORECAST_CAPACITY_TOLERANCE: u64 = 1_000_000_000;

// --- Memory level of the other systems (SPEC-0031 §3.3, §3.4) ---
// macOS gives its own level; the others give only numbers.

/// Swap-outs count only while memory in use is **≥** this: both systems also
/// write old pages while there is room.
#[cfg(any(test, not(target_os = "macos")))]
pub const SWAPOUT_MIN_LOAD_PCT: u8 = 80;
/// With **more** memory available than this the computer is not short of it,
/// whatever the swap or PSI say. It is 25% of 16 GB; 25% of 64 GB is plenty.
#[cfg(any(test, not(target_os = "macos")))]
pub const ENOUGH_AVAILABLE: u64 = 4_000_000_000;

#[cfg(any(test, target_os = "windows"))]
pub mod windows {
    /// Warn: available memory **<** this share of the total …
    pub const WARN_AVAILABLE_PCT: u64 = 10;
    /// … but never a line below this …
    pub const WARN_AVAILABLE_MIN: u64 = 600_000_000;
    /// … or above this.
    pub const WARN_AVAILABLE_MAX: u64 = 1_000_000_000;
    /// Warn: what programs can still reserve **<** this share of the limit …
    pub const WARN_COMMIT_LEFT_PCT: u64 = 5;
    /// … but never a line above this.
    pub const WARN_COMMIT_LEFT_MAX: u64 = 1_000_000_000;
    /// Critical: available memory **<** this …
    pub const CRITICAL_AVAILABLE: u64 = 400_000_000;
    /// … or what programs can still reserve **<** this.
    pub const CRITICAL_COMMIT_LEFT: u64 = 200_000_000;
}

#[cfg(any(test, target_os = "linux"))]
pub mod linux {
    /// Warn: some program waited for memory **≥** this % of the last 10 s …
    pub const WARN_PSI_SOME_AVG10: f32 = 10.0;
    /// Critical: every program waited **≥** this % of the last 10 s …
    pub const CRITICAL_PSI_FULL_AVG10: f32 = 10.0;
    /// … while available memory is **≤** this share of the total, and not above
    /// `ENOUGH_AVAILABLE`.
    pub const PSI_MAX_AVAILABLE_PCT: u64 = 25;
    /// Warn: available memory, and swap if there is any, **≤** this share left …
    pub const WARN_LEFT_PCT: u64 = 10;
    /// … but never a memory line above this.
    pub const WARN_LEFT_MAX: u64 = 1_600_000_000;
    /// Critical: the same with **≤** this share …
    pub const CRITICAL_LEFT_PCT: u64 = 5;
    /// … but never a memory line above this.
    pub const CRITICAL_LEFT_MAX: u64 = 800_000_000;

    /// Updates need little room and small system disks are common, so the bands
    /// are lower than those above. "Actually free" never differs from available.
    pub const STORAGE_LOW_AVAILABLE: u64 = 10_000_000_000;
    pub const STORAGE_LOW_EXIT_AVAILABLE: u64 = 12_000_000_000;
    pub const STORAGE_CRITICAL_AVAILABLE: u64 = 3_000_000_000;
    pub const STORAGE_CRITICAL_EXIT_AVAILABLE: u64 = 5_000_000_000;
    pub const STORAGE_CRITICAL_REAL_FREE: u64 = 1_000_000_000;
    pub const STORAGE_CRITICAL_EXIT_REAL_FREE: u64 = 2_000_000_000;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0007 §3.2 and SPEC-0008 AC-15: the values in the health model.
    #[test]
    fn values_match_the_health_model() {
        assert_eq!(MEM_WARN_FOR.as_secs(), 60);
        assert_eq!(MEM_CRITICAL_FOR.as_secs(), 30);
        assert_eq!(SWAP_GROWTH_WINDOW.as_secs(), 600);
        assert_eq!(SWAP_GROWTH_BYTES, 1_000_000_000);
        assert_eq!(SWAP_GROWTH_MIN_PRESSURE_PCT, 70);
        assert_eq!(SWAPOUT_WINDOW.as_secs(), 120);
        assert_eq!(SWAPOUT_HEAVY_BYTES, 200_000_000);
        assert_eq!(SWAPOUT_CRITICAL_WARN_FOR.as_secs(), 30);
        assert_eq!(CPU_BUSY_PCT, 85.0);
        assert_eq!(CPU_BUSY_FOR.as_secs(), 120);
        assert_eq!(RUNAWAY_CORE_PCT, 90.0);
        assert_eq!(RUNAWAY_FOR.as_secs(), 300);
        assert_eq!(RUNAWAY_RESUME_FOR.as_secs(), 60);
        assert_eq!(EXIT_HOLD.as_secs(), 180);
        assert_eq!(EASING_AFTER.as_secs(), 30);
        assert_eq!(MAX_SAMPLE_GAP.as_secs(), 10);
        assert_eq!(MAX_SNAPSHOT_GAP.as_secs(), 60);
        #[cfg(not(target_os = "linux"))] // `linux_values_match_the_health_model`
        {
            assert_eq!(STORAGE_LOW_EXIT_AVAILABLE, 30 * 1_000_000_000);
            assert_eq!(STORAGE_CRITICAL_EXIT_AVAILABLE, 15 * 1_000_000_000);
            assert_eq!(STORAGE_CRITICAL_EXIT_REAL_FREE, 7 * 1_000_000_000);
        }
        assert_eq!(UPTIME_HINT_SECS, 1_209_600);
        assert_eq!((MAX_REASONS, MEMORY_CULPRITS, CPU_CULPRITS), (3, 2, 1));
        assert_eq!(MEM_RING_CAP, 1024);
        assert_eq!(FORECAST_TARGET_AVAILABLE, STORAGE_CRITICAL_AVAILABLE);
        assert_eq!((FORECAST_RETENTION_DAYS, FORECAST_WINDOW_DAYS), (30, 14));
        assert_eq!(FORECAST_MIN_POINTS, 7);
        assert_eq!(FORECAST_HORIZON_DAYS, 14.0);
        assert_eq!(FORECAST_MIN_DECLINE_PER_DAY, 100 * 1_000_000);
        assert_eq!(FORECAST_JUMP_UP, 5 * 1_000_000_000);
        assert_eq!(FORECAST_CAPACITY_TOLERANCE, 1_000_000_000);
    }

    const MB: u64 = 1_000_000;
    const GB: u64 = 1_000 * MB;

    /// SPEC-0031 AC-5: the tables of Windows and Linux in the health model.
    #[test]
    fn windows_values_match_the_health_model() {
        use super::windows::*;
        assert_eq!((SWAPOUT_MIN_LOAD_PCT, ENOUGH_AVAILABLE), (80, 4 * GB));
        assert_eq!((WARN_AVAILABLE_PCT, WARN_COMMIT_LEFT_PCT), (10, 5));
        assert_eq!(
            (WARN_AVAILABLE_MIN, WARN_AVAILABLE_MAX),
            (600 * MB, 1_000 * MB)
        );
        assert_eq!(WARN_COMMIT_LEFT_MAX, 1_000 * MB);
        assert_eq!(
            (CRITICAL_AVAILABLE, CRITICAL_COMMIT_LEFT),
            (400 * MB, 200 * MB)
        );
        // Windows shares the storage bands of macOS.
        #[cfg(not(target_os = "linux"))]
        assert_eq!(
            (
                STORAGE_LOW_AVAILABLE,
                STORAGE_CRITICAL_AVAILABLE,
                STORAGE_CRITICAL_REAL_FREE
            ),
            (25 * GB, 10 * GB, 5 * GB)
        );
    }

    #[test]
    fn linux_values_match_the_health_model() {
        use super::linux::*;
        assert_eq!((WARN_PSI_SOME_AVG10, CRITICAL_PSI_FULL_AVG10), (10.0, 10.0));
        assert_eq!(PSI_MAX_AVAILABLE_PCT, 25);
        assert_eq!((WARN_LEFT_PCT, CRITICAL_LEFT_PCT), (10, 5));
        assert_eq!((WARN_LEFT_MAX, CRITICAL_LEFT_MAX), (1_600 * MB, 800 * MB));
        assert_eq!(
            (STORAGE_LOW_AVAILABLE, STORAGE_LOW_EXIT_AVAILABLE),
            (10 * GB, 12 * GB)
        );
        assert_eq!(
            (STORAGE_CRITICAL_AVAILABLE, STORAGE_CRITICAL_EXIT_AVAILABLE),
            (3 * GB, 5 * GB)
        );
        assert_eq!(
            (STORAGE_CRITICAL_REAL_FREE, STORAGE_CRITICAL_EXIT_REAL_FREE),
            (GB, 2 * GB)
        );
    }
}
