//! PURE: which rows Breathbar never quits on Linux (SPEC-0032 §3.10). The names
//! are in `processes::system_names_linux`.

use std::path::Path;

use super::deny::{DenyContext, DenyReason};
use crate::processes::system_names_linux::{never_quit_file, never_quit_id, never_quit_process};

/// Pids up to this one are init and pid 0.
pub const SYSTEM_PIDS: i32 = 1;

/// `Some(reason)` when the row must never be quit.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn check(
    key: &str,
    _bundle_path: Option<&Path>,
    pids: &[i32],
    ctx: &DenyContext,
) -> Option<DenyReason> {
    if pids.iter().any(|&pid| pid <= SYSTEM_PIDS) {
        return Some(DenyReason::Listed);
    }
    if key == ctx.self_key || pids.contains(&ctx.self_pid) {
        return Some(DenyReason::SelfApp);
    }
    let rest = key.strip_prefix("own:").unwrap_or(key);
    let hit = if let Some(path) = rest.strip_prefix("exe:") {
        never_quit_file(path.rsplit('/').next().unwrap_or(path))
    } else if let Some(name) = rest.strip_prefix("name:") {
        never_quit_process(name)
    } else {
        never_quit_id(rest)
    };
    hit.then_some(DenyReason::Listed)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{SELF_KEY, SELF_PID, ctx};
    use super::*;
    use crate::processes::system_names_linux::tests::{all_names, cut};

    fn denied(key: &str) -> bool {
        check(key, None, &[500], &ctx()) == Some(DenyReason::Listed)
    }

    #[test]
    fn breathbar_and_the_first_pids() {
        let denied = |key, pids: &[i32]| check(key, None, pids, &ctx());
        for pid in [-1, 0, SYSTEM_PIDS] {
            assert_eq!(denied("exe:x", &[500, pid]), Some(DenyReason::Listed));
        }
        assert_eq!(denied(SELF_KEY, &[500]), Some(DenyReason::SelfApp));
        assert_eq!(denied("exe:x", &[SELF_PID]), Some(DenyReason::SelfApp));
        assert_eq!(denied("exe:x", &[SYSTEM_PIDS + 1]), None);
    }

    /// AC-8.
    #[test]
    fn names() {
        for name in all_names() {
            for key in [
                format!("exe:/usr/libexec/{name}"),
                format!("own:exe:/usr/bin/{name}"),
                format!("exe:/usr/bin/{}", name.to_uppercase()),
                format!("name:{name}"),
                name.to_lowercase(),
            ] {
                assert!(denied(&key), "{key}");
            }
        }
        for id in [
            "org.kde.plasmashell",
            "org.gnome.shell.extensions",
            "org.freedesktop.impl.portal.desktop.kde",
        ] {
            assert!(denied(id), "{id}");
        }
        for key in [
            "exe:/usr/bin/nautilus",
            "org.gnome.nautilus",
            "name:nautilus",
            "firefox_firefox",
            "exe:/usr/bin/swaylock",
            "exe:/usr/bin/i3status",
            "exe:/opt/gala-games/launcher",
            "own:exe:/usr/bin/ping",
            "org.gnome.settings",
            "com.system76.cosmicsettings",
            "exe:/usr/bin/weston-terminal",
        ] {
            assert!(!denied(key), "{key}");
        }
    }

    /// AC-8: `/proc/<pid>/stat` has at most 15 characters of the name.
    #[test]
    fn cut_names() {
        for name in all_names() {
            let cut = cut(&name);
            assert!(denied(&format!("name:{cut}")), "{cut}");
            assert!(denied(&format!("own:name:{cut}")), "{cut}");
        }
        // A whole file name is no cut name: this one is an app of COSMIC.
        assert!(denied("name:cosmic-settings"));
        assert!(!denied("exe:/usr/bin/cosmic-settings"));
        assert!(!denied("name:xdg-desktop-po"), "one letter less");
    }
}
