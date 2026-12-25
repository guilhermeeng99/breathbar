//! The sampler's low priority on Windows (SPEC-0031 §3.7).

/// Lowers the priority of the calling thread. 0 = success; a failure is only
/// logged. 1 = not supported.
// SPEC-0031 fills this.
pub fn set_utility_qos() -> i32 {
    1
}
