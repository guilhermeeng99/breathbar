//! PURE rules of the Linux collectors (SPEC-0031 §3.4, §3.5, §3.8). The numbers are in
//! `health::thresholds::linux`.
// SPEC-0031 fills this: the parsers of `/proc`, `level(&MemInfo, Option<Psi>) ->
// PressureLevel` and `is_wayland`.

/// `/proc/meminfo`, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)] // SPEC-0031 fills this: `memory` uses it.
pub struct MemInfo {
    pub total: u64,
    pub available: u64,
    pub swap_total: u64,
    pub swap_free: u64,
    pub zswapped: u64,
}

/// `/proc/pressure/memory`: the 10 s averages, in percent.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code)] // SPEC-0031 fills this: `memory` uses it.
pub struct Psi {
    pub some_avg10: f32,
    pub full_avg10: f32,
}

/// `/proc/swaps`, in bytes, without the zram devices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)] // SPEC-0031 fills this: `memory` uses it.
pub struct Swaps {
    pub disk_total: u64,
    pub disk_used: u64,
    pub zram: bool,
}
