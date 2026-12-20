//! IPC commands (SPEC-0002 §3.7). Each one must also be listed in build.rs and
//! granted in a capabilities/*.json file.

use serde::Serialize;

use crate::login_item::{self, LoginItemError, LoginState};
use crate::onboarding;
use crate::panel::{self, HideReason};
use crate::panel_dto::PanelSnapshot;
use crate::panel_feed;
use crate::quit::{self, QuitError, QuitOutcome, QuitTracker};
use crate::settings::apply::SettingsError;
use crate::settings::mute::{self, MuteError};
use crate::settings::{self, SettingsPatch, SettingsView};
use crate::settings_window;
use crate::state::SharedAppState;
use crate::system_links::OpenError;

/// Hides the panel (Esc in the panel).
#[tauri::command]
pub fn hide_panel(app: tauri::AppHandle) {
    panel::hide(&app, HideReason::Escape);
}

/// The frontend reports the card's border-box height in logical points.
#[tauri::command]
pub fn set_panel_height(app: tauri::AppHandle, height: f64) {
    panel::set_card_height(&app, height);
}

/// Quits the app (Quit button, Cmd-Q in the panel or in Settings).
#[tauri::command]
pub fn quit_breathbar(app: tauri::AppHandle) {
    log::info!("quit requested");
    app.exit(0);
}

/// The settings and the effective locale (SPEC-0013 §3.5). Both windows call
/// it before their first render; the panel again on `panel:will-show`.
#[tauri::command(async)]
pub fn get_settings(app: tauri::AppHandle) -> SettingsView {
    let view = settings::apply::get(&app);
    log::debug!("ipc: get_settings -> revision {}", view.revision);
    view
}

/// Applies a partial change (Settings window only). Runs on Tauri's thread
/// pool: the fsync'd save never blocks the main thread.
#[tauri::command(async)]
pub fn set_settings(
    app: tauri::AppHandle,
    patch: SettingsPatch,
) -> Result<SettingsView, SettingsError> {
    settings::apply::set(&app, patch)
}

/// Mutes or unmutes one app row's notifications (SPEC-0015 §3.7): the
/// panel's toggle and the Settings window's "Voltar a avisar". The WebView
/// sends only the key; Rust resolves the name from its snapshot.
#[tauri::command(async)]
pub fn set_app_muted(
    app: tauri::AppHandle,
    key: String,
    muted: bool,
) -> Result<SettingsView, MuteError> {
    mute::set_app_muted(&app, &key, muted)
}

/// The gear button or Cmd-, in the panel.
#[tauri::command(async)]
pub fn open_settings(app: tauri::AppHandle) {
    settings_window::open(&app);
}

/// Cmd-W in the Settings window.
#[tauri::command(async)]
pub fn close_settings(app: tauri::AppHandle) {
    settings_window::close(&app);
}

/// The Settings window rendered once: show it.
#[tauri::command(async)]
pub fn settings_ready(app: tauri::AppHandle) {
    settings_window::ready(&app);
}

/// The panel's data (SPEC-0009 §3.2), fetched on `panel:will-show`. `None`
/// until the first health report exists.
#[tauri::command]
pub fn get_snapshot(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedAppState>,
) -> Option<PanelSnapshot> {
    let snapshot = panel_feed::get_snapshot(&app, &state);
    log::debug!(
        "ipc: get_snapshot -> {}",
        snapshot
            .as_ref()
            .map_or("none".to_owned(), |s| format!("seq={}", s.seq))
    );
    snapshot
}

/// Quits one app row (SPEC-0014 §3.6). The WebView sends only the row's key
/// and `force`; Rust resolves and re-checks the pids.
#[tauri::command]
pub async fn quit_app(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedAppState>,
    tracker: tauri::State<'_, QuitTracker>,
    key: String,
    force: bool,
) -> Result<QuitOutcome, QuitError> {
    quit::run(app, &state, &tracker, key, force).await
}

/// The launch-at-login state (SPEC-0016 §3.5). Settings and onboarding.
#[tauri::command(async)]
pub fn get_login_item(app: tauri::AppHandle) -> LoginState {
    login_item::apply::get(&app)
}

/// Switches launch at login. Thread pool: `register` is synchronous XPC.
#[tauri::command(async)]
pub fn set_login_item(app: tauri::AppHandle, enabled: bool) -> Result<LoginState, LoginItemError> {
    login_item::apply::set(&app, enabled)
}

/// The approval note's button: System Settings › Login Items.
#[tauri::command(async)]
pub fn open_login_items_settings(app: tauri::AppHandle) -> Result<(), OpenError> {
    login_item::apply::open_login_items_settings(&app)
}

#[derive(Serialize)]
pub struct AppInfo {
    version: String,
}

/// The "Sobre" group's version line.
#[tauri::command(async)]
pub fn get_app_info(app: tauri::AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
    }
}

/// The onboarding rendered once: show it.
#[tauri::command(async)]
pub fn onboarding_ready(app: tauri::AppHandle) {
    onboarding::ready(&app);
}

/// "Começar" (`showPanel: true`) or Cmd-W (`false`) in the onboarding.
#[tauri::command(async)]
pub fn finish_onboarding(app: tauri::AppHandle, show_panel: bool) {
    onboarding::finish(&app, show_panel);
}
