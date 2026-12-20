//! PURE disk forecast (SPEC-0008): the daily history, the trend and the
//! `DiskForecaster` the tray publisher holds. No clock and no file I/O here:
//! those live in `crate::forecast_io`.

pub mod day;
pub mod history;
pub mod trend;

#[cfg(test)]
mod tests;

pub use self::day::LocalDay;
pub use self::history::DiskHistory;
use self::trend::{Trend, project, trend};
use crate::sampler::DiskSample;

/// Calendar time for one forecaster step: unix seconds and the local date they
/// fall on. Only `DiskForecaster::observe` takes it; the engine never sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallTime {
    pub unix: u64,
    pub day: LocalDay,
}

/// "At the current pace the disk is full in ~`days` days" (1..=14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forecast {
    pub days: u32,
    /// Bytes per day.
    pub decline_per_day: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForecastStep {
    pub forecast: Option<Forecast>,
    pub history_changed: bool,
}

pub struct DiskForecaster {
    history: DiskHistory,
    trend: Option<Trend>,
    trend_day: Option<LocalDay>,
}

impl DiskForecaster {
    /// The trend is computed lazily, on the first `observe`.
    pub fn new(history: DiskHistory) -> Self {
        Self {
            history,
            trend: None,
            trend_day: None,
        }
    }

    /// For saving.
    pub fn history(&self) -> &DiskHistory {
        &self.history
    }

    /// One publisher tick. `disk` and `wall` come from the sample; no clock is read.
    pub fn observe(&mut self, disk: Option<&DiskSample>, wall: Option<WallTime>) -> ForecastStep {
        let (Some(disk), Some(wall)) = (disk, wall) else {
            return ForecastStep {
                forecast: None,
                history_changed: false,
            };
        };
        let changed = self.history.record(wall, disk.capacity, disk.available);
        if changed || self.trend_day != Some(wall.day) {
            self.trend = trend(self.history.points(), wall.day);
            self.trend_day = Some(wall.day);
            log::debug!(
                "forecast: points={} slope={:.2}GB/day forecast={:?}",
                self.trend.map_or(0, |t| t.points),
                self.trend.map_or(0.0, |t| t.slope_per_day / 1e9),
                self.trend.and_then(|t| project(t, disk.available))
            );
        }
        ForecastStep {
            forecast: self.trend.and_then(|t| project(t, disk.available)),
            history_changed: changed,
        }
    }
}
