//! PURE ledger of the notification policy (SPEC-0015 §3.4): deliveries in
//! the cap window, per-event cooldowns and the storage arm. Machine state in
//! `notify-state.json`, never in `settings.json`. File I/O is in `deliver.rs`.
//!
//! `{"version":1,"sent":[…],"storageNotified":"low","cooldowns":{"storageLow":…,
//! "storageCritical":null,"critical":null,"runaway":{"exe:/usr/bin/yes":…}}}`

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::thresholds::{CAP_WINDOW, COOLDOWN_RUNAWAY};

pub const VERSION: u64 = 1;

/// The storage level already notified; ordered `Low < Critical`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StorageNotified {
    Low,
    Critical,
}

/// Wall seconds of the last delivery of each event.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Cooldowns {
    pub storage_low: Option<u64>,
    pub storage_critical: Option<u64>,
    pub critical: Option<u64>,
    /// Per runaway key (keys contain paths: local only, never logged at info).
    pub runaway: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ledger {
    /// Wall seconds of each delivery (the cap counts the last `CAP_WINDOW`).
    pub sent: Vec<u64>,
    pub storage_notified: Option<StorageNotified>,
    pub cooldowns: Cooldowns,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LedgerError {
    /// Not JSON, not an object, or an unknown value.
    Json(String),
    /// `version` missing or not 1.
    Version(Option<u64>),
}

impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "invalid state: {e}"),
            Self::Version(Some(v)) => write!(f, "unsupported version {v}"),
            Self::Version(None) => f.write_str("no version"),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OnDisk<'a> {
    version: u64,
    sent: &'a [u64],
    storage_notified: Option<StorageNotified>,
    cooldowns: &'a Cooldowns,
}

impl Ledger {
    /// Without the entries that no longer matter at `wall`: deliveries older
    /// than `CAP_WINDOW` and runaway cooldowns older than `COOLDOWN_RUNAWAY`.
    pub fn pruned(&self, wall: u64) -> Ledger {
        let mut l = self.clone();
        l.sent.retain(|&t| wall.saturating_sub(t) < CAP_WINDOW);
        l.cooldowns
            .runaway
            .retain(|_, t| wall.saturating_sub(*t) < COOLDOWN_RUNAWAY);
        l
    }

    /// A recorded time later than `wall` (the clock moved back) becomes
    /// `wall`: its period restarts now and lasts at most one period.
    pub fn clamp(&mut self, wall: u64) {
        let c = &mut self.cooldowns;
        for t in self
            .sent
            .iter_mut()
            .chain(c.storage_low.iter_mut())
            .chain(c.storage_critical.iter_mut())
            .chain(c.critical.iter_mut())
            .chain(c.runaway.values_mut())
        {
            *t = (*t).min(wall);
        }
    }

    /// Deliveries in the cap window ending at `wall`.
    pub fn sent_in_window(&self, wall: u64) -> usize {
        self.sent
            .iter()
            .filter(|&&t| wall.saturating_sub(t) < CAP_WINDOW)
            .count()
    }
}

/// PURE. Pruned at `wall`; field order fixed.
pub fn to_json(ledger: &Ledger, wall: u64) -> String {
    let l = ledger.pruned(wall);
    let on_disk = OnDisk {
        version: VERSION,
        sent: &l.sent,
        storage_notified: l.storage_notified,
        cooldowns: &l.cooldowns,
    };
    serde_json::to_string(&on_disk).expect("the ledger always serialises")
}

/// PURE. Missing fields take defaults; a version other than 1, invalid JSON
/// or an unknown `storageNotified` value is an error.
pub fn from_json(text: &str) -> Result<Ledger, LedgerError> {
    let value: Value = serde_json::from_str(text).map_err(|e| LedgerError::Json(e.to_string()))?;
    let Value::Object(map) = &value else {
        return Err(LedgerError::Json("not an object".into()));
    };
    match map.get("version").and_then(Value::as_u64) {
        Some(VERSION) => {}
        other => return Err(LedgerError::Version(other)),
    }
    serde_json::from_value(value).map_err(|e| LedgerError::Json(e.to_string()))
}
