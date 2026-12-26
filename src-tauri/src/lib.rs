//! Breathbar: Rust core. A menu bar–only app (SPEC-0002) whose panel is a
//! non-activating NSPanel shown under the status item.

mod app_windows;
mod atomic_file;
#[cfg(any(test, not(target_os = "macos")))]
mod close_rules;
mod commands;
#[cfg_attr(not(target_os = "macos"), path = "dock_none.rs")]
mod dock;
mod forecast_io;
mod health;
mod i18n;
mod icons;
#[cfg(not(target_os = "macos"))]
#[cfg_attr(target_os = "windows", path = "links_windows.rs")]
#[cfg_attr(target_os = "linux", path = "links_linux.rs")]
mod links;
#[cfg(any(test, not(target_os = "macos")))]
mod links_rules;
mod login_item;
mod notify;
#[cfg_attr(not(target_os = "macos"), path = "panel_window.rs")]
mod panel;
#[cfg(any(test, not(target_os = "macos")))]
mod panel_click;
mod panel_dto;
mod panel_feed;
mod panel_geometry;
#[cfg(any(test, not(target_os = "macos")))]
mod panel_geometry_desktop;
mod panel_state;
mod privacy;
mod processes;
mod quit;
mod sampler;
#[cfg(any(test, target_os = "linux"))]
mod session_linux;
mod settings;
mod settings_window;
#[cfg(any(test, not(target_os = "macos")))]
mod start;
mod state;
mod storage_actions;
mod storage_scan;
mod system_links;
#[cfg(all(test, any(target_os = "windows", target_os = "linux")))]
mod test_child;
#[cfg(target_os = "windows")]
mod top_windows;
mod tray;
mod updater;
#[cfg(target_os = "linux")]
mod x11;

use std::time::{SystemTime, UNIX_EPOCH};

use log::LevelFilter;
use tauri::Manager;
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

use crate::i18n::I18n;
use crate::settings::apply::SettingsState;
use crate::state::SharedAppState;
use crate::tray::{ForcedLevel, TrayPublisher, TrayState};

/// UTC civil time of a Unix time in milliseconds: (year, month, day, hour,
/// minute, second, millisecond). Days to civil date: Howard Hinnant's algorithm.
fn utc_parts(unix_ms: u64) -> (i32, u8, u8, u8, u8, u8, u16) {
    let ms = (unix_ms % 1000) as u16;
    let secs = unix_ms / 1000;
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
    let (hour, minute, second) = ((sod / 3600) as u8, (sod / 60 % 60) as u8, (sod % 60) as u8);
    (year, month, day, hour, minute, second, ms)
}

/// `[YYYY-MM-DD][HH:MM:SS.mmm][target][LEVEL] message`, UTC (SPEC-0004 §3.13).
fn log_format(
    out: tauri_plugin_log::fern::FormatCallback,
    message: &std::fmt::Arguments,
    record: &log::Record,
) {
    let unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0);
    let (y, mo, d, h, mi, s, ms) = utc_parts(unix_ms);
    out.finish(format_args!(
        "[{y:04}-{mo:02}-{d:02}][{h:02}:{mi:02}:{s:02}.{ms:03}][{}][{}] {message}",
        record.target(),
        record.level()
    ));
}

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
        // Last; no timezone_strategy() after it, which would replace the formatter.
        .format(log_format)
        .build()
}

/// Where the files that describe this one computer go (SPEC-0030 §3.6): the disk
/// history, the notification ledger and the scan cache. On Windows the app data
/// folder follows the user to other computers, so it holds only the settings.
fn local_state_dir(app: &tauri::AppHandle) -> tauri::Result<std::path::PathBuf> {
    if cfg!(target_os = "windows") {
        app.path().app_local_data_dir()
    } else {
        app.path().app_data_dir()
    }
}

/// Entry point shared by the binary (and, in the future, tests).
pub fn run() {
    // SPEC-0033 §3.7: before any thread, and before GTK reads the variable.
    #[cfg(target_os = "linux")]
    session_linux::prefer_x11();
    // SPEC-0022 §3.3: decided before the builder, so the updater plugin is
    // registered only with a pubkey (it fails app start without one).
    let mut context = tauri::generate_context!();
    let availability = updater::env::prepare(&mut context);
    let builder = tauri::Builder::default();
    // First of all plugins, so a second start ends before it opens the log.
    // macOS itself opens an app only once.
    #[cfg(not(target_os = "macos"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(started_again));
    let builder = builder
        .plugin(log_plugin())
        // SPEC-0015 §3.6: notifications from Rust only (the JS API is not granted).
        .plugin(tauri_plugin_notification::init());
    #[cfg(target_os = "macos")]
    let builder = builder
        // Registers the panel registry that `to_panel` uses; must come before setup.
        .plugin(tauri_nspanel::init())
        // No app menu: Cmd-H/Cmd-W/Cmd-Q would bypass the panel's own handling.
        .enable_macos_default_menu(false)
        // Do not steal focus from the user's app at launch.
        .activate_ignoring_other_apps(false);
    let mut builder = builder
        // Each command is granted per window in capabilities/.
        .invoke_handler(tauri::generate_handler![
            commands::hide_panel,
            commands::set_panel_height,
            commands::quit_breathbar,
            commands::get_settings,
            commands::set_settings,
            commands::open_settings,
            commands::close_settings,
            commands::settings_ready,
            commands::get_snapshot,
            commands::quit_app,
            commands::set_app_muted,
            system_links::open_system_settings,
            icons::get_app_icons,
            system_links::open_activity_monitor,
            privacy::hooks::allow_downloads,
            privacy::hooks::relaunch_breathbar,
            commands::get_login_item,
            commands::set_login_item,
            commands::open_login_items_settings,
            commands::get_app_info,
            system_links::open_project_page,
            storage_actions::reveal_in_finder,
            storage_actions::rescan_storage,
            updater::get_update_status,
            updater::check_for_updates,
            updater::apply_update
        ]);
    if matches!(availability, updater::env::Availability::Enabled { .. }) {
        // Rust-only: no capability grants `updater:*` (SPEC-0022 §3.5).
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    let builder = builder.setup(move |app| {
            // The bundle's version (tauri.conf.json, or a `--config` override such
            // as SPEC-0022's updater-e2e.sh builds), not Cargo's.
            log::info!("Breathbar {} started", app.package_info().version);
            // SPEC-0016 §3.2: availability is read before anything (SPEC-0015's
            // attribution included) can touch the main bundle. No register call.
            let (login_service, forced_unavailable) = login_item::service::from_env();
            #[cfg(target_os = "macos")]
            app.manage(login_item::apply::LoginItemState::launch(
                &login_item::service::MainBundle::current(),
                &app.config().identifier,
                login_service,
                forced_unavailable,
            ));
            #[cfg(not(target_os = "macos"))]
            app.manage(login_item::apply::LoginItemState::launch_packaged(
                login_service,
                !forced_unavailable,
            ));
            // Order (SPEC-0006 §3.7, SPEC-0013 §3.4): system locale and
            // overrides, settings, managed state, panel, tray, then the
            // sampler last, so everything it and `tray::render` touch exists.
            let system = i18n::launch_locale();
            let dir = app.path().app_data_dir().map_err(|e| e.to_string());
            let (settings, settings_path) =
                settings::file::open(settings::file::settings_path(dir));
            log::info!("{}", settings::apply::loaded_line(&settings));
            let locale = settings::effective_locale(settings.language, system);
            let tray_display = settings.tray_display();
            app.manage(SettingsState::new(settings, settings_path, system));
            app.manage(I18n::new(locale));
            app.manage(settings_window::Hooks::from_env());
            let tray_state = TrayState::from_env(tray_display, locale);
            let forced = tray_state.forced();
            app.manage(ForcedLevel(forced));
            app.manage(panel_feed::fixture_from_env(forced));
            app.manage(SharedAppState::default());
            app.manage(icons::IconCache::default());
            app.manage(quit::QuitTracker::default());
            app.manage(tray_state);
            // SPEC-0032 §3.6: after GTK, and before the sampler asks for windows.
            #[cfg(target_os = "linux")]
            x11::init();
            panel::init(app.handle())?;
            #[cfg(not(target_os = "linux"))]
            tray::create(app.handle())?;
            #[cfg(target_os = "linux")]
            tray::host_linux::start(app.handle());
            // SPEC-0008 §3.6: the history is loaded before the sampler starts.
            let dir = local_state_dir(app.handle()).map_err(|e| e.to_string());
            #[cfg(not(debug_assertions))]
            let (path, fake_disk) = (forecast_io::history_path(dir), None);
            // SPEC-0012 §3.10: the debug-only disk override. With it active and
            // no explicit BREATHBAR_DISK_HISTORY, the real history is neither
            // loaded nor saved.
            #[cfg(debug_assertions)]
            let (path, fake_disk) = {
                let fake = std::env::var("BREATHBAR_FAKE_DISK").ok().and_then(|v| {
                    let parsed = sampler::disk::parse_fake_disk(&v);
                    match &parsed {
                        Some(d) => log::warn!(
                            "sampler: BREATHBAR_FAKE_DISK active ({}:{}:{} GB)",
                            d.capacity / sampler::disk::GB,
                            d.available / sampler::disk::GB,
                            d.real_free / sampler::disk::GB
                        ),
                        None => log::error!(
                            "sampler: BREATHBAR_FAKE_DISK ignored (expected <capacity>:<available>:<real_free> in GB)"
                        ),
                    }
                    parsed
                });
                let env = std::env::var_os("BREATHBAR_DISK_HISTORY").map(std::path::PathBuf::from);
                let default = forecast_io::history_path(dir);
                (sampler::disk::history_path_for(fake.is_some(), env, default), fake)
            };
            let (history, history_path) = forecast_io::open(path);
            // SPEC-0015 §3.6: mode and ledger, then (Live only) the bundle id
            // and the click handler, all before the sampler.
            let notifier = notify::Notifier::load(app.handle());
            notify::deliver::setup_live(app.handle(), notifier.mode());
            #[cfg(debug_assertions)]
            notify::test_hook::spawn(app.handle(), notifier.mode());
            let publisher =
                TrayPublisher::new(app.handle().clone(), history, history_path, notifier);
            sampler::spawn(app.handle(), publisher, fake_disk)?;
            // SPEC-0018 §3.8: the scanner starts after the sampler. Its
            // overrides (and SPEC-0019's BREATHBAR_FAKE_FDA) are debug-only.
            #[cfg(debug_assertions)]
            let scan_config = storage_scan::ScanConfig::from_env();
            #[cfg(not(debug_assertions))]
            let scan_config = storage_scan::ScanConfig::default();
            // SPEC-0019 §3.4: the UI follows the debug fake (None in release).
            state::lock(&app.state::<SharedAppState>()).access.fake = scan_config.fake_fda;
            storage_scan::spawn(app.handle(), scan_config)?;
            // SPEC-0019 §3.4: one silent probe in the background.
            privacy::refresh(app.handle(), privacy::Trigger::Launch);
            // SPEC-0022 §3.3: `Unavailable` starts no thread and no timer.
            updater::start(app.handle(), availability)?;
            #[cfg(not(target_os = "macos"))]
            open_at_start(app.handle());
            Ok(())
        });

    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut app = builder
        .build(context)
        .expect("error while building Breathbar");
    // Before run(): tao would otherwise launch as Regular and flash a Dock icon.
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    #[cfg(target_os = "macos")]
    app.run(|handle, event| {
        if let tauri::RunEvent::Reopen { .. } = event {
            reopened(handle);
        }
    });
    #[cfg(not(target_os = "macos"))]
    app.run(|_, _| {});
}

/// The last step of the start off macOS (SPEC-0033 §3.7).
#[cfg(not(target_os = "macos"))]
fn open_at_start(app: &tauri::AppHandle) {
    let asked = panel::end_of_start();
    #[cfg(target_os = "linux")]
    let bus = tray::host_linux::session_bus();
    #[cfg(target_os = "windows")]
    let bus = false;
    let var = |name: &str| std::env::var(name).ok();
    let (session, backend) = (var("XDG_SESSION_TYPE"), var("GDK_BACKEND"));
    log::info!(
        "{}",
        start::start_line(session.as_deref(), backend.as_deref(), bus, tray::present())
    );
    match start::forced_open() {
        Some(start::Open::Panel) => return panel::show(app),
        Some(start::Open::Settings) => return settings_window::open(app),
        None => {}
    }
    let args = std::env::args_os().map(|arg| arg.to_string_lossy().into_owned());
    let login = start::is_login_start(args);
    // A login start does not use up the first run.
    let first_run = !login && local_state_dir(app).is_ok_and(|dir| start::take_first_run(&dir));
    if start::opens_panel(login, first_run, tray::present(), asked) {
        panel::show(app);
    } else if tray::alone() {
        // A login start that nobody could ever open or quit.
        log::info!("start: no icon, and no second start would find this one: the app ends");
        app.exit(0);
    }
}

/// The program was started while it was open (SPEC-0033 §3.7). A start by the
/// login entry opens nothing.
#[cfg(not(target_os = "macos"))]
fn started_again(app: &tauri::AppHandle, args: Vec<String>, _folder: String) {
    if !start::is_login_start(args) {
        app_windows::post(app, "a second start", reopened);
    }
}

/// Finder, Spotlight or the Dock icon opened the app again (FR-66). With
/// Settings open, that window comes forward (SPEC-0013 §3.7).
fn reopened(app: &tauri::AppHandle) {
    if !app_windows::focus_first_open(app) {
        panel::reopen(app);
    }
}

#[cfg(test)]
mod tests {
    use super::utc_parts;

    #[test]
    fn epoch() {
        assert_eq!(utc_parts(0), (1970, 1, 1, 0, 0, 0, 0));
    }

    #[test]
    fn leap_day() {
        // 2024-02-29T23:59:59.999Z
        assert_eq!(utc_parts(1_709_251_199_999), (2024, 2, 29, 23, 59, 59, 999));
    }

    #[test]
    fn spec_day() {
        // 2026-12-20T10:00:00.123Z
        assert_eq!(utc_parts(1_797_760_800_123), (2026, 12, 20, 10, 0, 0, 123));
    }
}
