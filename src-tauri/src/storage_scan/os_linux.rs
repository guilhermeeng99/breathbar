//! The scan thread on Linux (SPEC-0034 §3.7).

/// The calling thread only: idle processor time and idle disk time. Returns 0,
/// or an error code.
// SPEC-0034 fills this: `SCHED_IDLE` and the idle class of `ioprio_set`.
pub fn set_background_qos() -> i32 {
    libc::ENOSYS
}

/// Cloud folders are FUSE mounts, and the reader refuses mounts.
pub fn forbid_materialisation() -> i32 {
    0
}
