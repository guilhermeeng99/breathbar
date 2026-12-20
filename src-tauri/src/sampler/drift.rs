//! Timer lateness statistics for NFR-2 (App Nap), SPEC-0004 §3.9.

use std::fmt;
use std::time::{Duration, Instant};

/// Upper bounds of the histogram buckets, in ms; one more bucket above the last.
const BOUNDS_MS: [u64; 8] = [50, 100, 250, 500, 1_000, 2_000, 5_000, 10_000];
/// How often the summary is logged (awake time).
pub const WINDOW: Duration = Duration::from_secs(600);

#[derive(Debug)]
pub struct DriftStats {
    started: Instant,
    count: u64,
    sum_ms: u64,
    max_ms: u64,
    buckets: [u64; BOUNDS_MS.len() + 1],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub n: u64,
    pub mean_ms: u64,
    /// Upper bound of the p95 bucket; `None` means above the last bound.
    pub p95_le_ms: Option<u64>,
    pub max_ms: u64,
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let p95 = match self.p95_le_ms {
            Some(b) => format!("p95≤{b}ms"),
            None => format!("p95>{}ms", BOUNDS_MS[BOUNDS_MS.len() - 1]),
        };
        write!(
            f,
            "n={} mean={}ms {p95} max={}ms",
            self.n, self.mean_ms, self.max_ms
        )
    }
}

impl DriftStats {
    pub fn new(now: Instant) -> Self {
        Self {
            started: now,
            count: 0,
            sum_ms: 0,
            max_ms: 0,
            buckets: [0; BOUNDS_MS.len() + 1],
        }
    }

    pub fn record(&mut self, lateness: Duration) {
        let ms = u64::try_from(lateness.as_millis()).unwrap_or(u64::MAX);
        self.count += 1;
        self.sum_ms = self.sum_ms.saturating_add(ms);
        self.max_ms = self.max_ms.max(ms);
        let i = BOUNDS_MS
            .iter()
            .position(|&b| ms <= b)
            .unwrap_or(BOUNDS_MS.len());
        self.buckets[i] += 1;
    }

    pub fn summary(&self) -> Summary {
        let p95_le_ms = if self.count == 0 {
            Some(0)
        } else {
            let needed = (self.count * 95).div_ceil(100);
            let mut seen = 0;
            let mut found = None;
            for (i, &n) in self.buckets.iter().enumerate() {
                seen += n;
                if seen >= needed {
                    found = BOUNDS_MS.get(i).copied();
                    break;
                }
            }
            found
        };
        Summary {
            n: self.count,
            mean_ms: self.sum_ms.checked_div(self.count).unwrap_or(0),
            p95_le_ms,
            max_ms: self.max_ms,
        }
    }

    /// After `WINDOW` of awake time: the summary, and the stats start over.
    pub fn take_if_due(&mut self, now: Instant) -> Option<Summary> {
        if now.saturating_duration_since(self.started) < WINDOW {
            return None;
        }
        let summary = self.summary();
        *self = Self::new(now);
        Some(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(m: u64) -> Duration {
        Duration::from_millis(m)
    }

    #[test]
    fn empty() {
        let s = DriftStats::new(Instant::now()).summary();
        assert_eq!(
            s,
            Summary {
                n: 0,
                mean_ms: 0,
                p95_le_ms: Some(0),
                max_ms: 0
            }
        );
    }

    #[test]
    fn mean_and_max() {
        let mut d = DriftStats::new(Instant::now());
        for m in [100, 50, 150] {
            d.record(ms(m));
        }
        let s = d.summary();
        assert_eq!((s.n, s.mean_ms, s.max_ms), (3, 100, 150));
        assert_eq!(s.to_string(), "n=3 mean=100ms p95≤250ms max=150ms");
    }

    #[test]
    fn p95_bucket_boundaries() {
        let mut d = DriftStats::new(Instant::now());
        for _ in 0..95 {
            d.record(ms(50)); // ≤ 50 bucket, boundary inclusive
        }
        for _ in 0..5 {
            d.record(ms(3_000));
        }
        assert_eq!(d.summary().p95_le_ms, Some(50));
        d.record(ms(51)); // 96 of 101 needed: lands in ≤ 100
        assert_eq!(d.summary().p95_le_ms, Some(100));

        let mut d = DriftStats::new(Instant::now());
        d.record(ms(20_000));
        assert_eq!(d.summary().p95_le_ms, None);
        assert_eq!(
            d.summary().to_string(),
            "n=1 mean=20000ms p95>10000ms max=20000ms"
        );
    }

    #[test]
    fn reset_after_window() {
        let t0 = Instant::now();
        let mut d = DriftStats::new(t0);
        d.record(ms(10));
        assert_eq!(d.take_if_due(t0 + Duration::from_secs(599)), None);
        let s = d.take_if_due(t0 + WINDOW).unwrap();
        assert_eq!(s.n, 1);
        assert_eq!(d.summary().n, 0);
        assert_eq!(d.take_if_due(t0 + WINDOW + Duration::from_secs(1)), None);
    }
}
