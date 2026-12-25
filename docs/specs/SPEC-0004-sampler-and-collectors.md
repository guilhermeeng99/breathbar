# SPEC-0004: Sampler and collectors

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending) |
| Milestone | M1 |
| Requirements | NFR-1, NFR-2, NFR-3 (system values), inputs for FR-2 and FR-5 |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0004](../architecture/decisions/0004-memory-pressure-and-footprint.md), [ADR-0006](../architecture/decisions/0006-storage-thresholds.md), [ADR-0008](../architecture/decisions/0008-platform-target.md) |
| Depends on | [SPEC-0002](SPEC-0002-menu-bar-and-panel.md) (panel shown/hidden). Followed by SPEC-0005 (process snapshot) and SPEC-0006 (tray rendering), which plug into the scheduler and `AppState` defined here |
| Branch / PR | `spec/0004-sampler-and-collectors` / #13 |
| Created / Done | 2026-12-20 / — |

## 1. Summary

Breathbar needs real numbers before it can say anything. This spec adds a sampler
thread in Rust that reads, cheaply and without root, the system values the menu bar
needs: memory pressure, the memory breakdown, swap, total CPU, thermal state, Low
Power Mode, uptime and the two disk numbers (Finder's "available" and the real free
space). It runs at utility priority on a schedule that is slow while the panel is
closed and faster while it is open. It pauses while the Mac sleeps and reacts at once
to thermal and power changes. The latest values live in one shared `AppState`.
After every tick a publisher is called; SPEC-0006 turns that call into the icon,
tooltip and accessibility label.

Nothing user-visible changes in this spec alone. In debug builds every sample is
logged, and a script compares the values with `sysctl`, `vm_stat`, `top`, `df` and
`diskutil` (NFR-3).

## 2. Scope

**In scope**
- `src-tauri/src/sampler/`: the `Sample` types, four collectors (memory, CPU, disk,
  system), a typed `sysctlbyname` helper, the scheduler (a pure state machine plus a
  thin worker thread), drift statistics, and the main-thread notification observers.
- `src-tauri/src/state.rs`: `AppState` and its lock helper.
- Panel → sampler signal: `panel.rs` tells the sampler when the panel is shown or
  hidden, so the cadence changes.
- Sleep/wake pause (NSWorkspace), event-driven thermal and power changes
  (NSProcessInfo).
- Drift measurement for App Nap (NFR-2), logged every 10 minutes.
- The scheduler slot and cadences for the process job (filled by SPEC-0005).
- `scripts/check-sampler.sh`: compares a live sample with command-line tools.
- `scripts/measure-idle.sh`: the NFR-1 idle measurement of AC-7 (the release
  bundle launched through LaunchServices, plus the WebKit processes it is
  responsible for).
- Millisecond log timestamps: `log_plugin` in `lib.rs` gets a `.format(...)` so
  every log line carries `HH:MM:SS.mmm` (§3.13). AC-6, AC-9, AC-10 and SPEC-0006
  AC-23 need sub-second timing.
- The `setup()` order in `lib.rs` for the state the sampler touches (§3.3).

**Out of scope**
- Process list, per-app memory and CPU, icons (SPEC-0005).
- Level, icon, title, tooltip, accessibility label, i18n (SPEC-0006).
- Health engine, hysteresis, windows, swap-growth rules (SPEC-0007, M2). This spec
  only provides the inputs, including a cumulative swap-out counter for the engine's
  windows (§3.2).
- Disk forecast and its daily samples (SPEC-0008).
- IPC: no new command or event. The panel gets data in M3 (`get_snapshot`).
- An event-driven `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE` source. Polling the sysctl
  costs microseconds (§3.11); the review recommended polling for v1.
- Slowing down on screen lock or display sleep. The Mac still works then, and a
  5 s tick is already cheap. Only system sleep pauses the sampler.
- Frontmost-app tracking for the runaway rule (SPEC-0007).
- Any App Nap opt-out (§3.9, §6).

**Docs to update** (in the PR that implements this spec; this spec does not edit
them itself):
- `docs/architecture/overview.md` § Sampling schedule: the process row's "every 5 s
  while verdict ≠ OK" becomes "every 5 s while `elevate_processes`" (true only when
  the level is not OK because of memory, CPU or thermal, never for storage alone;
  §3.6 rule 9). Add one line: all slower
  jobs run on the fast tick's wake-ups (§3.6 rule 3).
- `docs/architecture/metrics-collection.md`: name `swapouts_total` (bytes since
  boot) as the engine's swap input and `swapouts_per_sec` (bytes/s) as display only.
- `docs/product/health-model.md` §1: point `swapout_rate` at `swapouts_total`
  (no change of meaning).

## 3. Design

### 3.1 Module layout and data flow

```mermaid
flowchart LR
    subgraph main[Main thread]
        O[observers.rs<br/>NSWorkspace sleep/wake<br/>NSProcessInfo thermal/power]
        P[panel.rs<br/>shown / hidden]
    end
    subgraph worker[Sampler thread, QoS utility]
        S[schedule.rs<br/>pure state machine] --> W[worker.rs<br/>runs jobs]
        W --> C[memory.rs · cpu.rs<br/>disk.rs · system.rs]
    end
    O -- Msg --> W
    P -- Msg --> W
    W -- "store latest" --> A[(state.rs<br/>Mutex&lt;AppState&gt;)]
    W -- "publish(unlocked clone)" --> T[Publisher<br/>SPEC-0006: tray::render]
    T -- "elevate_processes" --> S
```

- All messages go through one `std::sync::mpsc::Sender<Msg>`. `Sender` is `Send +
  Sync`, so it can be captured by Objective-C blocks and stored in Tauri state.
- The worker blocks in `Receiver::recv_timeout(deadline − now)`. A message wakes it
  early; a timeout means a job is due. There is no other timer and no busy loop.

### 3.2 Types (`sampler/mod.rs`)

These are the shared-contract names used by SPEC-0005 and SPEC-0006.

```rust
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub at: Instant,              // when the fast job read memory/CPU (see §3.8 on sleep)
    pub wall: u64,                // unix seconds (SystemTime), for logs and M2 daily samples
    pub memory: MemorySample,
    pub cpu: CpuSample,
    pub disk: Option<DiskSample>, // own, slower cadence; last value carried; None until first read
    pub thermal: ThermalState,
    pub low_power: bool,
    pub uptime_secs: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MemorySample {
    pub pressure: PressureLevel,  // kern.memorystatus_vm_pressure_level 1/2/4
    pub pressure_pct: u8,         // 100 − kern.memorystatus_level, clamped to 0..=100
    pub total: u64,               // bytes, hw.memsize
    pub used: u64,                // app + wired + compressed
    pub app: u64,                 // (internal − purgeable) × page
    pub wired: u64,               // wire_count × page
    pub compressed: u64,          // compressor_page_count × page
    pub cached: u64,              // (external + purgeable) × page
    pub swap_used: u64,           // vm.swapusage xsu_used
    pub swap_total: u64,          // vm.swapusage xsu_total
    pub swapouts_per_sec: f64,    // BYTES per second since the previous fast tick; 0.0 on the first tick and after wake
    pub swapouts_total: u64,      // NEW (contract refinement): cumulative swapped-out BYTES since boot
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressureLevel { Normal, Warn, Critical }

#[derive(Clone, Debug, PartialEq)]
pub struct CpuSample { pub total_pct: f32 } // 0..=100 of the whole Mac (all cores)

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskSample {
    pub capacity: u64,   // NSURLVolumeTotalCapacityKey on "/"
    pub available: u64,  // NSURLVolumeAvailableCapacityForImportantUsageKey on "/" (Finder's number)
    pub real_free: u64,  // statfs("/System/Volumes/Data"): f_bavail × f_bsize
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThermalState { Nominal, Fair, Serious, Critical }
```

**Contract refinement: `swapouts_total`.** The health model computes the swap-out
rule over a **120 s window** and says rates are "computed over the whole window,
never per sample" ([health model §1](../product/health-model.md#1-memory-the-main-slow-signal)).
A per-tick rate cannot be summed exactly across skipped or late ticks, so the engine
needs the cumulative counter. It is `vm_statistics64.swapouts × page size`, read in
the same call, so it costs nothing. `swapouts_per_sec` stays for logs (and later
display), and is now defined as **bytes** per second (0.0 on the first fast tick and on
the first fast tick after wake).

**The M1 provisional level uses no swap field.** The swap rule needs the 120 s
window, which only the M2 engine (SPEC-0007) computes from `swapouts_total`.
SPEC-0006's provisional level reads pressure, thermal and storage only.

`Sample` has no `serde` derive: it never crosses IPC in M1. M3 defines its own DTO.

### 3.3 `AppState` (`src-tauri/src/state.rs`)

```rust
#[derive(Clone, Debug, Default)]
pub struct AppState {
    pub latest: Option<Sample>,
    // SPEC-0005 adds: pub processes: Option<ProcessSnapshot>,
}
pub type SharedAppState = Mutex<AppState>;

/// Poison-tolerant lock, like panel.rs: a panic elsewhere must not stop sampling.
pub fn lock(state: &SharedAppState) -> MutexGuard<'_, AppState>;
```

- Managed once in `setup` with `app.manage(SharedAppState::default())`, before the
  sampler starts.
- **Setup order** in `lib.rs` `setup()` (shared with SPEC-0006; the sampler is
  last, so everything it touches already exists):
  1. `app.manage(I18n)` (SPEC-0006);
  2. `app.manage(SharedAppState::default())`;
  3. `app.manage(TrayState)` (SPEC-0006);
  4. `panel::init`;
  5. `tray::create`;
  6. `sampler::spawn(app.handle(), publisher)?`, which also registers the
     observers (§3.8) and manages the `SamplerHandle` itself. `setup` propagates
     its `std::io::Result` error with `?` (thread creation failed: the app does not
     start half-working).

  Until SPEC-0006 lands, steps 1 and 3 do not exist and the order of the rest is
  unchanged. A `notify` sent before step 6 (none is expected) is a logged no-op.
- **Lock rule** (same as SPEC-0002): never hold the lock across an AppKit, tray or
  Tauri call. The worker writes `latest`, clones the state, releases the lock, then
  publishes the clone. **The publisher (`tray::render`) always receives an
  unlocked clone**; no `AppState` lock is held while it runs, so there is no lock
  order between `AppState` and SPEC-0006's `TrayState` (which has its own `Mutex`).
  The clone is small (one `Sample` now; a few hundred `AppUsage` rows after
  SPEC-0005) and happens at most once per tick.
- `PanelState` stays separate in `panel.rs`. The sampler does not read it; it learns
  about the panel from messages (§3.7).

### 3.4 sysctl helper (`sampler/sysctl.rs`)

```rust
/// Reads a fixed-size sysctl. Fails if the kernel returns a different size,
/// so a type mistake is an error, not garbage.
pub fn read<T: Copy>(name: &CStr) -> Result<T, CollectError>;
```

Implemented with `libc::sysctlbyname` into a buffer **twice the size of `T`**
(`MaybeUninit<[T; 2]>`, `oldlen = 2 × size_of::<T>()`). It checks the return code
(errno into `Sysctl`) and then that the returned length equals `size_of::<T>()`
(else `SysctlSize`); only then is the first element read.

The oversized buffer is what makes the size check work. With `oldlen` exactly
`size_of::<T>()` the kernel converts on purpose instead of failing: measured here,
`hw.pagesize` with a 4-byte buffer returns rc 0, len 4 and the value 16384, and
`hw.memsize` with a 4-byte buffer fails with `ERANGE` (a `Sysctl` error, not a size
error). With a larger buffer the kernel returns the native size: `hw.pagesize` 8
(buffer 8), `hw.memsize` 8 (buffer 16), `kern.memorystatus_level` and
`kern.memorystatus_vm_pressure_level` 4 (buffer 8), `vm.swapusage` 32 (buffer 64),
`kern.boottime` 16 (buffer 32). So reading `hw.pagesize` as `u32` (buffer 8,
returns 8) is a `SysctlSize` error. A size query with a NULL buffer would also work
but costs a second syscall per read.

Sizes measured on this Mac (macOS 27.0.1, M-series, 2026-12-20):

| Name | Type | Bytes returned | Value here |
| --- | --- | --- | --- |
| `kern.memorystatus_vm_pressure_level` | `i32` | 4 | 1 |
| `kern.memorystatus_level` | `i32` | 4 | 77 (`memory_pressure -Q`: "free percentage: 77%") |
| `hw.memsize` | `u64` | 8 | 17179869184 |
| `hw.pagesize` | **`u64`** | **8** | 16384 |
| `vm.swapusage` | `libc::xsw_usage` | 32 | total 0, used 0 |
| `kern.boottime` | `libc::timeval` | 16 | matches `sysctl kern.boottime` |

`hw.pagesize` is 8 bytes, not 4. Reading it into a 4-byte buffer "works" only
because the kernel down-converts the value; that would silently hide a type mistake
for a value that does not fit, so the helper rejects it (AC-1).

`CollectError` is one small enum: `Sysctl { name, errno }`, `SysctlSize { name,
expected, got }`, `Mach { call, kr }`, `Statfs { errno }`, `Foundation(String)`,
`Unexpected { what, value }`. It implements `Display` for logs.

### 3.5 Collectors

Each collector is one file with a **pure** part (maths and parsing over plain
structs, unit-tested on any machine) and a **thin FFI** part. The FFI part only
copies the raw numbers into the plain struct.

#### Memory (`memory.rs`)

FFI, every fast tick:
1. `kern.memorystatus_vm_pressure_level` and `kern.memorystatus_level` (§3.4).
2. `mach2::mach_host::host_statistics64(host, libc::HOST_VM_INFO64, …)` into a
   `mach2::vm_statistics::vm_statistics64` with
   `count = mach2::host_info::HOST_VM_INFO64_COUNT`. Check `kr == KERN_SUCCESS`.
3. `vm.swapusage` → `xsw_usage`.

Read once at start: `hw.memsize`, `hw.pagesize`, and the host port
`mach2::mach_init::mach_host_self()`. The host port is cached for the life of the
thread: every `mach_host_self()` call adds a send-right reference.

The FFI copies into a plain `VmCounts { internal, purgeable, wire, compressor,
external, swapouts }` (all `u64`). The pure part:

```rust
pub fn pressure_level(raw: i32) -> Result<PressureLevel, CollectError>; // 1, 2, 4; anything else is an error
pub fn pressure_fallback(raw: i32, last: Option<PressureLevel>) -> PressureLevel; // used only after an error
pub fn pressure_pct(memorystatus_level: i32) -> u8;                     // 100 − level, clamped
pub fn breakdown(c: &VmCounts, page: u64, total: u64) -> Breakdown;     // app, wired, compressed, cached, used
pub fn swapout_rate(prev: Option<(Instant, u64)>, now: (Instant, u64)) -> f64; // bytes/s
```

- `app = (internal − purgeable) × page`, saturating at 0.
- `used = app + wired + compressed`. This is sysinfo's `used_memory()` formula and
  Activity Monitor's "Memory Used".
- `swapout_rate` returns 0.0 when there is no previous point, when `dt ≤ 0`, or when
  the counter went backwards (it never should; logged at `warn`).
- An unknown pressure value fails **only the `pressure` field**, never the whole
  fast job: `pressure_level` returns the error, which is logged at `error` (§3.10,
  rate-limited), and the field gets `pressure_fallback(raw, last)`, a conservative
  mapping: `raw > 4` → `Critical`; `raw == 3` → `Warn`; anything else (0, negative,
  …) → the last known level, or `Warn` if there is none yet. Never a silent
  `Normal`. The rest of the `Sample` (breakdown, swap, CPU, thermal, low power,
  uptime) is still published.

Checked on this Mac: `HOST_VM_INFO64_COUNT` is 104 and the kernel returned 104, so
mach2 0.8.1's struct matches the macOS 27 revision. Formulas checked against
`vm_stat` in the same second: internal pages = "Anonymous pages" (285029),
purgeable 18828, giving app 4.36 GB; wired 142751 pages = 2.34 GB; compressor 73499
pages = 1.20 GB.

#### CPU (`cpu.rs`)

FFI: `mach2::mach_host::host_processor_info(host, libc::PROCESSOR_CPU_LOAD_INFO,
&mut ncpu, &mut info, &mut count)`. The result is `ncpu × CPU_STATE_MAX` (4) `u32`
ticks: user, system, idle, nice (`libc::CPU_STATE_*`). Copy them into
`Vec<[u32; 4]>`, then always free the array with
`mach2::vm::mach_vm_deallocate(mach2::traps::mach_task_self(), info as u64,
count as u64 × 4)` — also on the error path after a successful call. A
`Drop` guard does this, so an early return cannot leak.

Pure part:

```rust
pub fn total_pct(prev: &[[u32; 4]], cur: &[[u32; 4]]) -> Option<f32>;
```

- Deltas use `wrapping_sub` (the counters are `u32` and wrap).
- busy = user + system + nice; total = busy + idle; `pct = busy / total × 100`.
- `None` when the core count changed or the total delta is 0. The worker then keeps
  the previous value and logs at `debug`.
- The first fast tick needs a baseline: the worker reads one at thread start and
  after every wake, and the first tick runs 1 s later (§3.6).

Checked here: 10 cores (4 P + 6 E), 100 ticks/s per core. Over the same 2 s window,
`total_pct` gave 20.1% and `top -l 2 -s 2` gave 21.4% (17.6 user + 3.8 sys).

#### Disk (`disk.rs`)

Two reads with different cadences (§3.6):

- **Real free** (`statfs`): `libc::statfs("/System/Volumes/Data")` →
  `f_bavail × f_bsize` (saturating). Here: 12 993 818 624 bytes; `df -k` reported
  12 717 600 KiB = 13 022 822 400 bytes a moment later.
- **Available and capacity** (Foundation):

  ```rust
  let url = NSURL::fileURLWithPath(&NSString::from_str("/"));   // new object each call
  let keys = NSArray::from_slice(&[
      unsafe { NSURLVolumeAvailableCapacityForImportantUsageKey }, // extern statics need unsafe (edition 2024)
      unsafe { NSURLVolumeTotalCapacityKey },
  ]);
  let values = url.resourceValuesForKeys_error(&keys)?;           // safe fn in objc2-foundation 0.3.2
  // each value: values.objectForKey(key)?.downcast::<NSNumber>()?.longLongValue()
  ```

  A **new `NSURL` every call**: `NSURL` caches resource values for the object's
  lifetime, so reusing one would return stale numbers. Negative or missing values
  are `CollectError::Foundation`.
  Here: available 14 528 483 328, capacity 494 332 366 848 (equal to
  `diskutil info /` "Container Total Space").

**Choice: `NSURL` directly, not `sysinfo`.** sysinfo's `Disk::available_space()`
reads the same key (`kCFURLVolumeAvailableCapacityForImportantUsageKey`, sysinfo
0.40.5 `src/unix/apple/disk.rs`), but `Disks::new_with_refreshed_list()` walks every
mounted volume with `getfsstat` and reads several keys for each. We need one key on
one volume, so the direct call is cheaper and does not depend on sysinfo's disk
feature. sysinfo is added by SPEC-0005 for processes only.

**Cost.** The Foundation call is not free: 35–44 ms wall time for the first call in
a process, then about 10 ms per call (measured 9–11 ms). That is why it runs every
5 minutes, on wake and when the panel opens, never on the fast tick. `statfs` costs
microseconds.

Pure part: `fn real_free(bavail: u64, bsize: u64) -> u64`, `fn merge(prev:
Option<DiskSample>, update: DiskUpdate) -> Option<DiskSample>`. `DiskSample` stays
`None` until both reads have succeeded once; afterwards each read updates its own
fields and the other fields are carried.

#### System (`system.rs`)

- Thermal: `NSProcessInfo::processInfo().thermalState()` →
  `NSProcessInfoThermalState` (raw 0..=3 = `Nominal`, `Fair`, `Serious`,
  `Critical`). `NSProcessInfo` is `Send + Sync` in objc2-foundation 0.3.2, so the
  worker thread can call it. Pure mapping `fn thermal(raw: isize) ->
  Result<ThermalState, CollectError>`; other values are an error. As for pressure,
  the error affects only this field: it is logged and the field gets `fn
  thermal_fallback(raw: isize, last: Option<ThermalState>) -> ThermalState`
  (`raw > 3` → `Critical`; anything else → the last known state, or `Fair` if there
  is none). The rest of the `Sample` is published.
- Low Power Mode: `NSProcessInfo::processInfo().isLowPowerModeEnabled()`.
- Uptime: `kern.boottime` (`timeval`) and `SystemTime::now()`. Pure `fn
  uptime_secs(now_unix: u64, boot_sec: i64) -> u64` (saturating; a clock set before
  boot time gives 0). `NSProcessInfo::systemUptime` is not used: it needs the
  `NSDate` feature and does not count sleep, while users mean "since the last
  restart".
- These are read on every fast tick (cheap) **and** right after a thermal or power
  notification (§3.7).

### 3.6 Scheduler (`sampler/schedule.rs`, pure)

The scheduler is a state machine with no I/O and no clock of its own. Every input
carries `now: Instant`, so tests drive it with synthetic times.

```rust
pub enum Job { Fast, DiskFree, DiskAvailable, Processes }
pub enum Event { Start, Due, DarkWake, PanelShown, PanelHidden, WillSleep, DidWake, SystemChanged }

pub struct Plan { pub run: JobSet, pub rebaseline: bool }

impl Scheduler {
    pub fn new(now: Instant) -> Self;
    pub fn handle(&mut self, event: Event, now: Instant) -> Plan;
    pub fn deadline(&self) -> Instant;       // when the worker must wake next
    pub fn set_elevated(&mut self, elevated: bool); // RenderOutcome.elevate_processes (§3.7)
}
```

`JobSet` iterates in one fixed order: **`Fast`, `DiskFree`, `DiskAvailable`,
`Processes`**. Within one plan `Fast` therefore always runs before `Processes`, so
the process job can use this tick's `MemorySample.used` (§3.7).

**Cadences** (from the [overview](../architecture/overview.md#sampling-schedule)):

| Job | What it reads | Panel closed | Panel open |
| --- | --- | --- | --- |
| `Fast` | memory, swap, CPU, thermal, low power, uptime | 5 s | 2 s |
| `DiskFree` | `statfs` | 60 s | 10 s |
| `DiskAvailable` | `NSURL` keys | 300 s, plus on wake | on open (then the 300 s cadence continues) |
| `Processes` | SPEC-0005 | 30 s; 5 s while `elevated` | 2 s |

Every period is a multiple of the `Fast` period of the same panel state (closed:
5 | 30, 60, 300; open: 2 | 2, 10, 300). The rules use that to keep all jobs on
`Fast`'s wake-ups.

**Rules** (each one is a unit test, AC-12):
1. **Start.** Before `Scheduler::new(now)`, the worker primes:
   `ProcessSampler::new()` (SPEC-0005, one priming refresh) and then the CPU
   baseline; `now` is read **after** priming. `Start` returns `rebaseline = true`
   and no job. All four jobs are due together at `now + 1 s`, so the first CPU delta
   covers a real interval and the first `Processes` job comes ≥ 250 ms after the
   priming refresh (sysinfo needs ≥ 200 ms, SPEC-0005). They run in the `JobSet`
   order: `Fast` first, then `DiskFree` and `DiskAvailable`, then `Processes`.
   `now + 1 s` is the first point of the **fast grid** (rule 3).
2. **Due.** Runs every job whose deadline is ≤ `now + 250 ms`, in `JobSet` order.
3. **Fast grid and snapping.** `Fast`'s next deadline = previous deadline + period;
   if that is already in the past (late wake, long job), it becomes `now + period`
   (the grid moves; missed ticks are **never caught up** in a burst). Every other
   job's next deadline is `snap(t)`, where `t` is the job's natural next time
   (previous deadline + period, or as the rules below say) and `snap(t)` is the
   first future `Fast` deadline ≥ `t − 250 ms`. In steady state snapping changes
   nothing (periods are multiples); after any transition it puts the job back on a
   `Fast` wake-up. So with the panel closed the worker wakes **only** on the fast
   grid (every 5 s) and on messages, never in between (AC-12).
4. **Panel shown.** Runs `Fast`, `DiskFree`, `DiskAvailable` and `Processes` now,
   in that order, so the panel opens on fresh numbers. The fast grid restarts at
   `now + 2 s`; the others get `snap(now + open period)` (`DiskAvailable`:
   `snap(now + 300 s)`).
5. **Panel hidden.** No job runs. `Fast`'s next deadline becomes `last Fast run +
   5 s` (or `now` if that has passed) and the grid continues from there. Every
   other job gets `snap(last run + closed period)`.
6. **WillSleep.** Pauses: `handle` returns no jobs and `deadline()` is
   `now + 30 min` (safety net, §3.8). `Due` events while paused run nothing.
7. **DidWake.** Resumes: `rebaseline = true`. The fast grid restarts at `now + 1 s`,
   and `DiskFree` and `DiskAvailable` are due at that same point (disk use often
   changes across sleep: snapshots, iCloud), so the wake costs one wake-up.
   `Processes` gets `snap(last run + period)`. A `DidWake` while not paused is
   treated the same (harmless).
8. **SystemChanged** (thermal or power notification), **trailing-edge coalesced**:
   if no event-driven `Fast` ran in the last 1 s, `Fast` runs now. Otherwise a
   one-shot extra deadline is set at `last event-driven Fast run + 1 s` (if not
   already set); further notifications before it fires change nothing, and when it
   fires `Fast` runs (merged with a grid `Fast` within 250 ms, rule 2). So a change
   that arrives 0.5 s after the first is read at most 1 s after the first, never
   dropped. These extra runs do not move the fast grid.
9. **Elevated.** `set_elevated(e)` takes `RenderOutcome.elevate_processes` (§3.7):
   true only when the level is not OK **because of memory, CPU or thermal**, never
   for storage alone (so a Mac with a low disk keeps the 30 s process cadence and
   the NFR-1 budget). `true` gives the closed `Processes` job
   `snap(last run + 5 s)`; `false` gives `snap(last run + 30 s)`. While the panel is
   open it has no effect (2 s).
10. **Paused safety net.** If `Due` arrives while paused and the pause has lasted
    30 min of **awake** time (`Instant` does not advance during sleep, §3.8), the
    scheduler resumes as on `DidWake` and the worker logs a `warn` ("no didWake
    received"). That covers a lost notification without polling during sleep.
    Dark wakes (maintenance with the lid closed) count as awake time but send no
    `didWake`, so on a timeout while paused the worker first asks CoreGraphics
    whether the main display is asleep (`system::display_asleep`). If it is, the
    event is `DarkWake` instead of `Due`: the pause goes on and the 30 min start
    again. A Mac with no display counts as awake.

`Processes` is part of the planner now so its cadence is tested once. Until
SPEC-0005 lands, the worker's process runner and the priming step are no-ops.

### 3.7 Worker thread and messages (`sampler/worker.rs`, `sampler/mod.rs`)

```rust
pub enum Msg { PanelShown, PanelHidden, WillSleep, DidWake, SystemChanged }

pub struct SamplerHandle { tx: Sender<Msg> }   // managed state
pub fn notify(app: &AppHandle, msg: Msg);      // no-op + debug log if the handle is not managed

/// Called after each wake that ran a job, with an unlocked clone of AppState.
/// Returns RenderOutcome.elevate_processes (rule 9).
pub trait Publisher: Send + 'static {
    fn publish(&mut self, state: &AppState) -> bool;
}

// Defined by SPEC-0006 (shared contract):
// pub struct RenderOutcome { pub level: Level, pub elevate_processes: bool }
// pub fn tray::render(app: &AppHandle, state: &AppState) -> RenderOutcome;

/// Starts the thread, registers the observers and calls app.manage(SamplerHandle).
/// setup() calls it last, as `sampler::spawn(app.handle(), publisher)?`.
pub fn spawn(app: &AppHandle, publisher: impl Publisher + Send + 'static) -> std::io::Result<()>;
```

**Thread setup.** `std::thread::Builder::new().name("breathbar-sampler")`. The
first thing the thread does is
`libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0)`
(returned 0 in the experiment). A non-zero return is logged at `error` and the thread
continues at the default class. No other thread is created.

**Loop.**

```text
procs = ProcessSampler::new()            // SPEC-0005 priming refresh (no-op until then)
sched = Scheduler::new(now()); plan = sched.handle(Start, now()); execute(plan)   // rule 1
loop {
    match rx.recv_timeout(sched.deadline().saturating_duration_since(now())) {
        Ok(msg)            => plan = sched.handle(msg.into(), now()),
        Err(Timeout)       => {                       // rule 10
            event = if sched.paused() && display_asleep() { DarkWake } else { Due }
            if event == Due { drift.record(now() − sched.deadline()) }
            plan = sched.handle(event, now())
        }
        Err(Disconnected)  => break,     // defensive only: never happens in the app (below)
    }
    execute(plan)
}

execute(plan):
    if plan.rebaseline { cpu.baseline = read ticks; memory.prev_swapouts = None }
    for job in plan.run (order Fast, DiskFree, DiskAvailable, Processes; errors §3.10):
        Processes: procs.refresh(used) where used = this plan's MemorySample.used if
                   Fast ran and succeeded, else latest Sample's memory.used;
                   skipped (debug log) if there is no MemorySample yet
    log the "ran" line (§3.10)
    if any job ran:
        build Sample from the latest parts (Fast must have succeeded at least once)
        log the "sample" line at debug (§3.10), whatever the publisher
        lock state → latest = Some(sample) (and processes) → snapshot = clone → unlock
        elevate = publisher.publish(&snapshot); sched.set_elevated(elevate)
```

- If `ProcessSampler::new()` returns `Err`, it is logged at `error` (SPEC-0005),
  `AppState.processes` stays `None` and the `Processes` job is a no-op; everything
  else runs.
- **Thread lifetime.** The thread is never joined and ends only with the process.
  The managed `SamplerHandle` and every observer block (kept alive by the
  notification centre, §3.8) hold a `Sender`, so `Disconnected` never happens in the
  app; the `break` is a defensive path only. Tests that need the loop to end drive
  `execute` and the `Scheduler` directly (AC-11) instead of relying on dropped
  senders.
- A `Sample` is only built once `Fast` has succeeded once. Disk-only wakes publish a
  `Sample` with the last fast values and the new disk values; `Sample.at` keeps the
  fast job's time, so consumers can tell how old memory and CPU are.
- **The `sample` log line is the worker's**, not the publisher's: the worker logs
  it at `debug` right after each `Sample` is built, before publishing, whichever
  publisher is installed. So it stays after SPEC-0006 swaps the publisher.
- **Publisher in this spec:** `LogPublisher` does nothing and returns `false`
  (the `sample` line is already logged by the worker). SPEC-0006 replaces it with a publisher
  that calls `crate::tray::render(&app, &state)` and returns
  `outcome.elevate_processes`. `tray::render` is called on the sampler thread with
  an unlocked clone; SPEC-0006 owns any main-thread dispatch inside it.
- **Contract (shared with SPEC-0006):** `tray::render(app, &AppState) ->
  RenderOutcome { level, elevate_processes }`. `elevate_processes` is true only when
  the provisional level is not OK because of memory, CPU or thermal reasons, never
  for storage-only reasons (rule 9). The testing override
  `BREATHBAR_FORCE_LEVEL=ok|strained|critical` (SPEC-0006; every build, read once at
  startup, logged at `info`) feeds the same `RenderOutcome` as a memory-caused level,
  so `strained`/`critical` also set `elevate_processes` and the 5 s process cadence
  can be checked on a healthy Mac (AC-6).

**Panel signal.** `panel.rs` calls `sampler::notify(app, Msg::PanelShown)` in
`show()` right after `mark_shown`, and `notify(app, Msg::PanelHidden)` in `hide()`
once `begin_hide` returned true (so a nested, ignored hide sends nothing). Sending
never blocks.

### 3.8 Sleep, wake and time

**Observers** (`sampler/observers.rs`), registered once in `setup`, which runs on
the main thread:

| Centre | Notification | Message |
| --- | --- | --- |
| `NSWorkspace::sharedWorkspace().notificationCenter()` | `NSWorkspaceWillSleepNotification` | `WillSleep` |
| same | `NSWorkspaceDidWakeNotification` | `DidWake` |
| `NSNotificationCenter::defaultCenter()` | `NSProcessInfoThermalStateDidChangeNotification` | `SystemChanged` |
| same | `NSProcessInfoPowerStateDidChangeNotification` | `SystemChanged` |

```rust
let tx = tx.clone();
let block = block2::RcBlock::new(move |_n: NonNull<NSNotification>| { let _ = tx.send(Msg::WillSleep); });
// SAFETY: name is a valid notification name, no object filter, queue None runs the
// block on the posting thread; the block only sends on a channel (Send + Sync).
let _token = unsafe { center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block) };
```

- With `queue: None` the block runs on the thread that posts. NSWorkspace posts on
  the main thread; Apple does not promise a thread for the NSProcessInfo
  notifications. The block only sends a message, so the thread does not matter, and
  the worker re-reads the values itself.
- The returned token is dropped on purpose. The notification centre keeps a strong
  reference to it until `removeObserver` is called (Apple's documentation for
  `addObserverForName:object:queue:usingBlock:`), and Breathbar never removes these
  observers. AC-9 proves the registration survives.
- Compiled in the experiment with objc2-foundation features `NSNotification`,
  `NSOperation`, `NSString`, `block2` and objc2-app-kit feature `NSWorkspace`.

**Time.** `Instant` on macOS does not advance while the Mac sleeps (std uses the
uptime clock). That is what we want: deadlines do not all fire on wake, and the
health engine's windows (M2) count awake time. `wall` gives calendar time.

### 3.9 Drift measurement (NFR-2) (`sampler/drift.rs`)

App Nap can stretch timers of a windowless accessory app. Instead of guessing, the
worker measures it.

- On every `Due` wake: `lateness = now − deadline` (saturating at 0).
- `DriftStats` keeps count, sum, max, and a fixed histogram (buckets ≤ 50 ms,
  100, 250, 500 ms, 1, 2, 5, 10 s, more) for an approximate p95. Pure and tested.
- Every 10 minutes of awake time it logs at `info`, then resets:
  `sampler: drift 10 min: n=120 mean=96ms p95≤250ms max=150ms panel_open=false`.
- **Baseline measured here** (CLI experiment, 10 × 2 s sleeps): default QoS mean
  8 ms late (max 10 ms); utility QoS mean 100 ms late (max 150 ms). Utility QoS lets
  the kernel coalesce timers by up to ~10%; that is expected and fine.
- **Pass mark** (AC-8): panel closed for 10 min, p95 lateness < 1 s and max < 5 s.
  If App Nap makes it worse, the fix is **not** part of this spec: record it in the
  devlog and change this spec to add the narrowest `NSProcessInfo` activity around
  the sampler only (§6). No activity, `NSAppSleepDisabled` or
  `backgroundThrottling` is added here.

### 3.10 Errors and logging

- Collectors return `Result<_, CollectError>`. There are no expected failures on a
  supported Mac, so every error is logged at `error`.
- **Rate-limited logging.** The same error kind is logged at most once per
  10 minutes, with a count of repeats, so a persistent failure does not flood the
  log.
- **What is published.**
  - An unknown pressure or thermal value: only that field falls back (§3.5); the
    rest of the `Sample` is published.
  - Any other `Fast` failure (a sysctl or `host_statistics64` error): no new
    `Sample` this tick; `latest` keeps the previous one (its `at` shows its age).
  - A disk read fails: the other disk fields are carried; the failed ones keep their
    last value.
  - `CpuSample` delta unavailable (`None`): the previous CPU value is kept.
- **Exact log lines.** ACs match these strings. Debug builds log at `debug` and
  above; release builds at `info` and above (SPEC-0001 §3.6). No user data in any of
  them.

  | Level | When | Line |
  | --- | --- | --- |
  | `info` | thread started | `sampler: started (qos=utility)` |
  | `error` | QoS call failed | `sampler: started (qos=default, pthread_set_qos_class_self_np returned <rc>)` |
  | `debug` | every executed plan that ran a job | `sampler: ran [<jobs>] on=<event> late=<ms>ms took=<ms>ms`, plus ` cause=safety_net` at the end for the rule-10 resume |
  | `debug` | worker, after each `Sample` is built (any publisher) | `sampler: sample pressure=<Normal\|Warn\|Critical> pressure_pct=<n> used=<x.xx>GB app=… wired=… compressed=… swap_used=… swapouts_per_sec=<bytes> cpu=<n.n>% thermal=<state> low_power=<bool> available=<x.x>GB real_free=<x.x>GB uptime=<s>s` |
  | `info` | `WillSleep` handled | `sampler: paused (will sleep)` |
  | `info` | `DidWake` handled | `sampler: resumed (did wake)` |
  | `warn` | rule 10 | `sampler: resumed (safety net: no didWake received)` |
  | `info` | rule 10, display asleep | `sampler: still paused (display asleep)` |
  | `info` | every 10 min awake | the drift line (§3.9) |
  | `error` | collector error, rate-limited | `sampler: <job> failed: <CollectError> (repeated <n>×)` |

  `<jobs>` lists the jobs in run order (`Fast`, `DiskFree`, `DiskAvailable`,
  `Processes`); `<event>` is `Start`, `Due`, `PanelShown`, `PanelHidden`, `DidWake` or
  `SystemChanged` (the `Event` names of §3.6; `DarkWake` runs no job, so it has no `ran` line). The rule-10 resume is handled from a
  `Due` event, so its `ran` line says `on=Due` and ends with `cause=safety_net`
  (after the `warn` line above). Memory sizes in the `sample` line are binary
  (GiB written "GB", as Activity Monitor), disk sizes decimal (GB, as Finder),
  following SPEC-0006 §9's unit decision.

### 3.11 Cost budget (NFR-1)

Measured in the experiment (release build, this Mac):

| Read | Time |
| --- | --- |
| `host_statistics64` | 19 µs |
| `host_processor_info` + deallocate | 14 µs |
| five sysctls, `NSProcessInfo` reads | a few µs each |
| `statfs` | µs |
| `NSURL` resource values | ~10 ms wall (35–44 ms first call) |

The fast tick is well under 0.1 ms every 5 s, so the sampler's own CPU is far below
the 1% budget. The process job (SPEC-0005) is the expensive part and has its own
budget there. AC-7 measures the whole app.

### 3.12 Dependencies and features

| Crate | Change | Why (one line, AGENTS.md) |
| --- | --- | --- |
| `libc` | new direct dependency `0.2.192` (already in the lock file via tauri) | `sysctlbyname`, `statfs`, `xsw_usage`, `timeval`, QoS, mach constants |
| `mach2` | new `0.8.1` | non-deprecated `mach_host_self`, `mach_task_self`, `host_statistics64`, `host_processor_info`, `mach_vm_deallocate`, `vm_statistics64` (macOS 27 layout) |
| `block2` | new direct `0.6` (already in the lock file, 0.6.2) | `RcBlock` for notification observers |
| `objc2-foundation` | add features `NSURL`, `NSArray`, `NSDictionary`, `NSError`, `NSValue`, `NSProcessInfo`, `NSNotification`, `NSOperation`, `block2` | disk keys, `NSNumber`, thermal/power, observers |
| `objc2-app-kit` | add feature `NSWorkspace` | sleep/wake notifications |
| `objc2-core-graphics` | new direct `0.3.2`, features `CGDirectDisplay`, `CGDisplayConfiguration`, `libc` (already in the lock file via `objc2-app-kit`; added 2026-12-24) | `CGDisplayIsAsleep` for rule 10; callable off the main thread, unlike `NSScreen` |

**Why both libc and mach2.** Verified in the sources:
- mach2 0.8.1 has the functions and `vm_statistics64` but **not** the flavour
  constants `HOST_VM_INFO64` (4) and `PROCESSOR_CPU_LOAD_INFO` (2), nor
  `CPU_STATE_*`, nor `vm_deallocate` (only `mach_vm_deallocate`).
- libc 0.2.192 has those constants, but marks `mach_host_self` and
  `mach_task_self` deprecated ("Use the `mach2` crate instead"). Using them would
  fail `clippy -D warnings`.

So: functions and `vm_statistics64` from mach2, constants and `processor_cpu_load_info`
layout from libc. The types agree (`host_flavor_t` = `integer_t` = `i32`;
`processor_flavor_t` = `c_int`); the experiment compiled and ran with exactly this
mix. All four crates are already pulled in by tauri/objc2 except mach2, so the
build adds one small crate. AC-14 keeps one copy of each.

### 3.13 Files

| File | Approx. lines | Content |
| --- | --- | --- |
| `src-tauri/src/state.rs` | < 60 | `AppState`, `SharedAppState`, `lock` |
| `src-tauri/src/sampler/mod.rs` | < 200 | types (§3.2), `Msg`, `SamplerHandle`, `notify`, `Publisher`, `LogPublisher` (no-op), `spawn` |
| `src-tauri/src/sampler/schedule.rs` | < 380 | `Scheduler`, `Job`, `Event`, `Plan`, cadences and their tests |
| `src-tauri/src/sampler/drift.rs` | < 150 | `DriftStats` and tests |
| `src-tauri/src/sampler/worker.rs` | < 250 | thread setup, QoS, loop, `execute`, the `sample` log line, rate-limited errors |
| `src-tauri/src/sampler/sysctl.rs` | < 100 | typed `read`, `CollectError` |
| `src-tauri/src/sampler/memory.rs` | < 300 | pressure, VM, swap: pure + FFI + tests |
| `src-tauri/src/sampler/cpu.rs` | < 200 | ticks, deallocate guard, `total_pct` + tests |
| `src-tauri/src/sampler/disk.rs` | < 220 | `statfs`, `NSURL` keys, merge + tests |
| `src-tauri/src/sampler/system.rs` | < 150 | thermal, low power, uptime + tests |
| `src-tauri/src/sampler/observers.rs` | < 120 | main-thread registration (§3.8) |
| `src-tauri/src/sampler/live_tests.rs` | < 180 | smoke tests (CI), the `#[ignore]` sample printer for `check-sampler.sh`, and the `#[ignore]` responsible-pid printer for `measure-idle.sh` |
| `src-tauri/src/panel.rs` | +6 | two `notify` calls |
| `src-tauri/src/lib.rs` | +35 | `mod state; mod sampler;`, manage state, `spawn(...)?` (registers observers), in the §3.3 setup order; millisecond log format (below) |
| `scripts/check-sampler.sh` | < 150 | AC-4 comparisons |
| `scripts/measure-idle.sh` | < 120 | AC-7: checks the release bundle exists (else says to run `bun tauri build`), `open -n` launch, responsibility self-check, pid set, `top`, `footprint`, sums |

**Millisecond log timestamps (in scope).** The plugin's default format has whole
seconds only (`[2026-12-20][10:00:00][target][LEVEL] message`), which cannot show
AC-6's "within 200 ms", AC-9's and AC-10's "within 2 s / 1 s" or SPEC-0006 AC-23's
cadence with any margin. `log_plugin` in `lib.rs` therefore sets
`.format(...)` so every line reads
`[YYYY-MM-DD][HH:MM:SS.mmm][target][LEVEL] message`. Those ACs rely on it.

- Signature (tauri-plugin-log 2.10.2, `src/lib.rs`, `impl Builder`):
  `pub fn format<F>(mut self, formatter: F) -> Self where F: Fn(FormatCallback,
  &Arguments, &Record) + Sync + Send + 'static`. It forwards to
  `fern::Dispatch::format`; the closure gets `(out, message, record)` and ends with
  `out.finish(format_args!(...))`. `FormatCallback` is `fern::FormatCallback`,
  reachable as `tauri_plugin_log::fern::FormatCallback` (the plugin has
  `pub use fern; pub use log;`).
- **Time source: `std::time::SystemTime`, not the `time` crate.** tauri-plugin-log
  depends on `time` 0.3 but does not re-export it (only `fern` and `log`), and this
  spec adds no crate for a timestamp. The closure takes
  `SystemTime::now().duration_since(UNIX_EPOCH)`, splits it into days, seconds of
  day and milliseconds, and turns the days into a civil date with the standard
  days-to-civil algorithm (a pure `fn utc_parts(unix_ms: u64) -> (i32, u8, u8, u8,
  u8, u8, u16)` in `lib.rs` with unit tests for the epoch, a leap day and
  2026-12-20). Timestamps are **UTC**, as the plugin's default (`TimezoneStrategy::UseUtc`)
  already is. An AC that compares a log line with an outside event (AC-6's click)
  records that event's time in UTC with milliseconds too.
- `.format(...)` is called after the other builder calls, and
  `.timezone_strategy(...)` is **not** called: it would replace the formatter.

## 4. Acceptance criteria

"Agent" checks run on this Mac from a terminal. "Owner check" needs a person or
changes a system setting. Results go in §7.

- [x] AC-1: Unit tests pass for the pure parts (`cargo test`):
      - memory: `pressure_level` for 1, 2, 4 and an error for 0, 3, 5;
        `pressure_fallback` for 5 → Critical, 3 → Warn, 0 with last Normal →
        Normal, 0 with no last → Warn; `pressure_pct`
        for 77 → 23, 0 → 100, 100 → 0, 120 → 0, −5 → 100; `breakdown` with known
        counts (including purgeable > internal → app 0); `swapout_rate` for no
        previous point, normal, `dt = 0`, and a counter going backwards;
      - CPU: `total_pct` normal, all idle (0%), all busy (100%), `u32` wrap-around,
        a changed core count (`None`), zero delta (`None`);
      - disk: `real_free` saturation, `merge` (None until both reads, then each read
        updates only its fields);
      - system: thermal 0..=3 and an error for 4; `thermal_fallback` for 4 →
        Critical, −1 with last Nominal → Nominal, −1 with no last → Fair;
        `uptime_secs` normal and clock before boot (0);
      - memory: the pure assembly of a `MemorySample` from raw inputs with raw
        pressure 0 still returns a sample (pressure from the fallback, other fields
        intact) plus the error to log;
      - sysctl (live, any Mac): `hw.pagesize` as `u32` → `SysctlSize { expected: 4,
        got: 8 }`; `hw.memsize` as `u32` → `SysctlSize`; `hw.pagesize` as `u64` →
        `Ok`.
- [x] AC-2: Smoke tests on the live system pass locally and in CI (`macos-26`):
      pressure is one of the three levels; `total == hw.memsize`; `0 < used ≤ total`;
      `app + wired + compressed == used`; `swap_used ≤ swap_total`; CPU in 0..=100
      after a 1 s baseline; `0 < real_free ≤ capacity`; `0 < available ≤ capacity`;
      `uptime_secs > 0`; the QoS of a thread after the call is
      `QOS_CLASS_UTILITY` (`pthread_get_qos_class_np`).
- [x] AC-3: Collectors never leak: 10 000 calls to the CPU reader in a test do not
      grow the process's footprint by more than 16 MB (checks `mach_vm_deallocate`;
      a leak would be about 160 MB).
- [x] AC-4: **Agent.** `scripts/check-sampler.sh` prints one live sample (the
      `#[ignore]` printer) and, within the same 2 s, the reference values, then
      prints PASS/FAIL per line (NFR-3, system values):
      | Value | Reference | Tolerance |
      | --- | --- | --- |
      | pressure level | `sysctl -n kern.memorystatus_vm_pressure_level` | equal |
      | pressure % | `100 −` the "free percentage" from `memory_pressure -Q` | ± 3 points |
      | total | `sysctl -n hw.memsize` | equal |
      | app, wired, compressed | `vm_stat` (Anonymous − purgeable, wired down, occupied by compressor) × page | ± 5% or ± 64 MB |
      | swap used / total | `sysctl vm.swapusage` | ± 64 MB |
      | CPU total | `top -l 2 -s 2 -n 0`, second "CPU usage" line (user + sys), run over the same 2 s | ± 10 points |
      | real free | `df -k /System/Volumes/Data` "Available" × 1024 | ± 1% |
      | capacity | `diskutil info /` "Container Total Space" bytes | equal |
      | uptime | now − `sysctl -n kern.boottime` sec | ± 2 s |
      | low power | `pmset -g` `lowpowermode` | equal |
      | thermal | `Nominal` on an idle Mac | equal |
- [ ] AC-5: **Owner check.** Debug build (`bun tauri build --debug`, bundle at
      `src-tauri/target/debug/bundle/macos/Breathbar.app`; log in
      `~/Library/Logs/io.github.guilhermeeng99.breathbar/`). Activity Monitor ›
      Memory, at the same moment as a `sampler: sample` line: the pressure colour matches the level (green Normal, yellow
      Warn, red Critical) and "Memory Used", "Wired Memory", "Compressed" and
      "Swap Used" match within ± 5%. Finder (select Macintosh HD, File › Get Info,
      "Available") matches `available` within 1 GB. Record both screenshots.
- [ ] AC-6: **Agent.** Debug build (`bun tauri build --debug`, bundle at
      `src-tauri/target/debug/bundle/macos/Breathbar.app`), panel closed, reading the
      log lines of §3.10 with their millisecond timestamps (§3.13):
      - `sampler: ran [...]` lines containing `Fast` are 5 s apart (± 0.5 s), and
        those containing `DiskFree` are 60 s apart; **every** `ran` line with
        `on=Due` contains `Fast` and falls on the 5 s fast grid (no wake-up between
        fast ticks; a rule-8 trailing run after a power/thermal notification and a
        rule-10 line ending `cause=safety_net` are the only allowed exceptions);
      - opening the panel (click sent with screen automation, as in SPEC-0002 §7)
        gives `sampler: ran [Fast,DiskFree,DiskAvailable,Processes] on=PanelShown`
        within 200 ms of the click's timestamp, then `Fast` every 2 s; closing it
        returns to 5 s;
      - relaunched with `BREATHBAR_FORCE_LEVEL=strained` (SPEC-0006), panel closed:
        `Processes` appears in a `ran` line every 5 s; without the variable, every
        30 s. This sub-check needs SPEC-0006; if this spec lands first it is
        recorded as pending in §7 and run in SPEC-0006's verification.
- [x] AC-7: **Agent** (NFR-1). Release **bundle** (`bun tauri build`, bundle at
      `src-tauri/target/release/bundle/macos/Breathbar.app`), panel never opened,
      idle desktop, 10 minutes, run by `scripts/measure-idle.sh`:
      1. Launch the bundle through LaunchServices with `open -n <bundle>` (variables
         with `open -n --env VAR=value <bundle>`), never by running the binary from
         a shell, so Breathbar is its own responsible process and not attributed to
         the terminal. Wait 10 s, find Breathbar's pid, then **assert**
         `responsibility(breathbar pid) == breathbar pid` (same printer as below);
         if not, the script stops with an error. Then build the pid set: Breathbar's pid plus
         every `com.apple.WebKit.*` pid whose **responsible pid is Breathbar's**
         (the `#[ignore]` responsible-pid printer in `live_tests.rs`, which uses the
         same `responsibility_get_pid_responsible_for_pid` SPI as SPEC-0005 §3.3).
         WebKit processes of Safari, Mail or others are excluded by this check.
      2. `top -l 121 -s 5 -pid <p1> -pid <p2> … -stats pid,command,cpu,mem,power`
         (`-pid` may be repeated). Drop the first sample (it has no interval). For
         each pid take the mean CPU of samples 2…121; the **sum over the pid set**
         must be < 1%.
      3. Memory: `footprint -p <pid>` for every pid in the set; the total must be
         < 150 MB.
      Each pid's CPU and footprint is recorded separately in §7, with the raw output.
- [ ] AC-8: **Agent** (NFR-2). In the AC-7 run, the `info` drift line after 10 min
      shows p95 lateness < 1 s and max < 5 s. `grep -rn
      "beginActivity\|NSAppSleepDisabled\|backgroundThrottling" src-tauri src` finds
      nothing. **Owner check:** Activity Monitor's "App Nap" column for Breathbar
      shows "Yes" while the panel is closed (record it; "No" is a finding, not a
      failure, if AC-7 and AC-8 pass).
- [ ] AC-9: **Owner check.** Debug build (`bun tauri build --debug`, bundle at
      `src-tauri/target/debug/bundle/macos/Breathbar.app`). Sleep and wake: Apple
      menu › Sleep, wait at least 1 minute, wake. The log shows
      `sampler: paused (will sleep)` before sleep, `sampler: resumed (did wake)`
      after, no `sampler: ran` line between them, and
      `sampler: ran [Fast,DiskFree,DiskAvailable…] on=Due` within 2 s of the resume
      line (millisecond timestamps, §3.13). Repeat twice (observers survive).
- [ ] AC-10: **Owner check** (changes a system setting). Debug build as in AC-9.
      Toggle Low Power Mode in System Settings › Battery (or Energy). Within 1 s the
      log (millisecond timestamps, §3.13) shows `sampler: ran [Fast] on=SystemChanged`
      (or the rule-8 trailing run, `on=Due`) followed by a
      `sampler: sample` line with `low_power=true`, and again `false` after toggling
      back. Thermal changes
      cannot be triggered on purpose; the same code path is covered by AC-1 (mapping)
      and AC-12 (rule 8).
- [x] AC-11: A test with a fake publisher and the real `Scheduler` checks that the
      worker's `execute` stores `latest` before publishing, publishes with no lock
      held (the publisher locks the state itself without deadlock), feeds the
      returned `elevate_processes` back (rule 9), and passes `Processes` this plan's
      `MemorySample.used` when `Fast` ran in the same plan, else the latest
      sample's (fake process runner records the value). Review: `lib.rs` `setup()`
      follows the §3.3 order, with `sampler::spawn` last.
- [x] AC-12: `Scheduler` unit tests cover rules 1–10 in §3.6 with synthetic
      instants: start (no job at `now`, then all four at `now + 1 s`, in `JobSet`
      order with `Fast` first); closed cadence; open cadence; **alignment**: over
      10 simulated minutes with the panel closed (also after a show/hide cycle, a
      wake, and an elevated on/off), every `deadline()` the scheduler returns is a
      `Fast` deadline of the current grid, except rule-8 trailing deadlines; panel shown runs Fast,
      DiskFree, DiskAvailable and Processes at once, in that order; panel hidden
      restores closed deadlines (snapped) without running anything; no catch-up
      after a 40 s late wake; jobs within 250 ms run together; sleep pauses; wake
      rebaselines and runs `Fast` and both disk reads together at `now + 1 s`;
      `SystemChanged` twice 0.5 s apart runs `Fast` now and once more at first run
      + 1 s (trailing edge), and a third within that window adds nothing; elevated
      moves `Processes` to 5 s and back (snapped); the 30-min paused safety net,
      put off while the display is asleep.
- [x] AC-13: `DriftStats` tests: empty summary, mean and max, p95 bucket boundaries,
      reset after the 10-min window.
- [x] AC-14: `cargo tree -d --target aarch64-apple-darwin` shows a single version
      of `libc`, `mach2`, `block2`, `objc2`, `objc2-foundation` and
      `objc2-app-kit`.
- [x] AC-15: Every file in §3.13 stays under 400 lines, and `cargo clippy
      --all-targets -- -D warnings` passes with every `unsafe` block carrying a
      `// SAFETY:` comment (`clippy::undocumented_unsafe_blocks`).

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | unit tests in `memory.rs`, `cpu.rs`, `disk.rs`, `system.rs`, `sysctl.rs` | yes (CI) |
| AC-2 | `sampler::live_tests` smoke tests | yes (CI on `macos-26`) |
| AC-3 | `cpu::tests::no_leak` (reads `task_info` footprint before and after) | yes |
| AC-4 | `scripts/check-sampler.sh` on this Mac | agent, manual run |
| AC-5 | Activity Monitor and Finder vs the log | Owner check |
| AC-6 | debug-build log (§3.10 lines) with timestamps, panel driven by screen automation | agent |
| AC-7, AC-8 | `scripts/measure-idle.sh` (release bundle via `open -n`, responsibility self-check, `top -l 121 -s 5`, first sample dropped; `footprint`), drift log line, `grep` | agent; App Nap column is an Owner check |
| AC-9, AC-10 | sleep/wake and Low Power Mode with the log open | Owner check |
| AC-11 | `worker::tests` with a fake publisher | yes |
| AC-12 | `schedule::tests` | yes |
| AC-13 | `drift::tests` | yes |
| AC-14 | `cargo tree -d` | agent |
| AC-15 | `wc -l`, CI clippy | yes |

## 6. Risks and open questions

- **App Nap.** Not measured yet for the real app. The CLI experiment only shows
  the utility-QoS coalescing (~100 ms on a 2 s timer). If AC-8 fails, the narrowest
  candidate is an `NSProcessInfo::beginActivityWithOptions_reason` with
  `NSActivityOptions::Background` held only around each tick, or a latency
  option for the sampler only. Its energy effect must be measured before it is
  adopted. Decided in a change to this spec, never by default.
- **`NSProcessInfo` notification thread.** Apple does not document which thread
  posts them. The block only sends on a channel, which is safe from any thread.
- **Notification observers are never removed.** Intentional: they live as long as
  the app. If a later spec needs to tear the sampler down (tests of the whole app,
  a settings switch), it must keep the tokens and call `removeObserver`.
- **The Foundation disk call takes ~10 ms** and may be slower on a busy disk or
  right after wake. It runs on the sampler thread, so a slow call delays the next
  fast tick at most once every 5 minutes. If AC-6 shows ticks delayed by more than
  1 s, move it to its own short-lived task (spec change).
- **Pressure level values.** Only 1, 2 and 4 are documented by usage (they match
  the dispatch memory-pressure constants). Anything else is logged as an error and
  only the `pressure` field falls back (§3.5); the rest of the tick is published.
  **Decision:** with no last known level the fallback is `Warn`, not `Normal`: a
  false "strained" with an error in the log is better than a silent false "OK". If a
  real Mac ever reports another value, AC-1 and the mapping are updated. Thermal
  follows the same pattern (fallback `Fair`).
- **The fallback `Warn` can keep the tray "strained"** if a future macOS reports an
  unknown pressure value from the very first tick. That is visible and logged at
  `error`; it is the accepted cost of never mapping silently to `Normal`.
- **`hw.memsize` vs usable memory.** Activity Monitor's "Physical Memory" is
  `hw.memsize`; it is what we compare against.
- **CI runners are VMs.** Thermal, Low Power Mode and swap may be constant there;
  the smoke tests check only ranges, never specific values.
- **Contract refinements** (mirrored in SPEC-0005 and SPEC-0006; blocking for
  implementation until all three specs agree):
  `MemorySample.swapouts_total` (cumulative bytes since boot) and
  `swapouts_per_sec` in bytes/s (0.0 on the first tick and after wake; not used by
  the M1 provisional level); `AppState` is `Clone` and lives in `state.rs`;
  `tray::render(app, &AppState) -> RenderOutcome { level, elevate_processes }`,
  called with an unlocked clone; `elevate_processes` only for memory/CPU/thermal
  reasons; the §3.3 setup order; `Fast` before `Processes` in one plan, and the
  first `Processes` job ≥ 250 ms after `ProcessSampler::new()`'s priming refresh;
  `DiskSample` is `None` until both disk reads have succeeded.
- **Snapping trades a little timeliness for fewer wake-ups.** After a transition a
  slow job can run up to one fast period (5 s closed) later than its natural time.
  All slow cadences are ≥ 30 s, so that is accepted.
- **AC-7 depends on the responsibility SPI** to check that Breathbar is its own
  responsible process and to pick Breathbar's WebKit processes.
  If the symbol is missing, the script stops and says so rather than guessing from
  `pgrep`.
- **Experiments** were run in a scratch crate outside the repo on 2026-12-20 (macOS
  27.0.1, Rust 1.100.1, libc 0.2.192, mach2 0.8.1, objc2-foundation 0.3.2,
  objc2-app-kit 0.3.2, block2 0.6.2). Their numbers are quoted in §3; the code is
  not committed.

## 7. Verification

Run on 2026-12-20 on the owner's Mac (macOS 27.0.1, M-series, 10 cores, 16 GB),
branch `spec/0004-sampler-and-collectors`. Log times are UTC.

| AC | Result | Evidence |
| --- | --- | --- |
| AC-1 | **Pass** | `cargo test`: memory (`pressure_levels`, `pressure_fallbacks`, `pressure_percent`, `breakdown_formulas`, `purgeable_above_internal_gives_zero_app`, `swapout_rates`, `unknown_pressure_still_builds_a_sample`), CPU (5), disk (3), system (3), sysctl live (`pagesize_as_u32_is_a_size_error` gives `SysctlSize { expected: 4, got: 8 }`, `memsize_as_u32_is_a_size_error`, `pagesize_as_u64_reads`), plus `lib.rs` `utc_parts` (epoch, leap day, 2026-12-20) |
| AC-2 | **Pass** (locally; CI runs the same tests on `macos-26`) | `sampler::live_tests`: memory consistent, CPU in 0..=100 after a 1 s baseline, disk within capacity, uptime > 0, QoS after the call = `QOS_CLASS_UTILITY` |
| AC-3 | **Pass** | `cpu::tests::no_leak`: smallest footprint growth over three batches of 10 000 reads ≤ 1 MB (a leak would be one VM page per call, ~160 MB per batch) |
| AC-4 | **Pass** | `scripts/check-sampler.sh`: all 14 lines PASS (output below) |
| AC-5 | **Owner check — pending** | [owner checklist](../owner-checklist.md#spec-0004-about-15-minutes) |
| AC-6 | **Partly pass; rest pending** | Closed: 15 consecutive `on=Due` lines 10:40:30–10:41:40 all contain `Fast`, 5 s apart (4.88–5.12 s), `DiskFree` at 10:40:30.105 and 10:41:29.975, `Processes` every 30 s, no wake-up between fast ticks. Open: the panel was opened without screen automation by opening the running bundle again (Reopen, FR-66; command at 10:41:53.152) → `sampler: ran [Fast,DiskFree,DiskAvailable,Processes] on=PanelShown` at 10:41:53.247 (95 ms), then `[Fast,Processes]` every 2 s and `DiskFree` every 10 s. **Pending:** closing the panel and the return to 5 s (needs a click; activating another app with `open -a` did not close it, see §8) — added to the owner checklist. `BREATHBAR_FORCE_LEVEL` sub-check, run in SPEC-0006's verification (debug bundle, panel closed): with `=strained`, `Processes` in 38 consecutive `ran` lines 13:15:15–13:18:20, intervals 4.837–5.224 s (± 0.5 s); with `=critical`, 37 intervals 4.933–5.075 s; without the variable (disk-only Strained, elevation off) `Processes` every 30 s (30.04 s, 30.02 s): **pass** |
| AC-7 | **Pass** | `scripts/measure-idle.sh` on the release bundle, `open -n`, responsibility(46755) == 46755, pid set = Breathbar + 3 WebKit processes; `top -l 121 -s 5`, sample 1 dropped. CPU sum **0.007%** (< 1%), footprint sum **51.8 MB** (< 150 MB). Per pid below |
| AC-8 | **Pass**; App Nap column **owner check — pending** | Drift line of the AC-7 run: `sampler: drift 10 min: n=121 mean=104ms p95≤250ms max=150ms panel_open=false` (p95 < 1 s, max < 5 s). `grep -rn "beginActivity\|NSAppSleepDisabled\|backgroundThrottling" src-tauri/src src` finds nothing |
| AC-9 | **Owner check — pending** | sleep/wake twice |
| AC-10 | **Owner check — pending** | Low Power Mode on/off |
| AC-11 | **Pass** | `worker::tests` (6): stored before publishing, publisher locks the state with `try_lock` (no lock held), `elevate` fed back, `Processes` gets this plan's `used` or the latest sample's, skipped before any memory sample. Review: `setup()` manages `SharedAppState`, then `panel::init`, `tray::create`, `sampler::spawn(...)?` last |
| AC-12 | **Pass** | `schedule::tests` (15), one or more per rule 1–10, including the 10-minute alignment run with show/hide, sleep/wake and elevated on/off |
| AC-13 | **Pass** | `drift::tests` (4) |
| AC-14 | **Pass** | `cargo tree -d --target aarch64-apple-darwin`: one version each of `libc` 0.2.192, `mach2` 0.8.1, `block2` 0.6.2, `objc2` 0.6.5, `objc2-foundation` 0.3.2, `objc2-app-kit` 0.3.2 (`objc2`/`objc2-foundation` appear twice with the same version, as on `main`: build and normal edges) |
| AC-15 | **Pass** | Largest new file `memory.rs` 325 lines; `cargo clippy --all-targets --locked -- -D warnings` clean with `undocumented_unsafe_blocks` |

Also run: `bun run typecheck`, `bun run test` (39 tests), `bun run build`, `cargo fmt
--check`, `cargo test --locked` (71 passed, 2 ignored printers), `bun tauri build
--debug` and `bun tauri build --bundles app` — all succeed.

**AC-4 output** (`scripts/check-sampler.sh`):

```text
PASS  pressure level         ours=1                ref=1
PASS  pressure %             ours=23               ref=23
PASS  total                  ours=17179869184      ref=17179869184
PASS  app                    ours=5180801024       ref=5098438656
PASS  wired                  ours=2515353600       ref=2514452480
PASS  compressed             ours=1133969408       ref=1133969408
PASS  swap used              ours=0                ref=0
PASS  swap total             ours=0                ref=0
PASS  cpu total %            ours=3.0              ref=3.04
PASS  real free              ours=12087795712      ref=12087795712
PASS  capacity               ours=494332366848     ref=494332366848
PASS  uptime s               ours=56494            ref=56494
PASS  low power              ours=0                ref=0
PASS  thermal                ours=Nominal          ref=Nominal (idle Mac)
available (Finder): 12619448320 bytes (owner check AC-5 compares it with Get Info)
check-sampler: all PASS
```

**AC-7 output** (`scripts/measure-idle.sh`, 10:42:57–10:53:10 UTC):

```text
responsibility(46755) == 46755: OK
pid set: 46755 46758 46759 46760
  46755   breathbar                                cpu= 0.007%  footprint=  20.6 MB
  46758   com.apple.WebKit.GPU                     cpu= 0.000%  footprint=  10.3 MB
  46759   com.apple.WebKit.WebContent              cpu= 0.000%  footprint=  15.6 MB
  46760   com.apple.WebKit.Networking              cpu= 0.000%  footprint=   5.3 MB
PASS  CPU sum 0.007% (< 1%)
PASS  footprint sum 51.8 MB (< 150 MB)
```

Raw `top`: Breathbar showed 0.0% in 119 of 120 samples (max 0.4%); every WebKit
process 0.0% in all 120. Last sample:

```text
PID    COMMAND          %CPU MEM    POWER
46755  breathbar        0.0  21M    0.0
46758  com.apple.WebKit 0.0  10M    0.0
46760  com.apple.WebKit 0.0  5377K  0.0
46759  com.apple.WebKit 0.0  16M    0.0
```

**Debug-build log excerpt** (closed, then opened by Reopen):

```text
[2026-12-20][10:40:28.918][breathbar_lib::sampler::worker][INFO] sampler: started (qos=utility)
[2026-12-20][10:40:30.105][breathbar_lib::sampler::worker][DEBUG] sampler: ran [Fast,DiskFree,DiskAvailable,Processes] on=Due late=149ms took=37ms
[2026-12-20][10:40:35.069][breathbar_lib::sampler::worker][DEBUG] sampler: ran [Fast] on=Due late=150ms took=0ms
[2026-12-20][10:41:00.067][breathbar_lib::sampler::worker][DEBUG] sampler: ran [Fast,Processes] on=Due late=148ms took=0ms
[2026-12-20][10:41:29.975][breathbar_lib::sampler::worker][DEBUG] sampler: ran [Fast,DiskFree,Processes] on=Due late=57ms took=0ms
[2026-12-20][10:41:35.069][breathbar_lib::sampler::worker][DEBUG] sampler: sample pressure=Normal pressure_pct=23 used=8.31GB app=4.91GB wired=2.34GB compressed=1.06GB swap_used=0.00GB swapouts_per_sec=0 cpu=3.1% thermal=Nominal low_power=false available=11.8GB real_free=11.2GB uptime=56611s
[2026-12-20][10:41:53.247][breathbar_lib::sampler::worker][DEBUG] sampler: ran [Fast,DiskFree,DiskAvailable,Processes] on=PanelShown late=0ms took=16ms
[2026-12-20][10:41:55.380][breathbar_lib::sampler::worker][DEBUG] sampler: ran [Fast,Processes] on=Due late=150ms took=0ms
[2026-12-20][10:42:03.237][breathbar_lib::sampler::worker][DEBUG] sampler: ran [Fast,DiskFree,Processes] on=Due late=6ms took=0ms
```

## 8. Implementation log

- **Done:** `state.rs`; `sampler/` with `mod.rs` (types, `Msg`, `SamplerHandle`,
  `notify`, `Publisher`, `LogPublisher`, `spawn`), `sysctl.rs`, `memory.rs`,
  `cpu.rs`, `disk.rs`, `system.rs`, `schedule.rs` (+ `schedule_tests.rs`),
  `drift.rs`, `worker.rs` (+ `worker_tests.rs`), `observers.rs`,
  `live_tests.rs`; `panel.rs` sends `PanelShown`/`PanelHidden`; `lib.rs` manages
  `SharedAppState`, spawns the sampler last and formats log lines with
  millisecond UTC timestamps (`utc_parts`); `scripts/check-sampler.sh`,
  `scripts/measure-idle.sh`. 57 new Rust tests (55 + 2 ignored printers).
- **Dependencies** (AGENTS.md one-line justifications, as §3.12): `libc` 0.2.192
  (direct; already in the lock file) for `sysctlbyname`, `statfs`, QoS and the mach
  flavour constants; `mach2` 0.8.1 (the only new crate in `Cargo.lock`) for the
  non-deprecated `mach_host_self`/`mach_task_self`, `host_statistics64`,
  `host_processor_info`, `mach_vm_deallocate`; `block2` 0.6 (direct; already in the
  lock file) for the observer blocks; new `objc2-foundation` features `NSArray`,
  `NSDictionary`, `NSError`, `NSNotification`, `NSOperation`, `NSProcessInfo`,
  `NSURL`, `NSValue`, `block2`; `objc2-app-kit` feature `NSWorkspace`.
- **Problems → solutions:**
  - `clippy::implied_bounds_in_impls` rejected `impl Publisher + Send + 'static`
    (both bounds are supertraits) → `spawn(app, publisher: impl Publisher)`, same
    meaning.
  - `cpu::tests::no_leak` failed (1.5 MB growth) when run with the whole suite:
    `phys_footprint` is process-wide and other tests allocate in parallel → the
    test takes the smallest growth of three 10 000-call batches. A real leak grows
    every batch by about 160 MB, so the check keeps its power.
  - `merge(prev: Option<DiskSample>, update)` cannot remember the first disk read
    while the other has not succeeded yet → a `DiskParts` accumulator with
    `merge(DiskParts, DiskUpdate) -> DiskParts` and `DiskParts::sample()`.
  - Objective-C objects created on the sampler thread (the `NSURL` call) need an
    autorelease pool there → every `step` runs inside `objc2::rc::autoreleasepool`.
  - The QoS coalescing predicted by the experiment is visible: fast ticks are
    5–150 ms late (drift mean 104 ms, max 150 ms over 10 min), always inside the
    250 ms tolerance.
  - Observation, not changed here (SPEC-0002 behaviour): after a Reopen opens the
    panel, activating another app with `open -a Finder`/`open -a Calculator` did
    not close it (no `hide requested` in the log). The click-outside path that
    SPEC-0002 verified is untouched. Left to the owner check of the closing half of
    AC-6.
- **Follow-ups:** SPEC-0005 replaces `NoProcesses` with `ProcessSampler` (priming in
  `worker::run` before `now`, `AppState.processes`); SPEC-0006 replaces
  `LogPublisher` with `TrayPublisher` and runs AC-6's `BREATHBAR_FORCE_LEVEL`
  sub-check; owner checks AC-5, AC-6 (closing), AC-8 (App Nap column), AC-9,
  AC-10.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Code review fixes: a CPU delta shorter than 50 ticks per core (~0.5 s) is not published and keeps the baseline; `MemoryReader::new` takes the host port only after the fallible sysctls; when the fast grid moves after a late wake, slow jobs that did not run are re-snapped to it; a `SystemChanged` that runs Fast clears a stale trailing deadline; `check-sampler.sh` also compares the mapped pressure level. Regression tests added (74 Rust tests) | Independent code review |
| 2026-12-20 | First draft | M1 planning |
| 2026-12-20 | Revised after independent review: sysctl size check uses a 2×T buffer (AC-1 expects `SysctlSize`); slow jobs snapped to the fast grid; Start primes processes, then runs Fast → disk → Processes at `now + 1 s`; trailing-edge `SystemChanged`; field-level pressure/thermal fallback; exact log lines; AC-7 sums CPU over Breathbar and its responsible WebKit pids with `top -l 121 -s 5`, first sample dropped; debug-build paths in log ACs; thread lifetime stated; `Publisher` returns `RenderOutcome.elevate_processes` (memory/CPU/thermal only) from an unlocked clone; setup order; `BREATHBAR_FORCE_LEVEL` check | Review findings #0–#5, #7, #9 and the cross-spec decisions shared with SPEC-0005 and SPEC-0006 |
| 2026-12-20 | Cross-spec consistency pass | AC-7 measures the release bundle launched with `open -n` and asserts Breathbar is its own responsible process (no `--no-bundle`); millisecond UTC log timestamps via `log_plugin` `.format(...)` (std `SystemTime`; `time` is not re-exported) for the sub-second ACs; the `sampler: sample` line is logged by the worker, not `LogPublisher`; `SafetyNet` removed from `on=<event>`, rule-10 resume logs `on=Due … cause=safety_net`; `spawn` returns `std::io::Result<()>` and manages `SamplerHandle`, setup uses `?`; `swapouts_per_sec` for logs (and later display), not the tooltip; overview docs update says "while `elevate_processes`" |
| 2026-12-20 | Implementation deviations | `sysctl::read<T: Plain>` (a sealed marker for `i32`, `u32`, `u64`, `xsw_usage`, `timeval`) instead of `T: Copy`, so the safe function cannot produce an invalid value of a type such as `bool`; `disk::merge(DiskParts, DiskUpdate) -> DiskParts` plus `DiskParts::sample()` instead of `Option<DiskSample>` in and out (the first read must be remembered until the second succeeds); `Plan` gains `safety_net: bool`, and the worker appends ` cause=safety_net` to the next `ran` line (the resume itself runs no job; its first jobs run 1 s later, `on=Due`); `spawn(app, publisher: impl Publisher)` (the `Send + 'static` bounds are the trait's supertraits, clippy `implied_bounds_in_impls`); scheduler and worker tests in `schedule_tests.rs` and `worker_tests.rs` (`#[path]`) to keep each file under 400 lines; the process slot is a `ProcessRunner` trait with a no-op `NoProcesses`; the `sample` line prints `available=n/a real_free=n/a` until both disk reads succeeded; the first error line of a kind says `(repeated 0×)`; the AC-3 test takes the smallest growth of three batches |
| 2026-12-20 | Changed by SPEC-0007 | `Sample` gains `epoch: u32` (0 at start, +1 on every later rebaseline: `DidWake` or the safety-net resume; carried in disk-only republishes) and `front_pids: Vec<i32>` (drained from the new `sampler/frontmost.rs` observer on each fast read); `spawn` seeds and registers the frontmost observer; `TrayPublisher` now owns the health engine |
| 2026-12-20 | Changed by SPEC-0012 | Debug-only `BREATHBAR_FAKE_DISK=<capacity>:<available>:<real_free>` (decimal GB, `sampler::disk::parse_fake_disk`): `spawn` takes `fake_disk: Option<DiskSample>` and every built `Sample` carries it instead of the real disk (the disk jobs still run, cadences unchanged); release builds always pass `None` |
| 2026-12-24 | Rule 10: a dark wake no longer resumes the sampler (`Event::DarkWake`, `system::display_asleep`; new direct dependency `objc2-core-graphics`, same copy). AC-3's limit is 16 MB instead of 1 MB | Post-release audit: with the lid closed, 30 min of dark-wake time added up and the sampler ran at full rate for 35 min. `cpu::tests::no_leak` failed in 6 of 20 full runs of the unchanged code, because other tests allocate 1–2 MB in parallel; a real leak is ~160 MB per batch |
