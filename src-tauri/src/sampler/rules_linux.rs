//! PURE rules of the Linux collectors (SPEC-0031 §3.4, §3.5, §3.8). The numbers are in
//! `health::thresholds::linux`; the reads are in `memory`, `cpu` and `frontmost`.

use super::PressureLevel;
use super::meters::swapouts_count;
use crate::health::thresholds::ENOUGH_AVAILABLE;
use crate::health::thresholds::linux::{
    CRITICAL_LEFT_MAX, CRITICAL_LEFT_PCT, CRITICAL_PSI_FULL_AVG10, PSI_MAX_AVAILABLE_PCT,
    WARN_LEFT_MAX, WARN_LEFT_PCT, WARN_PSI_SOME_AVG10,
};

/// `/proc/meminfo`, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemInfo {
    pub total: u64,
    pub available: u64,
    pub swap_total: u64,
    pub swap_free: u64,
    pub zswapped: u64,
}

/// `/proc/pressure/memory`: the 10 s averages, in percent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Psi {
    pub some_avg10: f32,
    pub full_avg10: f32,
}

/// `/proc/swaps`, in bytes, without the zram devices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Swaps {
    pub disk_total: u64,
    pub disk_used: u64,
    pub zram: bool,
}

/// The files of `/proc` write "kB" and mean 1,024 bytes.
fn kib(text: &str) -> Option<u64> {
    text.parse::<u64>().ok()?.checked_mul(1024)
}

/// `None` without `MemTotal` or `MemAvailable`: a guess would be a wrong level.
pub fn parse_meminfo(text: &str) -> Option<MemInfo> {
    let field = |name: &str| {
        text.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            (key == name)
                .then(|| kib(value.split_whitespace().next()?))
                .flatten()
        })
    };
    let total = field("MemTotal").filter(|&t| t > 0)?;
    Some(MemInfo {
        total,
        available: field("MemAvailable")?.min(total),
        swap_total: field("SwapTotal").unwrap_or(0),
        swap_free: field("SwapFree").unwrap_or(0),
        zswapped: field("Zswapped").unwrap_or(0),
    })
}

/// ZFS gives its cache back, but `MemAvailable` does not know that. `arc`:
/// `size` and `c_min` of `parse_arcstats`.
pub fn with_arc(m: MemInfo, arc: Option<(u64, u64)>) -> MemInfo {
    let can_go = arc.map_or(0, |(size, c_min)| size.saturating_sub(c_min));
    MemInfo {
        available: m.available.saturating_add(can_go).min(m.total),
        ..m
    }
}

/// 100 − available, in percent of the total.
pub fn pressure_pct(m: &MemInfo) -> u8 {
    let left = m.available.min(m.total).saturating_mul(100) / m.total.max(1);
    u8::try_from(100 - left).unwrap_or(100)
}

pub fn parse_psi(text: &str) -> Option<Psi> {
    let avg10 = |kind: &str| {
        let line = text
            .lines()
            .find(|l| l.split_whitespace().next() == Some(kind))?;
        line.split_whitespace()
            .find_map(|part| part.strip_prefix("avg10="))?
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
    };
    Some(Psi {
        some_avg10: avg10("some")?,
        full_avg10: avg10("full")?,
    })
}

/// The columns are read from the right: priority, used, size, type, file name.
pub fn parse_swaps(text: &str) -> Swaps {
    let mut swaps = Swaps::default();
    for line in text.lines() {
        let mut columns = line.split_whitespace().rev().skip(1);
        // The first line holds the names of the columns, no numbers.
        let (Some(used), Some(size)) = (columns.next().and_then(kib), columns.next().and_then(kib))
        else {
            continue;
        };
        if line.starts_with("/dev/zram") {
            swaps.zram = true;
        } else {
            swaps.disk_total = swaps.disk_total.saturating_add(size);
            swaps.disk_used = swaps.disk_used.saturating_add(used);
        }
    }
    swaps
}

/// Whether `pswpout` shows pages that go to a disk because memory is short. It is
/// one number for all devices, and zram is memory.
pub fn pswpout_counts(swaps: &Swaps, m: &MemInfo) -> bool {
    !swaps.zram && swapouts_count(pressure_pct(m), m.available)
}

/// The swap that is really on a disk: a page in zswap has a place there too, but
/// is in memory.
pub fn on_disk(swaps: &Swaps, m: &MemInfo) -> u64 {
    swaps.disk_used.saturating_sub(m.zswapped)
}

/// `(size, c_min)` of the ZFS cache, in bytes.
pub fn parse_arcstats(text: &str) -> Option<(u64, u64)> {
    let row = |name: &str| {
        text.lines().find_map(|line| {
            let mut columns = line.split_whitespace();
            (columns.next() == Some(name))
                .then(|| columns.nth(1)?.parse::<u64>().ok())
                .flatten()
        })
    };
    Some((row("size")?, row("c_min")?))
}

/// Pages written to swap since the start, from `/proc/vmstat`.
pub fn parse_pswpout(text: &str) -> Option<u64> {
    text.lines()
        .find_map(|line| line.strip_prefix("pswpout "))?
        .trim()
        .parse()
        .ok()
}

/// A row per `cpuN` of `/proc/stat`: user, system, idle, nice, in ticks of 10 ms.
/// Interrupts are busy time, as on macOS; waiting for a disk is idle time; time
/// that a host took from a virtual machine (`steal`) is neither.
pub fn parse_stat(text: &str) -> Vec<[u64; 4]> {
    let row = |line: &str| {
        let (name, rest) = line.split_once(' ')?;
        // "cpu" alone is the sum of the others.
        let core = name.strip_prefix("cpu")?;
        if core.is_empty() || !core.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let mut columns = rest.split_whitespace().map(|n| n.parse::<u64>().ok());
        let mut next = || columns.next().flatten();
        let (user, nice, system, idle) = (next()?, next()?, next()?, next()?);
        let mut or_zero = || next().unwrap_or(0);
        let (iowait, irq, softirq) = (or_zero(), or_zero(), or_zero());
        let busy = system.saturating_add(irq).saturating_add(softirq);
        Some([user, busy, idle.saturating_add(iowait), nice])
    };
    text.lines().filter_map(row).collect()
}

/// The memory level. `psi` is `None` where the kernel has no such file. "Swap
/// left" includes zram: when that is full too, nothing is left.
pub fn level(m: &MemInfo, psi: Option<Psi>) -> PressureLevel {
    let share = |of: u64, pct: u64| of.saturating_mul(pct) / 100;
    let below = |pct, max| m.available <= share(m.total, pct).min(max);
    let warn_line = below(WARN_LEFT_PCT, WARN_LEFT_MAX);
    let critical_line = below(CRITICAL_LEFT_PCT, CRITICAL_LEFT_MAX);
    let (warn, critical) = match psi {
        None => (warn_line, critical_line),
        Some(psi) => {
            // PSI also counts one container that waits at its own limit.
            let short = below(PSI_MAX_AVAILABLE_PCT, ENOUGH_AVAILABLE);
            let no_swap = |pct| m.swap_total == 0 || m.swap_free <= share(m.swap_total, pct);
            (
                (psi.some_avg10 >= WARN_PSI_SOME_AVG10 && short)
                    || (warn_line && no_swap(WARN_LEFT_PCT)),
                (psi.full_avg10 >= CRITICAL_PSI_FULL_AVG10 && short)
                    || (critical_line && no_swap(CRITICAL_LEFT_PCT)),
            )
        }
    };
    match (critical, warn) {
        (true, _) => PressureLevel::Critical,
        (_, true) => PressureLevel::Warn,
        _ => PressureLevel::Normal,
    }
}

/// The power saver in `/sys/firmware/acpi/platform_profile`. The names of the
/// kernel that power-profiles-daemon, behind the menu of the desktop, uses for it:
/// "low-power", and "cool" or "quiet" on computers without it.
pub fn is_low_power(profile: &str) -> bool {
    matches!(profile.trim(), "low-power" | "cool" | "quiet")
}

/// `XDG_SESSION_TYPE` and `WAYLAND_DISPLAY`. A Wayland desktop tells no program
/// which app is in front, and through XWayland only some windows are seen.
pub fn is_wayland(session_type: Option<&str>, wayland_display: Option<&str>) -> bool {
    session_type.is_some_and(|s| s.trim().eq_ignore_ascii_case("wayland"))
        || wayland_display.is_some_and(|d| !d.is_empty())
}

/// The pid in a `_NET_WM_PID` property as GDK gives it: format 32 means one C
/// `long`, 8 bytes here, for each value.
pub fn window_pid(format: i32, data: &[u8]) -> Option<i32> {
    let value = u64::from_ne_bytes(*data.first_chunk::<8>()?);
    i32::try_from(value)
        .ok()
        .filter(|&pid| format == 32 && pid > 0)
}

/// The real user of a process, from `/proc/<pid>/status`.
pub fn owner(status: &str) -> Option<u32> {
    status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

#[cfg(test)]
#[path = "rules_linux_tests.rs"]
mod tests;
