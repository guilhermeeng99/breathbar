//! Delivery (SPEC-0015 §3.6): runs the policy each tick, saves the ledger,
//! and posts each `Deliver` through tauri-plugin-notification (`Live`) or
//! only logs it (`DryRun`, every dev run and debug bundle by default).

use std::path::PathBuf;
use std::time::Instant;

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use super::policy::NotifyPolicy;
use super::{Event, NotifyInput, NotifyPrefs, Outcome, store, text};
use crate::health::HealthReport;
use crate::i18n::{Catalog, I18n};
use crate::panel;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryMode {
    Live,
    DryRun,
}

impl DeliveryMode {
    fn name(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::DryRun => "dryRun",
        }
    }
}

/// What `delivery_mode` decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeChoice {
    pub mode: DeliveryMode,
    /// `None`: the ledger lives in memory only.
    pub path: Option<PathBuf>,
    /// `BREATHBAR_NOTIFY_LIVE=1` without a state path (logged as a `warn!`).
    pub live_without_state: bool,
}

/// PURE (§3.6 "Mode and state path"). Release builds: `Live` at the real
/// path. `tauri dev`: `DryRun`. Debug bundles: `DryRun` unless `live` and a
/// `state` path are both set. Debug builds never use the real path.
pub fn delivery_mode(
    debug: bool,
    is_dev: bool,
    live: bool,
    state: Option<PathBuf>,
    real: Option<PathBuf>,
) -> ModeChoice {
    if !debug {
        let mode = if is_dev {
            DeliveryMode::DryRun
        } else {
            DeliveryMode::Live
        };
        return ModeChoice {
            mode,
            path: real,
            live_without_state: false,
        };
    }
    let live_ok = live && state.is_some() && !is_dev;
    ModeChoice {
        mode: if live_ok {
            DeliveryMode::Live
        } else {
            DeliveryMode::DryRun
        },
        live_without_state: live && state.is_none() && !is_dev,
        path: state,
    }
}

pub struct Notifier {
    policy: NotifyPolicy,
    path: Option<PathBuf>,
    mode: DeliveryMode,
    /// The sampler's epoch at the last tick: a new one follows a sleep.
    #[cfg(any(test, not(target_os = "macos")))]
    epoch: Option<u32>,
}

impl Notifier {
    /// In `setup`, before `sampler::spawn`: mode, path and ledger.
    pub fn load(app: &AppHandle) -> Self {
        let real = crate::local_state_dir(app)
            .map(|d| d.join(store::FILE_NAME))
            .map_err(|e| log::error!("notify: no app data folder ({e}), state kept in memory"))
            .ok();
        #[cfg(debug_assertions)]
        let (live, state) = (
            std::env::var("BREATHBAR_NOTIFY_LIVE").is_ok_and(|v| v == "1"),
            std::env::var_os("BREATHBAR_NOTIFY_STATE").map(PathBuf::from),
        );
        #[cfg(not(debug_assertions))]
        let (live, state) = (false, None);
        let choice = delivery_mode(cfg!(debug_assertions), tauri::is_dev(), live, state, real);
        if choice.live_without_state {
            log::warn!("notify: live needs BREATHBAR_NOTIFY_STATE; dry run");
        }
        log::info!("notify: mode {}", choice.mode.name());
        let (mut ledger, path) = store::open(choice.path);
        ledger.clamp(crate::sampler::system::now_unix());
        Notifier {
            policy: NotifyPolicy::new(ledger),
            path,
            mode: choice.mode,
            #[cfg(any(test, not(target_os = "macos")))]
            epoch: None,
        }
    }

    /// Before `observe`: no streak goes on across a sleep. The first call only
    /// stores the number.
    #[cfg(any(test, not(target_os = "macos")))]
    pub fn note_epoch(&mut self, epoch: u32) {
        if self.epoch.replace(epoch).is_some_and(|old| old != epoch) {
            self.policy.restart_streaks();
        }
    }

    pub fn mode(&self) -> DeliveryMode {
        self.mode
    }

    /// One tick (§3.1), on the sampler thread, with the engine's real report.
    #[allow(clippy::too_many_arguments)]
    pub fn observe(
        &mut self,
        app: &AppHandle,
        report: &HealthReport,
        storage_known: bool,
        panel_visible: bool,
        app_active: bool,
        prefs: &NotifyPrefs,
        now: Instant,
        wall: u64,
    ) {
        let result = self.policy.step(&NotifyInput {
            report,
            storage_known,
            panel_visible,
            app_active,
            enabled: prefs.enabled,
            muted: &prefs.muted,
            now,
            wall,
        });
        if result.ledger_changed
            && let Some(path) = &self.path
            && let Err(e) = store::save(path, self.policy.ledger(), wall)
        {
            log::error!("notify: state save failed ({e})");
        }
        for outcome in result.outcomes {
            match outcome {
                Outcome::Deliver(event) => deliver(app, self.mode, &event),
                Outcome::Drop(event, why) => {
                    log::info!("notify: dropped {event} ({})", why.name());
                }
            }
        }
    }
}

/// Posts one notification (`Live`) or logs it (`DryRun`). `show` returns once
/// the payload is prepared; delivery runs on the plugin's thread.
pub fn deliver(app: &AppHandle, mode: DeliveryMode, event: &Event) {
    if mode == DeliveryMode::DryRun {
        log::info!("notify: dry run {event}");
        return;
    }
    let locale = app.state::<I18n>().current();
    let (title, body) = text::render(event, locale, Catalog::embedded());
    match app.notification().builder().title(title).body(body).show() {
        Ok(()) => log::info!("notify: delivered {event}"),
        Err(e) => log::error!("notify: show failed ({e})"),
    }
}

/// `Live` only, in `setup` before the sampler: registers the bundle id once
/// for the whole run (the plugin's later calls are no-ops), then the click
/// handler. `DryRun` never installs the main-bundle swizzle.
pub fn setup_live(app: &AppHandle, mode: DeliveryMode) {
    if mode != DeliveryMode::Live {
        return;
    }
    register_attribution(app);
    let handle = app.clone();
    let registered = app.notification().on_action(move |a| {
        if a.action_id() == "tap" {
            log::info!("notify: click → panel");
            panel::reopen(&handle);
        }
    });
    if let Err(e) = registered {
        log::error!("notify: click handler not registered ({e})");
    }
}

/// Whose name a notification carries.
#[cfg(target_os = "macos")]
fn register_attribution(app: &AppHandle) {
    match notify_rust::set_application(&app.config().identifier) {
        Ok(()) => log::info!("notify: bundle id registered"),
        Err(_) => {
            log::warn!("notify: bundle id not known to Launch Services; attribution falls back")
        }
    }
}

/// The plugin gives it with each notification (SPEC-0035 §3.1).
#[cfg(not(target_os = "macos"))]
fn register_attribution(_app: &AppHandle) {}

#[cfg(test)]
#[path = "deliver_tests.rs"]
mod tests;
