//! Memory on Windows (SPEC-0031 §3.3). Same functions as `memory.rs`; the level
//! is in `rules_windows`, the swap-out counter in `pdh_windows`.

use std::ffi::c_void;
use std::time::Instant;

use windows::Win32::System::ProcessStatus::{ENUM_PAGE_FILE_INFORMATION, EnumPageFilesW};
use windows::Win32::System::SystemInformation::{
    GetSystemInfo, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO,
};
use windows::core::{BOOL, PCWSTR};

use super::MemorySample;
use super::calibration::{Calibration, Reading, Span, mb};
use super::maths::swapout_rate;
use super::meters::{SwapoutMeter, swapouts_count};
use super::pdh_windows::PagesOutput;
use super::rules_windows::{Memory, level};
use super::sysctl::{CollectError, os};

/// Long-lived reader on the sampler thread.
pub struct MemoryReader {
    page: u64,
    /// `None` for the whole run when the counter could not be opened.
    pages_output: Option<PagesOutput>,
    /// One line per run and kind.
    swap_logged: bool,
    counter_logged: bool,
    swapouts: SwapoutMeter,
    prev_swap: Option<(Instant, u64)>,
    calibration: Calibration,
}

impl MemoryReader {
    pub fn new() -> Result<Self, CollectError> {
        let pages_output = PagesOutput::open()
            .inspect_err(|e| log::warn!("sampler: no swap-out numbers in this run ({e})"))
            .ok();
        Ok(Self {
            page: page_size(),
            pages_output,
            swap_logged: false,
            counter_logged: false,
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
        let (memory, load) = status()?;
        let (swap_used, swap_total) = page_files(self.page).unwrap_or_else(|e| {
            if !self.swap_logged {
                self.swap_logged = true;
                log::warn!("sampler: page files not readable ({e})");
            }
            (0, 0)
        });
        let raw = self.raw_swapouts();
        let counts = swapouts_count(load, memory.available);
        let swapouts_total = self.swapouts.add(raw, counts);
        let pressure = level(&memory);
        let reading = Reading {
            level: pressure,
            available: memory.available,
            raw_swapouts: raw,
            counted_swapouts: swapouts_total,
            strain: (load.into(), load.into()),
            room: memory.commit_left,
        };
        if let Some(span) = self.calibration.add(reading, now) {
            log::info!("{}", calibration_line(&span, &memory));
        }
        let sample = MemorySample {
            pressure,
            pressure_pct: load,
            total: memory.total,
            // The file cache that Windows can drop counts as available.
            used: memory.total.saturating_sub(memory.available),
            app: 0,
            wired: 0,
            compressed: 0,
            cached: 0,
            swap_used,
            swap_total,
            swapouts_per_sec: swapout_rate(self.prev_swap, (now, swapouts_total)),
            swapouts_total,
        };
        self.prev_swap = Some((now, swapouts_total));
        Ok((sample, None))
    }

    /// Bytes written to page files since the start, as Windows counts them.
    fn raw_swapouts(&mut self) -> Option<u64> {
        match self.pages_output.as_ref()?.read() {
            Ok(pages) => Some(pages.saturating_mul(self.page)),
            Err(e) => {
                if !self.counter_logged {
                    self.counter_logged = true;
                    log::warn!("sampler: swap-out counter not readable ({e})");
                }
                None
            }
        }
    }
}

/// Memory and commit, and the share of memory in use in percent.
pub(super) fn status() -> Result<(Memory, u8), CollectError> {
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `m` is valid for the call and `dwLength` holds its size.
    unsafe { GlobalMemoryStatusEx(&mut m) }.map_err(|e| os("GlobalMemoryStatusEx", &e))?;
    if m.ullTotalPhys == 0 {
        return Err(CollectError::Parse {
            what: "memory status",
        });
    }
    let memory = Memory {
        total: m.ullTotalPhys,
        available: m.ullAvailPhys.min(m.ullTotalPhys),
        // Despite the names: the commit limit and what is left of it.
        commit_limit: m.ullTotalPageFile,
        commit_left: m.ullAvailPageFile,
    };
    Ok((memory, m.dwMemoryLoad.min(100) as u8))
}

pub(super) fn page_size() -> u64 {
    let mut info = SYSTEM_INFO::default();
    // SAFETY: `info` is valid for the call, which cannot fail.
    unsafe { GetSystemInfo(&mut info) };
    info.dwPageSize.into()
}

/// Bytes in use and in total of all page files; 0 and 0 without any.
pub(super) fn page_files(page: u64) -> Result<(u64, u64), CollectError> {
    let mut sums = PageFiles::default();
    let context: *mut c_void = (&raw mut sums).cast();
    // SAFETY: `add_page_file` gets `context` back only during this call, while
    // `sums` is alive and not used here.
    unsafe { EnumPageFilesW(Some(add_page_file), context) }
        .map_err(|e| os("EnumPageFilesW", &e))?;
    let bytes = |pages: u64| pages.saturating_mul(page);
    Ok((bytes(sums.in_use), bytes(sums.size)))
}

/// In pages.
#[derive(Default)]
struct PageFiles {
    in_use: u64,
    size: u64,
}

unsafe extern "system" fn add_page_file(
    context: *mut c_void,
    file: *mut ENUM_PAGE_FILE_INFORMATION,
    _name: PCWSTR,
) -> BOOL {
    // SAFETY: `context` is the `PageFiles` that `page_files` lends for the walk;
    // nothing else uses it meanwhile. `file` is valid for this call.
    let (sums, file) = unsafe { (&mut *context.cast::<PageFiles>(), &*file) };
    sums.in_use = sums.in_use.saturating_add(file.TotalInUse as u64);
    sums.size = sums.size.saturating_add(file.TotalSize as u64);
    BOOL::from(true)
}

fn calibration_line(s: &Span, m: &Memory) -> String {
    format!(
        "sampler: calibration level={:?} total={}MB available_min={}MB swapouts_raw={}MB \
         swapouts_counted={}MB load_max={}% commit_left_min={}MB commit_limit={}MB",
        s.worst,
        mb(m.total),
        mb(s.lowest_available),
        mb(s.raw_swapouts),
        mb(s.counted_swapouts),
        s.highest_strain.0,
        mb(s.lowest_room),
        mb(m.commit_limit),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::PressureLevel;

    #[test]
    fn calibration_line_has_numbers_only() {
        let span = Span {
            worst: PressureLevel::Critical,
            lowest_available: 390_000_000,
            raw_swapouts: 3_000_000,
            counted_swapouts: 2_000_000,
            highest_strain: (97.0, 97.0),
            lowest_room: 150_000_000,
        };
        let memory = Memory {
            total: 8_000_000_000,
            available: 0,
            commit_limit: 9_000_000_000,
            commit_left: 0,
        };
        assert_eq!(
            calibration_line(&span, &memory),
            "sampler: calibration level=Critical total=8000MB available_min=390MB \
             swapouts_raw=3MB swapouts_counted=2MB load_max=97% commit_left_min=150MB \
             commit_limit=9000MB"
        );
    }
}
