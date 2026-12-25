//! What Breathbar opens on Linux (SPEC-0034 §3.8): only addresses and programs
//! of our own list. Called on a thread that may wait.

use crate::panel_dto::storage::LinksDto;
use crate::storage_actions::reveal_plan::RevealPlan;

/// `url` is always a constant of ours: the project page.
// SPEC-0034 fills this: `gio`, with the variables of `links_rules::clean_env`.
// `false`: nothing was opened.
pub fn open_url(_url: &str) -> bool {
    false
}

/// The first system monitor of our list that is installed.
// SPEC-0034 fills this.
pub fn open_system_monitor() -> bool {
    false
}

/// The first disk usage tool of our list that is installed.
// SPEC-0034 fills this.
pub fn open_storage() -> bool {
    false
}

/// Shows the folders of `plan` in the file manager.
// SPEC-0034 fills this: `org.freedesktop.FileManager1`.
pub fn show(_plan: &RevealPlan) -> bool {
    false
}

/// Which of the two tools exist here: the panel draws no button for the others.
// SPEC-0034 fills this. Until then no button promises what `open_*` cannot do.
pub fn detect() -> LinksDto {
    LinksDto {
        system_monitor: false,
        disk_tool: false,
    }
}
