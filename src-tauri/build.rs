fn main() {
    // App ACL manifest (SPEC-0001 §3.5): every custom command listed here must
    // be granted in a capabilities/*.json file.
    let attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "hide_panel",
            "set_panel_height",
            "quit_breathbar",
            "get_settings",
            "set_settings",
            "open_settings",
            "close_settings",
            "settings_ready",
            "get_snapshot",
            "open_system_settings",
            "get_app_icons",
            "open_activity_monitor",
            "quit_app",
            "set_app_muted",
            "allow_downloads",
            "relaunch_breathbar",
            "get_login_item",
            "set_login_item",
            "open_login_items_settings",
            "get_app_info",
            "open_project_page",
            "onboarding_ready",
            "finish_onboarding",
            "reveal_in_finder",
            "rescan_storage",
            "get_update_status",
            "check_for_updates",
            "apply_update",
        ]));
    tauri_build::try_build(attributes).expect("failed to run tauri-build");
}
