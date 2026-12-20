//! Breathbar: Rust core. M0 scaffold (SPEC-0001); the menu bar panel arrives
//! with SPEC-0002.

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
    let unused_vec = vec![1];
    let _len = unused_vec.len() == 0;
    tauri::Builder::default()
        .plugin(log_plugin())
        .setup(|_app| {
            log::info!("Breathbar {} started", env!("CARGO_PKG_VERSION"));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Breathbar");
}
