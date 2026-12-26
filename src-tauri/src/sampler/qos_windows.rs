//! The sampler's low priority on Windows (SPEC-0031 §3.7).

use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadInformation, THREAD_POWER_THROTTLING_CURRENT_VERSION,
    THREAD_POWER_THROTTLING_EXECUTION_SPEED, THREAD_POWER_THROTTLING_STATE, ThreadPowerThrottling,
};

/// Asks for efficiency cores and a low clock for the calling thread ("EcoQoS").
/// 0 = success, else the HRESULT; a failure is only logged.
pub fn set_utility_qos() -> i32 {
    let state = THREAD_POWER_THROTTLING_STATE {
        Version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
    };
    // SAFETY: the handle of the calling thread needs no closing; `state` is of
    // the type that the class names, with its size, and is only read.
    let set = unsafe {
        SetThreadInformation(
            GetCurrentThread(),
            ThreadPowerThrottling,
            (&raw const state).cast(),
            size_of_val(&state) as u32,
        )
    };
    set.map_or_else(|e| e.code().0, |()| 0)
}
