//! The updater's state machine (SPEC-0022 §3.4). Generic over [`Source`], so
//! tests drive it with a fake; `now` and `auto` are inputs. One thread owns
//! it, so there is a single flight by construction.

use std::time::SystemTime;

use super::schedule::{self, Attempt};
use super::status::{LastResult, SrcErr, UpdateError, UpdateStatus};

/// What the updater thread hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    /// The schedule says a check is due (sent by the thread itself).
    Tick,
    /// `panel::show` (SPEC-0002).
    PanelWillShow,
    /// "Procurar agora" in Settings: works with `auto` off.
    CheckNow,
    /// `autoCheckUpdates` changed.
    PrefsChanged,
    /// "Reiniciar para atualizar".
    Apply,
}

/// A newer release the source found.
#[derive(Clone, Debug)]
pub struct Found<U> {
    pub version: String,
    pub update: U,
}

/// A verified package, kept in memory until the user clicks (§3.4 staging).
pub struct Staged<U> {
    pub found: Found<U>,
    pub bytes: Vec<u8>,
}

/// Where updates come from: the plugin in the app (`source.rs`), a fake in tests.
pub trait Source {
    type Update;
    fn check(&self) -> Result<Option<Found<Self::Update>>, SrcErr>;
    /// The whole package, verified (minisign and signed version).
    fn download(&self, found: &Found<Self::Update>) -> Result<Vec<u8>, SrcErr>;
    /// Verifies again and swaps the bundle; does not relaunch.
    fn install(&self, staged: &Staged<Self::Update>) -> Result<(), SrcErr>;
    /// Relaunches into the new bundle (`request_restart`).
    fn restart(&self);
}

/// The states that persist between messages; `Checking`, `Downloading` and
/// `Installing` only exist while a message is handled.
enum State<U> {
    Idle(Option<LastResult>),
    Ready {
        staged: Staged<U>,
        install_error: bool,
    },
    Installing {
        version: String,
    },
}

pub struct Machine<S: Source> {
    source: S,
    state: State<S::Update>,
    last: Option<Attempt>,
}

impl<S: Source> Machine<S> {
    pub fn new(source: S) -> Self {
        Machine {
            source,
            state: State::Idle(None),
            last: None,
        }
    }

    pub fn last(&self) -> Option<Attempt> {
        self.last
    }

    /// No timer while a package waits for the click or installs: checks are
    /// skipped until restart.
    pub fn wants_timer(&self) -> bool {
        matches!(self.state, State::Idle(_))
    }

    pub fn status(&self) -> UpdateStatus {
        match &self.state {
            State::Idle(last) => UpdateStatus::Idle { last: *last },
            State::Ready {
                staged,
                install_error,
            } => UpdateStatus::Ready {
                version: staged.found.version.clone(),
                install_error: *install_error,
            },
            State::Installing { version } => UpdateStatus::Installing {
                version: version.clone(),
            },
        }
    }

    /// Handles one message; `publish` runs once per transition.
    pub fn handle(
        &mut self,
        msg: Msg,
        now: SystemTime,
        auto: bool,
        publish: &mut dyn FnMut(&UpdateStatus),
    ) -> Result<(), UpdateError> {
        match msg {
            Msg::Apply => return self.apply(publish),
            Msg::CheckNow => self.check(now, publish),
            Msg::Tick if auto => self.check(now, publish),
            Msg::PanelWillShow | Msg::PrefsChanged
                if schedule::panel_should_check(now, self.last, auto) =>
            {
                self.check(now, publish)
            }
            Msg::Tick | Msg::PanelWillShow | Msg::PrefsChanged => {}
        }
        Ok(())
    }

    fn check(&mut self, now: SystemTime, publish: &mut dyn FnMut(&UpdateStatus)) {
        if !matches!(self.state, State::Idle(_)) {
            log::debug!("update: check skipped (a package is staged)");
            return;
        }
        log::info!("update: checking");
        publish(&UpdateStatus::Checking);
        let found = match self.source.check() {
            Ok(None) => {
                log::info!("update: none");
                return self.end(now, Ok(()), publish);
            }
            Ok(Some(found)) => found,
            Err(kind) => {
                log::warn!("update: check failed ({kind:?})");
                return self.end(now, Err(()), publish);
            }
        };
        log::info!("update: found {}", found.version);
        publish(&UpdateStatus::Downloading {
            version: found.version.clone(),
        });
        match self.source.download(&found) {
            Ok(bytes) => {
                log::info!("update: ready {}", found.version);
                self.last = Some(Attempt { at: now, ok: true });
                self.state = State::Ready {
                    staged: Staged { found, bytes },
                    install_error: false,
                };
                publish(&self.status());
            }
            Err(kind) => {
                if kind == SrcErr::Signature {
                    log::error!("update: download rejected ({kind:?})");
                } else {
                    log::warn!("update: download failed ({kind:?})");
                }
                self.end(now, Err(()), publish);
            }
        }
    }

    fn end(&mut self, now: SystemTime, r: Result<(), ()>, publish: &mut dyn FnMut(&UpdateStatus)) {
        self.last = Some(Attempt {
            at: now,
            ok: r.is_ok(),
        });
        self.state = State::Idle(Some(match r {
            Ok(()) => LastResult::UpToDate,
            Err(()) => LastResult::Failed,
        }));
        publish(&self.status());
    }

    fn apply(&mut self, publish: &mut dyn FnMut(&UpdateStatus)) -> Result<(), UpdateError> {
        let version = match &self.state {
            State::Ready { staged, .. } => staged.found.version.clone(),
            _ => return Err(UpdateError::NotReady),
        };
        let installing = State::Installing {
            version: version.clone(),
        };
        let State::Ready { staged, .. } = std::mem::replace(&mut self.state, installing) else {
            return Err(UpdateError::NotReady);
        };
        publish(&self.status());
        match self.source.install(&staged) {
            Ok(()) => {
                log::info!("update: installed {version}, restarting");
                self.source.restart();
            }
            Err(kind) => {
                log::error!("update: install failed ({kind:?})");
                self.state = State::Ready {
                    staged,
                    install_error: true,
                };
                publish(&self.status());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "machine_tests.rs"]
mod tests;
