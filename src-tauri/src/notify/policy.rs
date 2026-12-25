//! PURE notification policy (SPEC-0015 §3.3): which events fire, their re-arm,
//! then one outcome per fired event (off, muted, panel open, app active,
//! cooldown, cap, deliver). Reads no clock, no settings and no file.

use std::collections::HashMap;
use std::time::Instant;

use super::ledger::{Ledger, StorageNotified};
use super::thresholds::{
    CAP, COOLDOWN_CRITICAL, COOLDOWN_RUNAWAY, COOLDOWN_STORAGE, CRITICAL_REARM, CRITICAL_SUSTAIN,
    RUNAWAY_REARM,
};
use super::{DropReason, Event, NotifyInput, Outcome, StepResult};
use crate::health::{Dimension, HealthReport, Level, Reason, ReasonKind, Severity, StorageLevel};

/// One runaway key's arm (not persisted: the cooldown is).
#[derive(Clone, Copy, Debug)]
struct RunawayArm {
    armed: bool,
    /// Since when the key is missing from `cpu_hot_apps`.
    cool_since: Option<Instant>,
}

pub struct NotifyPolicy {
    ledger: Ledger,
    critical_armed: bool,
    live_since: Option<Instant>,
    calm_since: Option<Instant>,
    runaways: HashMap<String, RunawayArm>,
}

/// Starts `since` on the first step with `cond`, clears it on any step
/// without; returns how long `cond` has held.
fn streak(since: &mut Option<Instant>, cond: bool, now: Instant) -> Option<std::time::Duration> {
    if cond {
        Some(now.saturating_duration_since(*since.get_or_insert(now)))
    } else {
        *since = None;
        None
    }
}

impl NotifyPolicy {
    pub fn new(ledger: Ledger) -> Self {
        NotifyPolicy {
            ledger,
            critical_armed: true,
            live_since: None,
            calm_since: None,
            runaways: HashMap::new(),
        }
    }

    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    /// After a sleep the time so far says nothing: on Windows `Instant` counts
    /// it (SPEC-0035 §3.1). What was sent, and what is armed, stays.
    #[cfg(any(test, not(target_os = "macos")))]
    pub fn restart_streaks(&mut self) {
        self.live_since = None;
        self.calm_since = None;
        for arm in self.runaways.values_mut() {
            arm.cool_since = None;
        }
    }

    pub fn step(&mut self, input: &NotifyInput) -> StepResult {
        let r = input.report;
        self.ledger.clamp(input.wall);
        let mut changed = false;
        let (storage_critical, storage_low) = self.storage(input, &mut changed);
        let critical = self.critical(r, input.now);
        let runaways = self.runaway(r, input.now, input.wall);
        // Decision order: StorageCritical, Critical, StorageLow, Runaway (by key).
        let fired = [storage_critical, critical, storage_low]
            .into_iter()
            .flatten()
            .chain(runaways);
        let mut outcomes = Vec::new();
        for event in fired {
            let outcome = self.decide(event, input);
            if matches!(outcome, Outcome::Deliver(_)) {
                changed = true;
            }
            outcomes.push(outcome);
        }
        StepResult {
            outcomes,
            ledger_changed: changed,
        }
    }

    /// `StorageCritical` and `StorageLow` on a worse level than notified;
    /// re-armed by storage Ok while the disk is known (D4).
    fn storage(
        &mut self,
        input: &NotifyInput,
        changed: &mut bool,
    ) -> (Option<Event>, Option<Event>) {
        let r = input.report;
        let notified = self.ledger.storage_notified;
        let (to, critical, low) = match r.dims.storage.level {
            StorageLevel::Ok if input.storage_known => (None, None, None),
            StorageLevel::Low if notified.is_none() => {
                let shown_free = disk_value(r, &ReasonKind::DiskLow).map_or(0, |x| x.0);
                let event = Event::StorageLow { shown_free };
                (Some(StorageNotified::Low), None, Some(event))
            }
            StorageLevel::Critical if notified < Some(StorageNotified::Critical) => {
                let (shown_free, by_real_free) =
                    disk_value(r, &ReasonKind::DiskFull).unwrap_or((0, false));
                let event = Event::StorageCritical {
                    shown_free,
                    by_real_free,
                };
                (Some(StorageNotified::Critical), Some(event), None)
            }
            _ => (notified, None, None),
        };
        if to != notified {
            self.ledger.storage_notified = to;
            *changed = true;
            if to.is_none() {
                log::debug!("notify: armed storage");
            }
        }
        (critical, low)
    }

    /// `Critical`: the live condition for `CRITICAL_SUSTAIN`; re-armed after
    /// `CRITICAL_REARM` with memory and thermal levels not Critical.
    fn critical(&mut self, r: &HealthReport, now: Instant) -> Option<Event> {
        let memory_live = r.dims.memory.level == Level::Critical && !r.dims.memory.clearing;
        let thermal = r.dims.thermal.level == Level::Critical;
        let held = streak(&mut self.live_since, memory_live || thermal, now);
        let calm = r.dims.memory.level != Level::Critical && !thermal;
        let calm_for = streak(&mut self.calm_since, calm, now);
        if !self.critical_armed && calm_for.is_some_and(|d| d >= CRITICAL_REARM) {
            self.critical_armed = true;
            log::debug!("notify: armed critical");
        }
        if !(self.critical_armed && held.is_some_and(|d| d >= CRITICAL_SUSTAIN)) {
            return None;
        }
        self.critical_armed = false;
        let pick = |dim: Dimension| {
            r.reasons
                .iter()
                .find(|x| x.severity == Severity::Critical && x.dimension == dim)
        };
        let reason = if memory_live {
            pick(Dimension::Memory).or_else(|| thermal.then(|| pick(Dimension::Thermal)).flatten())
        } else {
            pick(Dimension::Thermal)
        };
        Some(Event::Critical {
            reason: reason.cloned(),
        })
    }

    /// `Runaway` per key: fires when the key enters `runaways`; re-armed after
    /// `RUNAWAY_REARM` out of `cpu_hot_apps`. Returned sorted by key.
    fn runaway(&mut self, r: &HealthReport, now: Instant, wall: u64) -> Vec<Event> {
        for (key, arm) in self.runaways.iter_mut() {
            let hot = r.cpu_hot_apps.iter().any(|k| k == key);
            let cool = streak(&mut arm.cool_since, !hot, now);
            if !arm.armed && cool.is_some_and(|d| d >= RUNAWAY_REARM) {
                arm.armed = true;
                log::debug!("notify: armed runaway");
            }
        }
        let mut out = Vec::new();
        for x in &r.runaways {
            let arm = self.runaways.entry(x.key.clone()).or_insert(RunawayArm {
                armed: true,
                cool_since: None,
            });
            if arm.armed {
                arm.armed = false;
                let minutes = wall.saturating_sub(x.since_wall) / 60;
                log::debug!("notify: runaway {} {minutes} min", x.name);
                out.push(Event::Runaway {
                    key: x.key.clone(),
                    name: x.name.clone(),
                    minutes,
                });
            }
        }
        self.runaways
            .retain(|key, arm| !arm.armed || r.runaways.iter().any(|x| &x.key == key));
        out.sort_by(|a, b| runaway_key(a).cmp(runaway_key(b)));
        out
    }

    /// §3.3 "Fire, then decide": one outcome; only `Deliver` records.
    fn decide(&mut self, event: Event, input: &NotifyInput) -> Outcome {
        let wall = input.wall;
        let drop = |reason| Some(reason);
        let why = if !input.enabled {
            drop(DropReason::Disabled)
        } else if matches!(&event, Event::Runaway { key, .. } if input.muted.contains(key)) {
            drop(DropReason::Muted)
        } else if input.panel_visible {
            drop(DropReason::PanelOpen)
        } else if input.app_active {
            drop(DropReason::AppActive)
        } else if self
            .last_sent(&event)
            .is_some_and(|(t, period)| wall.saturating_sub(t) < period)
        {
            drop(DropReason::Cooldown)
        } else if self.ledger.sent_in_window(wall) >= CAP {
            drop(DropReason::Cap)
        } else {
            None
        };
        if let Some(reason) = why {
            return Outcome::Drop(event, reason);
        }
        let c = &mut self.ledger.cooldowns;
        match &event {
            Event::StorageLow { .. } => c.storage_low = Some(wall),
            Event::StorageCritical { .. } => c.storage_critical = Some(wall),
            Event::Critical { .. } => c.critical = Some(wall),
            Event::Runaway { key, .. } => {
                c.runaway.insert(key.clone(), wall);
            }
        }
        self.ledger.sent.push(wall);
        Outcome::Deliver(event)
    }

    /// The event's last delivery and its cooldown period.
    fn last_sent(&self, event: &Event) -> Option<(u64, u64)> {
        let c = &self.ledger.cooldowns;
        match event {
            Event::StorageLow { .. } => c.storage_low.map(|t| (t, COOLDOWN_STORAGE)),
            Event::StorageCritical { .. } => c.storage_critical.map(|t| (t, COOLDOWN_STORAGE)),
            Event::Critical { .. } => c.critical.map(|t| (t, COOLDOWN_CRITICAL)),
            Event::Runaway { key, .. } => c.runaway.get(key).map(|&t| (t, COOLDOWN_RUNAWAY)),
        }
    }
}

fn runaway_key(e: &Event) -> &str {
    match e {
        Event::Runaway { key, .. } => key,
        _ => "",
    }
}

/// `(value, by_real_free)` of the report's storage reason of `kind`.
fn disk_value(r: &HealthReport, kind: &ReasonKind) -> Option<(u64, bool)> {
    r.reasons
        .iter()
        .find(|x: &&Reason| &x.kind == kind)
        .map(|x| (x.value.unwrap_or(0), x.by_real_free))
}
