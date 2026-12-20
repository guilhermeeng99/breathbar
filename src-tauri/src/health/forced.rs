//! PURE `BREATHBAR_FORCE_LEVEL` (SPEC-0007 §3.10): SPEC-0006's `with_forced`
//! moved onto the report.

use super::causes::memory_culprits;
use super::{Dimension, HealthReport, Level, Reason, ReasonKind, Severity};
use crate::processes::ProcessSnapshot;

impl HealthReport {
    /// The report the tray shows under a forced level. Storage, `cpu_hot_apps`
    /// and `forecast` stay real; memory takes the level, CPU and thermal go Ok;
    /// one `MemoryPressure` reason with the real memory culprits (none for Ok).
    pub fn forced(&self, level: Level, processes: Option<&ProcessSnapshot>) -> HealthReport {
        let mut r = self.clone();
        r.verdict = level;
        r.dims.memory.level = level;
        r.dims.cpu.level = Level::Ok;
        r.dims.thermal.level = Level::Ok;
        let severity = match level {
            Level::Ok => {
                r.reasons.clear();
                return r;
            }
            Level::Strained => Severity::Strained,
            Level::Critical => Severity::Critical,
        };
        // The engine's own memory culprits when it has them (with presence
        // causes); else the snapshot's, with measured causes only.
        let culprits = self
            .reasons
            .iter()
            .find(|x| x.dimension == Dimension::Memory && !x.culprits.is_empty())
            .map(|x| x.culprits.clone())
            .or_else(|| processes.map(|p| memory_culprits(p, 0.0, None)))
            .unwrap_or_default();
        r.reasons = vec![
            Reason::plain(
                ReasonKind::MemoryPressure,
                severity,
                Dimension::Memory,
                self.since,
            )
            .with_culprits(culprits),
        ];
        r
    }
}
