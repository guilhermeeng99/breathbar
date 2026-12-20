fn main() {
    // App ACL manifest (SPEC-0001 §3.5): every custom command listed here must
    // be granted in capabilities/main.json.
    let attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "hide_panel",
            "set_panel_height",
            "quit_breathbar",
            "get_locale",
            "get_snapshot",
            "open_system_settings",
            "get_app_icons",
            "open_activity_monitor",
        ]));
    tauri_build::try_build(attributes).expect("failed to run tauri-build");
}
