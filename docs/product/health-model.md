# Health model

How Breathbar turns raw samples into a verdict. This is the heart of the product,
so it is specified precisely and implemented as **pure, unit-tested Rust**
(`health` module, see [architecture](../architecture/overview.md)).

All numbers here are **initial values**. They are constants in one place
(`health::thresholds`) and will be tuned with real usage. Any change to them must
update this document.

## Verdict levels

| Level | pt-BR | English | Icon shape |
| --- | --- | --- | --- |
| `Ok` | Tudo certo | All good | plain glyph (template, monochrome) |
| `Strained` | Pesado | Under strain | glyph with a half-filled mark, amber |
| `Critical` | Crítico | Critical | glyph with an exclamation mark, red |

Storage has its own levels (`Ok`, `Low`, `Critical`) and **can raise** the overall
verdict: `Low` disk → at least `Strained`; `Critical` disk → `Critical`.

**Overall verdict = the worst level among all dimensions.**

## Dimensions and signals

Each dimension produces a level plus zero or more **reasons**. A reason has a
`kind`, a severity, a start time and template parameters (app name, size, …).

### 1. Memory (the main "slow" signal)

Source signals (see [metrics collection](../architecture/metrics-collection.md)):

- `pressure_level` — kernel `kern.memorystatus_vm_pressure_level`: 1 normal, 2 warn, 4 critical.
- `pressure_pct` — `100 − kern.memorystatus_level`.
- `swap_used` — `vm.swapusage`.
- `swapout_rate` — Δ`swapouts_total` (cumulative swapped-out bytes since boot,
  `swapouts` × page size from `host_statistics64`; SPEC-0004 §3.2) over the window.

| Level | Condition |
| --- | --- |
| `Strained` | `pressure_level ≥ 2` for **60 s**, **or** `swap_used(now) − min(swap_used over the last 600 s) > 1 GB` while `pressure_pct ≥ 70` (evaluated only once 600 s of history exist) |
| `Critical` | `pressure_level = 4` for **30 s**, **or** Δ`swapouts` × page size over the last **120 s** > **200 MB** |

The engine keeps a ring buffer of `(time, swap_used, swapouts)` for these windows.
Swap-outs come in bursts, so rates are computed over the whole window, never per
sample.

Never a trigger: "memory used %" or "compressed memory %". They are shown only in
the expandable technical details.

Reason example: *"Falta memória — o Mac está usando o disco como memória extra
(8 GB). Quem mais usa: Chrome 6,1 GB, Docker 4,0 GB."*

### 2. CPU

- `cpu_total` — total CPU normalized to **0–100% of the whole Mac** (all cores).
- Per-app CPU — sum over the app's processes, same normalization.

| Level | Condition |
| --- | --- |
| `Strained` | `cpu_total ≥ 85%` for **2 min** |
| `Strained` (runaway) | a single app ≥ **90% of one core** (raw `cpu_usage()`, 100% = one core) for **5 min** and it was **never frontmost during that window** (tracked via `NSWorkspaceDidActivateApplicationNotification`) |

CPU alone never produces `Critical`. High CPU + thermal `Serious` is covered by the
thermal dimension.

Reason examples: *"O processador está muito ocupado há 3 min. Quem mais usa:
Xcode."* / *"O Docker está usando o processador em segundo plano há 7 min."*

### 3. Thermal and power

- `thermal_state` — `NSProcessInfo.thermalState`: nominal, fair, serious, critical.
- `low_power_mode` — `NSProcessInfo.isLowPowerModeEnabled`.

| Level | Condition |
| --- | --- |
| informational reason only | `fair`; or `low_power_mode` on ("Modo de Pouca Energia ativo — o Mac fica mais lento de propósito") |
| `Strained` | `serious` ("O Mac está quente e reduziu a velocidade para esfriar") |
| `Critical` | `critical` |

Thermal levels apply immediately in both directions — entering and leaving — with
no 3-min hold (the OS already smooths them).

### 4. Storage

Measured on the boot data volume:

- `available` — `NSURLVolumeAvailableCapacityForImportantUsageKey` (what Finder and
  System Settings call "available"; includes purgeable space).
- `real_free` — `statfs("/System/Volumes/Data").f_bavail × f_bsize`.

| Level | Condition |
| --- | --- |
| `Low` | `available < 25 GB` |
| `Critical` | `available < 10 GB` **or** `real_free < 5 GB` |

Absolute values instead of percentages: macOS needs room for swap, updates
(often 15–25 GB) and snapshots regardless of disk size.

**Forecast.** Once a day — the first sample of each local calendar day — store
`available` (keep 30 days; missed days are skipped, never interpolated). With at least 7 samples,
fit a least-squares line over the last 14 days. If the slope is negative and the
projected days-to-`10 GB` is ≤ 14, add the reason *"No ritmo atual, o disco enche em
~N dias"*. Hidden when the trend is flat or positive.

### 5. Uptime (informational)

If uptime > **14 days** and the verdict is not `Ok`, add the low-priority reason
*"O Mac está ligado há N dias. Reiniciar costuma ajudar."*

## Transient causes dictionary

Known system processes get a friendly name and a *temporary* tag, which lowers the
alarm in the wording (the level is still computed normally):

Some of these run as the user and can be measured; others run as root or a system
user, so `proc_pid_rusage` returns `EPERM` and we can only detect that they are
**present** (by name — confirmed in SPEC-0005 §3.9: `proc_pidpath` succeeds for
root processes too, and sysinfo's `name()` for them comes from that path; SPEC-0007
adds the name to the snapshot).

**Measurable (same user):**

| Process(es) | Friendly label (pt-BR) |
| --- | --- |
| `mdworker_shared` | Indexação do Spotlight (temporário) |
| `photoanalysisd`, `mediaanalysisd` | Fotos analisando a biblioteca (temporário) |
| `bird`, `cloudd` (user), `fileproviderd` | iCloud sincronizando (temporário) |

**Presence only (root / system user):**

| Process(es) | Friendly label (pt-BR) |
| --- | --- |
| `mds`, `mds_stores` | Provavelmente: indexação do Spotlight (temporário) |
| `backupd` | Provavelmente: backup do Time Machine (temporário) |
| `softwareupdated` | Provavelmente: atualização do macOS (temporário) |
| `cloudd` (system) | Provavelmente: iCloud sincronizando (temporário) |

Presence-only labels are shown as a *probable* cause, and only when the
"macOS (sistema)" bucket is among the top consumers. That bucket is a **lower
bound** (SPEC-0005 §6): footprints count compressed pages at their uncompressed
size, so under compression it shrinks and can read 0 exactly when memory is
tight (measured: 2.5 GB at rest → 0 under `memory_pressure -l warn`).

Processes owned by root/other users cannot be measured individually (EPERM). They
are folded into one **"macOS (sistema)"** bucket computed as
`max(0, used − Σ readable footprints)` for memory (used = app + wired + compressed)
and `max(0, cpu_total − Σ readable CPU)` for CPU, labelled "about". We do **not** claim things like "kernel_task is
throttling" from per-process data; the thermal state covers that.

## Smoothing and hysteresis

- System signals are sampled every **5 s** (2 s while the panel is open); the
  process list less often (see [sampling schedule](../architecture/overview.md#sampling-schedule)).
  Rules are written in seconds, not sample counts, so they hold for any interval.
- "For N seconds" means **every sample in the last N seconds** met the condition
  **and the window is covered**: the oldest sample in it is ≥ N s old and no gap
  between samples is longer than 2× the sampling interval. Otherwise the condition
  is false. After wake from sleep, all windows reset.
- Per-app rules (runaway) are evaluated only on samples that carry a process
  snapshot (`Sample { system, processes: Option<ProcessSnapshot> }`).
- **Entering** a worse level happens as soon as its condition holds.
- **Leaving** a level requires its condition to be **clear for 3 min** (prevents
  flapping between OK and Strained).
- Storage leaves `Low` only when `available ≥ 30 GB`, and leaves `Critical` only when
  `available ≥ 15 GB` and `real_free ≥ 7 GB`.

## Reason ranking

Show at most **3 reasons**, ordered by: severity (Critical > Strained > info) →
dimension priority (memory, storage, thermal, CPU, uptime) → duration (longer
first).

## Notification policy

Only these events notify:

| Event | Re-arm (hysteresis) | Cooldown |
| --- | --- | --- |
| Storage enters `Low` or `Critical` | storage back to `Ok` | 24 h per level, unless it drops to a worse level |
| Overall `Critical` caused by memory or thermal, sustained for **2 min** (storage has its own event) | 10 min continuously not Critical | 4 h |
| Runaway background app | that app below the threshold for 10 min | 4 h per app |

Global cap: **3 notifications per day**. Never notify for a `Strained` verdict except the storage-`Low` and runaway-app
events above, and never for
spikes, or for recovery. Suppressed while the panel is open. Users can mute a
specific app ("Não avisar sobre este app") or all notifications.

## Test strategy

The model is a pure function of a time-ordered sample stream:

```text
HealthEngine::step(&mut self, sample: Sample, now: Instant, wall: DateTime<Local>) -> HealthReport
```

`Instant` (monotonic) drives the "for N seconds" windows; `wall` (calendar time)
drives everything that must survive sleep and restarts: the daily forecast sample,
notification cooldowns, the daily cap and "since N min". Cooldowns and the cap are
persisted in the settings store.

Every rule above has table-driven unit tests with synthetic sample streams,
including boundary values, hysteresis exits and ranking ties. No macOS APIs are
needed to test it.
