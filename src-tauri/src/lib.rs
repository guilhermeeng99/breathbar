//! Breathbar: Rust core. A menu bar–only app (SPEC-0002) whose panel is a
//! non-activating NSPanel shown under the status item.

mod commands;
mod panel;
mod panel_geometry;
mod tray;

use log::LevelFilter;
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

/// Local log file + stdout only; no network (SPEC-0001 §3.6, ADR-0005).
/// User data (home paths, process names) is logged at `Debug` at most.
fn log_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_log::Builder::new()
        .clear_targets()
        .targets([
            Target::new(TargetKind::Stdout),
            Target::new(TargetKind::LogDir { file_name: None }),
        ])
        .max_file_size(5_000_000)
        // Not KeepOne: that deletes the old file on rotation.
        .rotation_strategy(RotationStrategy::KeepSome(1))
        .level(if cfg!(debug_assertions) {
            LevelFilter::Debug
        } else {
            LevelFilter::Info
        })
        .level_for("tao", LevelFilter::Warn)
        .level_for("wry", LevelFilter::Warn)
        .build()
}

/// Entry point shared by the binary (and, in the future, tests).
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(log_plugin())
        // Registers the panel registry that `to_panel` uses; must come before setup.
        .plugin(tauri_nspanel::init())
        // No app menu: Cmd-H/Cmd-W/Cmd-Q would bypass the panel's own handling.
        .enable_macos_default_menu(false)
        // Do not steal focus from the user's app at launch.
        .activate_ignoring_other_apps(false)
        .invoke_handler(tauri::generate_handler![
            commands::hide_panel,
            commands::set_panel_height,
            commands::quit_breathbar
        ])
        .setup(|app| {
            log::info!("Breathbar {} started", env!("CARGO_PKG_VERSION"));
            panel::init(app.handle())?;
            tray::create(app.handle())?;
            Ok(())
        });

    let mut app = builder
        .build(tauri::generate_context!())
        .expect("error while building Breathbar");
    // Before run(): tao would otherwise launch as Regular and flash a Dock icon.
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    app.run(|handle, event| {
        if let tauri::RunEvent::Reopen { .. } = event {
            // Finder or Spotlight opened the app again (FR-66).
            panel::reopen(handle);
        }
    });
}
