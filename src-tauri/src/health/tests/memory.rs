//! AC-1 to AC-4: memory pressure, gaps, swap growth, swap-outs.

use super::*;
use crate::health::Severity;
use crate::health::thresholds::{
    EXIT_HOLD, MAX_SAMPLE_GAP, MEM_CRITICAL_FOR, MEM_WARN_FOR, SWAP_GROWTH_BYTES,
    SWAP_GROWTH_MIN_PRESSURE_PCT, SWAP_GROWTH_WINDOW, SWAPOUT_HEAVY_BYTES, SWAPOUT_WINDOW,
};

fn memory(r: &HealthReport) -> Level {
    r.dims.memory.level
}

#[test]
fn ac1_warn_needs_60_s() {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    let w = MEM_WARN_FOR.as_secs();
    assert_eq!(memory(&s.run(0, w - 5)), Level::Ok);
    let r = s.at(w).clone();
    assert_eq!(memory(&r), Level::Strained);
    assert_eq!(r.reasons[0].kind, ReasonKind::MemoryPressure);
    assert_eq!(r.reasons[0].severity, Severity::Strained);
}

#[test]
fn ac1_critical_needs_30_s() {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Critical;
    let c = MEM_CRITICAL_FOR.as_secs();
    assert_eq!(memory(&s.run(0, c - 5)), Level::Ok);
    assert_eq!(memory(s.at(c)), Level::Critical);
}

#[test]
fn ac1_one_normal_sample_restarts_the_streak() {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    s.run(0, 50);
    s.sample.memory.pressure = PressureLevel::Normal;
    s.at(55);
    s.sample.memory.pressure = PressureLevel::Warn;
    assert_eq!(memory(&s.run(60, 115)), Level::Ok);
    assert_eq!(memory(s.at(120)), Level::Strained, "60 s after the restart");
}

#[test]
fn ac1_critical_steps_down_to_strained() {
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Critical;
    assert_eq!(memory(&s.run(0, 100)), Level::Critical);
    s.sample.memory.pressure = PressureLevel::Warn;
    let hold = EXIT_HOLD.as_secs();
    // The last Critical sample is at 100; the first clear evaluation at 105.
    assert_eq!(memory(&s.run(105, 105 + hold - 5)), Level::Critical);
    let r = s.at(105 + hold).clone();
    assert_eq!(memory(&r), Level::Strained, "R1 still holds");
    assert_eq!(r.reasons[0].severity, Severity::Strained);
}

#[test]
fn ac2_gap_limit() {
    let gap = MAX_SAMPLE_GAP.as_secs();
    let w = MEM_WARN_FOR.as_secs();
    // Gaps of exactly MAX_SAMPLE_GAP keep the streak.
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    let mut t = 0;
    while t < w {
        s.at(t);
        t += gap;
    }
    assert_eq!(memory(s.at(w)), Level::Strained);
    // One gap of MAX_SAMPLE_GAP + 1 s restarts it.
    let mut s = Stream::new();
    s.sample.memory.pressure = PressureLevel::Warn;
    s.run(0, 30);
    let after = 30 + gap + 1;
    s.run(after, after + w - 1);
    assert_eq!(memory(s.last.as_ref().unwrap()), Level::Ok);
    assert_eq!(memory(s.at(after + w)), Level::Strained);
}

#[test]
fn ac2_gap_clears_the_ring() {
    let mut s = Stream::new();
    s.sample.memory.pressure_pct = SWAP_GROWTH_MIN_PRESSURE_PCT;
    let win = SWAP_GROWTH_WINDOW.as_secs();
    s.run(0, win - 100);
    let after = win - 100 + MAX_SAMPLE_GAP.as_secs() + 1;
    s.sample.memory.swap_used = SWAP_GROWTH_BYTES + 1;
    let r = s.run(after, win + 50);
    assert!(
        !has(&r, &ReasonKind::SwapGrowth),
        "not covered since the gap"
    );
}

/// Swap growth over a covered window, with `pressure_pct` and growth as given.
fn swap_case(growth: u64, pct: u8, history: u64) -> HealthReport {
    let mut s = Stream::new();
    s.sample.memory.pressure_pct = pct;
    s.sample.memory.pressure = PressureLevel::Warn;
    s.run(0, history - 5);
    s.sample.memory.swap_used = growth;
    s.at(history).clone()
}

#[test]
fn ac3_swap_growth() {
    let win = SWAP_GROWTH_WINDOW.as_secs();
    let pct = SWAP_GROWTH_MIN_PRESSURE_PCT;
    let r = swap_case(SWAP_GROWTH_BYTES + 1, pct, win);
    assert!(has(&r, &ReasonKind::SwapGrowth));
    assert!(!has(
        &swap_case(SWAP_GROWTH_BYTES, pct, win),
        &ReasonKind::SwapGrowth
    ));
    assert!(!has(
        &swap_case(SWAP_GROWTH_BYTES + 1, pct - 1, win),
        &ReasonKind::SwapGrowth
    ));
    assert!(!has(
        &swap_case(SWAP_GROWTH_BYTES + 1, pct, win - 5),
        &ReasonKind::SwapGrowth
    ));
}

/// SPEC-0031 AC-2: off macOS the swap may grow while more than 4 GB are
/// available, whatever the size of the computer. macOS has no such limit.
#[test]
fn swap_growth_with_memory_to_spare() {
    let grown = |total: u64, available: u64| {
        let mut s = Stream::new();
        s.sample.memory.total = total;
        s.sample.memory.used = total - available;
        s.sample.memory.pressure_pct = 100 - (available * 100 / total) as u8;
        s.run(0, SWAP_GROWTH_WINDOW.as_secs());
        s.sample.memory.swap_used = SWAP_GROWTH_BYTES + 1;
        memory(&s.run(605, 700)) == Level::Strained
    };
    for total in [32 * GB, 64 * GB, 128 * GB] {
        assert!(grown(total, 4 * GB), "{total}");
        assert_eq!(grown(total, 4 * GB + 1), cfg!(target_os = "macos"));
    }
    assert_eq!(grown(64 * GB, 12 * GB), cfg!(target_os = "macos"));
    // Small computers: only the share decides, as on a Mac.
    assert!(grown(8 * GB, 2_400_000_000));
    assert!(!grown(8 * GB, 2_480_000_000));
}

#[test]
fn ac3_growth_from_the_low_point() {
    let mut s = Stream::new();
    s.sample.memory.pressure_pct = SWAP_GROWTH_MIN_PRESSURE_PCT;
    // Up 2 GB before the window, down 1.5 GB, then up 1.2 GB inside it.
    s.run(0, 100);
    s.sample.memory.swap_used = 2 * GB;
    s.run(105, 400);
    s.sample.memory.swap_used = GB / 2;
    s.run(405, 500);
    s.sample.memory.swap_used = GB / 2 + GB + GB / 5;
    let r = s.run(505, 720);
    // The anchor (≤ 120 s) holds 2 GB: from it the growth would be negative.
    assert!(
        has(&r, &ReasonKind::SwapGrowth),
        "1.2 GB above the low point"
    );
}

#[test]
fn ac4_swapouts() {
    let crit = SWAPOUT_HEAVY_BYTES;
    // Within the first 60 s (partial window).
    let mut s = Stream::new();
    s.run(0, 30);
    s.sample.memory.swapouts_total = crit + 1;
    let r = s.at(35).clone();
    assert!(has(&r, &ReasonKind::Swapping));
    assert_eq!(
        (memory(&r), r.reasons[0].severity),
        (Level::Strained, Severity::Strained)
    );
    // Exactly the threshold.
    let mut s = Stream::new();
    s.run(0, 30);
    s.sample.memory.swapouts_total = crit;
    assert!(!has(s.at(35), &ReasonKind::Swapping));
    // Spread so that part falls before latest − 120 s.
    let mut s = Stream::new();
    s.run(0, 100);
    s.sample.memory.swapouts_total = crit / 2;
    let end = 105 + SWAPOUT_WINDOW.as_secs();
    s.run(105, end);
    s.sample.memory.swapouts_total = crit + 1;
    let r = s.at(end + 5).clone();
    assert!(
        !has(&r, &ReasonKind::Swapping),
        "crit/2 fell before latest − 120 s"
    );
    // A counter going backwards.
    s.sample.memory.swapouts_total = 0;
    assert!(!has(s.at(end + 10), &ReasonKind::Swapping));
}
