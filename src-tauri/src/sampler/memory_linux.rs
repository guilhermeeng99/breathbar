//! Memory on Linux (SPEC-0031 §3.4). Same functions as `memory.rs`. The files of
//! `/proc` need no permission; what they mean is in `rules_linux`.

use std::fs;
use std::time::Instant;

use super::MemorySample;
use super::calibration::{Calibration, Reading, Span, mb};
use super::maths::swapout_rate;
use super::meters::SwapoutMeter;
use super::rules_linux::{self, MemInfo, Psi, Swaps};
use super::sysctl::{CollectError, io};
use crate::health::thresholds::SWAPOUT_MIN_LOAD_PCT;

const MEMINFO: &str = "/proc/meminfo";
const PRESSURE: &str = "/proc/pressure/memory";
const SWAPS: &str = "/proc/swaps";
const VMSTAT: &str = "/proc/vmstat";
/// Exists only with ZFS.
const ARCSTATS: &str = "/proc/spl/kstat/zfs/arcstats";

/// Long-lived reader on the sampler thread.
pub struct MemoryReader {
    page: u64,
    /// Off after the first failed read: a kernel without PSI does not get it later.
    psi: bool,
    /// One line per run when the swap numbers cannot be read.
    swap_logged: bool,
    swapouts: SwapoutMeter,
    prev_swap: Option<(Instant, u64)>,
    calibration: Calibration,
}

impl MemoryReader {
    pub fn new() -> Result<Self, CollectError> {
        // SAFETY: no pointer; an unknown name would give -1, which is checked.
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        let page = u64::try_from(page).map_err(|_| CollectError::Os {
            call: "sysconf(_SC_PAGESIZE)",
            code: page,
        })?;
        let psi = match read_psi() {
            Ok(_) => {
                log::info!("sampler: memory level from memory pressure (PSI) and free memory");
                true
            }
            Err(e) => {
                log::info!("sampler: memory level from free memory only ({e})");
                false
            }
        };
        Ok(Self {
            page,
            psi,
            swap_logged: false,
            swapouts: SwapoutMeter::default(),
            prev_swap: None,
            calibration: Calibration::default(),
        })
    }

    /// The next rate starts from scratch (start, wake).
    pub fn rebaseline(&mut self) {
        self.prev_swap = None;
        self.swapouts.rebaseline();
    }

    /// One fast-tick read. An `Err` skips the tick: no sample, never a guess.
    pub fn read(
        &mut self,
        now: Instant,
    ) -> Result<(MemorySample, Option<CollectError>), CollectError> {
        let text = fs::read_to_string(MEMINFO).map_err(|e| io(MEMINFO, &e))?;
        let info =
            rules_linux::parse_meminfo(&text).ok_or(CollectError::Parse { what: MEMINFO })?;
        // No file without ZFS: then `MemAvailable` is right as it is.
        let arc = fs::read_to_string(ARCSTATS)
            .ok()
            .and_then(|text| rules_linux::parse_arcstats(&text));
        let info = rules_linux::with_arc(info, arc);
        let psi = self.psi();
        let (swaps, pswpout) = self.swap();

        let pressure = rules_linux::level(&info, psi);
        let pressure_pct = rules_linux::pressure_pct(&info);
        // `pswpout` is one number for all devices, and zram is memory.
        let counts = !swaps.zram && pressure_pct >= SWAPOUT_MIN_LOAD_PCT;
        let raw = pswpout.map(|pages| pages.saturating_mul(self.page));
        let swapouts_total = self.swapouts.add(raw, counts);
        let reading = Reading {
            level: pressure,
            available: info.available,
            raw_swapouts: raw,
            counted_swapouts: swapouts_total,
            strain: psi.map_or((0.0, 0.0), |p| (p.some_avg10, p.full_avg10)),
            room: info.swap_free,
        };
        if let Some(span) = self.calibration.add(reading, now) {
            log::info!("{}", calibration_line(&span, &info, swaps.zram, self.psi));
        }
        let sample = MemorySample {
            pressure,
            pressure_pct,
            total: info.total,
            used: info.total.saturating_sub(info.available),
            app: 0,
            wired: 0,
            compressed: 0,
            cached: 0,
            // Pages in zswap have a place on the disk but are in memory.
            swap_used: swaps.disk_used.saturating_sub(info.zswapped),
            swap_total: swaps.disk_total,
            swapouts_per_sec: swapout_rate(self.prev_swap, (now, swapouts_total)),
            swapouts_total,
        };
        self.prev_swap = Some((now, swapouts_total));
        Ok((sample, None))
    }

    fn psi(&mut self) -> Option<Psi> {
        if !self.psi {
            return None;
        }
        match read_psi() {
            Ok(psi) => Some(psi),
            Err(e) => {
                self.psi = false;
                log::warn!("sampler: memory level from free memory only from now on ({e})");
                None
            }
        }
    }

    /// The disk swap and the swapped-out pages. A failure is "none": only the
    /// swap rules feel it.
    fn swap(&mut self) -> (Swaps, Option<u64>) {
        let swaps = fs::read_to_string(SWAPS).map(|text| rules_linux::parse_swaps(&text));
        let pages = fs::read_to_string(VMSTAT).map(|text| rules_linux::parse_pswpout(&text));
        if !self.swap_logged {
            for (file, error) in [
                (SWAPS, swaps.as_ref().err()),
                (VMSTAT, pages.as_ref().err()),
            ] {
                if let Some(e) = error {
                    self.swap_logged = true;
                    log::warn!("sampler: no swap numbers in this run ({file}: {e})");
                }
            }
        }
        // Without the list, nobody knows if the pages went to a disk.
        match swaps {
            Ok(swaps) => (swaps, pages.ok().flatten()),
            Err(_) => (Swaps::default(), None),
        }
    }
}

fn read_psi() -> Result<Psi, CollectError> {
    let text = fs::read_to_string(PRESSURE).map_err(|e| io(PRESSURE, &e))?;
    rules_linux::parse_psi(&text).ok_or(CollectError::Parse { what: PRESSURE })
}

fn calibration_line(s: &Span, m: &MemInfo, zram: bool, psi: bool) -> String {
    format!(
        "sampler: calibration level={:?} total={}MB available_min={}MB swapouts_raw={}MB \
         swapouts_counted={}MB some_max={:.1} full_max={:.1} swap_free_min={}MB swap_total={}MB \
         zram={zram} psi={psi}",
        s.worst,
        mb(m.total),
        mb(s.lowest_available),
        mb(s.raw_swapouts),
        mb(s.counted_swapouts),
        s.highest_strain.0,
        s.highest_strain.1,
        mb(s.lowest_room),
        mb(m.swap_total),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::PressureLevel;

    #[test]
    fn calibration_line_has_numbers_only() {
        let span = Span {
            worst: PressureLevel::Warn,
            lowest_available: 700_000_000,
            raw_swapouts: 3_000_000,
            counted_swapouts: 2_000_000,
            highest_strain: (12.34, 1.0),
            lowest_room: 0,
        };
        let info = MemInfo {
            total: 8_000_000_000,
            swap_total: 2_000_000_000,
            ..MemInfo::default()
        };
        assert_eq!(
            calibration_line(&span, &info, true, false),
            "sampler: calibration level=Warn total=8000MB available_min=700MB swapouts_raw=3MB \
             swapouts_counted=2MB some_max=12.3 full_max=1.0 swap_free_min=0MB swap_total=2000MB \
             zram=true psi=false"
        );
    }
}
