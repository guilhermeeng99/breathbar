//! PURE: the list of processes that `NtQuerySystemInformation` returns
//! (SPEC-0032 §3.3). Checks every offset against the buffer, with no `unsafe`.

/// One entry of the list.
#[allow(dead_code)] // SPEC-0032 reads the list
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NtProc {
    pub pid: i32,
    pub ppid: Option<i32>,
    /// `CreateTime`, in units of 100 ns.
    pub start: u64,
    /// User plus kernel time, in units of 100 ns.
    pub cpu_100ns: u64,
    pub session: u32,
    /// The figure of Task Manager's Processes tab.
    pub private_bytes: u64,
    pub working_set: u64,
    pub name: String,
}

/// The buffer is not the list this code knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NtLayout;

/// `base` is the address the system wrote the buffer at: names are pointers.
// SPEC-0032 fills this.
#[allow(dead_code)]
pub fn parse(_buf: &[u8], _base: usize) -> Result<Vec<NtProc>, NtLayout> {
    Err(NtLayout)
}
