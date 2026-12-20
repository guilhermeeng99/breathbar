//! In-app updater (SPEC-0022, FR-65): one `updater` thread checks GitHub
//! Releases once a day, downloads and verifies the package in memory, and
//! installs it on the user's click. The WebViews get three commands and the
//! `update:changed` event, never a plugin permission (§3.5).

pub mod env;
pub mod machine;
pub mod schedule;
pub mod source;
pub mod status;

#[cfg(test)]
mod config_tests;
#[cfg(test)]
mod exit_rule_tests;

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::SystemTime;

use tauri::{AppHandle, Emitter, Manager};

use crate::panel::{self, HideReason};
use env::Availability;
use machine::{Machine, Msg};
use source::PluginSource;
pub use status::{Stamped, UpdateError, UpdateStatus};

pub const CHANGED_EVENT: &str = "update:changed";

/// Managed state: the published status and, when enabled, the thread's channel.
pub struct UpdaterState {
    status: Mutex<Stamped>,
    tx: Option<Sender<Msg>>,
}

impl UpdaterState {
    fn lock(&self) -> MutexGuard<'_, Stamped> {
        self.status.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// Debug-only hooks (§3.4, §3.8); compiled out of release builds.
#[derive(Clone, Copy, Debug, Default)]
struct Hooks {
    apply_when_ready: bool,
    no_escalation: bool,
}

impl Hooks {
    fn from_env() -> Self {
        #[cfg(debug_assertions)]
        {
            let on = |name: &str| std::env::var(name).is_ok_and(|v| v == "1");
            let hooks = Hooks {
                apply_when_ready: on("BREATHBAR_UPDATER_APPLY_WHEN_READY"),
                no_escalation: on("BREATHBAR_UPDATER_NO_ESCALATION"),
            };
            if hooks.apply_when_ready || hooks.no_escalation {
                log::warn!("updater: test hooks {hooks:?}");
            }
            hooks
        }
        #[cfg(not(debug_assertions))]
        Hooks::default()
    }
}

/// Called in `setup`. `Unavailable` manages the state and starts nothing: no
/// thread, no timer, no socket (AC-9).
pub fn start(app: &AppHandle, availability: Availability) -> tauri::Result<()> {
    let endpoint = match availability {
        Availability::Enabled { endpoint, .. } => endpoint,
        Availability::Unavailable(why) => {
            log::info!("updater: unavailable ({why:?})");
            app.manage(UpdaterState {
                status: Mutex::new(Stamped::initial(UpdateStatus::Unavailable { why })),
                tx: None,
            });
            return Ok(());
        }
    };
    log::info!("updater: enabled");
    let (tx, rx) = mpsc::channel();
    app.manage(UpdaterState {
        status: Mutex::new(Stamped::initial(UpdateStatus::Idle { last: None })),
        tx: Some(tx.clone()),
    });
    let hooks = Hooks::from_env();
    let source = PluginSource {
        app: app.clone(),
        endpoint,
        no_escalation: hooks.no_escalation,
    };
    let app = app.clone();
    std::thread::Builder::new()
        .name("updater".into())
        .spawn(move || run(app, source, rx, tx, hooks))?;
    Ok(())
}

fn auto(app: &AppHandle) -> bool {
    crate::settings::apply::get(app).settings.auto_check_updates
}

/// Stamps (`seq + 1`), stores, emits, hides the panel on `Installing`, and (debug hook) sends
/// `Apply` on a fresh `Ready`.
fn publish(app: &AppHandle, tx: &Sender<Msg>, hooks: Hooks, status: &UpdateStatus) {
    // Stamped and stored under the lock, emitted after it (one publisher).
    let stamped = app.state::<UpdaterState>().lock().advance(status.clone());
    if let Err(e) = app.emit(CHANGED_EVENT, &stamped) {
        log::error!("updater: could not emit {CHANGED_EVENT}: {e}");
    }
    match status {
        // The app is about to relaunch: hide as Esc would (activation back).
        UpdateStatus::Installing { .. } => panel::hide(app, HideReason::Escape),
        UpdateStatus::Ready {
            install_error: false,
            ..
        } if hooks.apply_when_ready => {
            let _ = tx.send(Msg::Apply);
        }
        _ => {}
    }
}

/// The thread: blocks on the channel, waking only when a check is due
/// (re-reading the wall clock at least hourly). No polling loop.
fn run(
    app: AppHandle,
    source: PluginSource<tauri::Wry>,
    rx: mpsc::Receiver<Msg>,
    tx: Sender<Msg>,
    hooks: Hooks,
) {
    if crate::sampler::worker::set_utility_qos() != 0 {
        log::warn!("updater: could not set utility QoS");
    }
    let started = SystemTime::now();
    let mut machine = Machine::new(source);
    loop {
        let now = SystemTime::now();
        let left = machine
            .wants_timer()
            .then(|| schedule::remaining(now, started, machine.last(), auto(&app)))
            .flatten();
        let msg = match left {
            Some(d) if d.is_zero() => Msg::Tick,
            Some(d) => match rx.recv_timeout(schedule::wait(d)) {
                Ok(m) => m,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match rx.recv() {
                Ok(m) => m,
                Err(_) => return,
            },
        };
        let mut sink = |s: &UpdateStatus| publish(&app, &tx, hooks, s);
        if let Err(e) = machine.handle(msg, SystemTime::now(), auto(&app), &mut sink) {
            log::debug!("updater: {msg:?} ignored ({e:?})");
        }
    }
}

/// Sends `msg` to the thread, if there is one. Never blocks (unbounded).
pub fn notify(app: &AppHandle, msg: Msg) {
    if let Some(state) = app.try_state::<UpdaterState>()
        && let Some(tx) = &state.tx
    {
        let _ = tx.send(msg);
    }
}

/// The stamped status (panel bootstrap and `panel:will-show`, Settings).
#[tauri::command(async)]
pub fn get_update_status(app: AppHandle) -> Stamped {
    app.state::<UpdaterState>().lock().clone()
}

/// "Procurar agora" (Settings only).
#[tauri::command(async)]
pub fn check_for_updates(app: AppHandle) -> Result<(), UpdateError> {
    let state = app.state::<UpdaterState>();
    let tx = state.tx.as_ref().ok_or(UpdateError::NotReady)?;
    tx.send(Msg::CheckNow).map_err(|_| UpdateError::NotReady)
}

/// "Reiniciar para atualizar" (panel footer, Settings). Only in `Ready`.
#[tauri::command(async)]
pub fn apply_update(app: AppHandle) -> Result<(), UpdateError> {
    let state = app.state::<UpdaterState>();
    let ready = matches!(state.lock().status, UpdateStatus::Ready { .. });
    match (&state.tx, ready) {
        (Some(tx), true) => tx.send(Msg::Apply).map_err(|_| UpdateError::NotReady),
        _ => Err(UpdateError::NotReady),
    }
}
