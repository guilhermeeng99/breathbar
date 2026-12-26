//! PURE: the transient causes of Windows (SPEC-0031 §3.9), with the three tables of
//! `causes`.

use super::CauseId;
use super::causes::Entry;

// SPEC-0031 fills this.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const DICTIONARY: &[Entry] = &[];

/// The process names of the system row that `ProcessSnapshot.present_system` keeps.
// SPEC-0031 fills this.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const PRESENCE_NAMES: &[&str] = &[];

/// The order when several "seen" causes qualify.
// SPEC-0031 fills this.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const PRESENCE_ORDER: [CauseId; 0] = [];
