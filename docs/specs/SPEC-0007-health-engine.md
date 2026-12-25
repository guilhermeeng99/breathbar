# SPEC-0007: Health engine

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending: AC-24 or D13 acceptance; AC-23 optional, run or skip with a reason) |
| Milestone | M2 |
| Requirements | FR-2, FR-4, FR-5 (now driven by the engine), FR-13 (data for the reasons), NFR-1, NFR-7; health-model sections 1–3 and 5, smoothing and hysteresis, reason ranking, transient causes, system bucket. Section 4's forecast is SPEC-0008 |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0004](../architecture/decisions/0004-memory-pressure-and-footprint.md), [ADR-0006](../architecture/decisions/0006-storage-thresholds.md) |
| Depends on | SPEC-0004 (`Sample`, worker, observers), SPEC-0005 (`ProcessSnapshot`), SPEC-0006 (`Level`, `health::thresholds`, `tray::render`, `RenderOutcome`, `TrayPublisher`, `BREATHBAR_FORCE_LEVEL`). Implemented **after** all three are merged. SPEC-0008's pure types and history/forecaster (`Forecast`, `WallTime`, `LocalDay`, `DiskHistory`, `DiskForecaster`; its §3.2–§3.5, `health/forecast/`) land **first or in the same PR**, because `step` takes `Forecast` and the publisher holds the forecaster (§3.4, §3.10). **Recommended: one implementation PR for SPEC-0007 + SPEC-0008**, since the two are coupled (§6). Followed by SPEC-0010 (panel reasons) and SPEC-0015 (notifications) |
| Branch / PR | `spec/0007-0008-health-engine-and-forecast` (one PR with SPEC-0008) / #20 |
| Created / Done | 2026-12-20 / — |

## 1. Summary

The [health model](../product/health-model.md) becomes code. A pure Rust module,
`health`, takes the stream of samples and process snapshots and returns a
`HealthReport { verdict, since, dims, reasons, cpu_hot_apps, forecast }` (§3.4;
`forecast` carries SPEC-0008's gated forecast). It applies the model's rules
over time windows (memory pressure held for 60 s, swap-outs over 120 s, swap
growth over 600 s, CPU busy for 2 min, a background app at ≥ 90% of a core for
5 min), holds a worse level until its condition has been clear for 3 minutes,
ranks the reasons, names the apps behind them (including a "macOS (system)"
bucket), and tags known temporary system work, such as Spotlight indexing.

The engine reads no clock and calls no macOS API. Time comes in as arguments and
as the sample's own times, so
every rule is checked with table-driven tests over synthetic streams. The tray
stops using SPEC-0006's provisional level and draws from the report.
`RenderOutcome { level, elevate_processes }` stays as it is, and storage alone
still never speeds up the process refresh. Nothing new is shown in the panel
(M3), and no notification is sent (SPEC-0015, M4). The report does carry the
state the notification policy will need.

## 2. Scope

**In scope**
- `src-tauri/src/health/`: report types, the `HealthEngine`, windows, rules,
  hysteresis, ranking, the transient-cause dictionary, culprits and the system
  bucket, plus their tests.
- `health::thresholds`: every number in this spec (§3.2).
- Small additions to the shared contracts (§3.9):
  - `Sample.epoch` (wake detection) and `Sample.front_pids` (frontmost apps);
  - a frontmost-app observer;
  - `ProcessSnapshot.logical_cpus` and `ProcessSnapshot.present_system`;
  - `AppState.health`.
- Tray integration (§3.10). `tray/provisional.rs` is deleted, `tray_view` reads
  the report, and new tooltip lines are added for the CPU reasons and the
  transient labels.
- Log lines for transitions (§3.11), the cost budget (§3.12), and the M2 manual
  stress test (§3.13, AC-22 to AC-24).

**Out of scope**
- Disk forecast, its daily samples and their file (SPEC-0008). §3.4, §3.5 and
  §3.10 declare the engine and publisher side of its contract (signature, Critical
  gate, Info reason, `TrayPublisher` fields).
- The panel's reason sentences, "since N min", the top-apps list and the IPC DTO
  (SPEC-0010/0011, M3). The engine exposes kinds and parameters, not sentences,
  except the tray lines in §3.10.
- Notification delivery, cooldowns, the daily cap and muting (SPEC-0015, M4).
- Roadmap Q7 (a short-window storage rule): answered by SPEC-0008: no
  short-window storage rule in M2.
- User-tunable thresholds (P2).

## 3. Design

### 3.1 Module layout

```text
src-tauri/src/health/
├── mod.rs          # Level (SPEC-0006), StorageLevel, Dimension, Severity, report types, re-exports
├── thresholds.rs   # every constant (§3.2)
├── engine.rs       # HealthEngine::step: the orchestration (§3.4)
├── window.rs       # Sustained streaks, MemRing (§3.3)
├── rules.rs        # per-dimension conditions + RuleState hysteresis + storage bands (§3.5, §3.6)
├── causes.rs       # transient dictionary, culprits, system bucket (§3.7)
├── rank.rs         # ordering, truncation (§3.8)
├── forced.rs       # HealthReport::forced for BREATHBAR_FORCE_LEVEL (§3.10)
├── forecast/       # SPEC-0008, pure (Forecast, DiskForecaster, WallTime, …); not part of this spec
└── tests/          # mod.rs (StreamBuilder), memory.rs, cpu.rs, thermal_storage.rs,
                    # hysteresis.rs, causes_rank.rs, report.rs, live.rs (AC-14)
```

The module stays **pure**, with one path-based exception. It uses only `std`,
`crate::sampler::{Sample, …}` (plain data), `crate::processes::{ProcessSnapshot,
AppUsage}`, the pure `processes::hosts::is_host`, and SPEC-0008's pure
`health::forecast` types. No `objc2`, `libc`, `tauri`, `std::fs`, `Instant::now()`
or `SystemTime` appears under `health/`, except in `health/tests/`: the
`StreamBuilder` needs one `Instant::now()` as its base (std has no other way to
make an `Instant`), and the AC-14 live test takes a real snapshot.

SPEC-0008's impure parts (the local date via `libc::localtime_r` and the history
file I/O) live **outside** `health/`, in `src-tauri/src/forecast_io.rs`. The
engine never calls them; the publisher calls them (§3.10).

AC-19 checks this with a `grep` whose only exclusion is `tests/`, a path, not
code regions.

### 3.2 Thresholds (`health::thresholds`)

These are the only place these numbers appear (AGENTS.md). Byte sizes are
**decimal**, as in ADR-0006. The model writes "GB" and "MB", and the storage
constants are already decimal. Comparison operators are part of the rule and are
tested at ± 1 unit (AC-1 to AC-9).

| Constant | Value | Rule (operator) |
| --- | --- | --- |
| `MEM_WARN_FOR` | 60 s | pressure ≥ Warn held **≥** 60 s → Strained |
| `MEM_CRITICAL_FOR` | 30 s | pressure = Critical held **≥** 30 s → Critical |
| `SWAP_GROWTH_WINDOW` | 600 s | swap growth window; must be covered |
| `SWAP_GROWTH_BYTES` | 1 000 000 000 | growth **>** this … |
| `SWAP_GROWTH_MIN_PRESSURE_PCT` | 70 | … while `pressure_pct` **≥** 70 → Strained |
| `SWAPOUT_WINDOW` | 120 s | swap-out window |
| `SWAPOUT_HEAVY_BYTES` | 200 000 000 | Δ`swapouts_total` **>** this → Strained … (SPEC-0029) |
| `SWAPOUT_CRITICAL_WARN_FOR` | 30 s | … and Critical while pressure ≥ Warn is held **≥** 30 s |
| `CPU_BUSY_PCT` | 85.0 | `cpu.total_pct` **≥** 85 … |
| `CPU_BUSY_FOR` | 120 s | … held **≥** 120 s → Strained |
| `RUNAWAY_CORE_PCT` | 90.0 | app CPU in one-core units **≥** 90 … |
| `RUNAWAY_FOR` | 300 s | … held **≥** 300 s, never frontmost → Strained |
| `RUNAWAY_RESUME_FOR` | 60 s | an active runaway holds again after **≥** 60 s, unless it was frontmost (§3.6; added 2026-12-24) |
| `EXIT_HOLD` | 180 s | memory and CPU rules leave after being clear **≥** 180 s |
| `EASING_AFTER` | 30 s | a held level is "easing" once its condition has been false **≥** 30 s (SPEC-0029 §3.4) |
| `MAX_SAMPLE_GAP` | 10 s | a gap **>** this between fast samples breaks every streak and the ring |
| `MAX_SNAPSHOT_GAP` | 60 s | same, between process snapshots (runaway) |
| `STORAGE_LOW_AVAILABLE` | 25 GB | (SPEC-0006) available **<** → Low |
| `STORAGE_CRITICAL_AVAILABLE` | 10 GB | (SPEC-0006) available **<** → Critical |
| `STORAGE_CRITICAL_REAL_FREE` | 5 GB | (SPEC-0006) real free **<** → Critical |
| `STORAGE_LOW_EXIT_AVAILABLE` | 30 GB | Low → Ok when available **≥** |
| `STORAGE_CRITICAL_EXIT_AVAILABLE` | 15 GB | Critical exits when available **≥** 15 GB … |
| `STORAGE_CRITICAL_EXIT_REAL_FREE` | 7 GB | … **and** real free **≥** 7 GB |
| `UPTIME_HINT_SECS` | 14 × 86 400 | uptime **>** → info reason (verdict not Ok only) |
| `MAX_REASONS` | 3 | shown reasons |
| `MEMORY_CULPRITS` / `CPU_CULPRITS` | 2 / 1 | culprits named per reason |
| `MEM_RING_CAP` | 1024 | hard cap on ring points (§3.3) |

`MAX_SAMPLE_GAP` is 2 × the **closed-panel** fast period (5 s). The model says
"2× the sampling interval". The engine does not know the current interval, and
reading it would couple the engine to the panel. With the panel open (2 s), a gap
of up to 10 s is therefore tolerated (D3, §9). `MAX_SNAPSHOT_GAP` is 2 × the 30 s
process period.

### 3.3 Windows (`window.rs`)

**"For N seconds".** This follows the model's rule: every sample in the last N
seconds meets the condition, the window is covered, and no gap is longer than
the limit. It is implemented as a streak:

```rust
pub struct Sustained { start: Option<Instant>, last: Option<Instant> }
impl Sustained {
    /// `at` = the data time (Sample.at or ProcessSnapshot.at), strictly increasing.
    pub fn update(&mut self, at: Instant, holds: bool, max_gap: Duration);
    /// Some(at − start) while the streak is alive; None otherwise.
    pub fn held(&self) -> Option<Duration>;
    pub fn start(&self) -> Option<Instant>;
    pub fn reset(&mut self);
}
```

- `update` with `holds = false` ends the streak. With `holds = true`, the streak
  restarts at `at` when there is no streak or when `at − last > max_gap`.
  Otherwise it continues.
- A condition "holds for N" ⇔ `held() ≥ N`. The first sample of the streak is
  then ≥ N s older than the latest one, and every sample in between met the
  condition with no long gap. That is the model's covered window, with the first
  sample of the streak as its oldest sample (D2).
- Time is **data time**: `Sample.at` for fast rules and `ProcessSnapshot.at` for
  the runaway rule. It is never the publish time. A `Sample` with the same `at`
  as the previous one is a disk-only republish (SPEC-0004 §3.7). It pushes
  nothing and moves no streak (AC-10).

**Memory ring** (`MemRing`). It holds `VecDeque<MemPoint { at, swap_used,
swapouts_total }>` for the two swap rules.
- **Pruning.** After each push, the ring keeps exactly one point at or before
  `at − SWAP_GROWTH_WINDOW` (the *anchor*) and everything newer. `MEM_RING_CAP`
  bounds a pathological stream: when the cap is reached the oldest point is
  dropped and a `warn!` is logged once.
- **Swap growth.** It is *covered* when an anchor exists. Then
  `growth = swap_used(latest) − min(swap_used of the anchor and every later point)`,
  saturating. The rule holds when it is covered, `growth > SWAP_GROWTH_BYTES` and
  the latest `pressure_pct ≥ SWAP_GROWTH_MIN_PRESSURE_PCT`. The pressure condition
  applies at the current sample only, as the model's "while" reads.
- **Swap-outs.** `delta = swapouts_total(latest) − swapouts_total(oldest point
  with at ≥ latest.at − SWAPOUT_WINDOW)`, saturating, so a counter that went
  backwards gives 0. **No coverage is required.** A partial window can only
  under-count, so a delta above 200 MB in less than 120 s is also above it over
  the full window (D4). With one point, the delta is 0.

**Gaps and wake reset all windows.**
- When the gap between this fast sample and the previous one is longer than
  `MAX_SAMPLE_GAP`, the ring is cleared before the push, and every fast streak
  restarts with this sample.
- When `Sample.epoch` differs from the last one seen (§3.9), the engine does the
  same and also clears the runaway streaks and the frontmost set. It logs
  `info!("health: windows reset (epoch {n})")`.
- A process snapshot whose `at` is more than `MAX_SNAPSHOT_GAP` after the previous
  one restarts the runaway streaks (§3.6).
- The ring needs no mark for a reset: it is uncovered exactly until an anchor
  exists again. §3.6 uses that to tell "not covered yet since a reset" (unknown)
  from "clear".

Wake has to be signalled, because `Instant` does not advance during sleep
(SPEC-0004 §3.8): across a sleep the samples look continuous. Rule **levels are
kept** across a reset, as described under "Uncovered windows" in §3.6.

### 3.4 Engine (`engine.rs`)

**Report types** (`mod.rs`). `Level` is SPEC-0006's. `Forecast` is SPEC-0008's
pure type (`health::forecast::Forecast { days: u32, decline_per_day: u64 }`).

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity { Info, Strained, Critical }            // ordered: Info < Strained < Critical

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StorageLevel { Ok, Low, Critical }

/// Declaration order = the model's dimension priority (§3.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Dimension { Memory, Storage, Thermal, Cpu, Uptime }

/// Declaration order = the last ranking tie-break (§3.8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReasonKind {
    MemoryPressure, SwapGrowth, Swapping,                   // Memory
    DiskFull, DiskLow, DiskForecast,                        // Storage; DiskForecast: SPEC-0008, Info
    Hot, Warm, LowPower,                                    // Thermal
    CpuBusy, CpuRunaway { key: String /* AppUsage.key */ }, // CPU
    LongUptime,                                             // Uptime
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DimState<L> { pub level: L, pub since: Instant, pub since_wall: u64 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dims {
    pub memory: DimState<Level>, pub cpu: DimState<Level>,
    pub thermal: DimState<Level>, pub storage: DimState<StorageLevel>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HealthReport {
    pub verdict: Level,
    pub since: u64,                    // Unix s of the last verdict change
    pub dims: Dims,
    pub reasons: Vec<Reason>,          // ranked, ≤ MAX_REASONS, empty when verdict Ok (§3.8)
    pub cpu_hot_apps: Vec<String>,     // AppUsage keys, sorted (§3.6)
    pub forecast: Option<Forecast>,    // the gated input: None while storage is Critical (SPEC-0008 §3.5)
    pub runaways: Vec<Runaway>,        // every active R6 (SPEC-0015 §3.2)
    pub leading: Leading,              // each card's own reason (SPEC-0029 §3.4)
}
```

`Reason` and `Culprit` are in §3.7–§3.8. No type derives `Serialize`: the M3 IPC
DTO is SPEC-0011's and is built from the report.

**Engine.** The engine holds no forecaster, history, file or local date: those
stay in the publisher (§3.10, SPEC-0008 §3.5). It receives only the forecaster's
result.

```rust
pub struct HealthEngine { /* ring, streaks, rule states, storage state, verdict,
                             forecast_since: Option<u64>, … */ }

impl HealthEngine {
    pub fn new() -> Self;
    /// `forecast`: SPEC-0008's `ForecastStep.forecast` for this tick (`None` when
    /// there is none). `now`: monotonic time of this evaluation (hysteresis holds,
    /// dimension `since`). `wall`: unix seconds read together with `now`
    /// (`sampler::system::now_unix()`); it maps instants to display times (below).
    /// The caller reads the clocks; the engine reads none.
    pub fn step(&mut self, sample: &Sample, processes: Option<&ProcessSnapshot>,
                forecast: Option<&Forecast>, now: Instant, wall: u64) -> HealthReport;
}
```

`step`, in order:
1. **Epoch.** If it changed, reset the windows (§3.3).
2. **Fast data.** If `sample.at` is newer than the last one, apply the gap rule,
   push the ring, and update the streaks `mem_warn` (pressure ≠ Normal),
   `mem_critical` (pressure = Critical) and `cpu_busy` (`total_pct ≥
   CPU_BUSY_PCT`). Add `sample.front_pids` to the frontmost set (§3.6).
3. **Process data.** If `processes` is `Some` and its `at` is newer than the last
   one seen, update the runaway streaks (§3.6) and `cpu_hot_apps`, then clear the
   frontmost set. On the first snapshot the engine ever sees, it records the
   baseline of `present_system` pids (§3.7).
4. **Rules.** Evaluate every rule (§3.5) to `Eval` (§3.6: holds with the
   condition's start time, clear, or unknown). Update each `RuleState` (§3.6) and
   the storage band machine. Then apply SPEC-0008's **Critical gate**:
   `forecast = forecast.copied().filter(|_| storage != StorageLevel::Critical)`,
   on every step including disk-only republishes. The gated value fills
   `report.forecast` and drives R12 and `forecast_since` (§3.5).
5. **Dimensions.** Each dimension's level is the highest severity among its
   active rules (Info counts as Ok). A change is logged (§3.11), and
   `DimState.since` and `since_wall` are set.
6. **Reasons.** Build one reason per active rule (§3.5), with culprits and causes
   (§3.7) from `processes`, which is always the latest snapshot. Rank and
   truncate (§3.8).
7. **Verdict.** The worst of memory, CPU, thermal and storage (Low → Strained,
   Critical → Critical). On a change, `since = wall` and a log line is written.
   The first `step` sets `since = wall`.

Windows and holds use monotonic awake time. Display times (`since`,
`since_wall`) come from the caller's pair (`now`, `wall`):
`wall_of(t) = wall − (now − t)` for `t ≤ now`, and `wall + (t − now)` otherwise,
both saturating, so `wall_of(now) = wall`. This is the same `u64` that SPEC-0008
uses for the forecast reason's `since_wall` and SPEC-0015 for cooldowns; the
local date (`WallTime`) never reaches the engine. A display time is written only
when its state changes, so a republished sample leaves the existing ones as they
are.

### 3.5 Rules per dimension (`rules.rs`)

| # | Dimension | Rule → reason kind | Severity | Holds when |
| --- | --- | --- | --- | --- |
| R1 | Memory | `MemoryPressure` | Strained | `mem_warn.held() ≥ MEM_WARN_FOR` |
| R2 | Memory | `MemoryPressure` | Critical | `mem_critical.held() ≥ MEM_CRITICAL_FOR` |
| R3 | Memory | `SwapGrowth` | Strained | swap growth rule (§3.3) |
| R4 | Memory | `Swapping` | Strained | swap-out delta `> SWAPOUT_HEAVY_BYTES` |
| R4c | Memory | `Swapping` | Critical | R4 **and** `mem_warn.held() ≥ SWAPOUT_CRITICAL_WARN_FOR` (SPEC-0029) |
| R5 | CPU | `CpuBusy` | Strained | `cpu_busy.held() ≥ CPU_BUSY_FOR` |
| R6 | CPU | `CpuRunaway { app key }` | Strained | per app, §3.6 |
| R7 | Thermal | `Hot` | Strained / Critical | `thermal` = Serious / Critical; no hold, in or out |
| R8 | Thermal | `Warm` | Info | `thermal` = Fair |
| R9 | Thermal | `LowPower` | Info | `low_power` |
| R10 | Storage | `DiskLow` / `DiskFull` | Strained / Critical | band machine below |
| R11 | Uptime | `LongUptime` | Info | `uptime_secs > UPTIME_HINT_SECS` **and** verdict ≠ Ok |
| R12 | Storage | `DiskForecast` (SPEC-0008) | Info | the gated `forecast` is `Some`; never a level (below) |

- **One reason per kind.** When R1 and R2 are both active, a single
  `MemoryPressure` reason is shown, with the higher severity and its `since`. The
  same goes for `Swapping` with R4 and R4c.
  When R1's streak breaks while R2 is still held, R2's hold carries the level.
- **Condition start.** For R1, R2 and R5 it is the streak start, so "busy for
  3 min" counts from when the CPU *became* busy, not from when the 2 minutes
  were reached. For R6 it is the app's streak start. For the others it is the
  sample time at which the rule first held.
- **Storage band machine (R10).** It has no time hold; the bands give the
  hysteresis. `disk = None` means `Ok` with no reason (the dimension is not
  known yet), and the machine stays where it was.

  | From | To Critical if | Else to |
  | --- | --- | --- |
  | Ok | `available < STORAGE_CRITICAL_AVAILABLE` or `real_free < STORAGE_CRITICAL_REAL_FREE` | Low if `available < STORAGE_LOW_AVAILABLE`, else Ok |
  | Low | same | Ok if `available ≥ STORAGE_LOW_EXIT_AVAILABLE`, else Low |
  | Critical | — (stays) unless `available ≥ STORAGE_CRITICAL_EXIT_AVAILABLE` **and** `real_free ≥ STORAGE_CRITICAL_EXIT_REAL_FREE` | then Ok if `available ≥ STORAGE_LOW_EXIT_AVAILABLE`, else Low |

  `DiskFull.by_real_free` is true when storage is Critical,
  `available ≥ STORAGE_CRITICAL_AVAILABLE` (available space alone would
  not have made it Critical) **and** `real_free < STORAGE_CRITICAL_EXIT_REAL_FREE`
  (real free space is what keeps it Critical). In the 10–15 GB exit zone with
  `real_free ≥ 7 GB` the available wording is used. The tray then shows the real-free wording
  (SPEC-0006 §3.6, "shown free"). This replaces SPEC-0006's `real_free <
  available` test, which can no longer decide it under the band hysteresis.
  The predicate is one `pub fn by_real_free(storage, disk)` in `rules.rs`,
  re-exported as `health::by_real_free` and shared by the engine's `DiskFull`
  reason, the tray view and the panel's `StorageDto` (SPEC-0012).
- **Uptime (R11).** It is decided after the verdict, because it needs it. It never
  changes a level.
- **Forecast (R12, SPEC-0008 §3.5).** When the gated `forecast` is `Some(f)`, the
  storage dimension gets a `DiskForecast` reason (unit variant) with **Info**
  severity, `value = Some(f.days as u64)`, no culprits, `temporary` and
  `by_real_free` false, built outside the engine's windows. Its `since_wall` is
  `forecast_since`: the `wall` of the first step where the gated forecast became
  `Some`, kept while it stays `Some` (even when `days` changes) and reset when it
  goes `None`. It is reason text only (FR-43), as the health model writes it ("add
  the reason"): it never changes the storage level, the verdict, the disk badge
  or `elevate_processes()`. Like every Info reason it is dropped when the verdict
  is Ok (§3.8); the tooltip's disk line shows the forecast from
  `report.forecast` at every level except storage Critical (SPEC-0008 §3.7). The
  variant is declared here (§3.4) with SPEC-0008's name; SPEC-0008 owns its tests
  (its AC-12).

### 3.6 Hysteresis and the runaway rule

**`RuleState`** (one for each of R1–R6, with R6 keyed by app):

```rust
pub enum Eval { Holds { cond_start: Instant }, Clear, Unknown }
pub struct RuleState { active: bool, since: Instant, since_wall: u64, clear_since: Option<Instant> }
pub fn update(&mut self, eval: Eval, now: Instant, wall_of: impl Fn(Instant) -> u64, hold: Duration);
```

- **Enter.** `Holds` and not active → active at once, with `since = cond_start`.
- **Stay.** `Holds` and active → `clear_since = None`.
- **Leave.** `Clear` and active → `clear_since` is set to `now` on the first
  clear evaluation. The rule becomes inactive when `now − clear_since ≥ hold`.
  The hold is `EXIT_HOLD` for R1–R6. R7–R9 have no state: they follow the
  current sample, entering and leaving at once. Storage uses the bands.
- **Unknown.** Nothing changes: no entry, no exit, and a running `clear_since`
  is neither reset nor completed. An exit hold already running before the
  unknown stretch completes at the first later `Clear` once `now − clear_since ≥
  hold`, or is cancelled by a `Holds`.
- **Uncovered windows (D7).** What a rule reports while its window is not
  covered after a wake or a data gap depends on the window's length:
  - **R1, R2, R5** (60 s, 30 s, 120 s, all ≤ `EXIT_HOLD`): *clear*, following the
    model ("otherwise the condition is false"). If the cause persists, the streak
    covers the window again 30–120 s after the reset, inside `EXIT_HOLD`, so the
    level does not drop. If the cause has gone, the level leaves `EXIT_HOLD` after
    the first post-reset evaluation. R4 needs no coverage (§3.3), R4c follows
    R1's streak, and R7–R11 have no window.
  - **R3** (swap growth, 600 s > `EXIT_HOLD`): `Unknown` while the ring has no
    anchor, **unless** the latest `pressure_pct < SWAP_GROWTH_MIN_PRESSURE_PCT`,
    which needs no window and makes it `Clear`. Covered → `Holds` or `Clear` as
    in §3.3. Cost: with pressure still ≥ 70 but growth gone, a stale
    `SwapGrowth` can last up to `SWAP_GROWTH_WINDOW + EXIT_HOLD` (13 min) after a
    wake.
  - **R6** (runaway, 300 s > `EXIT_HOLD`), per app: while its rule is **active**,
    a streak of `RUNAWAY_RESUME_FOR` (60 s) makes it `Holds` again, and a shorter
    one is `Unknown`. That covers a wake, a snapshot gap, and one quieter snapshot
    in the middle of a long runaway. Not hot, frontmost, or missing from the
    snapshot → `Clear` at once, so a runaway that ended still leaves `EXIT_HOLD`
    later, and isolated spikes shorter than 60 s do not keep it. Once the app was
    **frontmost**, the episode is over: every shorter streak is `Clear` until the
    rule leaves. Entering always needs the full `RUNAWAY_FOR`. **Limit:** a load
    that sits at the threshold, with dips less than 60 s apart, can still leave and
    come back every few minutes: it enters on 30 s averages and is then judged on
    5 s ones, because a Strained CPU raises the snapshot rate.
  - Without this, R3 and R6 would drop 180 s after every wake while their cause
    persisted, then come back at 600 s or 300 s: the flapping the hold exists to
    prevent, with a reset `DimState.since` that SPEC-0015's "sustained" logic
    reads.
- **Exit to the right level.** A dimension's level is recomputed from its active
  rules each step. Critical by R4c with R1 or R4 still holding therefore steps
  down to Strained 3 min after R4c clears. With nothing else holding, it goes
  straight to Ok. Holding each rule separately gives the model's dimension-level hysteresis
  and keeps a matching reason for every level shown (D6).

**Runaway (R6).**
- **CPU in core units.** An app's CPU in one-core units is
  `app.cpu_pct × snapshot.logical_cpus`, because `cpu_pct` is normalised to the
  whole Mac (SPEC-0005 §3.1). `logical_cpus` is new in the snapshot (§3.9).
- **Per-snapshot condition** for app A: `core_pct(A) ≥ RUNAWAY_CORE_PCT` **and**
  A was **not frontmost** since the previous snapshot.
  - **Frontmost set.** The engine collects `Sample.front_pids` from every fast
    sample: the current frontmost pid and every pid activated since the last
    sample (§3.9). The set is cleared after each snapshot evaluation, and on a
    reset.
  - A normal row was frontmost if any of its `pids` is in the set.
  - An **own row** (`own_row`, a terminal or IDE child, SPEC-0005 §3.5) usually
    has no window of its own. It counts as frontmost if any **host** row
    (`hosts::is_host(bundle_id)`) has a pid in the set. Someone watching
    `cargo build` in Terminal is not running it "in the background" (D10). Some
    own rows do have a window (the Android emulator, a dev build started from the
    terminal), so, like a normal row, it also counts when one of its own `pids`
    is in the set.
- **Streaks.** Each app key has a `Sustained`, updated at the snapshot's `at` with
  `MAX_SNAPSHOT_GAP`. The rule starts when `held() ≥ RUNAWAY_FOR`; once active it
  holds as in "Uncovered windows" above (R6). Being frontmost once breaks the
  streak and ends the episode.
- **Pruning.** An app missing from a snapshot gets `update(holds = false)`. Its
  entry is dropped once its streak is gone and its `RuleState` is inactive.
- **`cpu_hot_apps`.** Keys with `core_pct ≥ RUNAWAY_CORE_PCT` in the latest
  snapshot, whether frontmost or not, with no hold. It is for SPEC-0015's re-arm
  ("that app below the threshold for 10 min").
- **Evaluation times.** Runaway is evaluated on snapshot times only. The model
  says per-app rules run only on samples that carry a snapshot. Between
  snapshots, the state carries over.

### 3.7 Causes, culprits and the system bucket (`causes.rs`)

**Culprits.** Each memory or CPU reason names who uses the most.

```rust
pub enum CulpritKey { App(String /* AppUsage.key */), System }
pub struct Culprit { pub key: CulpritKey, pub name: String, pub memory_bytes: u64,
                     pub cpu_pct: f32, pub cause: Option<Cause> }
pub struct Cause { pub id: CauseId, pub certainty: Certainty }
pub enum CauseId { Spotlight, Photos, ICloud, TimeMachine, MacosUpdate }
pub enum Certainty { Measured, Probable }
```

- **Memory reasons (R1–R4).** The candidates are every `AppUsage` plus the
  System row, sized by `system_bucket_bytes`. The reason names the top
  `MEMORY_CULPRITS` by `memory_bytes`. Ties go to the lower key: System sorts
  after apps, apps by `key`.
- **CPU busy (R5).** The candidates are the apps plus the System row, using the
  CPU system bucket `max(0, cpu.total_pct − snapshot.readable_cpu_pct())`. The
  reason names the top `CPU_CULPRITS`.
  - The bucket mixes two time bases: the fast tick's CPU delta and the snapshot's.
    That is approximate and labelled "about" in M3.
  - Breathbar itself is a candidate like any other app (UX §3.3).
- **Runaway (R6).** The culprit is that app.
- **No snapshot.** The reasons have no culprits, and the tray uses its no-app
  wording.
- The System row's `name` is `""`. The tray and panel translate `System` through
  the catalog (`app.system`, §3.10).

**Transient-cause dictionary.** It is a `const` table in `causes.rs`, with a test
per entry.

| Cause | Measurable (same user): row whose executable file name is | Presence only (root / system user): `present_system` name |
| --- | --- | --- |
| `Spotlight` | `mdworker_shared` | `mds`, `mds_stores` |
| `Photos` | `photoanalysisd`, `mediaanalysisd` | — |
| `ICloud` | `bird`, `cloudd`, `fileproviderd` | `cloudd` |
| `TimeMachine` | — | `backupd` |
| `MacosUpdate` | — | `softwareupdated` |

- **Measurable match.** A culprit row matches when its key is `exe:`, `name:`,
  `own:exe:` or `own:name:` and the last path component (or the name) equals an
  entry exactly. The culprit gets `Cause { id, Measured }`.
  - On this Mac on 2026-12-20, `ps -axo user,comm` showed `mdworker_shared`,
    `photoanalysisd`, `mediaanalysisd`, `bird`, `cloudd` and `fileproviderd`
    running as the user, at framework paths outside any `.app`.
  - SPEC-0005 should therefore key them as `exe:`. A live `#[ignore]` test (AC-14)
    confirms that on a real snapshot.
  - The user `cloudd` is readable, so it lands here. The root `cloudd` is
    unreadable and lands in `present_system`. That is how the two rows of the
    model's table are told apart.
- **Presence match (D1, a change to the model).** The same day, `ps` showed
  `mds`, `mds_stores`, `backupd`, `softwareupdated` and the root `cloudd` running
  **since boot** (18 h earlier) with no indexing, backup or update in progress.
  Presence alone therefore says nothing; read literally, the model would blame
  Spotlight whenever the system bucket is high. The engine attaches
  `Cause { id, Probable }` to the **System** culprit only when all three hold:
  1. the System row is among that reason's named culprits (the model's "among the
     top consumers", made concrete);
  2. a `present_system` entry for that cause has a pid that was **not** in the
     engine's first snapshot. That means it was launched on demand since
     Breathbar started, which is evidence of activity;
  3. if several causes qualify, the first in the order Spotlight, Time Machine,
     macOS update, iCloud is used.
- **Effect.** `Reason.temporary` is true when the reason's first culprit has a
  cause. The level is unchanged (the model: "the level is still computed
  normally"). The tray shows the friendly label in place of the process name
  (§3.10). Transient work does **not** become a reason of its own: it is a label
  on the culprit, so the three slots go to causes, not to who is behind them (D9).

### 3.8 Ranking (`rank.rs`)

```rust
pub struct Reason {
    pub kind: ReasonKind, pub severity: Severity, pub dimension: Dimension,
    pub since_wall: u64,          // the condition start, as wall time
    pub temporary: bool,
    pub culprits: Vec<Culprit>,   // empty for thermal, storage, uptime
    pub value: Option<u64>,       // per kind, below
    pub by_real_free: bool,       // DiskFull only (§3.5)
}
```

`value` holds `swap_used` bytes for `MemoryPressure`, `SwapGrowth` and
`Swapping`, the "shown free" bytes for `DiskLow` and `DiskFull` (`real_free` when
`by_real_free`, else `available`), whole days for `LongUptime` and
`DiskForecast`, and `None` otherwise.

The order is a total order, so ties are deterministic:
1. severity: Critical > Strained > Info;
2. dimension: Memory, Storage, Thermal, CPU, Uptime (the model's order, which is
   also `Dimension`'s declaration order);
3. a cause that is still going on before one that only its exit hold keeps
   (`kept_by_hold`; added by SPEC-0029 §3.4). A Strained `Swapping` counts as going
   on while `SwapGrowth` does, unless macOS reports pressure;
4. duration: the earlier `since_wall` first;
5. kind declaration order, then the first culprit's key.

`reasons` keeps the first `MAX_REASONS`. **When the verdict is Ok, `reasons` is
empty** (D8). That matches UX §3.2 ("Nada pesando agora"). Info reasons (Warm,
LowPower, LongUptime, DiskForecast) therefore show only next to a real problem,
and the model's uptime rule already says so. They are never the top reason: any
verdict other than Ok has a Strained or Critical reason, which ranks first.

### 3.9 Contract additions (other modules, same PR)

| Where | Addition | Why |
| --- | --- | --- |
| `sampler::Sample` | `pub epoch: u32`. The worker starts at 0 and adds 1 whenever a plan has `rebaseline` set after the first (`DidWake`, the safety-net resume). It is carried in disk-only republishes | wake reset (§3.3). `Instant` cannot show sleep |
| `sampler::Sample` | `pub front_pids: Vec<i32>`: the frontmost pid at the fast read, plus every pid activated since the previous fast read, deduplicated | runaway "never frontmost" (§3.6) |
| `sampler/frontmost.rs` (new, < 120 lines) | `FrontTracker { current: Option<i32>, since_drain: Vec<i32> }` in an `Arc<Mutex<…>>`. The observer for `NSWorkspaceDidActivateApplicationNotification` (on `NSWorkspace::sharedWorkspace().notificationCenter()`, registered in `observers::register`) reads `userInfo[NSWorkspaceApplicationKey]` as `NSRunningApplication` and pushes its `processIdentifier()`. `setup` seeds `current` once with `frontmostApplication()` on the main thread. The worker's `run_fast` drains it. The lock is held only for a push or a drain, never across AppKit | the model's chosen signal. Polling alone would miss short activations |
| `objc2-app-kit` features | `+ NSRunningApplication` (its deps `NSArray`, `NSDate`, `NSString`, `NSURL` come through the feature) | `frontmostApplication`, `processIdentifier` |
| `processes::ProcessSnapshot` | `pub logical_cpus: u32` (already in `ProcessSampler`) | runaway core units |
| `processes::ProcessSnapshot` | `pub present_system: Vec<(i32, String)>`: unreadable processes whose name is in `health::causes::PRESENCE_NAMES` (five names), sorted by pid. The name comes from `proc_pidpath`'s file name (SPEC-0005 §3.9) | presence causes, without cloning ~300 names every tick |
| `state::AppState` | `pub health: Option<HealthReport>` | the latest report for M3's `get_snapshot` (overview data flow) |

APIs checked against the crate sources, objc2-app-kit 0.3.2 and objc2-foundation
0.3.2 in `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f`:
- `NSWorkspace::sharedWorkspace()`, `notificationCenter()` and
  `frontmostApplication()` (the last one behind feature `NSRunningApplication`).
  They are in `src/generated/NSWorkspace.rs:50,54,298`. `NSWorkspace` is not
  marked main-thread-only.
- The statics `NSWorkspaceApplicationKey` (`:634`) and
  `NSWorkspaceDidActivateApplicationNotification` (`:664`).
- `NSRunningApplication` is `Send + Sync` and has `processIdentifier() -> pid_t`
  (`NSRunningApplication.rs:84,86,161`).
- `NSNotification::userInfo()` (objc2-foundation `NSNotification.rs:56`) and
  `NSDictionary::objectForKey` (`NSDictionary.rs:120`).
- The observer uses the same `addObserverForName_object_queue_usingBlock` pattern
  as SPEC-0004 §3.8.
- The `userInfo` key's runtime value is checked by AC-21. No scratch build was
  run for this spec.

### 3.10 Tray integration (replaces the provisional level)

**The publisher owns the engine.** The engine needs `&mut` state across ticks,
and `Publisher::publish(&mut self, …)` already runs on the sampler thread after
every tick:

The publisher also holds SPEC-0008's forecaster and history path (SPEC-0008
§3.5, §3.6). Each tick runs **observe → save → step → render**:

```rust
pub struct TrayPublisher {
    app: AppHandle,
    engine: HealthEngine,
    forecaster: DiskForecaster,        // health::forecast (SPEC-0008, pure)
    history_path: Option<PathBuf>,     // None = no saving this run (SPEC-0008 §3.6)
}
impl Publisher for TrayPublisher {
    fn publish(&mut self, state: &AppState) -> bool {
        let report = state.latest.as_ref().map(|s| {
            // SPEC-0008 §3.2: Option<WallTime>; None when the local date is unknown.
            let wt = (s.wall != 0).then(|| forecast_io::local_day(s.wall)).flatten()
                .map(|day| WallTime { unix: s.wall, day });
            let fs = self.forecaster.observe(s.disk.as_ref(), wt);          // observe
            if fs.history_changed {                                         // save
                if let Some(p) = &self.history_path {
                    forecast_io::save_logged(p, self.forecaster.history());
                }
            }
            self.engine.step(s, state.processes.as_ref(), fs.forecast.as_ref(), // step
                             Instant::now(), sampler::system::now_unix())
        });
        if let Some(r) = &report {             // brief lock; no AppKit while held
            state::lock(&self.app.state::<SharedAppState>()).health = Some(r.clone());
        }
        render(&self.app, state, report.as_ref()).elevate_processes        // render
    }
}
/// The one function the tray calls. Pure up to the dedupe/apply of SPEC-0006 §3.7.
pub fn render(app: &AppHandle, state: &AppState, report: Option<&HealthReport>) -> RenderOutcome;
```

`setup` resolves `history_path` and loads the history (`forecast_io`, SPEC-0008
§3.6) **before** `sampler::spawn` (the last step of SPEC-0006 §3.7's setup
order), then builds `TrayPublisher { app, engine: HealthEngine::new(),
forecaster: DiskForecaster::new(history), history_path }`, which moves to the
sampler thread.

- **`render`.** With `None`, it shows `starting_view` and returns `{ Ok, false }`,
  as before. With `Some(r)`:
  - it computes `shown = match tray.forced { Some(l) => r.forced(l,
    state.processes.as_ref()), None => r.clone() }`;
  - `RenderOutcome { level: shown.verdict, elevate_processes:
    shown.elevate_processes() }`;
  - the view is `tray_view(sample, &shown, mode, locale, catalog)`.

  Everything else in SPEC-0006 §3.7 stays: the dedupe, the non-blocking
  main-thread apply, the `tray: level … → …` and `tray: process elevation on|off`
  lines.
- **`HealthReport::elevate_processes()`** is `dims.memory`, `dims.cpu` or
  `dims.thermal` ≠ Ok. It uses the **held** levels, so the fast process cadence
  stays on through the 3-min exit. **Storage never elevates** (SPEC-0006 §3.5,
  SPEC-0004 rule 9). CPU joins the rule here, as SPEC-0006 announced.
- **`HealthReport::forced(level, processes)`** (`forced.rs`, pure) is SPEC-0006's
  `with_forced` moved onto the report:
  - `verdict = level`;
  - `dims.memory.level = level`, with CPU and thermal set to Ok;
  - storage stays real (disk badge and disk line), and so do `cpu_hot_apps` and
    `forecast`, which is copied unchanged (SPEC-0008 §3.5);
  - reasons: for Strained or Critical, one `MemoryPressure` reason at that
    severity, with the real memory culprits; for Ok, none. `leading.memory` is
    the same reason and `leading.cpu` is `None` (SPEC-0029).

  So `elevate_processes() == (level != Ok)`. `BREATHBAR_FORCE_LEVEL` is read
  once in `setup`, as before, and the engine keeps stepping underneath, so its
  log lines stay real.
- **`tray_view(sample, report, mode, locale, catalog)`.**
  - level = `report.verdict`, glyph by level;
  - `disk_badge = report.dims.storage.level != StorageLevel::Ok`;
  - the reason line, title and label come from `report.reasons.first()`;
  - the disk line still comes from `sample.disk`; the "shown free" real-free
    wording follows the `DiskFull` reason's `by_real_free` (§3.5).

  `processes` is no longer a parameter: culprits come inside the report.
  `tray/provisional.rs` is deleted, and its AC-8 tests move to the engine
  (AC-1 to AC-9, AC-17) and `forced.rs` (AC-17).
- **Reason lines** (tooltip line 2, mode-B title unchanged, a11y short form).
  `{app}` is the first culprit's display name: the catalog label for a cause,
  `app.system` for System, else `name` (cut to 32 characters + `…`).

  | Top reason | Tooltip line (pt-BR / en) | Short (a11y) |
  | --- | --- | --- |
  | `MemoryPressure`, `SwapGrowth`, `Swapping` Critical | existing `tray.reason.memoryTopApp` / `tray.reason.memory` | `pouca memória` |
  | `Swapping` Strained (SPEC-0029) | `tray.reason.swappingTopApp` "Usando o disco como memória: {app} usa {size}" / "Using the disk as memory: {app} uses {size}"; no culprit: `tray.reason.swapping` | `usando o disco como memória` |
  | `CpuBusy` | `tray.reason.cpuBusyTopApp` "Processador muito ocupado: {app}" / "Processor very busy: {app}"; no culprit: `tray.reason.cpuBusy` | `tray.short.cpu` "processador ocupado" / "busy processor" |
  | `CpuRunaway` | `tray.reason.runaway` "{app} usa o processador em segundo plano" / "{app} is using the processor in the background" | `tray.short.cpu` |
  | `Hot`, `DiskLow`, `DiskFull` | existing keys | existing |
  | fallback `_`: `Warm`, `LowPower`, `LongUptime`, `DiskForecast` (Info) | none: line 2 is omitted, the mode-B title shows the level word alone | the level only, no reason part |

  The fallback arm keeps the match total. It is unreachable from the engine (an
  Info reason is never first, §3.8) and from `forced` (its only reason is
  `MemoryPressure`). The forecast reaches the tooltip only through SPEC-0008's
  disk line (`tray.tooltip.diskForecast*`, its §3.7), never through line 2.

- **Cause labels** (also for M3): `cause.spotlight` "Indexação do Spotlight" /
  "Spotlight indexing", `cause.photos` "Fotos analisando a biblioteca" /
  "Photos analysing the library", `cause.icloud` "iCloud sincronizando" /
  "iCloud syncing", `cause.timeMachine` "Backup do Time Machine" /
  "Time Machine backup", `cause.macosUpdate` "Atualização do macOS" /
  "macOS update", `cause.temporary` "{label} (temporário)" / "{label}
  (temporary)", `cause.probable` "Provavelmente: {label}" / "Probably: {label}",
  and `app.system` "macOS (sistema)" / "macOS (system)".
  - A Probable cause renders `cause.probable` wrapped in `cause.temporary`.
  - The memory line's `{size}` is the culprit's `memory_bytes` through
    `format_memory`. For System it is the bucket.
- **Catalog keys.** `tray::view::KEYS` lists every new key (SPEC-0006 AC-1). The
  CI parity test covers both files.

### 3.11 Logging

No user data at `info` (SPEC-0001 §3.6): no app names, pids or paths.

| Level | When | Line |
| --- | --- | --- |
| `info` | a dimension changes level | `health: <memory\|cpu\|thermal\|storage> <Old> → <New>`; for memory followed by ` (level=<1\|2\|4> pct=<n> swapout=<n>MB/120s swap=<n.n>GB)` (SPEC-0029 §3.5) |
| `info` | the verdict changes | `health: verdict <Old> → <New> (top=<ReasonKind>)` (`top=none` for Ok) |
| `info` | windows reset by epoch | `health: windows reset (epoch <n>)` |
| `info` | windows reset by a data gap | `health: windows reset (gap <fast\|snapshot> <s>s)` |
| `warn` | ring cap hit, once per run | `health: memory ring full, oldest point dropped` |
| `debug` | every `step` | `health: step verdict=<L> memory=<L> cpu=<L> thermal=<L> storage=<S> reasons=[<kind>,…] hot=<n> took=<µs>us` (`hot` = `cpu_hot_apps.len()`) |
| `debug` | a runaway rule enters or leaves | `health: runaway <on\|off> <app name>` |

`took` is measured by the **publisher** around `step`. The engine reads no clock.
The publisher hands it to the engine's logging helper, so the line comes from
`publish`.

### 3.12 Cost budget (NFR-1)

- **Per step, release build.**
  - Without a new snapshot: ring push and prune (amortised O(1)), three streak
    updates, a min over ≤ 300 ring points (2 s cadence × 600 s), and R7–R11.
  - With a new snapshot (every 30 s, or 5 s elevated): one pass over ~300 rows,
    plus a sort for the top 2 and top 1.
  - In `publish`, next to `step`, SPEC-0008's `observe` adds a compare per tick
    and a ≤ 14-point fit once a day (its §3.4); the engine itself adds only the
    Critical gate. Both are inside the same budget.
  - Budget: median ≤ **50 µs** without a snapshot and ≤ **300 µs** with one, at
    ≥ 300 apps (AC-18). At 5 s that is < 0.01% of a core: negligible next to
    SPEC-0005's ≈ 23 ms refresh.
- **Memory.**
  - The ring holds ≤ 1024 × 24 B.
  - The runaway map holds only apps present in the latest snapshot.
  - `HealthReport` is a few hundred bytes. It is cloned once per tick into
    `AppState`, plus `forced`/`clone` in `render`.

  Total: well under 100 KB.
- **No new wake-ups.** The engine runs inside `publish`. The frontmost observer
  runs only when the user switches apps.

### 3.13 M2 stress test (exit criterion)

The M2 exit runs on the **debug** app (it logs `debug`):
`bun tauri build --debug` and
`APP=src-tauri/target/debug/bundle/macos/Breathbar.app/Contents/MacOS/breathbar`,
with the log at `~/Library/Logs/io.github.guilhermeeng99.breathbar/`.

1. **Disk state first.** Record it with SPEC-0006 §7's `osascript` and `df`.
   - With storage Ok, the verdict itself flips (AC-22).
   - On a disk-low Mac (this one: ~14 GB available, so storage is Low and the
     verdict is already Strained), the observable flips are the **CPU dimension
     line** and **`tray: process elevation on/off`**. Storage alone never
     elevates (§3.10), so the elevation line is a tray state that only the CPU
     rule can turn on here. This substitutes for the roadmap's "flips the
     verdict" (D13); the owner accepts it in the owner checklist, or AC-24's
     owner run is done on a Mac with storage Ok.
   - **Gaps.** Throughout steps 2 and 3, `grep 'health: windows reset'` and
     the `sampler: ran … late=` lines. A `windows reset (gap …)` line inside a
     timed window restarts the streaks, so that window's timing is void: record
     it in §7 and rerun the step. A late tick within `MAX_SAMPLE_GAP` changes
     nothing.
2. **CPU** (agent, AC-22). **Precondition:** bring a non-host app (Finder) to
   the front before T0 and do not switch to any app in SPEC-0005's host list
   (Terminal, iTerm2, VS Code, Cursor, Zed, JetBrains, …) until the runaway line
   appears. Any frontmost host makes every own row count as frontmost (D10) and
   voids the runaway check. §7 records the frontmost app. Note T0, then run
   `N=$(sysctl -n hw.logicalcpu); for i in $(seq "$N"); do yes > /dev/null & done`.
   - **Expected** between T0 + 120 s and T0 + 140 s:
     - `health: cpu Ok → Strained`, then `tray: process elevation on`;
     - with storage Ok, also `health: verdict Ok → Strained (top=CpuBusy)` and
       the amber glyph, plus, in mode B, "Pesado" / "Under strain" (screenshot).
   - **Runaway.** The `yes` processes form one own row whose host (the agent's
     CLI host, `LSBackgroundOnly`) is never frontmost. A new pid shows 0% CPU in
     its first snapshot (SPEC-0005), and snapshots run every 30 s until CPU is
     Strained, so the streak starts at the second snapshot after T0, in
     (T0 + 30 s, T0 + 60 s]. **Expected** between T0 + 330 s and T0 + 370 s: the
     debug `step` line lists `CpuRunaway`. Exact check: S is the time of the first
     `health: step` line after T0 with `hot=` ≥ 1 (the first snapshot that shows
     the `yes` row hot); `CpuRunaway` and `health: runaway on` appear 300–310 s
     after S.
   - **Recovery.** Note T1 and run `pkill -x yes`.
     - Expected between T1 + 180 s and T1 + 200 s: `health: cpu Strained → Ok`
       and `tray: process elevation off`.
     - With storage Ok, also `health: verdict Strained → Ok` and the template
       glyph.
     - No `cpu` transition may appear between T1 and T1 + 175 s.
3. **Memory** (agent, optional, AC-23). Run `/usr/bin/memory_pressure -l warn`
   (no root; it allocates until the kernel's warn notification, then holds).
   - **Expected:** `sampler: sample pressure=Warn`, then
     `health: memory Ok → Strained` ≥ 60 s later.
   - Memory outranks storage, so the tooltip's line 2 changes to the memory line
     even on this disk-low Mac (screenshot), and `tray: process elevation on` is
     logged.
   - **Recovery.** Stop the tool (Ctrl-C). `health: memory Strained → Ok` comes
     180–200 s after the first `pressure=Normal` sample.
   - **Abort** if pressure reaches Critical for more than 60 s or the Mac stops
     responding. The result is recorded either way.
4. **Owner check (AC-24).** Many browser tabs, or the owner's usual heavy work, on
   a release bundle. The icon changes when the Mac feels slow and recovers about
   3 min after. Reported in plain words in the owner checklist.

## 4. Acceptance criteria

All automated tests are table-driven over a `StreamBuilder`: synthetic `Sample`s
at 5 s steps from a fixed `Instant`, overridable per step, with optional
snapshots. Boundary inputs are written from `thresholds::*` ± 1 unit (1 byte,
0.1 pct, 1 s), never as literals.

**Rules (pure, `cargo test`)**
- [x] AC-1: Memory pressure.
  - Warn on every sample from t0 → Ok at t0 + 55 s and `MemoryPressure`
    Strained at t0 + 60 s.
  - Critical → Critical at t0 + 30 s, not at t0 + 25 s.
  - One Normal sample restarts the streak.
  - Pressure stays Warn after Critical ends → the level steps down to Strained
    `EXIT_HOLD` after the last Critical (not to Ok).
- [x] AC-2: Gaps. Two samples `MAX_SAMPLE_GAP` apart keep a streak.
  `MAX_SAMPLE_GAP + 1 s` restarts it and clears the ring, so swap growth becomes
  not covered.
- [x] AC-3: Swap growth.
  - Growth of `SWAP_GROWTH_BYTES + 1` with `pressure_pct = 70` over a covered
    600 s → `SwapGrowth` Strained.
  - Growth exactly `SWAP_GROWTH_BYTES` → Ok; `pressure_pct = 69` → Ok.
  - History of 595 s (not covered) → Ok.
  - The minimum is taken over the window: swap goes up 2 GB, down 1.5 GB, then
    up 1.2 GB, and the growth is measured from the low point.
- [x] AC-4: Swap-outs.
  - Δ`swapouts_total` = `SWAPOUT_HEAVY_BYTES + 1` within 120 s → `Swapping`
    Strained on that sample, including in the first 60 s after start (partial
    window). Critical: SPEC-0029 AC-2.
  - Exactly `SWAPOUT_HEAVY_BYTES` → Ok.
  - The same bytes spread so that part falls before `latest − 120 s` → Ok.
  - A counter that goes backwards → delta 0, no panic.
- [x] AC-5: CPU busy. 85.0% for 120 s → `CpuBusy` Strained. 84.9% → Ok. 85% for
  115 s → Ok. CPU alone never yields Critical (100% for 30 min → Strained).
- [x] AC-6: Runaway, with `logical_cpus = 10`.
  - `cpu_pct` 9.0 (90% of a core) on snapshots every 30 s for 300 s, never
    frontmost → `CpuRunaway` for that key. 8.99 → Ok.
  - Its pid in `front_pids` on any fast sample inside the window → no reason,
    and the streak restarts after it.
  - Own row with a host row's pid or one of its own pids frontmost → no reason.
    Own row with any other app frontmost → reason.
  - Snapshot gap of `MAX_SNAPSHOT_GAP + 1 s` → restart.
  - The same snapshot (same `at`) passed on 6 fast steps advances nothing.
  - Two runaway apps → two reasons. `cpu_hot_apps` lists frontmost hot apps too.
- [x] AC-7: Thermal and power.
  - Fair alone → thermal level Ok, verdict Ok and `reasons.is_empty()`. Fair
    with memory Strained → `Warm` among the reasons, ranked after the memory
    reason.
  - Serious → Strained on the same sample; back to Nominal → Ok on the next
    sample (no hold). Critical → Critical.
  - Low power with memory Strained → `LowPower` among the reasons, ranked after
    the memory reason.
- [x] AC-8: Storage band machine. A table of transitions covers every row of §3.5:
  - Ok→Low at `STORAGE_LOW_AVAILABLE − 1`, which stays Low at
    `STORAGE_LOW_EXIT_AVAILABLE − 1` and goes to Ok at `STORAGE_LOW_EXIT_AVAILABLE`;
  - Critical at `STORAGE_CRITICAL_AVAILABLE − 1`, and by real free at
    `STORAGE_CRITICAL_REAL_FREE − 1`;
  - Critical stays at `STORAGE_CRITICAL_EXIT_AVAILABLE − 1`, and at exit
    available with `STORAGE_CRITICAL_EXIT_REAL_FREE − 1`;
  - Critical→Low at both exit values; Critical→Ok directly at
    `STORAGE_LOW_EXIT_AVAILABLE`;
  - `disk: None` → Ok with no reason;
  - `by_real_free` true for available 400 GB with real free 3 GB, false for
    available 4 GB; in the 10–15 GB exit zone, false with real free
    `STORAGE_CRITICAL_EXIT_REAL_FREE` and true one byte below.
- [x] AC-9: Uptime. `UPTIME_HINT_SECS + 1` with memory Strained → `LongUptime`
  with `value` = 14 days. Exactly `UPTIME_HINT_SECS` → none. More than 14 days
  with verdict Ok → none.

**Windows, hysteresis, report**
- [x] AC-10: Dedupe and wake.
  - A `Sample` repeated with the same `at` (a disk-only republish with new disk
    values) changes the storage state but no streak.
  - An `epoch` change clears the windows: 50 s of Warn, then an epoch change,
    then 15 s of Warn → still Ok.
  - R1 (window ≤ `EXIT_HOLD`): active before the wake, Warn continuing after it
    → still active at every step (re-covered at 60 s, inside the hold). Normal
    after the wake → leaves exactly `EXIT_HOLD` after the first post-wake
    evaluation.
  - R3 across an epoch change: `SwapGrowth` active; after the wake swap keeps
    growing with `pressure_pct = 70` → still active at wake + `EXIT_HOLD` and at
    wake + `SWAP_GROWTH_WINDOW − 5 s` (unknown, no exit), and `Holds` again once
    covered. Swap flat after the wake → still active until covered, then leaves
    `EXIT_HOLD` after the first covered evaluation. `pressure_pct = 69` right
    after the wake → `Clear` at once, leaves `EXIT_HOLD` later.
  - R6 across an epoch change: `CpuRunaway` active; the app stays hot and in the
    background → still active at wake + `EXIT_HOLD` and for `RUNAWAY_FOR` after
    the first snapshot. The app frontmost, below `RUNAWAY_CORE_PCT`, or gone
    after the wake → leaves `EXIT_HOLD` after that snapshot.
  - The same three cases with a fast gap of `MAX_SAMPLE_GAP + 1 s` (R1, R3) and a
    snapshot gap of `MAX_SNAPSHOT_GAP + 1 s` (R6) instead of an epoch change.
  - An exit hold running before an unknown stretch completes at the first later
    `Clear` (`RuleState` table test).
- [x] AC-11: Exit hold.
  - Memory Strained, then Normal from t1 → still Strained at
    t1 + `EXIT_HOLD − 1 s`, Ok at t1 + `EXIT_HOLD`.
  - A Warn streak that re-reaches 60 s inside the hold cancels the exit.
  - A burst of swap-outs (R4) with nothing else → Ok directly after the hold.
  - CPU busy and runaway follow the same hold.
  - Active runaway with 30 s below the threshold every 240 s → one episode, same
    `since`; quiet for good → leaves `EXIT_HOLD` after the first quiet snapshot.
    Quiet with one hot 5 s snapshot every 175 s → leaves at that same time. Quiet
    for 130 s, then hot again → stays active.
  - Active runaway whose app is frontmost in one snapshot, then hot in the
    background → leaves `EXIT_HOLD` after that snapshot, and starts again only
    after a full `RUNAWAY_FOR`, with a new `since`.
  - Thermal and storage have no time hold.
- [x] AC-12: Report.
  - `verdict` = the worst dimension (storage Low → Strained).
  - `since` changes only when the verdict changes, and equals `wall_of(now)` of
    that step (§3.4), i.e. the `wall` argument. A republished sample at a later
    `now`/`wall` with no level change leaves `since` and every `since_wall` as
    they were. The `forecast` argument does not touch them: `None` and `Some`
    give identical `since` values.
  - `dims.*.since` / `since_wall` are set on each dimension change.
  - A reason's `since_wall` for `CpuBusy` is the streak start (`wall − 120 s` on
    the entering step, with `now = sample.at`), not the entering step.
  - `elevate_processes()` table:
    - storage Low or Critical alone → false;
    - memory, CPU or thermal ≠ Ok → true, including during the exit hold;
    - all Ok → false.

**Causes and ranking**
- [x] AC-13: Culprits and causes.
  - Memory reasons name the top 2 of the apps plus the System row (System first
    when `system_bucket_bytes` is largest). CPU busy names the top 1, with the
    CPU bucket = `total_pct − readable_cpu_pct()`, clamped at 0.
  - Row `exe:/System/…/mdworker_shared` first → `Cause { Spotlight, Measured }`,
    `temporary = true`. User `cloudd` → `ICloud` Measured.
  - System first with `present_system` = `(4242, "mds_stores")`, where 4242 is
    not in the first snapshot → `Spotlight` Probable. The same pid present in
    the first snapshot → no cause.
  - System not among the named culprits → no cause.
  - Both `backupd` and `mds` new → Spotlight (order rule).
  - No snapshot → no culprits.
- [x] AC-14: The dictionary has one test per entry. The `#[ignore]` live test
  (`cargo test -- --ignored live_transient`), on this Mac, finds the user's
  `mdworker_shared` or `bird` as an `exe:` row in a real snapshot, and at least
  one `PRESENCE_NAMES` entry in `present_system`. The result is recorded in §7.
- [x] AC-15: Ranking.
  - Critical before Strained before Info.
  - Equal severity follows Memory, Storage, Thermal, CPU, Uptime: storage Low +
    CPU busy → `DiskLow` first.
  - Equal dimension → a live cause before a held one (SPEC-0029), then the earlier
    `since_wall` first.
  - A full tie → kind order, then culprit key.
  - At most 3 reasons; none when the verdict is Ok.

**Integration**
- [x] AC-16: Tray golden strings (extending SPEC-0006 AC-10), both locales:
  - `CpuBusy` with Xcode → "Processador muito ocupado: Xcode";
  - `CpuRunaway` Docker → "Docker usa o processador em segundo plano";
  - a System culprit with Probable Spotlight → "Pouca memória: Provavelmente:
    Indexação do Spotlight (temporário) usa 3,4 GB";
  - an a11y label with `processador ocupado`;
  - the disk badge follows `dims.storage`;
  - `by_real_free` gives the real-free wording.

  Every new key is in `tray::view::KEYS` and resolves in both catalogs.
- [x] AC-17: Forced level.
  - `forced(Ok)` on a memory-Critical report → verdict Ok, no reasons,
    `elevate_processes() == false`, disk badge real.
  - `forced(Strained | Critical)` on an all-Ok report → that verdict, one
    `MemoryPressure` reason with the real memory culprits, elevation true.
  - On the real app, `BREATHBAR_FORCE_LEVEL=critical` gives `tray: level forced
    to Critical` and `tray: process elevation on`, while `health: step` lines
    show the real levels.

**Cost, purity, hygiene**
- [x] AC-18: Cost.
  - An `#[ignore]` release test (`cargo test --release -- --ignored health_cost`)
    steps 10 000 samples with a 300-app snapshot every 6th step and reports
    medians within §3.12's budget.
  - The real debug app's `took=` values over 10 min: median ≤ 300 µs. Debug
    builds are slower, so only the release number is the pass mark for the
    50/300 µs split.
- [x] AC-19: Purity and thresholds.
  - `grep -rnE 'objc2|libc|tauri|std::fs|Instant::now|SystemTime' src-tauri/src/health --exclude-dir=tests`
    matches nothing (§3.1's one path exception; SPEC-0008's impure code is in
    `src-tauri/src/forecast_io.rs`).
  - `grep -rnE '(^|[^0-9_])(1_000_000_000|200_000_000|30_000_000_000|25_000_000_000|15_000_000_000|10_000_000_000|7_000_000_000|5_000_000_000)($|[^0-9_])' src-tauri/src`
    matches only `health/thresholds.rs` (bounded, as SPEC-0006 AC-21, which this
    pattern includes).
  - `grep -rnE 'from_secs\((30|60|120|180|300|600)\)' src-tauri/src/health src-tauri/src/tray`
    matches only `health/thresholds.rs`. The sampler's own constants
    (`sampler/drift.rs` `WINDOW`, `sampler/worker.rs` `ERROR_LOG_PERIOD`, both
    600 s) are outside these paths on purpose.
  - `tray/provisional.rs` no longer exists.
- [x] AC-20: CI is green. Every touched file is < 400 lines. `cargo tree -d`
  still shows one copy of each `objc2*` crate. Clippy is clean with `-D warnings`.

**Real app (debug build, agent unless marked)**
- [x] AC-21: The frontmost observer. Switching between two apps (Finder, then
  another app) with the debug app running produces `front_pids` containing both
  pids. This is checked with a temporary `debug!` in `run_fast`, removed before
  merge, or with the `health: runaway` lines in AC-22. The result is recorded in
  §7.
- [x] AC-22: CPU stress (§3.13 step 2): the log lines and timings listed there,
  plus a menu bar screenshot at the Strained and the recovered state.
- [ ] AC-23: Memory stress (§3.13 step 3), optional. It is run or explicitly
  skipped with the reason recorded.
- [ ] AC-24: **Owner check:** many tabs or a real heavy workload (§3.13 step 4).

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 to AC-9 | `cargo test` in `health/tests/{memory,cpu,thermal_storage}.rs` | yes |
| AC-10 to AC-12 | `health/tests/{hysteresis,report}.rs` | yes |
| AC-13, AC-15 | `health/tests/causes_rank.rs` | yes |
| AC-14 | dictionary tests + `#[ignore]` live test on this Mac | partly |
| AC-16 | `tray/view_tests.rs` | yes |
| AC-17 | `health/tests/report.rs` + a real-app log check | partly |
| AC-18 | `#[ignore]` release cost test + log `took=` | partly |
| AC-19, AC-20 | `grep`, CI, `wc -l`, `cargo tree -d` | partly |
| AC-21, AC-22, AC-23 | agent run of §3.13 on the debug app: log `grep` with timestamps, screenshots | no |
| AC-24 | **Owner check** (owner checklist) | no |

## 6. Risks and open questions

- **The presence-only causes are weaker than the model says (D1).** The daemons run
  from boot, so the new-pid gate will rarely fire. That is accepted: a missing
  "probably Spotlight" costs little, a false one costs trust. If AC-14 or later
  use shows that on-demand pids never appear, the presence column may be dropped
  in a later spec. `tmutil startbackup` could test Time Machine, but it writes a
  backup; that is left to the owner and not part of this spec's ACs.
- **The presence gate can also fire falsely (review #9, uncertain; recorded, not
  hardened).** The baseline is the engine's first snapshot. If Breathbar starts
  before these daemons (launch at login, FR-60, M4, off by default) or launchd
  idle-exits and relaunches one without new work, its new pid looks like
  activity for the rest of the run. On this Mac the daemons started 13–17 s
  after boot (`ps -o lstart` against `kern.boottime`), before a login item would
  normally run, so the M2 risk is low. Revisit with SPEC-0016 (launch at login):
  a pid-age limit or a baseline retaken after a settling period.
- **The CPU system bucket mixes time bases** (§3.7). The fast CPU delta covers
  5 s and the snapshot's CPU covers up to 30 s, so the bucket can read high or
  low for one tick after a change. It only picks a culprit, never a level.
- **The memory system bucket is a lower bound** (SPEC-0005 §6). It can read 0
  under heavy compression, so System may be missed as a culprit exactly when
  memory is tight. Accepted for v1.
- **Unknown pressure value → Warn** (SPEC-0004 fallback). A persistent sysctl
  oddity would hold Strained after 60 s. It would be visible in the `error` log.
  Accepted, the same as M1.
- **10 s gap tolerance with the panel open** (D3). Panel-open samples arrive
  every 2 s, so a missing 6 s stretch still counts as covered. The model's
  intent (no long blind spots) holds.
- **A late tick on a saturated Mac (review #8, uncertain; kept at 10 s).** The
  sampler runs at utility QoS. A closed-panel tick more than 5 s late exceeds
  `MAX_SAMPLE_GAP`: it does not just delay a log line, it **restarts** every fast
  streak and clears the ring (R3 then goes unknown, §3.6). Nothing shows macOS
  delaying a utility thread that long under default-QoS `yes`, so the limit
  stays at the model's 2× and the engine logs every gap reset (§3.11). §3.13
  voids and reruns a timed step that contains one. If real use shows such resets
  under load, raise the limit in a later spec.
- **Frontmost via notification.** If the notification's `userInfo` does not carry
  the key on macOS 27, AC-21 catches it. The fallback is
  `frontmostApplication()` read on the main thread on each fast tick through
  `run_on_main_thread`. That costs one main-thread hop per tick, and the spec
  would be updated.
- **Own-row host rule (D10)** can hide a real runaway: a `node` server forgotten in
  one Terminal window while the user types in another. The model's intent is to
  flag work the user is not watching. With the host frontmost, the user is
  nearby. Revisit after real use.
- **The stress-test timing tolerances** assume the 5 s closed cadence and
  SPEC-0004's measured drift (p95 < 1 s). A tick late by less than 5 s only moves
  log times a few seconds; a later one resets the windows (previous item). §7
  records the actual times.
- **Ordering dependency.** If SPEC-0006 changes during its implementation (names
  of `tray_view`, `with_forced`, `KEYS`), §3.10 follows it. The contract that
  must not change is `render(...) -> RenderOutcome { level, elevate_processes }`
  and "storage alone never elevates".
- **Order with SPEC-0008.** SPEC-0008's pure types and history/forecaster
  (`health/forecast/`, its §3.2–§3.5) are implemented first or in the same PR as
  this spec: `step` takes `Option<&Forecast>` and `TrayPublisher` holds the
  `DiskForecaster`. **Recommended: one implementation PR for SPEC-0007 +
  SPEC-0008**, since the specs are coupled (signature, Critical gate, reason,
  publisher, tooltip). The shared contract is SPEC-0008 §3.5 and §6.
- **Catalog keys for panel reasons.** The `reason.*` prefix family (the panel's
  reason sentences) is owned by SPEC-0010 (M3). This spec adds only `tray.*`,
  `cause.*` and `app.system` keys. SPEC-0008's `reason.storage.forecast` and
  `reason.storage.forecastOne` are adopted by SPEC-0010 into that family.

**Docs to update** (in this spec's implementation PR; this spec's author edits no
other doc now):
- **health-model.md:**
  - `step` signature → `HealthEngine::step(&mut self, sample: &Sample,
    processes: Option<&ProcessSnapshot>, forecast: Option<&Forecast>, now:
    Instant, wall: u64) -> HealthReport`, with `wall` the unix seconds read with
    `now` and display times `wall_of(t)` from that pair; the local date is
    SPEC-0008's `Option<WallTime>`, for the forecaster only (the same edit as
    SPEC-0008's Docs to update; no chrono) (D12);
  - byte thresholds are decimal (D5);
  - the "for N s" covered window as a streak with a fixed 10 s gap limit (D2,
    D3);
  - the swap-out window needs no coverage (D4);
  - hysteresis per rule (D6); uncovered windows count as clear for windows ≤
    3 min and as unknown for swap growth (D7; runaway: §3.6, changed 2026-12-24);
  - wake through `Sample.epoch` (D11);
  - reasons are empty when the verdict is Ok (D8);
  - transient causes label culprits (D9);
  - the presence-only gate (D1) and the own-row host rule (D10);
  - Critical storage exits to Low or Ok by the bands.
- **overview.md:**
  - data flow: the engine and SPEC-0008's forecaster live in `TrayPublisher`
    (observe → save → step → render), and the report is stored in
    `AppState.health`; `health/` is pure and `forecast_io.rs` holds the
    forecast's clock and file I/O;
  - `system.rs`: frontmost via notification (`sampler/frontmost.rs`).
- **metrics-collection.md:** frontmost app = `NSWorkspaceDidActivateApplicationNotification`
  + a seed from `frontmostApplication()`.
- **SPEC-0004 / SPEC-0005 / SPEC-0006 §9:** a "changed by SPEC-0007" row each,
  for `Sample.epoch` and `front_pids`; `logical_cpus` and `present_system`;
  and the deletion of `provisional.rs` with the new `tray_view` and `render`
  signatures.
- **Roadmap:** the M2 checkboxes at close, and a note on the M2 exit that a Mac
  with storage Low meets it by the CPU dimension and elevation lines (D13).
  **Owner checklist:** an item to accept that substitution (or to run AC-24 on a
  Mac with storage Ok). **Specs README:** the SPEC-0007 row.
  **Devlog** and **CHANGELOG** (unreleased).

## 7. Verification

Agent run, 2026-12-20, on the owner's Mac (macOS 27, 10 logical CPUs, debug
bundle from `bun tauri build --debug`, launched with `open -n`). Log times are
UTC (this Mac's zone is GMT).

| AC | Result |
| --- | --- |
| AC-1 … AC-9 | Pass. `health/tests/{memory,cpu,thermal_storage}.rs`, boundaries from `thresholds::*` ± 1 unit |
| AC-10 … AC-12 | Pass. `health/tests/{hysteresis,report}.rs`: republish, epoch, the R1/R3/R6 cases across an epoch change **and** across a fast/snapshot gap, the `RuleState` unknown-stretch table, exit holds, `since`/`since_wall`, `elevate_processes()` |
| AC-13, AC-15 | Pass. `health/tests/causes_rank.rs` |
| AC-14 | Pass. One test per dictionary entry (`ac14_dictionary_entries`). Live (`cargo test -- --ignored live_transient --nocapture`): `exe:` rows for `mdworker_shared` (Spotlight), `photoanalysisd`/`mediaanalysisd` (Photos), user `cloudd`, `fileproviderd` and `bird` (iCloud); `present_system` = `softwareupdated` ×2, `mds`, `backupd`, `cloudd`, `mds_stores` (all root, from boot, as D1 expected); `logical_cpus` 10 |
| AC-16 | Pass. `tray/view_health_tests.rs` (`cpu_reason_lines`, `system_culprit_with_probable_cause`), disk badge and real-free tests in `tray/view_tests.rs`; every new key in `KEYS`, both catalogs (`i18n::tests::every_tray_key_resolves_in_both_locales` + the TS parity test) |
| AC-17 | Pass. `report.rs::ac17_forced_levels`, `view_health_tests.rs::forced_levels`. Real app with `open -n --env BREATHBAR_FORCE_LEVEL=critical`: `tray: level forced to Critical by BREATHBAR_FORCE_LEVEL`, `tray: level Ok → Critical (MemoryPressure)`, `tray: process elevation on`, while `health: step verdict=Strained memory=Ok cpu=Ok thermal=Ok storage=Low` showed the real levels (16:11:01) |
| AC-18 | Release (`cargo test --release -- --ignored health_cost`, 10 000 steps, 300 apps, a snapshot every 6th step, memory and CPU reasons active): median **6.1 µs** without a snapshot, **8.6 µs** with one (budget 50 / 300 µs): pass. Debug app `took=` over 10 min: quiet steps 32–48 µs; windows with `yes` × 10 running for ~6 of the 10 minutes (elevated: a 389-app snapshot every 5 s, CPU culprits every step): median 645 µs (run 1), 385 µs (run 2, after replacing the culprit sort by a top-n pass), **225 µs** (run 4, final code, after making the runaway pass skip hashing and the host scan; p90 358 µs, 16:11:21–16:21:21): pass |
| AC-19 | Pass. The purity grep (with `--exclude-dir=tests`) matches nothing; the byte grep matches only `health/thresholds.rs`; the `from_secs` grep matches only `health/thresholds.rs`; `tray/provisional.rs` is gone |
| AC-20 | Pass locally: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (209 passed, 11 ignored), `bun run typecheck`/`test`/`build`, `bun tauri build --debug`. Largest touched files: `tray/mod.rs` 398, `tray/view_tests.rs` 362, `sampler/worker.rs` 342, `tray/view.rs` 340 lines. `cargo tree -d`: one version (0.3.2 / 0.6.x) of every `objc2*` crate; `Cargo.lock` unchanged |
| AC-21 | Pass. With a temporary `debug!` in `run_fast` (removed before commit), `open -a Finder` then `open -a "Google Chrome"`: `front_pids=[60877]` (Chrome) → `[646]` (Finder) → `[646, 1778, 60877]` (both, plus one more activation in between), 15:59:35–15:59:55 |
| AC-22 | Pass (D13 form, storage Low: ~13 GB available, verdict Strained before the test). Details below |
| AC-23 | Skipped: `memory_pressure -l warn` on a Mac with ~12 GB of free disk risks filling it with swap. Left as an optional owner item |
| AC-24 | Owner check (owner checklist) |

**AC-22, §3.13 step 2.** Frontmost app during the runs: Google Chrome (one
reading showed "zapfast", also not a host); no terminal or IDE was brought to the
front. No `health: windows reset` line and no tick ≥ 1 s late in any run.

| Run | T0 (`yes` × 10) | `health: cpu Ok → Strained` + `tray: process elevation on` | S (first `hot=1`) | `health: runaway on yes` | T1 (`kill`) | `health: cpu Strained → Ok` + `elevation off` |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 15:49:05 | 15:51:18.830 (T0 + 133.8 s) | 15:49:38.876 (T0 + 33.9 s) | 15:54:41.577 (S + 302.7 s, T0 + 336.6 s) | 15:55:07 | 15:58:11.506 (T1 + 184.5 s; no `cpu` line before) |
| 2 (temporary AC-21 log) | 15:59:42 | 16:01:50.893 (T0 + 128.9 s) | 16:00:35.983 (T0 + 54.0 s) | 16:05:36.018 (S + 300.0 s, T0 + 354.0 s) | 16:05:54 | 16:08:55.991 (T1 + 182.0 s) |
| 4 (final code) | 16:11:27 | 16:13:32.350 (T0 + 125.4 s) | 16:12:22.397 (T0 + 55.4 s) | 16:17:27.378 (S + 305.0 s, T0 + 360.4 s) | 16:17:30 | 16:20:33.225 (T1 + 183.2 s) |

All within §3.13's windows (CPU 120–140 s, runaway 300–310 s after S and
330–370 s after T0, recovery 180–200 s). The `step` lines listed
`reasons=[DiskLow,CpuBusy,CpuRunaway]` while both rules held; the verdict stayed
Strained (storage Low), so the flips are the `health: cpu` and elevation lines
(D13). Menu bar screenshots (amber glyph with disk badge at the Strained and the
recovered state, red under the forced level) were taken in the agent's
scratchpad; on this disk-low Mac the glyph is amber throughout, as D13 predicts.

## 8. Implementation log

- **Done:** everything in §2 in one PR with SPEC-0008. `health/` =
  `mod.rs` (types, `elevate_processes`), `thresholds.rs`, `window.rs`,
  `rules.rs`, `runaway.rs`, `causes.rs`, `rank.rs`, `forced.rs`, `engine.rs` +
  `engine_parts.rs`, `forecast/` (SPEC-0008), `tests/`. `sampler/frontmost.rs`,
  `Sample.{epoch, front_pids}`, `ProcessSnapshot.{logical_cpus, present_system}`,
  `AppState.health`, `TrayPublisher { app, engine, forecaster, history_path,
  elevated }`, `render(app, state, report)`, `tray_view(sample, report, …)`,
  `tray/provisional.rs` deleted.
- **Deviations:**
  1. `health/runaway.rs` (R6 state: streaks, carried evaluations, frontmost set,
     `snap_reset_at` until 2026-12-24) and `health/engine_parts.rs` (dimension levels and reason
     building, a child module of `engine`) are extra files, to keep `engine.rs`
     under 400 lines (it would have been ~470).
  2. R6 is evaluated at snapshot times and the evaluation is **carried**: each
     `step` re-applies the last per-app `Eval` to its `RuleState`, so a runaway's
     3-min exit completes on the first step ≥ 180 s after its first clear
     snapshot instead of waiting for the next snapshot.
  3. The spec's `hosts::is_host` is SPEC-0005's existing `hosts::is_dev_host`
     (the module became `pub`).
  4. `RuleState` stores `active: Option<(Instant, u64)>` instead of
     `active` + `since` + `since_wall` (same meaning; no placeholder `Instant`).
     `update` returns a `Transition` for the runaway debug lines.
  5. `HealthReport::forced` reuses the engine's memory culprits when the report
     has a memory reason (so presence causes survive), else computes them from the
     snapshot with measured causes only; its reason's `since_wall` is the
     report's `since` and `value` is `None`.
  6. The first verdict is logged as `health: verdict none → <L>` (the spec lists
     only changes).
  7. `TrayPublisher` keeps SPEC-0006's `elevated` field for the
     `tray: process elevation` line; `took` is measured around `step` with the
     same `Instant` the engine receives as `now`.
  8. The `objc2-app-kit` feature `NSRunningApplication` is listed explicitly; it
     was already on through the crate's default features, so `Cargo.lock` did not
     change.
- **Problems → solutions:**
  - `tray_view` test for "storage Critical at 12 GB" (SPEC-0008 AC-13) expected
    the plain disk line, but §3.5 defines `by_real_free` as storage Critical with
    `available ≥ 10 GB`, which holds in the 10–15 GB hysteresis zone, so the line
    is the real-free form ("Disco: 8,0 GB realmente livres"). Resolved by the
    code review fixes below: `by_real_free` now also needs `real_free < 7 GB`.
  - Debug `took=` medians were above 300 µs under load. The culprit selection
    sorted ~390 rows every step; it is now one top-n pass. The runaway pass hashed
    every row's key and scanned every row against the host list per snapshot; it
    now hashes only when entries exist and checks hosts only for a hot own row.
  - The temporary AC-21 line first drained the frontmost set twice (the second
    drain fed the sample); found while removing it, fixed, and covered by
    `sampler::worker::tests::epoch_and_front_pids`.
- **Follow-ups:**
  - AC-23 (memory stress) and AC-24 (owner) remain; the D13 substitution needs
    the owner's acceptance.

- **Code review fixes (2026-12-20):**
  1. R7 (Hot), R8 (Warm), R9 (LowPower) and R11 (LongUptime) recomputed their
     `since_wall` every step as `wall − (now − start)`, which jittered by 1 s
     (whole-second `wall` and `as_secs`) and drifted by the sleep length after a
     wake (`Instant` stops in sleep, `wall` does not). `hot_start`,
     `warm_start`, `low_power_start` and `uptime_start` are now
     `Option<(Instant, u64)>` with the display time written once on entry, like
     `RuleState`. Test: `thermal_storage::stateless_since_wall_is_written_once`
     (sub-second republish and a new epoch with wall +1 h).
  2. `by_real_free` (§3.5) requires `real_free < STORAGE_CRITICAL_EXIT_REAL_FREE`
     as well (orchestrator decision): Critical at 10–15 GB available with real
     free ≥ 7 GB shows "Disco: 12 GB livres". Tests: `ac8_band_machine`,
     `report::forecast_since_and_critical_gate`,
     `tray::view::tests::health_reasons::tooltip_forecast_hidden_while_storage_critical`.
  3. SPEC-0008's history loader: see SPEC-0008 §8.

## 9. Changes to this spec

Decisions where the health model was ambiguous or contradicted this Mac's facts
are numbered D1–D13 and referenced above.

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | §3.10: `render`'s `match tray.forced { … }` is now `tray::shown_report(forced, report, processes)` (SPEC-0009 §3.2), shared with the panel feed; `TrayPublisher` moved to `tray/publisher.rs` and also bumps `AppState.panel_seq` and emits `health:update` while the panel is open | SPEC-0009 |
| 2026-12-20 | Draft | M2 planning |
| 2026-12-20 | D1: presence-only causes need a pid launched after Breathbar's first snapshot **and** the System row among the reason's culprits | `mds`, `mds_stores`, `backupd`, `softwareupdated` and root `cloudd` run from boot on this Mac (`ps`, 2026-12-20). Presence alone would blame them all the time |
| 2026-12-20 | D2: "for N s" = a streak whose first sample is ≥ N s older than the latest, with no gap above the limit | The model's "oldest sample ≥ N s old" needs an anchor sample; a streak is the same property and O(1) |
| 2026-12-20 | D3: one fixed gap limit, 10 s (2 × the closed 5 s period); 60 s for snapshots | The engine does not know the current interval (2 s or 5 s) and should not |
| 2026-12-20 | D4: the 120 s swap-out window needs no coverage | A partial window only under-counts, so a hit is always real; it also catches a burst right after start |
| 2026-12-20 | D5: byte thresholds are decimal (1 GB = 10⁹ B, 200 MB = 2 × 10⁸ B) | Consistent with ADR-0006 and the existing storage constants; the model writes GB/MB without a base |
| 2026-12-20 | D6: hysteresis per rule; a dimension's level is the max of its active rules | Same levels as dimension-level hysteresis, and every level shown keeps a matching reason during its 3-min exit |
| 2026-12-20 | D7: after a wake or data gap, an uncovered window counts as **clear** for R1, R2, R5 (windows ≤ `EXIT_HOLD`) and as **unknown** for R3 (600 s) and R6 (300 s): the rule keeps its state, with no clear evaluation, until its window can be covered again (R3 is clear at once when `pressure_pct` < 70; R6 when the app is not hot, frontmost or gone). Levels are kept across a wake | The model says such a condition "is false", and with the 3-min hold that is safe for short windows. For R3/R6 the window cannot be re-covered inside the hold, so "clear" would drop the level 180 s after every wake and bring it back later (review #0; orchestrator decision) |
| 2026-12-20 | D8: no reasons when the verdict is Ok; Info reasons only next to a real problem | UX §3.2 ("Nada pesando agora") and the model's uptime rule |
| 2026-12-20 | D9: transient causes label culprits (friendly name, `temporary`) instead of being reasons of their own | The model's "lowers the alarm in the wording, level unchanged"; the three slots go to causes |
| 2026-12-20 | D10: an own row counts as frontmost when any terminal/IDE host was frontmost | Own rows have no window; without this, a watched `cargo build` would be reported as running "in the background" |
| 2026-12-20 | D11: `Sample.epoch` signals wake; the windows reset on change | `Instant` does not advance during sleep, so a gap test cannot see a sleep |
| 2026-12-20 | D12: `new(history: DiskHistory)` and `step(sample, processes, now: Instant, wall: Option<WallTime>)` with SPEC-0008's types; display times from `sample.wall`; runaway in core units = `cpu_pct × logical_cpus` | The per-app rule needs the snapshot; one wall source (`Sample.wall`) for both specs, deterministic on republishes, no chrono; SPEC-0005's `cpu_pct` is whole-Mac normalised |
| 2026-12-20 | D13: on a Mac whose storage is already Low, the M2 stress-test exit ("flips the verdict and recovers after 3 min") is met by the `health: cpu` transition and `tray: process elevation on/off` lines; the owner accepts this or runs AC-24 with storage Ok | This Mac has ~14 GB available, so the verdict is Strained before the test starts and CPU alone cannot flip it |
| 2026-12-20 | Revised after independent review | Report types defined in §3.4 (`HealthReport`, `Dims`, `DimState<L>`, full `ReasonKind`, `Severity`, `StorageLevel`, `Dimension`, derives) (#4). D7 rewritten: R3/R6 uncovered windows are `Eval::Unknown`, not clear; new AC-10 cases for R1/R3/R6 across a wake and a gap; `snap_reset_at` (#0). SPEC-0008 contract adopted: `new(DiskHistory)`, `step(…, wall: Option<WallTime>)`, `disk_history()`, `HealthReport.{forecast, disk_history_changed}`, `ReasonKind::DiskForecast { days }` as Info reason text only (FR-43, never a level); display times from `sample.wall`, not `now_unix()` at publish (#5). Purity rule and AC-19 grep scoped by path (`forecast/clock.rs`, `forecast/file.rs`, `tests/`) (#2). AC-19 threshold grep bounded and `from_secs` limited to `health/` and `tray/` (#3). Runaway stress window T0 + 330–370 s, plus an exact check from the first `hot=` ≥ 1 line (#1). Non-host frontmost precondition (#7). D13 for the disk-low exit, roadmap and owner-checklist items (#6). AC-7 reworded (#10). §3.9 AC-15 → AC-21 (#11). Gap-reset log line, rerun rule and §6 risk (#8, uncertain, applied as docs and logging only). Presence-gate false-positive risk recorded in §6 (#9, uncertain, not hardened) | Independent review of SPEC-0007 and the orchestrator's cross-spec decisions |
| 2026-12-20 | Cross-spec alignment (SPEC-0007/0008) | Binding cross-spec decisions. `step(&mut self, sample, processes, forecast: Option<&Forecast>, now: Instant, wall: u64)`; `new()` takes no history; `disk_history()` and `HealthReport.disk_history_changed` removed; `HealthReport.forecast` is the gated value, copied unchanged by `forced`. `ReasonKind::DiskForecast` is a unit variant (`value = Some(days)`, `since_wall` per SPEC-0008 §3.5) and joins the §3.5 and §3.8 lists. D12 changes accordingly: display times come from the (`now`, `wall`) pair, not `sample.wall`. Purity: SPEC-0008's clock and file I/O move to `src-tauri/src/forecast_io.rs`; the AC-19 `clock.rs` / `file.rs` exclusions are removed (`std::fs` added to the grep). Order: SPEC-0008's pure parts first or in the same PR; one PR for both recommended (header, §6). `TrayPublisher { app, engine, forecaster, history_path }`, observe → save → step → render, history loaded before `sampler::spawn`; reason-line fallback arm for Info kinds. Q7 answered by SPEC-0008. `reason.*` keys owned by SPEC-0010 (§6) |
| 2026-12-20 | Implementation deviations (§8): `runaway.rs` and `engine_parts.rs` added; R6 evaluations carried between snapshots; `is_dev_host` for `is_host`; `RuleState` field layout; `forced` culprit source; first verdict log line; explicit `NSRunningApplication` feature | Implementation (one PR with SPEC-0008) |
| 2026-12-20 | Code review fixes | §3.5 `by_real_free` also needs `real_free < STORAGE_CRITICAL_EXIT_REAL_FREE`, so the 10–15 GB exit zone with real free ≥ 7 GB uses the available wording (orchestrator decision; AC-8 case added). R7–R9/R11 display times stored on entry instead of recomputed each step (§3.4 "written only when its state changes"; 1 s jitter and post-sleep drift). See §8 |
| 2026-12-20 | Changed by SPEC-0012 | §3.5: `rules::by_real_free` is re-exported as `health::by_real_free`, the one predicate also used by `panel_dto/storage.rs` (`StorageDto.byRealFree`); behaviour unchanged |
| 2026-12-20 | Changed by SPEC-0015 | `DimState.clearing` (memory and CPU: the level is kept only by `EXIT_HOLD`, every active rule at that level has `clear_since`; thermal and storage always false; `RuleState::clearing`, `Runaway::all_clearing`) and `HealthReport.runaways: Vec<Runaway { key, name, since_wall }>` (every active R6, untruncated, sorted by key). `forced` copies `runaways` and clears `clearing` on memory, CPU and thermal. Tests in `health/tests/notify_fields.rs` (SPEC-0015 AC-9) |
| 2026-12-21 | Status header lists AC-23 (optional owner item) | Docs refresh: §4 had AC-23 open but the header left it out |
| 2026-12-24 | R6: an active runaway holds again after `RUNAWAY_RESUME_FOR` (60 s) hot in the background, unless its app was frontmost (replaces the `snap_reset_at` case); an own row also counts as frontmost by its own pids (§3.2, §3.3, §3.6 "Uncovered windows" and Runaway, AC-6, AC-10, AC-11) | Post-release audit: the 180 s exit hold is shorter than the 300 s streak, so one quieter snapshot ended a runaway that was still going and brought it back 2 min later; the Android emulator, with its window in front, was reported as running "in the background" |
| 2026-12-25 | Changed by [SPEC-0029](SPEC-0029-memory-level.md): R4 (swap-outs) is Strained; the new R4c is Critical, when macOS has also reported pressure for 30 s. `SWAPOUT_CRITICAL_BYTES` renamed `SWAPOUT_HEAVY_BYTES`; `SWAPOUT_CRITICAL_WARN_FOR` and `EASING_AFTER` added. §3.8: a cause that is still going on comes before one that is only held. `HealthReport.leading`; the memory line of the log carries the values; the tooltip words of a Strained `Swapping`. AC-4, AC-11 and AC-15 follow | Owner decision D1: 45 of 54 entries into Critical came straight from OK, with no pressure reported by macOS for 60 s |
