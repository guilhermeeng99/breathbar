//! PURE reason ordering and truncation (SPEC-0007 §3.8).

use std::cmp::Ordering;

use super::causes::Culprit;
use super::thresholds::MAX_REASONS;
use super::{Dimension, Level, ReasonKind, Severity};

#[derive(Clone, Debug, PartialEq)]
pub struct Reason {
    pub kind: ReasonKind,
    pub severity: Severity,
    pub dimension: Dimension,
    /// The condition start, as wall time.
    pub since_wall: u64,
    /// The first culprit has a transient cause.
    pub temporary: bool,
    /// Empty for thermal, storage and uptime.
    pub culprits: Vec<Culprit>,
    /// `swap_used` (memory kinds), shown free bytes (disk), whole days
    /// (`LongUptime`, `DiskForecast`), else `None`.
    pub value: Option<u64>,
    /// `DiskFull` only (§3.5).
    pub by_real_free: bool,
}

impl Reason {
    /// A reason with no culprits, value or flags.
    pub fn plain(
        kind: ReasonKind,
        severity: Severity,
        dimension: Dimension,
        since_wall: u64,
    ) -> Self {
        Self {
            kind,
            severity,
            dimension,
            since_wall,
            temporary: false,
            culprits: Vec::new(),
            value: None,
            by_real_free: false,
        }
    }

    pub fn with_culprits(mut self, culprits: Vec<Culprit>) -> Self {
        self.temporary = culprits.first().is_some_and(|c| c.cause.is_some());
        self.culprits = culprits;
        self
    }
}

/// The total order: severity desc, dimension, a cause that is still going on
/// before one that is only `held` (SPEC-0029 §3.4), earlier `since_wall`, kind
/// declaration order, then the first culprit's key.
pub fn compare(a: &Reason, b: &Reason, held: impl Fn(&Reason) -> bool) -> Ordering {
    b.severity
        .cmp(&a.severity)
        .then(a.dimension.cmp(&b.dimension))
        .then_with(|| held(a).cmp(&held(b)))
        .then(a.since_wall.cmp(&b.since_wall))
        .then(a.kind.order().cmp(&b.kind.order()))
        .then_with(|| {
            let key = |r: &Reason| r.culprits.first().map(|c| c.key.clone());
            key(a).cmp(&key(b))
        })
}

/// Sorts, keeps `MAX_REASONS`; empty when the verdict is Ok (D8).
pub fn rank(
    mut reasons: Vec<Reason>,
    verdict: Level,
    held: impl Fn(&Reason) -> bool,
) -> Vec<Reason> {
    if verdict == Level::Ok {
        return Vec::new();
    }
    reasons.sort_by(|a, b| compare(a, b, &held));
    reasons.truncate(MAX_REASONS);
    reasons
}
