//! PURE: terminals and code editors whose children get their own rows
//! (SPEC-0005 §3.5). Ids checked in local `Info.plist` files or Homebrew casks.

#[cfg(target_os = "linux")]
pub use super::hosts_linux::is_dev_host;
#[cfg(target_os = "windows")]
pub use super::hosts_windows::is_dev_host;

/// Exact bundle ids, compared ASCII case-insensitively.
#[cfg(target_os = "macos")]
pub const DEV_HOSTS: &[&str] = &[
    "com.apple.Terminal",
    "com.googlecode.iterm2",
    "dev.warp.Warp-Stable",
    "dev.warp.Warp-Preview",
    "com.mitchellh.ghostty",
    "net.kovidgoyal.kitty",
    "org.alacritty",
    "com.github.wez.wezterm",
    "co.zeit.hyper",
    "org.tabby",
    "com.microsoft.VSCode",
    "com.microsoft.VSCodeInsiders",
    "com.todesktop.230313mzl4w4u92",
    "com.google.antigravity",
    "dev.zed.Zed",
    "dev.zed.Zed-Preview",
    "com.google.android.studio",
    "com.anthropic.claude-code",
];

/// Every JetBrains IDE (`com.jetbrains.intellij`, `.goland`, …).
#[cfg(target_os = "macos")]
pub const DEV_HOST_PREFIX: &str = "com.jetbrains.";

#[cfg(target_os = "macos")]
pub fn is_dev_host(bundle_id: &str) -> bool {
    DEV_HOSTS.iter().any(|h| h.eq_ignore_ascii_case(bundle_id))
        || (bundle_id.len() > DEV_HOST_PREFIX.len()
            && bundle_id
                .get(..DEV_HOST_PREFIX.len())
                .is_some_and(|p| p.eq_ignore_ascii_case(DEV_HOST_PREFIX)))
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    /// The §3.5 table, copied independently of `DEV_HOSTS`.
    const EXPECTED: &[&str] = &[
        "com.apple.Terminal",
        "com.googlecode.iterm2",
        "dev.warp.Warp-Stable",
        "dev.warp.Warp-Preview",
        "com.mitchellh.ghostty",
        "net.kovidgoyal.kitty",
        "org.alacritty",
        "com.github.wez.wezterm",
        "co.zeit.hyper",
        "org.tabby",
        "com.microsoft.VSCode",
        "com.microsoft.VSCodeInsiders",
        "com.todesktop.230313mzl4w4u92",
        "com.google.antigravity",
        "dev.zed.Zed",
        "dev.zed.Zed-Preview",
        "com.google.android.studio",
        "com.anthropic.claude-code",
    ];

    #[test]
    fn every_listed_id_matches_in_any_case() {
        assert_eq!(
            DEV_HOSTS.len(),
            EXPECTED.len(),
            "DEV_HOSTS gained or lost an id"
        );
        for id in EXPECTED {
            assert!(DEV_HOSTS.contains(id), "{id} missing or misspelled");
            assert!(is_dev_host(id), "{id}");
            assert!(is_dev_host(&id.to_ascii_lowercase()), "{id} lower");
            assert!(is_dev_host(&id.to_ascii_uppercase()), "{id} upper");
        }
        assert!(is_dev_host("COM.ANTHROPIC.CLAUDE-CODE"));
    }

    #[test]
    fn jetbrains_ides_match_by_prefix() {
        for id in [
            "com.jetbrains.goland",
            "com.jetbrains.intellij.ce",
            "com.jetbrains.rustrover",
            "COM.JetBrains.WebStorm",
        ] {
            assert!(is_dev_host(id), "{id}");
        }
    }

    #[test]
    fn non_hosts_do_not_match() {
        for id in [
            "com.apple.dt.Xcode",
            "com.anthropic.claudefordesktop",
            "com.jetbrainsx.foo",
            "com.jetbrains.",
            "com.google.Chrome",
            "",
        ] {
            assert!(!is_dev_host(id), "{id}");
        }
    }
}
