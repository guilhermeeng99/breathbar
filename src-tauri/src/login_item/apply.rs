//! Managed login-item state (SPEC-0016 §3.3–§3.4). Never called at launch:
//! nothing registers without a user action (FR-60 "off by default").

use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use super::service::{self, LoginService};
use super::{
    BundleInfo, CHANGED_EVENT, LoginItemError, LoginState, availability, classify, map_status,
    needs_call, register_claims_success,
};
use crate::system_links::{self, OpenError};

/// The second status read after a register that "worked" but reads off.
pub const REREAD_DELAY: Duration = Duration::from_millis(300);

pub struct LoginItemState {
    svc: Box<dyn LoginService>,
    available: bool,
    /// Serialises changes from the Settings window.
    lock: Mutex<()>,
    reread_delay: Duration,
}

impl LoginItemState {
    pub fn new(svc: Box<dyn LoginService>, available: bool, reread_delay: Duration) -> Self {
        LoginItemState {
            svc,
            available,
            lock: Mutex::new(()),
            reread_delay,
        }
    }

    /// `setup`'s login-item part: availability and the service, no call.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn launch(
        bundle: &dyn BundleInfo,
        expected_id: &str,
        svc: Box<dyn LoginService>,
        forced_unavailable: bool,
    ) -> Self {
        let available = !forced_unavailable && availability(bundle, expected_id);
        if !available {
            log::info!("login item: unavailable (not an installed app bundle)");
        }
        LoginItemState::new(svc, available, REREAD_DELAY)
    }

    /// The same off macOS, where the service knows whether this is a package
    /// (SPEC-0035 §3.2).
    #[cfg(not(target_os = "macos"))]
    pub fn launch_packaged(svc: Box<dyn LoginService>, available: bool) -> Self {
        if !available {
            log::info!("login item: unavailable (not an installed package)");
        }
        LoginItemState::new(svc, available, REREAD_DELAY)
    }

    pub fn get(&self) -> LoginState {
        if self.available {
            map_status(self.svc.status())
        } else {
            LoginState::Unavailable
        }
    }

    /// §3.3: the change, with `emit` called for every state the windows must
    /// show (a real change, or the re-read state after a failure).
    pub fn set(
        &self,
        enabled: bool,
        mut emit: impl FnMut(LoginState),
    ) -> Result<LoginState, LoginItemError> {
        if !self.available {
            return Err(LoginItemError::Unavailable);
        }
        let _guard = self.lock.lock().unwrap_or_else(|p| p.into_inner());
        let op = if enabled { "register" } else { "unregister" };
        let before = self.get();
        let err = if needs_call(enabled, before) {
            let result = if enabled {
                self.svc.register()
            } else {
                self.svc.unregister()
            };
            result.err()
        } else {
            None
        };
        let mut after = self.get();
        if enabled && after == LoginState::Off && register_claims_success(err) {
            std::thread::sleep(self.reread_delay);
            after = self.get();
            if after == LoginState::Off {
                log::error!(
                    "login item: register returned no error but status is {}",
                    self.svc.status()
                );
            }
        }
        let result = classify(enabled, err, after);
        match result {
            Ok(state) if state != before => {
                log::info!("login item: {before:?} → {state:?}");
                emit(state);
            }
            Ok(_) => {}
            Err(e) => {
                let (domain, code) = err.map_or(("none", 0), |e| {
                    (if e.sm_domain { "SMAppService" } else { "other" }, e.code)
                });
                log::error!("login item: {op} failed ({e:?}, domain={domain}, code={code})");
                emit(self.get());
            }
        }
        result
    }
}

pub fn get(app: &AppHandle) -> LoginState {
    app.state::<LoginItemState>().get()
}

pub fn set(app: &AppHandle, enabled: bool) -> Result<LoginState, LoginItemError> {
    app.state::<LoginItemState>().set(enabled, |state| {
        if let Err(e) = app.emit(CHANGED_EVENT, state) {
            log::error!("login item: could not emit {CHANGED_EVENT}: {e}");
        }
    })
}

/// The approval note's button (§3.4): System Settings › Login Items.
pub fn open_login_items_settings(app: &AppHandle) -> Result<(), OpenError> {
    system_links::on_main_sync(app, service::open_login_items)?;
    log::info!("login item: opened Login Items");
    Ok(())
}
