//! PURE: the 14-day trend and the projection to the 10 GB line (SPEC-0008 §3.4).

use super::Forecast;
use super::day::LocalDay;
use super::history::Point;
use crate::health::thresholds::{
    FORECAST_HORIZON_DAYS, FORECAST_JUMP_UP, FORECAST_MIN_DECLINE_PER_DAY, FORECAST_MIN_POINTS,
    FORECAST_TARGET_AVAILABLE, FORECAST_WINDOW_DAYS,
};

const SECS_PER_DAY: f64 = 86_400.0;

/// The least-squares slope over the window, in bytes per day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trend {
    pub slope_per_day: f64,
    pub points: usize,
}

/// Window, jump rule, minimum points, least squares on unix-second x.
pub fn trend(points: &[Point], today: LocalDay) -> Option<Trend> {
    let first_day = LocalDay(today.0 - (FORECAST_WINDOW_DAYS - 1));
    let window: Vec<&Point> = points
        .iter()
        .filter(|p| p.day >= first_day && p.day <= today)
        .collect();
    // The last rise of ≥ 5 GB starts a new trend; drops are kept.
    let start = (1..window.len())
        .rev()
        .find(|&i| window[i].available >= window[i - 1].available.saturating_add(FORECAST_JUMP_UP))
        .unwrap_or(0);
    let fit = &window[start..];
    if fit.len() < FORECAST_MIN_POINTS {
        return None;
    }
    let last = fit.last()?.unix as f64;
    let xs: Vec<f64> = fit
        .iter()
        .map(|p| (p.unix as f64 - last) / SECS_PER_DAY)
        .collect();
    let ys: Vec<f64> = fit.iter().map(|p| p.available as f64).collect();
    let n = fit.len() as f64;
    let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
    let (mut num, mut den) = (0.0, 0.0);
    for (x, y) in xs.iter().zip(&ys) {
        num += (x - mx) * (y - my);
        den += (x - mx) * (x - mx);
    }
    if den <= 0.0 {
        return None;
    }
    let slope = num / den;
    slope.is_finite().then_some(Trend {
        slope_per_day: slope,
        points: fit.len(),
    })
}

/// Days until `available_now` reaches 10 GB at the trend's pace, if within 14.
pub fn project(trend: Trend, available_now: u64) -> Option<Forecast> {
    let slope = trend.slope_per_day;
    if slope > -(FORECAST_MIN_DECLINE_PER_DAY as f64) {
        return None;
    }
    if available_now <= FORECAST_TARGET_AVAILABLE {
        return None;
    }
    let d = (available_now - FORECAST_TARGET_AVAILABLE) as f64 / -slope;
    if d > FORECAST_HORIZON_DAYS {
        return None;
    }
    let days = d.round().clamp(1.0, FORECAST_HORIZON_DAYS) as u32;
    Some(Forecast {
        days,
        decline_per_day: (-slope).round() as u64,
    })
}
