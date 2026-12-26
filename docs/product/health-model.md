# Health model

How Breathbar turns raw samples into a verdict. This is the heart of the product,
so it is specified precisely and implemented as **pure, unit-tested Rust**
(`health` module, see [architecture](../architecture/overview.md)).

All numbers here are **initial values**. They are constants in one place
(`health::thresholds`) and will be tuned with real usage. Any change to them must
update this document. Byte sizes are **decimal** (1 GB = 10⁹ B, 200 MB = 2 × 10⁸ B),
as in ADR-0006 (SPEC-0007 D5).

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
| `Strained` | `pressure_level ≥ 2` for **60 s**, **or** `swap_used(now) − min(swap_used over the last 600 s) > 1 GB` while `pressure_pct ≥ 70` (evaluated only once 600 s of history exist), **or** Δ`swapouts` × page size over the last **120 s** > **200 MB** |
| `Critical` | `pressure_level = 4` for **30 s**, **or** the same swap-outs while `pressure_level ≥ 2` for **30 s** |

The engine keeps a ring buffer of `(time, swap_used, swapouts)` for these windows.
Swap-outs come in bursts, so rates are computed over the whole window, never per
sample. The 120 s swap-out window needs **no coverage**: a partial window can only
under-count, so a hit is always real (SPEC-0007 D4).

Swap-outs **alone** are never `Critical`: macOS writes memory that has been idle for
a long time to swap while it still has room, so a burst does not show that the Mac
is short of memory. The words follow: a burst reads "O Mac está usando o disco como
memória extra", without "Falta memória"
([SPEC-0029](../specs/SPEC-0029-memory-level.md)).

Never a trigger: "memory used %" or "compressed memory %". Memory used is shown,
but not judged: it is the headline figure of the panel's Memory card ("10,0 GB /
16,0 GB"; app + wired + compressed, like Activity Monitor). Its **colour is the
memory level** from the table above, never the used ÷ total ratio
([SPEC-0025](../specs/SPEC-0025-visual-refresh.md) §3.2). So 10 of 16 GB can be
amber or red, and it keeps that colour while the level is held on exit (3 min,
see [smoothing](#smoothing-and-hysteresis)); a line in the card then says why.
Compressed memory has no figure of its own in the UI.

Reason example: *"Falta memória — o Mac está usando o disco como memória extra
(8 GB). Quem mais usa: Chrome 6,1 GB, Docker 4,0 GB."*

#### On Windows and Linux

The rules above are the same, with "macOS" and "Mac" replaced in the texts. macOS gives
its own `pressure_level`; the other two give only numbers, so Breathbar makes the level
itself ([SPEC-0031](../specs/SPEC-0031-windows-linux-metrics.md) §3.3, §3.4). Swap-outs
count only while memory in use is **≥ 80%**, because both systems also write old pages to
the disk while there is room. **With more than 4 GB available, a computer of any size is
not short of memory**: swap-outs, swap growth and the pressure of Linux then do not count.
4 GB is 25% of 16 GB; on a larger computer a share alone would call many free GB too
little. Only the commit limit of Windows still counts, because programs fail when it ends.
**These limits are not calibrated yet**: they come from the systems' documents,
from other programs and from judgement.

**Windows.** Critical is checked first. "Commit left" is what programs can still reserve
in memory and page file together.

| `pressure_level` | Condition |
| --- | --- |
| 2, warn | available memory < 10% of the total, but never below 600 MB nor above 1,000 MB, **or** commit left < 5% of its limit, at most 1,000 MB |
| 4, critical | available memory < 400 MB **or** commit left < 200 MB |

**Linux.** `some` and `full` are the kernel's memory pressure (PSI): the share of the last
10 s in which some program, or every one, waited for memory. Warn line: 10% of the
memory, at most 1,600 MB. Critical line: 5%, at most 800 MB.

| `pressure_level` | Condition |
| --- | --- |
| 2, warn | `some ≥ 10%` with ≤ 25% of the memory available, at most 4 GB, **or** available memory ≤ the warn line with no swap or ≤ 10% of it free |
| 4, critical | `full ≥ 10%` with ≤ 25% of the memory available, at most 4 GB, **or** available memory ≤ the critical line with no swap or ≤ 5% of it free |

Without PSI only the two lines decide, whatever the swap. Swap in memory (zram, zswap) is
not "the disk as extra memory": it counts neither as swap used nor as swap-outs. With
ZFS, the cache that it gives back counts as available.

### 2. CPU

- `cpu_total` — total CPU normalized to **0–100% of the whole Mac** (all cores).
- Per-app CPU — sum over the app's processes, same normalization.

| Level | Condition |
| --- | --- |
| `Strained` | `cpu_total ≥ 85%` for **2 min** |
| `Strained` (runaway) | a single app ≥ **90% of one core** (one-core units: the app's whole-Mac CPU % × logical CPUs, so 100% = one core; see below) for **5 min** and it was **never frontmost during that window** (tracked via `NSWorkspaceDidActivateApplicationNotification`) |

CPU alone never produces `Critical`. High CPU + thermal `Serious` is covered by the
thermal dimension.

"One core" units are the app's whole-Mac `cpu_pct` × logical CPUs (SPEC-0007 D12).
"Frontmost" is collected from every fast sample (the current frontmost pid plus every
pid activated since the previous sample) and checked at each process snapshot. A
terminal/IDE child row (SPEC-0005 own row) counts as frontmost when any
terminal/IDE host was frontmost: someone watching `cargo build` is not running it
"in the background" (SPEC-0007 D10). It also counts when one of its own processes
was frontmost, as with the Android emulator's window.

On Windows and Linux Breathbar asks which app is in front at each fast sample, because
nothing tells it. When the system cannot say (always on Wayland, and while Windows is
locked), every app counts as in front until it can: no app is then called a background app,
and only "the processor is busy" can appear (SPEC-0031 §3.8).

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

On Windows and Linux heat is not measured: always nominal, so this dimension has only the
power-saver reason.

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

Leaving: `Low` → `Ok` when `available ≥ 30 GB`; `Critical` exits when
`available ≥ 15 GB` **and** `real_free ≥ 7 GB`, to `Ok` if `available ≥ 30 GB`, else
to `Low`. The bands are the only hysteresis (no time hold). While storage is
`Critical` and `available ≥ 10 GB`, the tray shows `real_free` with its own wording.

On Windows and Linux `real_free` is always equal to `available`, so that wording never
appears. Windows has the bands of the Mac, for the drive that Windows is on. **Linux** has
lower ones, for the volume of the home folder, because its updates need little room and
small system disks are common; its forecast aims at 3 GB:

| Linux | Enter | Leave |
| --- | --- | --- |
| `Low` | `available < 10 GB` | `available ≥ 12 GB` |
| `Critical` | `available < 3 GB` (or `real_free < 1 GB`) | `available ≥ 5 GB` (and `real_free ≥ 2 GB`) |

**Forecast** (SPEC-0008). Once a day — the first sample of each local calendar day — store
`available` (keep 30 days; missed days are skipped, never interpolated). With at least 7 samples,
fit a least-squares line over the last 14 days. If the slope is negative and the
projected days-to-`10 GB` is ≤ 14, add the reason *"No ritmo atual, o disco enche em
~N dias"*. Hidden when the trend is flat or positive. Resolved details:

1. "First sample of each day" = the first sample **with a disk reading**.
2. "At least 7 samples" = at least 7 points **inside the 14-day window, after the
   jump rule** (6 below), not 7 points ever.
3. "Last 14 days" = the 14 local calendar days ending today; "keep 30 days" = 30
   calendar days, not 30 points.
4. Days-to-10 GB = `(current available − 10 GB) / −slope`, from the **current**
   `available`, so the tooltip's two numbers agree. The x axis of the fit is unix
   seconds, so DST and time zones do not distort the slope.
5. "Flat" = a decline smaller than **100 MB/day** (`FORECAST_MIN_DECLINE_PER_DAY`).
6. A rise of **≥ 5 GB** between consecutive points (a cleanup) restarts the trend
   (`FORECAST_JUMP_UP`); drops are kept.
7. A disk capacity change above **1 GB** resets the history
   (`FORECAST_CAPACITY_TOLERANCE`). Points dated after today, or after now, are
   dropped (clock moved back).
8. The forecast reason is **Info**: it never changes a level, sets the disk badge,
   speeds up the process refresh or notifies. It is hidden when
   `available ≤ 10 GB` and whenever storage is `Critical` (the 10–15 GB exit zone
   included). The tooltip's disk line shows it at every verdict
   ("Disco: 38 GB livres — enche em ~8 dias").
9. `~N` rounds to the nearest day, at least 1.
10. The daily points live in `disk-history.json` in the app data folder (this Mac
    only), not in the settings store.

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
"macOS (sistema)" bucket is among the named culprits of that reason **and** a
process of that cause has a pid that was not in Breathbar's first snapshot (it was
launched on demand since: evidence of activity). On this Mac these daemons run
from boot with no work in progress, so presence alone says nothing (SPEC-0007 D1).
When several qualify: Spotlight, Time Machine, macOS update, iCloud.

Transient causes **label the culprit** (friendly name, `temporary`); they are not
reasons of their own, so the three reason slots go to causes, not to who is
behind them (SPEC-0007 D9). That bucket is a **lower
bound** (SPEC-0005 §6): footprints count compressed pages at their uncompressed
size, so under compression it shrinks and can read 0 exactly when memory is
tight (measured: 2.5 GB at rest → 0 under `memory_pressure -l warn`).

Processes owned by root/other users cannot be measured individually (EPERM). They
are folded into one **"macOS (sistema)"** bucket computed as
`max(0, used − Σ readable footprints)` for memory (used = app + wired + compressed)
and `max(0, cpu_total − Σ readable CPU)` for CPU, labelled "about". We do **not** claim things like "kernel_task is
throttling" from per-process data; the thermal state covers that.

### On Windows and Linux

The same two kinds: a program of the user's own rows is certain, one of the system row
that started after Breathbar's first snapshot is "Provavelmente". Services that always
run are left out. The names are in `health/causes_windows.rs` and `causes_linux.rs`; those
marked \* in [SPEC-0031](../specs/SPEC-0031-windows-linux-metrics.md) §3.9 wait for
somebody to see them. When several qualify, the order is that of the table.

| Friendly label (pt-BR) | Windows | Linux |
| --- | --- | --- |
| Atualização do sistema | `tiworker`, `trustedinstaller`, `mousocoreworker`, `setuphost` | `packagekitd`, `dnf5daemon-server`, `flatpak-system-helper`, `apt`, `dpkg`, `dnf`, `pacman`, `zypper` and others |
| Verificação do antivírus | `mpcmdrun` | – |
| Indexação da busca | `searchprotocolhost`, `searchfilterhost` | `localsearch-3`, `tracker-miner-fs-3`, `baloo_file` and their extractors |
| Manutenção do sistema | `mscorsvw`, `compattelrunner`, `defrag` | `updatedb`, `mandb`, `fstrim`, `dkms` |
| Sincronização com a nuvem | `onedrive` | – |
| Backup em andamento | `wbengine` | `restic`, `borg`, `duplicity`, `timeshift` |

## Smoothing and hysteresis

- System signals are sampled every **5 s** (2 s while the panel is open); the
  process list less often (see [sampling schedule](../architecture/overview.md#sampling-schedule)).
  Rules are written in seconds, not sample counts, so they hold for any interval.
- "For N seconds" means **every sample in the last N seconds** met the condition
  **and the window is covered**: the oldest sample in it is ≥ N s old and no gap
  between samples is longer than 2× the sampling interval. Otherwise the condition
  is false. After wake from sleep, all windows reset.
  - Implemented as a **streak** whose first sample is ≥ N s older than the latest,
    with no gap above a **fixed 10 s** (2 × the closed-panel 5 s period; 60 s
    between process snapshots). The engine does not know the current interval
    (SPEC-0007 D2, D3).
  - Wake is signalled by `Sample.epoch` (+1 on every wake), because the monotonic
    clock does not advance during sleep (D11). Levels are kept across a reset.
    Windows and Linux send no wake message: the sampler sees that the clock which
    counts sleep ran 5 s or more ahead, or that it woke over 60 s late (SPEC-0031 §3.7).
  - After a reset, an uncovered window counts as **clear** for the rules whose
    window is ≤ 3 min (memory pressure, CPU busy) and as **unknown** (the rule keeps
    its state) for swap growth (600 s), whose window cannot be re-covered inside
    the 3-min hold (D7).
  - A runaway (300 s) needs the full window only to **start**. Once active, 60 s
    over the threshold in the background again are enough to keep it, so one
    quieter snapshot or a wake does not end it, and isolated spikes do not keep
    it. When the app comes to the front the episode is over: it leaves 3 min
    later and needs the full 5 min to start again (SPEC-0007 §3.6).
- Per-app rules (runaway) are evaluated only on samples that carry a process
  snapshot (`Sample { system, processes: Option<ProcessSnapshot> }`).
- **Entering** a worse level happens as soon as its condition holds.
- **Leaving** a level requires its condition to be **clear for 3 min** (prevents
  flapping between OK and Strained). The hold is kept **per rule**; a dimension's
  level is the highest of its active rules, so every level shown keeps a matching
  reason during its exit (SPEC-0007 D6).
- **Easing.** Once the condition of the memory or CPU level has been false for
  **30 s**, the card's reason line adds "Já está melhorando." until the level
  drops. The memory condition is any of: `pressure_level ≥ 2`, the swap-outs of the
  table, the swap growth of the table; for CPU, `cpu_total ≥ 85%` or an app over
  the runaway threshold in the background. After a wake, a swap rule that was
  active counts as still true until its window is covered again (SPEC-0029 §3.4).
- Storage leaves `Low` only when `available ≥ 30 GB`, and leaves `Critical` only when
  `available ≥ 15 GB` and `real_free ≥ 7 GB` (to `Low` or `Ok` by the bands).

## Reason ranking

The report keeps at most **3 reasons**, ordered by: severity (Critical > Strained >
info) → dimension priority (memory, storage, thermal, CPU, uptime) → still going on
before only held (SPEC-0029 §3.4) → duration (longer first) → reason kind → first
culprit (a total order). **When the verdict is `Ok`
there are no reasons**; informational reasons are therefore in the report only next
to a real problem (SPEC-0007 D8). The panel has no reason list since SPEC-0025: the
tooltip, the status item's label and the panel's VoiceOver verdict use the first
reason only. The Memory and Processor cards each show the first reason of their own
dimension, in the same order, even when it is not among the three. So the tooltip and
a card never name different causes for the same problem.

## Notification policy

Only these events notify:

| Event | Re-arm (hysteresis) | Cooldown |
| --- | --- | --- |
| Storage enters `Low` or `Critical` | storage back to `Ok` while the disk is known | 24 h per level, unless it drops to a worse level |
| Overall `Critical` caused by memory or thermal, sustained for **2 min** of the *live* condition (memory Critical and not only held by the exit hold, or thermal Critical; storage has its own event) | 10 min continuously not Critical (held levels) | 4 h |
| Runaway background app | that app out of the hot list for 10 min | 4 h per app |

Global cap: **3 notifications in any rolling 24 hours**. Never notify for a `Strained` verdict except the storage-`Low` and runaway-app
events above, and never for
spikes, or for recovery. Users can mute a
specific app ("Não avisar sobre este app") or all notifications.

A fired event consumes its arm and gets exactly one outcome: dropped (off,
muted, panel open, Breathbar's own window focused, cooldown, cap) or
delivered. Dropped events are never queued or retried, so a Low entered while
the panel is open is not notified until storage is Ok again. Only a delivery
spends a cooldown and a cap slot. The numbers live in `notify::thresholds`
(SPEC-0015 §3.3), not in `health::thresholds`.

## Test strategy

The model is a pure function of a time-ordered sample stream:

```text
HealthEngine::step(&mut self, sample: &Sample, processes: Option<&ProcessSnapshot>,
                   forecast: Option<&Forecast>, now: Instant, wall: u64) -> HealthReport
```

`Instant` (monotonic) drives the "for N seconds" windows and the exit holds; `wall`
(unix seconds, read together with `now`) gives display times: a time `t` shows as
`wall − (now − t)`. It drives everything that must survive sleep and restarts:
notification cooldowns, the daily cap and "since N min". Cooldowns, the cap and
the storage arm are persisted in `notify-state.json` next to the settings file
(SPEC-0015 §3.4), not in the settings themselves. The daily forecast sample uses the publisher's
`Option<WallTime>` (unix seconds and the local date from `localtime_r`; `None` when
the date is unknown); the engine only receives the forecaster's result,
`forecast: Option<&Forecast>` (SPEC-0007 D12, SPEC-0008). No `chrono`.

Every rule above has table-driven unit tests with synthetic sample streams,
including boundary values, hysteresis exits and ranking ties. No macOS APIs are
needed to test it.
