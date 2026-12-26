//! What Breathbar opens on Windows (SPEC-0034 §3.8): only addresses and
//! programs of our own list. Called on a thread that may wait.

use crate::storage_actions::reveal_plan::RevealPlan;

/// `url` is always a constant of ours: the project page, or a page of the
/// Settings app.
// SPEC-0034 fills this: `ShellExecuteExW`. `false`: nothing was opened.
pub fn open_url(_url: &str) -> bool {
    false
}

/// Task Manager.
// SPEC-0034 fills this.
pub fn open_system_monitor() -> bool {
    false
}

/// The Storage page of the Settings app.
// SPEC-0034 fills this.
pub fn open_storage() -> bool {
    false
}

/// Shows the folders of `plan` in File Explorer.
// SPEC-0034 fills this: `SHOpenFolderAndSelectItems`.
pub fn show(_plan: &RevealPlan) -> bool {
    false
}
