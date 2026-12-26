//! PURE: the value of the `Run` key that starts Breathbar with Windows
//! (SPEC-0035 §3.2).

/// `"<exe>" --login`; `None` for a path that the value cannot hold.
// SPEC-0035 fills this.
#[allow(dead_code)]
pub fn command(_exe: &str) -> Option<String> {
    None
}

/// 0 off, 1 on, 2 turned off in Windows itself. `run` is our value and
/// `approved` what Windows says about it.
// SPEC-0035 fills this.
#[allow(dead_code)]
pub fn status(_run: Option<&str>, _approved: Option<&[u8]>, _exe: &str) -> isize {
    0
}
