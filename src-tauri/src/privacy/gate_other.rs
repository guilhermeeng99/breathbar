//! PURE: the path gate of Windows and Linux (SPEC-0034 §3.6), the sibling of
//! `gate.rs`. It refuses by default.

use std::path::Path;

use super::{AccessContext, BlockReason, Gate};

/// The verdict for `path`; callers open that same path.
// SPEC-0034 fills this: the ordered rules. Until then nothing may be read.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn gate(_path: &Path, _ctx: &AccessContext) -> Gate {
    Gate::Skip
}

/// The verdict for a directory of the `node_modules` search.
// SPEC-0034 fills this: also not below the Downloads folder.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn search_gate(path: &Path, ctx: &AccessContext) -> Gate {
    gate(path, ctx)
}

/// Whether `path` is where the scanner may look at all.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn inside(path: &Path, ctx: &AccessContext) -> bool {
    gate(path, ctx) != Gate::Skip
}

/// A root that does not open is left out, whatever the error.
// SPEC-0034 fills this: except a Docker folder that only root can read.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn root_is_absent(_code: i32, _root: &Path) -> bool {
    true
}

/// `None` = not a matter of permission.
// SPEC-0034 fills this: `System` for that Docker folder.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn classify_root_errno(_code: i32, _root: &Path, _ctx: &AccessContext) -> Option<BlockReason> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::privacy::{FdaState, access_context};

    /// The user's own folders stay closed, whatever the switches say.
    #[test]
    fn refuses_by_default() {
        let home = Path::new("/home/u");
        let ctx = access_context(home, FdaState::Granted, true, false, None);
        for path in ["/home/u/Documents", "/home/u/../x", "/etc", "relative", ""] {
            let path = Path::new(path);
            assert_eq!(gate(path, &ctx), Gate::Skip, "{path:?}");
            assert_eq!(search_gate(path, &ctx), Gate::Skip, "{path:?}");
            assert!(!inside(path, &ctx), "{path:?}");
        }
    }
}
