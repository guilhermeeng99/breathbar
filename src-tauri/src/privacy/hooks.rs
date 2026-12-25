//! Access triggers and hooks (SPEC-0019 §3.4, §3.5, §3.7): `refresh` on
//! launch, panel show and before each scan; publish and rescan on a change;
//! `awaiting_grant`; the Downloads and `node_modules` opt-in hooks of the
//! settings apply chain (step 8a); the `allow_downloads` and
//! `relaunch_breathbar` commands. The side effects go through [`Env`] and
//! [`Spawn`], so tests use fakes.

use std::path::PathBuf;
use std::time::Instant;

use tauri::{AppHandle, Manager};

use super::fda::{self, Opener, RealOpener};
use super::{FdaState, Trigger, context_fda, real_home};
use crate::settings::apply::{self, SettingsError};
use crate::settings::{Settings, SettingsPatch};
use crate::state::{self, SharedAppState};
use crate::storage_scan::{self, RescanOutcome, RescanWhy};
use crate::system_links::SettingsPane;

/// Runs a job off the caller's thread (`std::thread` in production).
pub trait Spawn {
    fn spawn(&self, job: Box<dyn FnOnce() + Send + 'static>);
}

/// One short-lived thread per job (a probe is four `openat` + `close`).
pub struct ThreadSpawn;

impl Spawn for ThreadSpawn {
    fn spawn(&self, job: Box<dyn FnOnce() + Send + 'static>) {
        if let Err(e) = std::thread::Builder::new()
            .name("breathbar-privacy".into())
            .spawn(job)
        {
            log::error!("privacy: could not start a probe thread ({e})");
        }
    }
}

/// What a refresh or hook touches: the app in production, a fake in tests.
pub trait Env: Clone + Send + 'static {
    fn shared(&self) -> &SharedAppState;
    /// The real home: the FDA probe never looks anywhere else.
    fn home(&self) -> Option<PathBuf>;
    /// The home whose `Downloads` the scanner measures (the scanner's home).
    fn downloads_home(&self) -> Option<PathBuf>;
    fn opener(&self) -> &dyn Opener;
    /// The `scanDownloads` opt-in now.
    fn scan_downloads(&self) -> bool;
    /// A new snapshot through SPEC-0009's path (new `seq`).
    fn publish(&self);
    /// `storage_scan::request_rescan(AccessChanged)`.
    fn request_rescan(&self);
}

impl Env for AppHandle {
    fn shared(&self) -> &SharedAppState {
        self.state::<SharedAppState>().inner()
    }
    fn home(&self) -> Option<PathBuf> {
        real_home()
    }
    fn downloads_home(&self) -> Option<PathBuf> {
        let scan_home = state::lock(self.shared()).access.scan_home.clone();
        scan_home.or_else(real_home)
    }
    fn opener(&self) -> &dyn Opener {
        &RealOpener
    }
    fn scan_downloads(&self) -> bool {
        apply::get(self).settings.scan_downloads
    }
    fn publish(&self) {
        crate::panel_feed::republish(self);
    }
    fn request_rescan(&self) {
        let outcome = storage_scan::request_rescan(self, RescanWhy::AccessChanged);
        if outcome != RescanOutcome::Started {
            log::debug!("privacy: rescan {outcome:?}");
        }
    }
}

/// Whether a refresh asks the scanner for a scan. Never for `BeforeScan` (the
/// scan is starting) nor while a scan runs. With a last report: when what it
/// saw differs from the context now (so a grant made before a relaunch still
/// gets its scan); without one: on a real change (not the first probe).
pub fn wants_rescan(
    why: Trigger,
    first_probe: bool,
    changed: bool,
    last_scan_fda: Option<bool>,
    granted_now: bool,
    running: bool,
) -> bool {
    if why == Trigger::BeforeScan || running {
        return false;
    }
    match last_scan_fda {
        Some(saw) => saw != granted_now,
        None => changed && !first_probe,
    }
}

/// Probes on the caller's thread, stores the result and returns it. On a
/// change: one `privacy: fda=` line, `awaiting_grant` cleared when
/// `Granted`, one snapshot published; a rescan per [`wants_rescan`].
pub fn refresh_now<E: Env>(env: &E, why: Trigger) -> FdaState {
    let Some(home) = env.home() else {
        log::error!("privacy: no home directory, fda unknown");
        return FdaState::Unknown;
    };
    let new = fda::probe(&home, env.opener());
    let (old, first, rescan) = {
        let mut s = state::lock(env.shared());
        let old = s.access.fda;
        let first = s.access.checked_at.is_none();
        s.access.fda = new;
        s.access.checked_at = Some(Instant::now());
        if new == FdaState::Granted {
            s.access.awaiting_grant = false;
        }
        let granted_now = context_fda(new, s.access.fake) == FdaState::Granted;
        let last = s.storage_scan.report.as_ref().map(|r| r.full_disk_access);
        let running = s.storage_scan.running;
        let rescan = wants_rescan(why, first, old != new, last, granted_now, running);
        (old, first, rescan)
    };
    if old != new {
        log::info!("privacy: fda={new:?} (was {old:?}, {why:?})");
    } else if first {
        log::info!("privacy: fda={new:?} ({why:?})");
    }
    if rescan {
        env.request_rescan();
    }
    if old != new {
        env.publish();
    }
    new
}

/// `BeforeScan` runs at once on the caller's thread; `Launch` and
/// `PanelShown` hand the probe to `spawner` and return the stored value.
/// `PanelShown` also re-checks a recorded Downloads denial
/// ([`recheck_downloads`]) and asks for a rescan when it is gone.
pub fn refresh_with<E: Env>(env: &E, spawner: &dyn Spawn, why: Trigger) -> FdaState {
    if why == Trigger::BeforeScan {
        return refresh_now(env, why);
    }
    let job_env = env.clone();
    spawner.spawn(Box::new(move || {
        refresh_now(&job_env, why);
        if why == Trigger::PanelShown && recheck_downloads(&job_env) {
            job_env.request_rescan();
        }
    }));
    state::lock(env.shared()).access.fda
}

/// SPEC-0019 §3.4: never runs the probe on the main thread unless asked for
/// `BeforeScan` (which only the scanner thread does).
pub fn refresh(app: &AppHandle, why: Trigger) -> FdaState {
    refresh_with(app, &ThreadSpawn, why)
}

/// `open_system_settings` opened `pane`: the FDA pane sets `awaiting_grant`.
pub fn note_settings_opened(app: &AppHandle, pane: SettingsPane) {
    note_settings_opened_in(app.shared(), pane);
}

pub fn note_settings_opened_in(shared: &SharedAppState, pane: SettingsPane) {
    if pane == SettingsPane::FullDiskAccess {
        let mut s = state::lock(shared);
        if s.access.fda != FdaState::Granted {
            s.access.awaiting_grant = true;
        }
    }
}

/// One `open` + `close` of `Downloads` (the macOS prompt appears now, right
/// after the user's click), then a rescan. `EPERM` → denied, success → not.
pub fn on_downloads_enabled<E: Env>(env: &E, spawner: &dyn Spawn) {
    let env = env.clone();
    spawner.spawn(Box::new(move || {
        let Some(home) = env.downloads_home() else {
            log::error!("privacy: no home directory, Downloads not opened");
            return;
        };
        let denied = match env.opener().open_dir(&home, "Downloads") {
            Ok(()) => Some(false),
            Err(fda::DENIED) => Some(true),
            Err(errno) => {
                log::warn!("privacy: Downloads not opened (errno {errno})");
                None
            }
        };
        if let Some(denied) = denied {
            state::lock(env.shared()).access.downloads_denied = denied;
            log::info!("privacy: downloads denied={denied}");
        }
        env.request_rescan();
    }));
}

/// A Downloads denial is not final: the user can allow Breathbar later in
/// Privacy & Security › Files and Folders (the row's own remedy), which takes
/// effect without a relaunch. With the opt-in on and `downloads_denied` set,
/// one `open` + `close` of `Downloads` (after a recorded decision macOS
/// answers without a prompt); success clears the flag and returns `true`.
/// Runs on panel show (spawned) and at the start of each scan (SPEC-0019
/// code review fix). Touches nothing otherwise.
pub fn recheck_downloads<E: Env>(env: &E) -> bool {
    if !env.scan_downloads() || !state::lock(env.shared()).access.downloads_denied {
        return false;
    }
    let Some(home) = env.downloads_home() else {
        return false;
    };
    if env.opener().open_dir(&home, "Downloads").is_err() {
        return false;
    }
    state::lock(env.shared()).access.downloads_denied = false;
    log::info!("privacy: downloads denied=false (allowed since)");
    true
}

/// Step 8a of SPEC-0013's apply chain: only `false → true` does anything.
pub fn on_settings_changed_with<E: Env>(
    env: &E,
    spawner: &dyn Spawn,
    old: &Settings,
    new: &Settings,
) {
    if !old.scan_downloads && new.scan_downloads {
        on_downloads_enabled(env, spawner);
    }
    if !old.scan_node_modules && new.scan_node_modules {
        // Scope changed: no `TooSoon`; the hook itself touches no file.
        env.request_rescan();
    }
}

pub fn on_settings_changed(app: &AppHandle, old: &Settings, new: &Settings) {
    on_settings_changed_with(app, &ThreadSpawn, old, new);
}

/// What `allow_downloads` applies.
pub fn allow_downloads_patch() -> SettingsPatch {
    SettingsPatch {
        scan_downloads: Some(true),
        ..SettingsPatch::default()
    }
}

/// "Permitir" in the panel (SPEC-0019 §3.7): the shared apply chain, so the
/// hook and `settings:changed` run as for the Settings checkbox. The panel
/// still cannot call `set_settings`.
#[tauri::command(async)]
pub fn allow_downloads(app: AppHandle) -> Result<(), SettingsError> {
    apply::set(&app, allow_downloads_patch()).map(drop)
}

/// "Reabrir o Breathbar" (§3.5): FDA applies only after a relaunch. tauri's
/// restart runs `open -n -g` on the same bundle, then exits.
#[tauri::command]
pub fn relaunch_breathbar(app: AppHandle) {
    log::info!("privacy: relaunch requested");
    app.request_restart();
}
