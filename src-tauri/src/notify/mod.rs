//! Notifications (SPEC-0015, FR-50/FR-51): a pure policy over each
//! `HealthReport` (`policy.rs`), its persisted ledger (`ledger.rs`), the text
//! (`text.rs`), window focus tracking (`focus.rs`) and delivery through
//! tauri-plugin-notification (`deliver.rs`, the only impure part).

pub mod deliver;
pub mod focus;
pub mod ledger;
pub mod policy;
pub mod store;
#[cfg(debug_assertions)]
pub mod test_hook;
pub mod text;

#[cfg(all(test, target_os = "linux"))]
mod live_ci;
#[cfg(test)]
mod tests;

use std::fmt;
use std::time::Instant;

use crate::health::{HealthReport, Reason};

pub use self::deliver::Notifier;

/// The notification policy's numbers (SPEC-0015 §3.3). The health rules'
/// thresholds stay in `health::thresholds`.
pub mod thresholds {
    use std::time::Duration;

    /// `Critical` fires after the live condition held this long (awake time).
    pub const CRITICAL_SUSTAIN: Duration = Duration::from_secs(120);
    /// `Critical` re-arms after memory and thermal are not Critical this long.
    pub const CRITICAL_REARM: Duration = Duration::from_secs(600);
    /// A runaway key re-arms after it is out of `cpu_hot_apps` this long.
    pub const RUNAWAY_REARM: Duration = Duration::from_secs(600);
    /// Cooldowns in wall seconds, per event (runaway: per key).
    pub const COOLDOWN_STORAGE: u64 = 86_400;
    pub const COOLDOWN_CRITICAL: u64 = 14_400;
    pub const COOLDOWN_RUNAWAY: u64 = 14_400;
    /// At most `CAP` deliveries in any rolling `CAP_WINDOW` wall seconds.
    pub const CAP: usize = 3;
    pub const CAP_WINDOW: u64 = 86_400;
}

/// What the policy reads from the settings each tick (SPEC-0015 §3.7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotifyPrefs {
    pub enabled: bool,
    /// `MutedApp` keys.
    pub muted: Vec<String>,
}

/// One policy step's input. `now` is monotonic (awake time), `wall` Unix seconds.
pub struct NotifyInput<'a> {
    pub report: &'a HealthReport,
    pub storage_known: bool,
    pub panel_visible: bool,
    /// A Breathbar normal window (Settings) is focused (§3.6).
    pub app_active: bool,
    pub enabled: bool,
    /// `MutedApp` keys.
    pub muted: &'a [String],
    pub now: Instant,
    pub wall: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// `shown_free`: the `DiskLow` reason's value (0 when missing).
    StorageLow {
        shown_free: u64,
    },
    StorageCritical {
        shown_free: u64,
        by_real_free: bool,
    },
    /// The reason the body is built from (§3.5); `None` → the generic body.
    Critical {
        reason: Option<Reason>,
    },
    /// `minutes` = (wall − since_wall) / 60.
    Runaway {
        key: String,
        name: String,
        minutes: u64,
    },
}

impl Event {
    /// The kind, safe for `info!` (no app names or keys).
    pub fn name(&self) -> &'static str {
        match self {
            Self::StorageLow { .. } => "storageLow",
            Self::StorageCritical { .. } => "storageCritical",
            Self::Critical { .. } => "critical",
            Self::Runaway { .. } => "runaway",
        }
    }
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropReason {
    Disabled,
    Muted,
    PanelOpen,
    AppActive,
    Cooldown,
    Cap,
}

impl DropReason {
    pub fn name(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Muted => "muted",
            Self::PanelOpen => "panelOpen",
            Self::AppActive => "appActive",
            Self::Cooldown => "cooldown",
            Self::Cap => "cap",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Deliver(Event),
    Drop(Event, DropReason),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepResult {
    pub outcomes: Vec<Outcome>,
    /// A delivery or a change of `storage_notified`: save the ledger.
    pub ledger_changed: bool,
}

/// Every catalog key Rust uses here (SPEC-0006's key test).
#[cfg(test)]
pub const KEYS: &[&str] = &[
    "notify.storageLow.title",
    "notify.storageLow.body",
    "notify.storageLow.bodyNoValue",
    "notify.storageCritical.title",
    "notify.storageCritical.body",
    "notify.storageCritical.bodyNoValue",
    "notify.critical.title",
    "notify.critical.culprit",
    "notify.critical.generic",
    "notify.runaway.title",
    "notify.runaway.body",
    "verdict.sentence.memory",
    "verdict.sentence.swap",
    "verdict.sentence.hotCritical",
];
