//! The only home of health thresholds (AGENTS.md). Values must match
//! `docs/product/health-model.md`. SPEC-0007 adds the windowed rules (swap, CPU).

/// Storage Low: available < 25 GB (decimal, like Finder).
pub const STORAGE_LOW_AVAILABLE: u64 = 25_000_000_000;
/// Storage Critical: available < 10 GB …
pub const STORAGE_CRITICAL_AVAILABLE: u64 = 10_000_000_000;
/// … or real free space < 5 GB.
pub const STORAGE_CRITICAL_REAL_FREE: u64 = 5_000_000_000;
