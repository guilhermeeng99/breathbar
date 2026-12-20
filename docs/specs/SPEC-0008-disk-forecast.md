# SPEC-0008: Disk forecast

| Field | Value |
| --- | --- |
| Status | Done |
| Milestone | M2 |
| Requirements | FR-43; supports FR-5 (tooltip storage line), FR-16 (forecast line, M3), NFR-4, NFR-7, NFR-10 |
| Related ADRs | [ADR-0005](../architecture/decisions/0005-no-telemetry.md), [ADR-0006](../architecture/decisions/0006-storage-thresholds.md) |
| Depends on | SPEC-0004 (`Sample.wall`, `DiskSample`), SPEC-0006 (`health::thresholds`, tooltip, catalog), SPEC-0007 (`HealthEngine::step`, `HealthReport`, reasons, `TrayPublisher`). The pure types and history/forecaster (`health/forecast/`, §3.2–§3.5) depend on none of them and are implemented **first or in the same PR as SPEC-0007**, which uses them. **Recommended: one implementation PR for SPEC-0007 + SPEC-0008**, since the two are coupled (§6) |
| Branch / PR | `spec/0007-0008-health-engine-and-forecast` (one PR with SPEC-0007) / #20 |
| Created / Done | 2026-12-20 / 2026-12-20 |

## 1. Summary

Breathbar remembers how much disk space was available once per local calendar day
and, when the disk is filling up fast enough to be full within two weeks, says so:
*"No ritmo atual, o disco enche em ~8 dias"*. The daily values live in a small
JSON file in the app's data folder, on this Mac only. A pure module fits a
least-squares line over the last 14 days, ignores the days before a big cleanup,
and projects when `available` will reach the 10 GB Critical line. The result is a
`Forecast { days, decline_per_day }` that the tray publisher hands to the health
engine as one input; the engine turns it into an informational storage reason, and
the tooltip appends it to its disk line
("Disco: 38 GB livres — enche em ~8 dias"). The forecast never changes a level,
never elevates the process cadence and never notifies.

## 2. Scope

**In scope**
- `LocalDay`: a local calendar date as a day number, with pure civil-date maths,
  and one thin libc call (`localtime_r`, in `forecast_io.rs`, outside `health/`)
  that turns `Sample.wall` into it (§3.2).
- `DiskHistory`: at most one point per local day, 30-day retention, clock-change and
  disk-change rules, JSON encoding with a version (§3.3).
- The trend: 14-day window, jump rule, least squares, minimum points, projection to
  10 GB, rounding (§3.4).
- `DiskForecaster`, the stateful pure component that the tray publisher holds and
  calls on every tick, and the one input (`Option<&Forecast>`) it passes to
  SPEC-0007's `HealthEngine::step` (§3.5).
- Persistence in `<app data>/disk-history.json` with `std::fs` in
  `forecast_io.rs`, atomic writes,
  corrupt-file handling, and a debug-only path override for testing (§3.6).
- The forecast reason (Info severity) in the storage dimension, and the tooltip's
  disk line with the forecast suffix, with its two catalog keys in both locales
  (§3.7).
- The answer to roadmap Q7 for M2: no short-window storage rule (§6).
- The forecast constants in `health::thresholds` (§3.8).

**Out of scope**
- The panel's forecast line (FR-16): SPEC-0012 (M3) reads `HealthReport`'s forecast.
- Any notification about the forecast. The [notification policy](../product/health-model.md#notification-policy)
  has no forecast event; storage notifies on `Low`/`Critical` only (SPEC-0015, M4).
- A short-window "sudden fill" rule (roadmap Q7). This spec answers Q7 with
  **no for M2** (§6); neither SPEC-0007 nor this spec adds one.
- The panel's reason sentence for the forecast ("No ritmo atual, o disco enche em
  ~N dias"): its keys are named here (`reason.storage.forecast*`) but added to the
  catalogs by SPEC-0010 (panel reasons), which owns the `reason.*` prefix (§3.7).
- Settings, `tauri-plugin-store` and the settings file (SPEC-0013, M3).
- Forecasting other volumes than the boot data volume, or forecasting `real_free`.
- A "reset history" button. Deleting the file resets it (§3.9).

## 3. Design

### 3.1 Files

Everything under `health/forecast/` is **pure** (SPEC-0007 §3.1: no `libc`,
`std::fs`, `tauri` or clock under `health/`). The two impure parts live in one
file outside `health/`. Each file stays under ~400 lines (NFR-10).

| File | Content |
| --- | --- |
| `src-tauri/src/health/forecast/mod.rs` | `DiskForecaster`, `Forecast`, `ForecastStep`, `WallTime` (§3.5) |
| `health/forecast/day.rs` | `LocalDay`: civil date ↔ day number, `YYYY-MM-DD` parse/format (§3.2) |
| `health/forecast/history.rs` | `DiskHistory`, `Point`, `record`, retention, `to_json` / `from_json` (§3.3) |
| `health/forecast/trend.rs` | window, jump rule, least squares, projection (§3.4) |
| `health/forecast/tests.rs` | table-driven tests for day, history, trend, forecaster |
| `src-tauri/src/forecast_io.rs` | **impure**: `local_day(unix) -> Option<LocalDay>` via `libc::localtime_r` (§3.2); `load`, `save` (atomic), `save_logged`, the corrupt-file move-aside helper (§3.6); their tests. About 200 lines; if it would exceed ~400, it becomes `forecast_io/{clock.rs,file.rs}` |
| `health/thresholds.rs` | + forecast constants (§3.8) |
| `tray/view.rs`, `locales/{pt-BR,en}.json` | tooltip suffix and its two keys (§3.7) |
| `tray/mod.rs` | `TrayPublisher` gains `forecaster` and `history_path`; `publish` observes, saves, steps (§3.5, §3.6) |
| `lib.rs` | resolve the file path, load the history, build the `TrayPublisher` (§3.6) |

No new dependency: `serde`, `serde_json` and `libc` are already in `Cargo.toml`.

### 3.2 Calendar days and wall-clock time

```rust
/// A local calendar date, as days since 1970-01-01 (proleptic Gregorian).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalDay(pub i32);
impl LocalDay {
    pub fn from_ymd(y: i32, m: u32, d: u32) -> Option<LocalDay>;   // None if invalid
    pub fn ymd(self) -> (i32, u32, u32);
    pub fn parse(s: &str) -> Option<LocalDay>;                      // "2026-12-20" only
    pub fn format(self) -> String;                                  // "2026-12-20"
}

/// Calendar time for one forecaster step: unix seconds and the local date they
/// fall on. Only `DiskForecaster::observe` takes it; the engine never sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallTime { pub unix: u64, pub day: LocalDay }
```

- **Day maths** use Howard Hinnant's `days_from_civil` / `civil_from_days`
  (integer only, exact). 2026-12-20 is day 20 807, 2000-02-29 is 11 016,
  2100-03-01 is 47 541 (checked with Python's `datetime`).
- **Local date** (`forecast_io::local_day`, outside `health/`):

  ```rust
  pub fn local_day(unix: u64) -> Option<LocalDay> {
      let t = libc::time_t::try_from(unix).ok()?;
      let mut tm = MaybeUninit::<libc::tm>::zeroed();
      // SAFETY: both pointers are valid; localtime_r is thread-safe and writes `tm`.
      let r = unsafe { libc::localtime_r(&t, tm.as_mut_ptr()) };
      if r.is_null() { return None; }
      // SAFETY: localtime_r returned non-null, so it filled `tm`.
      let tm = unsafe { tm.assume_init() };
      LocalDay::from_ymd(tm.tm_year + 1900, u32::try_from(tm.tm_mon + 1).ok()?, u32::try_from(tm.tm_mday).ok()?)
  }
  ```

  `libc::localtime_r` and `tm.tm_gmtoff` exist in libc 0.2.192
  (`src/unix/mod.rs:1575`, `src/unix/bsd/apple/mod.rs:299`). A scratchpad
  experiment (2026-12-20, libc 0.2.192, edition 2024) ran it from four threads at
  once and, with `TZ=America/New_York`, mapped 1 772 953 199 (01:59:59 EST) and
  1 772 953 200 (03:00:00 EDT, the DST start) both to 2026-03-08 with offsets
  −18 000 and −14 400. With `TZ=America/Sao_Paulo` it gave offset −10 800.
- **Who calls it.** `TrayPublisher::publish` (SPEC-0007 §3.10) builds the
  forecaster's time once per tick:
  `let wt: Option<WallTime> = (sample.wall != 0).then(|| forecast_io::local_day(sample.wall)).flatten().map(|day| WallTime { unix: sample.wall, day });`
  The result is an `Option<WallTime>`: the local date may be unknown. When
  `sample.wall == 0` (SPEC-0004's `now_unix` returns 0 if the clock is before
  1970) or `local_day` returns `None`, `observe` gets `None` and the forecaster
  records nothing that tick. This touches **only** the forecast: the
  engine keeps SPEC-0007's `wall: u64` (unix seconds) for `since` and
  `since_wall`, and SPEC-0015 uses the same `u64` for cooldowns and the daily cap,
  so a failed `localtime_r` never blinds them.
- **Why not `chrono` or `time`.** The health model's test strategy writes
  `wall: DateTime<Local>`. Only two facts are needed: unix seconds (already in
  `Sample`) and the local date. `chrono` would be a new dependency for one call.
  `time` is in `Cargo.lock` only transitively; using it would make it a direct
  dependency with the `local-offset` feature, which on macOS itself calls
  `libc::localtime_r` (time 0.3.55 `src/sys/local_offset_at/unix.rs`). Calling
  `localtime_r` directly gives the same answer with no new dependency. **Decision:**
  the health model's `wall: DateTime<Local>` becomes two things (Docs to update):
  the engine's `wall: u64` (unix seconds, SPEC-0007 D12) and, for the forecast
  only, `Option<WallTime>` (`WallTime { unix, day }`, `None` when the local date is
  unknown) built by the publisher. The engine receives the forecast's result,
  `Option<&Forecast>`, never a `LocalDay` (§3.5).

**Rules for time** (each has a test, AC-2…AC-5):

1. **Day boundaries** are local midnight as `localtime_r` sees it, so DST days of 23
   or 25 hours are still one day each, and a time-zone change moves the boundary.
2. **The x axis of the fit is unix seconds**, not the day number (§3.4). A point
   taken at 23:00 and the next at 08:00 are 9 hours apart, not a day. DST and time
   zones do not distort the slope.
3. **Clock moved back** (manual change, NTP correction, flying west past
   midnight): points whose `day` is after today **or** whose `unix` is after now
   are dropped before recording. A wrong clock set to 2030 and then fixed cannot
   block recording until 2030. Flying west may cost one point; accepted.
4. **Clock moved forward** or days without samples (Mac off, asleep, app not
   running): those days are simply missing. Nothing is interpolated.

### 3.3 Daily history (`history.rs`)

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Point { pub day: LocalDay, pub unix: u64, pub available: u64 }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiskHistory {
    capacity: Option<u64>,      // capacity of the disk the points belong to
    points: Vec<Point>,         // strictly increasing `day`, non-decreasing `unix`
}

impl DiskHistory {
    pub fn points(&self) -> &[Point];
    /// Applies §3.2 rule 3, the capacity rule, retention, then appends today's
    /// point if there is none. Returns true when anything changed.
    pub fn record(&mut self, wall: WallTime, capacity: u64, available: u64) -> bool;
    pub fn to_json(&self) -> String;
    pub fn from_json(s: &str) -> Result<DiskHistory, HistoryError>;
}
```

`record`, in this order:

1. **Disk changed.** If `capacity` is known and differs from the new `capacity` by
   more than `FORECAST_CAPACITY_TOLERANCE` (1 GB), all points are cleared (a new
   disk, a restore to another Mac, a resized container). `capacity` is then set.
   `info!("forecast: disk capacity changed, history reset")`.
2. **Future points** (§3.2 rule 3) are removed; `info!` with the count.
3. **Retention.** Points with `day ≤ today − FORECAST_RETENTION_DAYS` (30) are
   removed, so at most the 30 calendar days `today − 29 … today` are kept.
4. **One point per day.** If the last point's day is today, nothing is appended.
   Otherwise `Point { day: today, unix: wall.unix, available }` is appended. This is
   the health model's "first sample of each local calendar day", with one
   precision: the first sample **that has a `DiskSample`** (SPEC-0004 keeps `disk`
   `None` until both disk reads succeeded once).

**Freshness of `available`.** SPEC-0004 reads `available` every 5 minutes and on
wake, and the sample is built after all jobs of a tick ran, so the first sample of
a day after wake carries the value read on wake. Only if that read failed does the
sample carry an older value (logged by the sampler). This is accepted: one stale
point in a 7–14 point fit, never a wrong day.

**JSON** (`to_json` / `from_json`, `serde` derives on private DTOs):

```json
{
  "version": 1,
  "capacity": 494332366848,
  "points": [
    { "day": "2026-12-20", "unix": 1797757200, "available": 14175838208 }
  ]
}
```

`from_json` returns `HistoryError::{Json, Version(u32), Day(String), Order}`: invalid
JSON, a `version` other than 1, a day that does not parse, or days not strictly
increasing / `unix` decreasing. It does not trim; the next `record` applies the
rules above. A file with more than 30 points is therefore accepted and trimmed.

### 3.4 Trend and projection (`trend.rs`)

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trend { pub slope_per_day: f64, pub points: usize }   // bytes per day

pub fn trend(points: &[Point], today: LocalDay) -> Option<Trend>;
pub fn project(trend: Trend, available_now: u64) -> Option<Forecast>;
```

`trend`:

1. **Window.** Points with `day ≥ today − (FORECAST_WINDOW_DAYS − 1)`, i.e. the 14
   calendar days ending today.
2. **Jump rule (cleanups).** Find the **last** index `i` in the window where
   `available[i] ≥ available[i−1] + FORECAST_JUMP_UP` (5 GB). If there is one, keep
   only the points from `i` on. A big deletion, an emptied Trash or a removed
   Docker image starts a new trend instead of turning a fast fill into a flat or
   rising line. Smaller rises (purgeable space macOS freed, a few GB of caches)
   stay in the fit. **Drops are kept**: space going away is what the forecast is
   for, even when it goes in one step (see the step example in AC-7 and §6).
3. **Minimum.** Fewer than `FORECAST_MIN_POINTS` (7) points left → `None`. Points
   are on distinct days, so 7 points span at least 6 days.
4. **Least squares** on `x = (unix − unix_last) / 86 400` (days, f64, rule 2 of §3.2)
   and `y = available` (bytes, f64): `slope = Σ(x−x̄)(y−ȳ) / Σ(x−x̄)²`. If the
   denominator is not `> 0` or the slope is not finite → `None`.

`project` (the health model's "projected days-to-10 GB"):

1. **Flat or rising.** `slope > −FORECAST_MIN_DECLINE_PER_DAY` (−100 MB/day) →
   `None`. The health model says "negative"; a minimum decline keeps noise in
   `available` (purgeable churn, snapshots) from producing a forecast on a disk
   that is not really filling. It only matters when `available` is already close
   to 10 GB (at −100 MB/day, 14 days ahead means < 11.4 GB).
2. **Already full.** `available_now ≤ FORECAST_TARGET_AVAILABLE` (10 GB) → `None`.
   Storage is already Critical and says "Disco cheio"; a forecast adds nothing.
   Between 10 and 15 GB storage can still be Critical through its exit
   hysteresis; `project` cannot see levels, so the engine drops the forecast
   whenever storage is Critical (§3.5, the Critical gate).
3. **Days** `d = (available_now − 10 GB) / (−slope)`, from the **current**
   `available`, not the fitted line's value today. The tooltip shows both numbers
   next to each other ("38 GB livres — enche em ~14 dias"), so they must agree,
   and a cleanup earlier today shows up at once.
4. **Horizon.** `d > FORECAST_HORIZON_DAYS` (14.0) → `None`.
5. **Rounding.** `days = clamp(round(d), 1, 14)` (`f64::round`, half away from
   zero). `decline_per_day = (−slope).round() as u64`.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forecast { pub days: u32, pub decline_per_day: u64 }   // 1..=14, bytes
```

Cost: at most 14 points, a few dozen float operations, once per step. The trend is
recomputed only when the history changed (§3.5).

### 3.5 `DiskForecaster` (`mod.rs`) and the engine

```rust
pub struct DiskForecaster { history: DiskHistory, trend: Option<Trend>, trend_day: Option<LocalDay> }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForecastStep { pub forecast: Option<Forecast>, pub history_changed: bool }

impl DiskForecaster {
    pub fn new(history: DiskHistory) -> Self;          // trend computed lazily
    pub fn history(&self) -> &DiskHistory;             // for saving
    /// One publisher tick. `disk` and `wall` come from the sample; no clock is read.
    pub fn observe(&mut self, disk: Option<&DiskSample>, wall: Option<WallTime>) -> ForecastStep;
}
```

`observe`:

- `disk` or `wall` is `None` → `ForecastStep { forecast: None, history_changed: false }`.
  No current `available` means no honest forecast.
- Otherwise `changed = history.record(wall, disk.capacity, disk.available)`. The
  trend is recomputed when `changed` or when `wall.day != trend_day` (the window
  moves at midnight even if no point was added). Then
  `forecast = trend.and_then(|t| project(t, disk.available))`.
- On recompute: `debug!("forecast: points={n} slope={x:.2}GB/day forecast={f:?}")`.

**Integration with SPEC-0007** (the contract this spec adds; SPEC-0007 must use
exactly these names):

- **Who holds what.** The forecaster lives in SPEC-0007 §3.10's `TrayPublisher`,
  next to the engine, not inside it. The engine stays free of history, files and
  local dates:

  ```rust
  pub struct TrayPublisher {
      app: AppHandle,
      engine: HealthEngine,
      forecaster: DiskForecaster,        // health::forecast
      history_path: Option<PathBuf>,     // None = persistence disabled (§3.6)
  }
  impl Publisher for TrayPublisher {
      fn publish(&mut self, state: &AppState) -> bool {
          let report = state.latest.as_ref().map(|s| {
              let wt = (s.wall != 0).then(|| forecast_io::local_day(s.wall)).flatten()  // §3.2
                  .map(|day| WallTime { unix: s.wall, day });                       // Option<WallTime>
              let fs = self.forecaster.observe(s.disk.as_ref(), wt);                 // observe
              if fs.history_changed {                                                // save
                  if let Some(p) = &self.history_path { forecast_io::save_logged(p, self.forecaster.history()); }
              }
              self.engine.step(s, state.processes.as_ref(), fs.forecast.as_ref(),    // step
                               Instant::now(), sampler::system::now_unix())
          });
          // unchanged from SPEC-0007 §3.10: store `report` in AppState.health,
          // then `render(&self.app, state, report.as_ref()).elevate_processes`
      }
  }
  ```

  The order is **observe → save → step → render**. `HealthEngine::new()` is
  unchanged. `RenderOutcome { level, elevate_processes }` is unchanged.
  `forecast_io::save_logged` is `save` plus the `error!` of §3.6.
- **The one input.** `HealthEngine::step(&mut self, sample: &Sample, processes:
  Option<&ProcessSnapshot>, forecast: Option<&Forecast>, now: Instant, wall: u64)
  -> HealthReport`. `Forecast` is this spec's type (`health::forecast::Forecast`,
  fields `days: u32`, `decline_per_day: u64`). Tests pass `None` or a literal
  `Forecast`, so the engine's tests need no history.
- **The Critical gate.** After the storage band machine (SPEC-0007 §3.4 step 4),
  the engine keeps the forecast only if `dims.storage.level != Critical`:
  `let forecast = forecast.copied().filter(|_| storage != StorageLevel::Critical);`. This
  covers the 10–15 GB hysteresis zone that `project` rule 2 cannot see, so the
  report never holds `DiskFull` ("Disco cheio") and a forecast at the same time.
  Because `DiskFull.by_real_free` implies storage Critical, the real-free disk
  line never meets a forecast either (§3.7).
- **Report.** `HealthReport.forecast: Option<Forecast>` holds the gated value, for
  the tooltip and, in M3, the panel. `HealthReport::forced(..)` copies it
  unchanged (storage stays real under `BREATHBAR_FORCE_LEVEL`).
- **Reason.** When the gated `forecast` is `Some`, the storage dimension adds a
  reason `ReasonKind::DiskForecast` (no payload) with **Info** severity,
  `dimension: Storage`, `value: Some(days as u64)`, no culprits,
  `temporary: false`, `by_real_free: false`. Its `since_wall` is the `wall` of the
  first step where the gated forecast became `Some`; it is kept while the forecast
  stays `Some`, even when `days` changes, and reset when it goes `None` (the
  engine holds one `Option<u64>` for it). The reason does **not** change the
  storage level (levels come only from the 25 GB / 10 GB / 5 GB bands and their
  hysteresis, as the health model says: the forecast only adds a reason, FR-43),
  so it never raises the verdict, never sets the disk badge, never sets
  `elevate_processes` (storage never elevates, SPEC-0006 §3.5), and has no
  notification event. Ranking follows SPEC-0007 §3.8: Info after Critical and
  Strained; among Info reasons, Storage before Thermal, CPU and Uptime. Under
  SPEC-0007 D8 `reasons` is empty while the verdict is `Ok`, so the reason shows
  only next to a real problem; the tooltip shows the forecast on its disk line
  anyway, from `report.forecast` (§3.7). The reason can never be the top reason
  (any verdict other than `Ok` has a Strained or Critical reason ranked first), so
  the tray's reason-line mapping gives it the fallback arm SPEC-0007 §3.10
  defines for every Info kind (`Warm`, `LowPower`, `LongUptime`, `DiskForecast`):
  no line 2. The tooltip shows the forecast only on its disk line (§3.7).

### 3.6 Persistence (`forecast_io.rs`, `lib.rs`)

**Decision: a small JSON file with `std::fs`, not `tauri-plugin-store`.**

- It is **data, not a setting**. The store plugin arrives with the settings window
  (SPEC-0013, M3), and the notification cooldowns join it in SPEC-0015. Keeping the
  history out of the settings file means a corrupt or reset history never touches
  settings, and each file has its own version.
- **No new dependency in M2** (AGENTS.md: every dependency needs a reason). The
  plugin would be added a milestone early only to hold 30 numbers, together with a
  JS-side permission surface the history does not need: nothing in the WebView
  reads it.
- **Testable.** `to_json` / `from_json` are pure (in `health/forecast/`); the file
  part is ~60 lines in `forecast_io.rs`.

Path: `app.path().app_data_dir()?.join("disk-history.json")`, which is
`~/Library/Application Support/io.github.guilhermeeng99.breathbar/disk-history.json`
(tauri 2.13.1 `src/path/desktop.rs:251`: `data_dir()` joined with the bundle
identifier). In debug builds only, `BREATHBAR_DISK_HISTORY=<path>` replaces it
(AC-14).

```rust
pub fn load(path: &Path) -> Result<DiskHistory, LoadError>;   // NotFound → Ok(empty)
pub fn save(path: &Path, history: &DiskHistory) -> std::io::Result<()>;
pub fn save_logged(path: &Path, history: &DiskHistory);          // save + error! on failure
```

- **Load** in `setup`, just before step 7 of SPEC-0006 §3.7's setup order
  (`sampler::spawn`, last). `setup` resolves `history_path: Option<PathBuf>`,
  loads the history and builds `TrayPublisher { app, engine: HealthEngine::new(),
  forecaster: DiskForecaster::new(history), history_path }`, which moves to the
  sampler thread. A missing file is an empty history. A file that fails `from_json` is renamed to `disk-history.bad.json`
  (replacing an older one) and an empty history is used, with
  `error!("forecast: history unreadable ({e}), moved aside")`. An I/O error other
  than `NotFound` (permissions) logs `error!`, uses an empty history and sets
  `history_path = None`, which disables saving for this run (documented degradation; the forecast then needs 7 days of
  uptime in one run).
- **Save** in `TrayPublisher::publish`, after an `observe` whose `ForecastStep`
  has `history_changed` and before `engine.step` (§3.5), when `history_path` is
  `Some` (at most a few times a day: normally once, at the first sample of the
  day). `create_dir_all` on the
  parent, write `disk-history.json.tmp`, `sync_all`, `rename` over the real file.
  A crash mid-write leaves the old file intact. On error: `error!` once per failure,
  no retry loop; the next change tries again. Losing one day's point is harmless.
- `app_data_dir()` failing (no home directory) logs `error!` and runs without
  persistence (`history_path = None`), like the case above.
- Debug builds only (SPEC-0012 §3.10): with `BREATHBAR_FAKE_DISK` active and no
  `BREATHBAR_DISK_HISTORY`, `history_path = None` too (empty history, nothing
  loaded or saved), so fake points never reach the real file.
- **Thread.** Saving runs on the sampler thread at utility QoS. The file is under
  2 KB; one write a day does not affect NFR-1.

### 3.7 Tooltip and reason text

The tooltip's disk line (SPEC-0006 §3.6, line 3) gets a forecast form when
`report.forecast` is `Some` **and** the line is the normal `available` form. It
reaches the view through SPEC-0007 §3.10's `tray_view(sample, report, mode,
locale, catalog)`, which already takes the report; no separate parameter is
added. The real-free form ("realmente livres") never gets the suffix: the
forecast is about `available`, and mixing the two numbers in one line would
confuse. With the Critical gate (§3.5) the two cannot meet anyway, since the
real-free form needs storage Critical; the view still checks both, so a forced
or hand-built report cannot mix them.

| Key | pt-BR | en |
| --- | --- | --- |
| `tray.tooltip.diskForecast` | `Disco: {free} livres — enche em ~{days} dias` | `Disk: {free} free — full in ~{days} days` |
| `tray.tooltip.diskForecastOne` | `Disco: {free} livres — enche em ~1 dia` | `Disk: {free} free — full in ~1 day` |

- `{days}` is the plain integer (1–14; no separator needed). `days == 1` uses the
  `One` key; the catalog has no plural rules (SPEC-0006 §3.1).
- The forecast shows at `Ok`, `Strained` and `Critical` verdicts ("Disco: 60 GB
  livres — enche em ~10 dias" when OK), because the tooltip's disk line is always
  shown, but never while **storage** is Critical (the gate, §3.5). This makes the
  OK tooltip 3 lines with a longer line 3; still ≤ 4 lines (FR-5).
- Exactly these two keys, `tray.tooltip.diskForecast` and
  `tray.tooltip.diskForecastOne`, join `tray::view::KEYS` (SPEC-0006 AC-1).
- **No reason-sentence key in M2's catalogs.** The `DiskForecast` reason never
  reaches tooltip line 2 (§3.5). The panel's reason sentences use the `reason.*`
  prefix family, which is **owned by SPEC-0010** (M3). This spec names its two
  keys in that family, `reason.storage.forecast` ("No ritmo atual, o disco enche
  em ~{days} dias" / "At this pace, the disk will be full in ~{days} days") and
  `reason.storage.forecastOne` (the `~1 dia` / `~1 day` form), and SPEC-0010
  adopts them; they are added to the catalogs with SPEC-0010, not here (§6).

### 3.8 Thresholds

Added to `health::thresholds` (AGENTS.md: thresholds live only there):

```rust
pub const FORECAST_TARGET_AVAILABLE: u64 = STORAGE_CRITICAL_AVAILABLE; // 10 GB
pub const FORECAST_RETENTION_DAYS: i32 = 30;
pub const FORECAST_WINDOW_DAYS: i32 = 14;
pub const FORECAST_MIN_POINTS: usize = 7;
pub const FORECAST_HORIZON_DAYS: f64 = 14.0;
pub const FORECAST_MIN_DECLINE_PER_DAY: u64 = 100_000_000;    // 100 MB/day
pub const FORECAST_JUMP_UP: u64 = 5_000_000_000;              // 5 GB
pub const FORECAST_CAPACITY_TOLERANCE: u64 = 1_000_000_000;   // 1 GB
```

The last three are new; the health model gets them in the same PR (Docs to update).

### 3.9 Privacy (NFR-4, ADR-0005)

- The file holds only dates, unix times, free-space byte counts and the disk's
  capacity. No paths, names or app data. It never leaves the Mac: no network call
  exists or is added, and nothing in the WebView can read it (no command exposes
  it in M2).
- Logs: point values only at `debug!`; resets at `info!` without numbers.
- Removing `disk-history.json` resets the forecast. SPEC-0023 (install guide)
  lists this folder in its uninstall section (Docs to update).

## 4. Acceptance criteria

- [x] AC-1: `LocalDay` maps 1970-01-01 → 0, 2000-02-29 → 11 016,
      2026-12-20 → 20 807, 2100-03-01 → 47 541; round-trips every day from
      1900-01-01 to 2200-12-31 through `ymd`/`from_ymd` and `format`/`parse`;
      `from_ymd` rejects 2100-02-29, month 13 and day 0; `parse` rejects
      `2026-1-5`, `2026-12-20T00:00` and empty strings.
- [x] AC-2: `forecast_io::local_day` follows local time. A test runs the test binary again
      (`std::env::current_exe()`, `--exact --ignored` on a child test) with
      `TZ=America/New_York`; the child asserts 1 772 953 199 and 1 772 953 200 →
      2026-03-08 (DST start), 1 773 028 799 → 2026-03-08 and 1 773 028 800 →
      2026-03-09 (local midnight after a 23-hour day). A second test compares
      `local_day(now)` with `/bin/date +%Y-%m-%d` (retried once if the two reads
      straddle midnight).
- [x] AC-3: `record` stores one point per local day: many samples on day D → one
      point with the first sample's `unix` and `available`; the first sample of
      D+1 appends; an `observe` with `disk: None` or `wall: None` records nothing
      and returns no forecast; the next sample with a disk on that day records.
- [x] AC-4: Retention and gaps: after recording days D … D+40 (with gaps), only
      days `> today − 30` remain; missing days stay missing (no point is invented);
      `history_changed` is true only on steps that appended or removed a point.
- [x] AC-5: Clock changes: with points up to D+5, a step at day D+2 removes D+3…D+5
      and appends D+2 (if absent); a point whose `unix` is after the step's `unix`
      is removed even on the same day; a jump forward to D+20 appends D+20 and
      keeps the in-retention points.
- [x] AC-6: A capacity differing by more than 1 GB clears the history before
      recording; a difference of ≤ 1 GB keeps it.
- [x] AC-7: Trend vectors (`trend` + `project`; GB = 10⁹ B; one point per day at
      the same hour unless stated):
      (a) 38, 36, …, 26 GB on 7 days, current 26 GB → slope −2 GB/day, `days` 8;
      (b) 8 points at hours 9, 23, 8, 14, 7, 22, 10, 9 lying on 40 − 1.5·t GB →
      slope −1.5 GB/day (relative error < 10⁻⁹);
      (c) 30, 28, 26, 66, 64, 62, 60, 58, 56, 54 GB on 10 days → the jump at 66
      restarts the fit: 7 points, slope −2 GB/day, current 54 → `days` 22 → `None`
      (beyond 14), and with current 36 GB → `days` 13;
      (d) 14 days at 60 GB then 40 GB (7 + 7) → slope ≈ −2.154 GB/day,
      current 40 GB → d ≈ 13.93 → `days` 14 (documents that drops are kept);
      (e) slope −50 MB/day → `None`; rising → `None`;
      (f) 6 points in the window (a 7th older than 14 days) → `None`.
- [x] AC-8: Projection boundaries: d = 13.9 → `days` 14; d = 14.1 → `None`;
      d = 0.3 → `days` 1; `available_now` = 10 GB exactly → `None`;
      `decline_per_day` equals the rounded slope magnitude.
- [x] AC-9: JSON: `to_json` → `from_json` round-trips; `from_json` returns
      `Version` for `"version": 2`, `Day` for `"2026-13-01"`, `Order` for repeated
      or decreasing days, `Json` for truncated input; a 35-point valid file loads
      and the next `record` trims it to ≤ 30.
- [x] AC-10: File (`forecast_io::tests`, in a temp dir under `std::env::temp_dir()`):
      `load` of a missing file → empty; `save` then `load` → equal; `save` leaves no
      `.tmp` file; `load` of a corrupt file → error, and the setup helper moves it
      to `disk-history.bad.json` and returns an empty history.
- [x] AC-11: `DiskForecaster` over a synthetic 20-day stream with 100 steps per day
      saves (has `history_changed`) exactly once per day, recomputes the trend once
      per day, and its forecast equals `project(trend(...))` on every step.
- [x] AC-12: Engine (SPEC-0007 tests, `step(sample, processes, forecast, now,
      wall)` with `None` or `Some(&literal Forecast)`): (a) with a verdict other than `Ok`, a forecast adds a
      `DiskForecast` reason with Info severity, `dimension` Storage and
      `value == Some(days)`; storage level, verdict, disk badge and
      `elevate_processes` are identical with `Some` and `None`; it ranks after
      any Strained/Critical reason; (b) at verdict `Ok` `reasons` stays empty
      (D8) but `report.forecast` is `Some`; (c) `since_wall` is the `wall` of the
      first step with a forecast, unchanged when `days` goes 8 → 7, and set anew
      after a step with `None`; (d) storage Critical by hysteresis (real free
      8 GB throughout; available 9 GB, then 12 GB with a forecast of 2 days) →
      `report.forecast` is `None` and there is no `DiskForecast` reason, while
      `DiskFull` stays; at 16 GB (storage exits to Low, SPEC-0007 §3.5) the
      forecast is back; (e) `forced(Critical)` keeps
      `report.forecast`.
- [x] AC-13: Tooltip (`tray::view` tests, pt-BR and en): forecast 8 → "Disco: 38 GB
      livres — enche em ~8 dias" / "Disk: 38 GB free — full in ~8 days"; forecast 1
      → the `One` form; OK level with forecast shows it; the real-free line never
      has a suffix, even with a hand-built report that has both; a report from
      the engine with storage Critical at 12 GB (real free 8 GB) and a falling
      trend shows the available line "Disco: 12 GB livres" with no suffix (real
      free ≥ 7 GB, SPEC-0007 §3.5), and the real-free line once real free drops
      to 6 GB; no forecast → SPEC-0006's line unchanged.
      The two `tray.tooltip.diskForecast*` keys exist in both catalogs and in
      `tray::view::KEYS`.
- [x] AC-14: Manual (debug build): a throw-away scratchpad script reads this
      Mac's `capacity` and `available` (`df -k /`, × 1024) and writes a fixture
      with that `capacity` (so `record` rule 1 keeps it) and 9 daily points that
      end yesterday at `available + 1 GB` and rise by 1 GB per day going back
      (i.e. a 1 GB/day decline). With `BREATHBAR_DISK_HISTORY` pointing at it,
      the debug log has a `forecast:` line whose `forecast` equals
      `project(trend(fixture + today))` for the `available` the app read, and
      the tooltip shows that `days` (or no suffix if the result is `None`, e.g.
      `available ≤ 10 GB` or beyond 14 days; storage Critical also hides it).
      After the run the fixture has today's point appended; the default file
      appears in the app data folder after a normal run and contains only the
      fields in §3.3.
- [x] AC-15: The constants in §3.8 match the health model (a test asserts the
      values); `Cargo.toml` has no new dependency; no file in `health/forecast/`,
      and not `forecast_io.rs`, exceeds 400 lines; SPEC-0007 AC-19's purity grep
      (no `libc`, `std::fs`, `SystemTime` under `health/`) passes with this
      spec's code in.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | `health::forecast::tests::local_day_*` | yes |
| AC-2 | `forecast_io::tests::{dst_new_york, matches_date_command}` | yes (macOS CI) |
| AC-3–AC-6 | `health::forecast::tests::record_*` (tables of `(wall, capacity, available)` → points) | yes |
| AC-7, AC-8 | `health::forecast::tests::trend_*`, `project_*` (tables) | yes |
| AC-9 | `health::forecast::tests::json_*` | yes |
| AC-10 | `forecast_io::tests` (file cases) | yes |
| AC-11 | `health::forecast::tests::forecaster_stream` | yes |
| AC-12 | `health::engine` tests (SPEC-0007 suite), `health::forced` tests | yes |
| AC-13 | `tray::view::tests::tooltip_forecast_*`; SPEC-0006 AC-1 key test | yes |
| AC-14 | manual, §7 commands | no |
| AC-15 | `health::thresholds::tests`; review of `Cargo.toml` diff; `wc -l`; SPEC-0007 AC-19 grep | partly |

## 6. Risks and open questions

- **Health-model ambiguities, resolved here** (each goes into health-model.md §4,
  Docs to update):
  1. "First sample of each day" = the first sample **with a `DiskSample`**.
  2. "At least 7 samples" = at least 7 points **inside the 14-day window, after the
     jump rule**, not 7 points ever.
  3. "Last 14 days" = the 14 local calendar days ending today; "keep 30 days" =
     30 calendar days, not 30 points.
  4. "Projected days-to-10 GB" is computed from the **current** `available` and the
     fitted slope, so the tooltip's two numbers agree.
  5. "Hidden when flat" = decline smaller than 100 MB/day (new constant).
  6. Rises of ≥ 5 GB between consecutive points restart the trend (new constant);
     drops are kept.
  7. A disk capacity change (> 1 GB) resets the history (new constant).
  8. The forecast reason is **Info**: no level change, no badge, no process
     elevation, no notification (FR-43 is reason text only). Hidden when
     `available ≤ 10 GB` **and** whenever the storage dimension is Critical,
     whatever `available` is (the 10–15 GB exit hysteresis); this also keeps it
     off the real-free disk line, which needs storage Critical.
  9. `~N` rounds to the nearest day, at least 1.
  10. The model's `wall: DateTime<Local>` becomes the engine's `wall: u64` (unix
      seconds, SPEC-0007 D12) plus, for the forecast only, `Option<WallTime>`
      (`WallTime { unix, day }`, `None` when the local date is unknown) built by
      the publisher; the engine gets `forecast: Option<&Forecast>`.
- **Roadmap Q7 (short-window storage rule): no for M2.** The daily forecast and
  the 25 / 10 / 5 GB bands are the only storage rules in M2. A sudden fill (a
  Docker pull, an Xcode build) already reaches Low or Critical through the bands
  within one 5-minute disk read; a separate "dropped > 10 GB in 60 min" rule would
  add a second threshold set to tune before any real-use data exists. Revisit
  with M2 real-use logs (`forecast:` debug lines and storage level changes). This
  spec owns the answer; SPEC-0007 §2 says "answered by SPEC-0008: no
  short-window storage rule in M2", and the roadmap moves Q7 to Resolved (Docs to
  update).
- **A single big drop can produce a forecast** (AC-7 d): 20 GB gone in one day on a
  disk with 40 GB left gives "~14 days". That is a true statement about the recent
  pace, but it may overstate a one-off (a Docker pull, a macOS update download that
  is later removed; a later rise ≥ 5 GB resets it). Accepted for M2; tuning input.
  A robust estimator (Theil–Sen) was considered and rejected: the health model asks
  for least squares, and with a 7+7 step the median pairwise slope is negative too.
- **Purgeable space.** `available` includes purgeable space that macOS manages on
  its own, so it can move by several GB without user action. The 100 MB/day floor
  and the 7-point minimum dampen this; real-use measurements may move the constants.
- **Time-zone change while running.** It is not verified whether macOS's
  `localtime_r` notices a system time-zone change without a relaunch (Apple's Libc
  re-reads it through `tzset`; not tested, it needs an admin change). Worst case,
  the day boundary is off by the zone difference until relaunch: one point taken a
  few hours early or late. Harmless for a daily fit.
- **Stale value on a failed wake read** (§3.3). Accepted.
- **A forecast needs ≥ 7 days of use.** Nothing shows during the first week, nor
  for about a week after a big cleanup. Intended: no history, no forecast.
- **SPEC-0007 contract** (the names SPEC-0007 must use exactly):
  - `HealthEngine::step(&mut self, sample: &Sample, processes:
    Option<&ProcessSnapshot>, forecast: Option<&Forecast>, now: Instant, wall:
    u64) -> HealthReport`; `new()` unchanged; the engine never sees `WallTime`,
    `LocalDay` or `DiskHistory`.
  - `Forecast { days: u32, decline_per_day: u64 }`.
  - `HealthReport.forecast: Option<Forecast>`, gated on storage ≠ Critical;
    `HealthReport::forced()` copies it unchanged.
  - `ReasonKind::DiskForecast` (unit variant), Info, Storage, `value =
    Some(days)`, `since_wall` as in §3.5; listed with the Info kinds in
    SPEC-0007 §3.5 and §3.8, and in its tray reason-line fallback arm (§3.10).
  - `TrayPublisher { app, engine, forecaster: DiskForecaster, history_path:
    Option<PathBuf> }`; `publish` = observe → save if changed → `step` →
    render, as in §3.5; `setup` loads the history before `sampler::spawn`.
  - Purity: the clock and file I/O are in `src-tauri/src/forecast_io.rs`, not
    under `health/`; SPEC-0007 AC-19 has no exclusion for them.
  - SPEC-0007 §2: Q7 answered here (no for M2).
  The earlier draft's `HealthEngine::new(DiskHistory)`,
  `HealthReport.disk_history_changed`, `HealthEngine::disk_history()` and the
  `WallTime` engine argument are withdrawn. SPEC-0007 was aligned to these names
  on 2026-12-20 (§9).
- **Order with SPEC-0007.** The pure types and history/forecaster
  (`health/forecast/`, §3.2–§3.5) are implemented first or in the same PR as
  SPEC-0007, which takes `Option<&Forecast>` and holds the `DiskForecaster` in its
  publisher. **Recommended: one implementation PR for SPEC-0007 + SPEC-0008**,
  since the two are coupled (signature, Critical gate, reason, publisher,
  tooltip); `forecast_io.rs`, the tooltip suffix and AC-14 go in the same PR.
- **Catalog keys for panel reasons.** The `reason.*` prefix family is owned by
  SPEC-0010 (M3). This spec's `reason.storage.forecast` and
  `reason.storage.forecastOne` (§3.7) are adopted there; M2 adds only the two
  `tray.tooltip.diskForecast*` keys.
- **Independent review (2026-12-20).** Findings #0–#3 and #5–#8 applied (§9).
  #4 (AC-11 "recomputes once per day" not observable) was refuted: the tests
  module is a child of `health::forecast` and can read `trend_day`; AC-11 is
  unchanged. No finding was left uncertain.
- **Evidence for the APIs cited** (2026-12-20, crate sources in
  `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f`, versions from
  `Cargo.lock`): libc 0.2.192 `localtime_r` (`src/unix/mod.rs:1575`) and
  `tm_gmtoff` (`src/unix/bsd/apple/mod.rs:299`); tauri 2.13.1
  `PathResolver::app_data_dir` (`src/path/desktop.rs:251`); the scratchpad
  experiment in §3.2; time 0.3.55's local offset also uses `localtime_r`.
  `tauri-plugin-store` is not in the registry cache or the
  lockfile, consistent with SPEC-0001 deferring it to M3.

**Docs to update** (in this spec's implementation PR):
- `docs/product/health-model.md` §4 *Forecast*: the ten resolutions above and the
  three new constants; *Test strategy*: the signature
  `HealthEngine::step(&mut self, sample: &Sample, processes:
  Option<&ProcessSnapshot>, forecast: Option<&Forecast>, now: Instant, wall: u64)`,
  where `wall` is unix seconds, and the daily forecast sample uses the publisher's
  `Option<WallTime>` (`None` when the local date is unknown; resolution 10).
- `docs/roadmap.md` M2: "daily samples in the store" → "daily samples in a local
  JSON file"; Q7 moves from Open questions to Resolved ("No for M2: daily
  forecast and bands only; revisit with real-use data", SPEC-0008).
- `docs/architecture/overview.md`: `health/forecast/` (pure) and
  `forecast_io.rs` (clock and file I/O, outside the pure `health/`) in the layout;
  Plugins row: the store holds settings (M3) only.
- `docs/product/ux-spec.md` §2: the forecast suffix also in the OK tooltip; the
  singular form.
- SPEC-0006 §3.6 "No forecast suffix … until SPEC-0008" → points here.
- SPEC-0023 (when written): uninstall removes the app data folder.

## 7. Verification

Agent run, 2026-12-20, on the owner's Mac (time zone GMT, so local midnight is
00:00 UTC).

| AC | Result |
| --- | --- |
| AC-1 | Pass. `health::forecast::tests::local_day_*` (known values, every day 1900-01-01…2200-12-31 round-tripped, invalid dates and strings rejected) |
| AC-2 | Pass. `forecast_io::tests::dst_new_york` re-runs the test binary with `TZ=America/New_York` on the ignored child `dst_child` (all four instants as specified); `matches_date_command` agrees with `/bin/date` |
| AC-3 … AC-6 | Pass. `record_one_point_per_day`, `record_retention_and_gaps`, `record_clock_changes`, `record_capacity_change` |
| AC-7, AC-8 | Pass. `trend_vectors` (a)–(f): (a) −2 GB/day, 8 days; (b) relative error < 10⁻⁹; (c) 7 points after the jump, `None` at 54 GB, 13 days at 36 GB; (d) −2.154 GB/day, 14 days; (e) and (f) `None`. `projection_boundaries` |
| AC-9 | Pass. `json_round_trip_and_errors` |
| AC-10 | Pass. `forecast_io::tests::file_cases` (also: a directory in the file's place is an I/O error and disables saving) |
| AC-11 | Pass. `forecaster_stream`: 20 days × 100 steps, exactly one save and one trend recompute per day, forecast equal to `project(trend(..))` on every step |
| AC-12 | Pass. `health::tests::report::{forecast_reason_is_info_only, forecast_since_and_critical_gate}` (a)–(e) |
| AC-13 | Pass. `tray::view::tests::health_reasons::{tooltip_forecast_suffix, tooltip_forecast_hidden_while_storage_critical}`; both keys in both catalogs and in `KEYS`. The engine-made report at 12 GB with storage Critical shows no suffix; with real free 8 GB its disk line is the available form ("Disco: 12 GB livres"), and with real free 6 GB the real-free form (SPEC-0007 §3.5 as changed by the code review fixes) |
| AC-14 | Pass. Fixture from `df -k /` (capacity 494 332 366 848 B, available 11 775 975 424 B): 9 daily points 2026-12-11…2026-12-19 at 09:00, from available + 9 GB down to available + 1 GB, written by a throw-away scratchpad script. Debug app with `open -n --env BREATHBAR_DISK_HISTORY=<fixture>` (16:21:41): `forecast: history path overridden`, `history loaded (9 points)`, the app read `available=12.6GB`, `forecast: points=10 slope=-0.93GB/day forecast=Some(Forecast { days: 3, decline_per_day: 934298831 })`; an independent Python least-squares over the saved file gives the same slope (−934 298 831 B/day) and d = 2.83 → 3. `tray: apply … tooltip="…Disk: 12 GB free — full in ~3 days…"`. The fixture gained today's point (2026-12-20, 12 643 278 848 B). After a normal run (15:48), `~/Library/Application Support/io.github.guilhermeeng99.breathbar/disk-history.json` existed with only `version`, `capacity` and one `points` entry (`day`, `unix`, `available`) |
| AC-15 | Pass. `thresholds::tests::values_match_the_health_model`; no new dependency (`Cargo.lock` unchanged); largest files `forecast/tests.rs` 323, `forecast_io.rs` 136, `forecast/history.rs` 165 lines; SPEC-0007 AC-19's purity grep matches nothing |

## 8. Implementation log

- **Done:** `health/forecast/{mod,day,history,trend,tests}.rs`,
  `forecast_io.rs` (+ `forecast_io_tests.rs`), the forecast constants, the
  publisher's observe → save → step order, `setup` loading the history before
  `sampler::spawn`, the tooltip suffix and its two keys.
- **Deviations:**
  1. `forecast_io` also has `open(path) -> (DiskHistory, Option<PathBuf>)` (the
     §3.6 setup helper: load, move a corrupt file aside, disable saving on an I/O
     error) and `history_path(app_data_dir)` (the `BREATHBAR_DISK_HISTORY`
     override, debug builds only). Its tests are in `forecast_io_tests.rs`
     (module path `forecast_io::tests`).
  2. `DiskHistory::record` sets an unknown capacity without reporting a change on
     its own; the first appended point saves it.
  3. A successful save logs `forecast: history saved (N points)` at `debug`.
- **Problems → solutions:** see SPEC-0007 §8 (the 10–15 GB real-free wording).
- **Code review fixes (2026-12-20):**
  1. `forecast_io::load` used `fs::read_to_string`, so a history file whose
     bytes are not UTF-8 failed as `io::ErrorKind::InvalidData` →
     `LoadError::Io`: the file was never moved aside and saving was disabled on
     every launch. `load` now reads bytes with `fs::read` and maps a UTF-8
     failure to `HistoryError::Json` (`LoadError::History`), so §3.6's
     move-aside path applies and saving stays on. Test: `file_cases` writes
     `[0xff, 0xfe, 0x00]` and expects `open` → `Some(path)` and
     `disk-history.bad.json`.
  2. AC-13: SPEC-0007 §3.5's `by_real_free` now needs real free < 7 GB, so
     the engine-made 12 GB Critical report (real free 8 GB) shows the available
     line; the test also checks real free 6 GB → the real-free line.
- **Follow-ups:** tune the constants with real-use `forecast:` debug lines; Q7
  (short-window storage rule) is answered "no for M2" in the roadmap.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M2 planning. Decisions: JSON file via `std::fs` instead of `tauri-plugin-store` (data, not settings; no dependency before M3); `localtime_r` instead of `chrono`/`time`; fit on unix-second x axis; jump-up reset at 5 GB; 100 MB/day flat floor; projection from current `available`; Info-severity reason |
| 2026-12-20 | Revised after independent review | The forecaster moves to `TrayPublisher` (with `history_path: Option<PathBuf>`, None = no saving); the engine gets one input, `step(..., wall: u64, forecast: Option<Forecast>)`, and `new()`, `wall: u64` stay as SPEC-0007 has them; `WallTime` is the forecaster's only (#0, #2). Critical gate: no forecast or reason while storage is Critical, covering the 10–15 GB hysteresis (#1). AC-14 fixture uses this Mac's capacity and today's `available`, expected days checked against the `forecast:` log (#3). Only the two tooltip keys join `KEYS`; the panel reason sentence moves to SPEC-0010; no `reason.*` prefix (#5). `DiskForecast` reason's `since_wall`, `value` and fields defined (#6). §7 commands run from the root with subshells (#7). Roadmap Q7 answered: no for M2 (#8). New AC-12 cases. Rules longer than `EXIT_HOLD` (orchestrator decision on D7) do not apply to this spec | Independent review findings #0–#3, #5–#8 (#4 refuted) and the M2 cross-spec decisions |
| 2026-12-20 | Cross-spec alignment (SPEC-0007/0008) | Binding cross-spec decisions. `step(&mut self, sample, processes, forecast: Option<&Forecast>, now: Instant, wall: u64)` (argument order and borrow; the gate uses `.copied()`). `Option<WallTime>` wherever the local date may be unknown (§3.2 decision text, §6 resolution 10, health-model doc edit). Purity: `clock.rs` and `file.rs` leave `health/forecast/` for one impure `src-tauri/src/forecast_io.rs` (split into `forecast_io/{clock.rs,file.rs}` past ~400 lines); AC-2/AC-10/AC-15 and §5/§7 paths follow. Order: pure types and history/forecaster first or with SPEC-0007; one PR for both recommended (header, §6). Publisher order observe → save → step → render, history loaded before `sampler::spawn`; Info reason-line fallback defined in SPEC-0007 §3.10. Q7 wording matches SPEC-0007 §2. `reason.*` prefix owned by SPEC-0010; `reason.storage.forecast` / `reason.storage.forecastOne` named here and adopted there (§3.7, §6) |
| 2026-12-20 | Implementation deviations (§8): `forecast_io::{open, history_path}` helpers, tests in `forecast_io_tests.rs`; capacity set silently on first record; debug save line | Implementation (one PR with SPEC-0007) |
| 2026-12-20 | Code review fixes | A non-UTF-8 history file is corrupt content (moved aside, saving on), not an I/O error (§3.6). AC-13 expectation follows SPEC-0007 §3.5's new `by_real_free` rule (real free < 7 GB): Critical at 12 GB with real free 8 GB shows "Disco: 12 GB livres". See §8 |
| 2026-12-20 | Changed by SPEC-0012 | §3.6: a third reason for `history_path = None` in debug builds: the `BREATHBAR_FAKE_DISK` override without an explicit `BREATHBAR_DISK_HISTORY` (`sampler::disk::history_path_for`, called only in the `cfg(debug_assertions)` block of `lib.rs`) |
