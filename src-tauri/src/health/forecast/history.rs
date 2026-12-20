//! PURE: the daily disk history (SPEC-0008 §3.3): one point per local day,
//! 30-day retention, clock-change and disk-change rules, versioned JSON.

use std::fmt;

use serde::{Deserialize, Serialize};

use super::WallTime;
use super::day::LocalDay;
use crate::health::thresholds::{FORECAST_CAPACITY_TOLERANCE, FORECAST_RETENTION_DAYS};

const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Point {
    pub day: LocalDay,
    pub unix: u64,
    pub available: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiskHistory {
    /// Capacity of the disk the points belong to.
    capacity: Option<u64>,
    /// Strictly increasing `day`, non-decreasing `unix`.
    points: Vec<Point>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum HistoryError {
    Json(String),
    Version(u32),
    Day(String),
    Order,
}

impl fmt::Display for HistoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "invalid JSON: {e}"),
            Self::Version(v) => write!(f, "unsupported version {v}"),
            Self::Day(d) => write!(f, "invalid day {d:?}"),
            Self::Order => write!(f, "points out of order"),
        }
    }
}

impl std::error::Error for HistoryError {}

#[derive(Serialize, Deserialize)]
struct FileDto {
    version: u32,
    capacity: Option<u64>,
    points: Vec<PointDto>,
}

#[derive(Serialize, Deserialize)]
struct PointDto {
    day: String,
    unix: u64,
    available: u64,
}

impl DiskHistory {
    #[cfg(test)]
    pub fn from_parts(capacity: Option<u64>, points: Vec<Point>) -> Self {
        Self { capacity, points }
    }

    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// Applies §3.2 rule 3, the capacity rule, retention, then appends today's
    /// point if there is none. Returns true when anything changed.
    pub fn record(&mut self, wall: WallTime, capacity: u64, available: u64) -> bool {
        let before = self.points.len();
        let mut removed = false;
        match self.capacity {
            Some(known) if known.abs_diff(capacity) > FORECAST_CAPACITY_TOLERANCE => {
                removed |= !self.points.is_empty();
                self.points.clear();
                self.capacity = Some(capacity);
                log::info!("forecast: disk capacity changed, history reset");
            }
            Some(_) => {}
            // Saved with the next appended point.
            None => self.capacity = Some(capacity),
        }
        let today = wall.day;
        let n = self.points.len();
        self.points
            .retain(|p| p.day <= today && p.unix <= wall.unix);
        if self.points.len() != n {
            log::info!(
                "forecast: {} future point(s) dropped (clock moved back)",
                n - self.points.len()
            );
            removed = true;
        }
        let oldest_kept = LocalDay(today.0 - FORECAST_RETENTION_DAYS);
        let n = self.points.len();
        self.points.retain(|p| p.day > oldest_kept);
        removed |= self.points.len() != n;
        let appended = self.points.last().is_none_or(|p| p.day != today);
        if appended {
            self.points.push(Point {
                day: today,
                unix: wall.unix,
                available,
            });
        }
        removed || appended || self.points.len() != before
    }

    #[cfg(test)]
    pub fn capacity(&self) -> Option<u64> {
        self.capacity
    }

    pub fn to_json(&self) -> String {
        let dto = FileDto {
            version: VERSION,
            capacity: self.capacity,
            points: self
                .points
                .iter()
                .map(|p| PointDto {
                    day: p.day.format(),
                    unix: p.unix,
                    available: p.available,
                })
                .collect(),
        };
        serde_json::to_string_pretty(&dto).expect("plain DTO serialises")
    }

    /// Validates; does not trim (the next `record` applies the rules).
    pub fn from_json(s: &str) -> Result<DiskHistory, HistoryError> {
        let dto: FileDto =
            serde_json::from_str(s).map_err(|e| HistoryError::Json(e.to_string()))?;
        if dto.version != VERSION {
            return Err(HistoryError::Version(dto.version));
        }
        let mut points: Vec<Point> = Vec::with_capacity(dto.points.len());
        for p in dto.points {
            let day = LocalDay::parse(&p.day).ok_or(HistoryError::Day(p.day.clone()))?;
            if points
                .last()
                .is_some_and(|last| day <= last.day || p.unix < last.unix)
            {
                return Err(HistoryError::Order);
            }
            points.push(Point {
                day,
                unix: p.unix,
                available: p.available,
            });
        }
        Ok(DiskHistory {
            capacity: dto.capacity,
            points,
        })
    }
}
