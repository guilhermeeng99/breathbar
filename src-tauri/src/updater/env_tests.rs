//! SPEC-0022 AC-5: availability and `prepare`.

use std::path::Path;

use serde_json::json;
use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};

use super::*;

const APP: &str = "/Applications/Breathbar.app/Contents/MacOS/breathbar";
const KEY: &str = "Y29uZmlnIGtleQ==";
const LOCAL: &str = "http://127.0.0.1:8123/latest.json";

fn enabled(endpoint: &str, pubkey: &str) -> Availability {
    Availability::Enabled {
        endpoint: Url::parse(endpoint).unwrap(),
        pubkey: pubkey.into(),
    }
}

fn off(why: Why) -> Availability {
    Availability::Unavailable(why)
}

#[test]
fn decide_table() {
    type Row<'a> = (
        &'a str,
        bool,
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a str>,
        Availability,
    );
    let rows: Vec<Row> = vec![
        // Not in a bundle: `bun tauri dev`, `cargo run`.
        (
            "/repo/src-tauri/target/debug/breathbar",
            true,
            Some(KEY),
            Some(LOCAL),
            None,
            off(Why::NotBundled),
        ),
        (
            "/repo/src-tauri/target/release/breathbar",
            false,
            Some(KEY),
            None,
            None,
            off(Why::NotBundled),
        ),
        (
            "/tmp/Breathbar/Contents/MacOS/breathbar",
            false,
            Some(KEY),
            None,
            None,
            off(Why::NotBundled),
        ),
        // Translocated (run in place from Downloads).
        (
            "/private/var/folders/x/AppTranslocation/ABC/d/Breathbar.app/Contents/MacOS/breathbar",
            false,
            Some(KEY),
            None,
            None,
            off(Why::Translocated),
        ),
        // Debug without the endpoint variable never reaches GitHub.
        (APP, true, Some(KEY), None, None, off(Why::DevBuild)),
        (
            APP,
            true,
            Some(KEY),
            Some("  "),
            Some("ZW52"),
            off(Why::DevBuild),
        ),
        (
            APP,
            true,
            Some(KEY),
            Some("not a url"),
            None,
            off(Why::DevBuild),
        ),
        // Debug with it: http allowed; the variable's key wins over the config's.
        (
            APP,
            true,
            Some(KEY),
            Some(LOCAL),
            Some("ZW52"),
            enabled(LOCAL, "ZW52"),
        ),
        (APP, true, Some(KEY), Some(LOCAL), None, enabled(LOCAL, KEY)),
        (APP, true, None, Some(LOCAL), None, off(Why::NoKey)),
        (APP, true, Some(""), Some(LOCAL), Some(""), off(Why::NoKey)),
        // Release ignores both variables.
        (
            APP,
            false,
            Some(KEY),
            Some(LOCAL),
            Some("ZW52"),
            enabled(ENDPOINT, KEY),
        ),
        (APP, false, None, Some(LOCAL), Some("ZW52"), off(Why::NoKey)),
        (APP, false, Some(""), None, None, off(Why::NoKey)),
        (APP, false, Some(" \n"), None, None, off(Why::NoKey)),
    ];
    for (exe, debug, config, endpoint, pubkey, want) in rows {
        assert_eq!(
            decide(Path::new(exe), debug, config, endpoint, pubkey),
            want,
            "{exe} debug={debug} config={config:?} endpoint={endpoint:?} pubkey={pubkey:?}"
        );
    }
}

/// SPEC-0035 AC-5: the installed paths of Windows and Linux. The key and even the
/// debug variables change nothing, so no plugin, thread or request exists there.
#[test]
fn windows_and_linux_paths_are_not_bundled() {
    for exe in [
        r"C:\Users\José da Silva\AppData\Local\Breathbar\breathbar.exe",
        "/usr/bin/breathbar",
        // The mount point of an AppImage.
        "/tmp/.mount_BreathAbC123/usr/bin/breathbar",
    ] {
        for debug in [false, true] {
            let got = decide(Path::new(exe), debug, Some(KEY), Some(LOCAL), Some(KEY));
            assert_eq!(got, off(Why::NotBundled), "{exe}");
        }
        let mut ctx = context(Some(json!({ "endpoints": [ENDPOINT], "pubkey": KEY })));
        let got = prepare_with(&mut ctx, Path::new(exe), false, None, None);
        assert_eq!(got, off(Why::NotBundled), "{exe}");
    }
}

fn context(updater: Option<serde_json::Value>) -> tauri::Context<MockRuntime> {
    let mut ctx = mock_context(noop_assets());
    if let Some(u) = updater {
        ctx.config_mut().plugins.0.insert("updater".into(), u);
    }
    ctx
}

#[test]
fn enabled_writes_the_pubkey_and_endpoint_into_the_config() {
    let mut ctx = context(Some(json!({
        "endpoints": [ENDPOINT],
        "requireSignedVersion": true
    })));
    let got = prepare_with(&mut ctx, Path::new(APP), true, Some(LOCAL), Some("ZW52"));
    assert_eq!(got, enabled(LOCAL, "ZW52"));
    assert_eq!(
        ctx.config().plugins.0["updater"],
        json!({ "endpoints": [LOCAL], "requireSignedVersion": true, "pubkey": "ZW52" })
    );
    // A context with no `plugins.updater` at all gets one.
    let mut bare = context(None);
    let got = prepare_with(&mut bare, Path::new(APP), false, None, None);
    assert_eq!(got, off(Why::NoKey));
    assert!(!bare.config().plugins.0.contains_key("updater"));
    let mut keyed = context(Some(json!({ "pubkey": KEY })));
    assert_eq!(
        prepare_with(&mut keyed, Path::new(APP), false, None, None),
        enabled(ENDPOINT, KEY)
    );
    assert_eq!(
        keyed.config().plugins.0["updater"]["endpoints"],
        json!([ENDPOINT])
    );
}

#[test]
fn unavailable_leaves_the_config_alone_and_the_app_starts_without_the_plugin() {
    let committed = json!({ "endpoints": [ENDPOINT], "requireSignedVersion": true });
    let mut ctx = context(Some(committed.clone()));
    let got = prepare_with(&mut ctx, Path::new(APP), false, None, None);
    assert_eq!(got, off(Why::NoKey));
    assert_eq!(ctx.config().plugins.0["updater"], committed);
    // The caller registers no plugin: the app builds (mock runtime).
    let app = mock_builder().build(ctx);
    assert!(app.is_ok());
}

#[test]
fn the_plugin_cannot_start_without_a_pubkey() {
    // §3.1-9: why `Unavailable` must not register the plugin.
    let ctx = context(Some(
        json!({ "endpoints": [ENDPOINT], "requireSignedVersion": true }),
    ));
    let app = mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(ctx);
    assert!(app.is_err());
}
