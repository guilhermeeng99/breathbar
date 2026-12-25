# SPEC-0031: Windows and Linux, metrics and levels

| Field | Value |
| --- | --- |
| Status | Implemented (real computers open). Approved in autonomous mode on 2026-12-25 |
| Milestone | M7 |
| Requirements | FR-2, FR-67, FR-68, NFR-4, NFR-7, NFR-8, NFR-12 |
| Related ADRs | ADR-0012, ADR-0005, ADR-0006, ADR-0008 |
| Branch / PR | [73](https://github.com/guilhermeeng99/breathbar/pull/73), step 4 of [SPEC-0030](SPEC-0030-windows-and-linux-foundation.md) §3.8 |
| Created / Done | 2026-12-25 / |
| Depends on | SPEC-0030 (frame); SPEC-0004, 0007, 0008, 0029 (sampler, engine, forecast, memory level) |

## 1. Summary

The sampler reads memory, CPU, disk, power, uptime and the app in front on Windows and
Linux, and gives the health engine the same `Sample` as on a Mac. The rules of the
engine stay. What changes per system is where a number comes from and, for memory and
the Linux disk, which numbers mean "under strain" and "critical". What a system cannot
tell is "unknown", never a guess.

## 2. Scope

**In scope**
- Collectors, the memory level as a pure function, sleep detection, Linux storage bands.
- `Sample.front_known` and its effect on the "in the background" CPU rule.
- Causes per system, texts of reasons and causes, the local day of the forecast, tests
  that pass on the three systems.

**Out of scope**
- Heat: always `Nominal` on both systems in this version. Any change on macOS.
- Per-process numbers and the system row
  ([SPEC-0032](SPEC-0032-windows-linux-processes-and-quit.md)); clearing notification
  streaks after a sleep and `notify.*` texts
  ([SPEC-0035](SPEC-0035-windows-linux-packages.md)).

## 3. Design

### 3.1 Files

All in `src-tauri/src`. "Pure" files, and the modules
`health::thresholds::{windows, linux}`, are compiled with
`cfg(any(test, target_os = …))`, so their tests run on a Mac and nothing of them is in
the Mac app.

| File | Content |
| --- | --- |
| `sampler/maths.rs` | **moved** from `cpu.rs`, `memory.rs`: `Ticks`, `total_pct`, `long_enough`, `MIN_TICKS_PER_CORE`, `swapout_rate` |
| `sampler/system_types.rs`, `front_tracker.rs` | **moved** from `system.rs`: `SystemRead`, `now_unix`; from `frontmost.rs`: `FrontTracker`, `FrontSource`, `lock`, `drain` |
| `sampler/meters.rs` (pure) | `SwapoutMeter`, `CpuMeter`, `SleepWatch` |
| `sampler/calibration.rs` (pure), `pdh_windows.rs` | when the calibration line of §3.2 is due; the counter of §3.3 |
| `sampler/rules_windows.rs`, `rules_linux.rs` (pure) | levels and parsers |
| `sampler/{memory,cpu,system,frontmost,qos}_{windows,linux}.rs` | the thin calls |
| `sampler/volume_{windows,linux}.rs` | `read() -> Result<(u64, u64), CollectError>`: capacity, available |
| `sampler/collect_error.rs` | off macOS: `enum CollectError { Os { call: &'static str, code: i64 }, Parse { what: &'static str } }` with `kind()` and `Display` |
| `health/causes_windows.rs`, `causes_linux.rs` (pure) | the tables of §3.9 |

The whole diff in files that macOS compiles, besides `cfg`, moves and `pub use`:

| File | Diff |
| --- | --- |
| `sampler/mod.rs` | `front_known`; off macOS `sysctl` gets `path = "collect_error.rs"` (so no `use` line changes) and `Msg` gets `allow(dead_code)` (only the Mac observers send three of its messages) |
| `sampler/maths.rs` | own constants (user 0, system 1, idle 2, nice 3) for `libc::CPU_STATE_*`, which only macOS has; a macOS test compares them |
| `sampler/worker.rs`, `front_tracker.rs` | `front_known`; off macOS only: §3.7, and the field `known: bool` |
| `health/engine.rs`, `rules.rs`, `runaway.rs`, `thresholds.rs` | §3.8; §3.3 to §3.6; the condition of swap growth moved to `rules::swap_growth_counts`, with its second half off macOS only |
| `health/causes.rs` | six variants; `#[allow(dead_code)]` on `CauseId` (each system makes only its part); `rsplit(std::path::MAIN_SEPARATOR)` in `exe_name` (`/` on a Mac, as today) |
| `panel_dto/health.rs`, `i18n/names.rs`, `src/lib/ipc.ts`, `src/lib/reasons.ts` | the six causes |
| observers, `frontmost::seed`, autorelease pool | `cfg` macOS. So the sampler is never paused elsewhere, and `display_asleep()` answers `false` |

### 3.2 Common rules of the collectors

- Signatures are those of macOS. An `Err` from memory or CPU skips the tick: the last
  sample stays, and the error is logged at most once per `ERROR_LOG_PERIOD`, as today.
- A part that feeds only one rule never fails the tick. Page files, swap-outs and power
  mode give 0 or `false` and one log line per run.
- **Calibration** (both systems): one info line, at most every 10 min, while the level is not
  Normal or when raw swap-outs grew. It has the level, total, lowest available, raw and
  counted swap-outs; on Windows also the highest load, the lowest commit left and the
  commit limit; on Linux also the highest `some` and `full`, `SwapFree`, zram yes or no,
  and the mode (PSI or not).
- `app`, `wired`, `compressed`, `cached` are 0; only the debug log reads them. Logs hold
  numbers and error codes, never names or paths.
- **Dependencies.** Windows: `windows` 0.62.2 with `Win32_Foundation`,
  `Win32_Storage_FileSystem`, `Win32_UI_WindowsAndMessaging` and `Win32_System_` +
  `Performance`, `Power`, `ProcessStatus`, `RemoteDesktop`, `SystemInformation`,
  `Threading`, `Time`, `WindowsProgramming`. Linux: `libc` 0.2.192, `gtk` 0.19 (with its
  `gdk` and `glib`). All are in `Cargo.lock` and linked on their system through Tauri. No
  network call.

### 3.3 Memory on Windows

| Field | Source |
| --- | --- |
| `total`, `used` | `GlobalMemoryStatusEx`: `ullTotalPhys`, `ullTotalPhys − ullAvailPhys` (file cache that can be dropped is not "used") |
| `pressure_pct` | `dwMemoryLoad` |
| commit limit, commit left | `ullTotalPageFile`, `ullAvailPageFile` of the same call |
| `swap_used`, `swap_total` | `EnumPageFilesW`: sums of `TotalInUse`, `TotalSize` × page size (`GetSystemInfo`); no page file: 0, 0 |
| `swapouts_total` | `SwapoutMeter` over the raw `FirstValue` of the PDH counter `\Memory\Pages Output/sec` × page size |
| PDH calls | `PdhOpenQueryW`, `PdhAddEnglishCounterW` (works in any language), `PdhCollectQueryData`, `PdhGetRawCounterValue` (`CStatus` = `PDH_CSTATUS_VALID_DATA` or `PDH_CSTATUS_NEW_DATA`), `PdhCloseQuery` in `Drop`. If opening fails there is no second try in this run: swap-outs stay 0, the other rules work |
| `rules_windows.rs` | `level(m: &Memory) -> PressureLevel`, with `Memory { total, available, commit_limit, commit_left: u64 }`; `cpu_row(..) -> [u64; 4]` (§3.5). Critical is checked first |

- **Warn**: `available < clamp(10% of total, 600 MB, 1,000 MB)`, or
  `commit_left < min(5% of commit_limit, 1,000 MB)`.
- **Critical**: `available < 400 MB`, or `commit_left < 200 MB`.

| `thresholds::windows` | Value | Reason |
| --- | --- | --- |
| `WARN_AVAILABLE_PCT` | 10 | Microsoft's own warning line for available memory |
| `WARN_AVAILABLE_MIN` | 600 MB | our judgement: keeps Warn well above Critical on a 4 GB PC |
| `WARN_AVAILABLE_MAX` | 1,000 MB | Chromium's "moderate" line; with no cap a 64 GB PC is amber with 6 GB free |
| `WARN_COMMIT_LEFT_PCT` | 5 | well past the 90% at which Windows grows a page file it manages; staying here means it could not |
| `WARN_COMMIT_LEFT_MAX` | 1,000 MB | our judgement: above the 200 MB of Critical, and quiet on a PC with a small or no page file and free memory |
| `CRITICAL_AVAILABLE` | 400 MB | Chromium's "critical" line; Windows itself starts to page near 300 MB |
| `CRITICAL_COMMIT_LEFT` | 200 MB | the limit of Chromium and Firefox; programs fail when it ends |
| `SWAPOUT_MIN_LOAD_PCT`: in `health::thresholds` itself, with `cfg(any(test, not(target_os = "macos")))`, because Linux uses it too | 80 | our judgement: both systems also write old pages while there is room |
| `ENOUGH_AVAILABLE`: same place, same reason | 4,000 MB | our judgement: 25% of 16 GB. With shares alone, a 64 GB computer would be amber or red with 12 to 16 GB free |

- MB is decimal; percentages multiply first (`saturating_mul(pct) / 100`). Warn starts
  below 600 MB on 4 GB, 859 MB on 8 GiB and 1,000 MB from 10 GB up. The low-memory
  notification of Windows is not used: Microsoft gives no number for it.
- **`SwapoutMeter::add(raw: Option<u64>, counts: bool) -> u64`** returns its own total.
  It adds the growth of the raw counter only while `counts` is true. A first, missing or
  backward read adds nothing and only moves the baseline.
- **`meters::swapouts_count(load_pct, available) -> bool`**, both systems: `load ≥ 80` and
  available ≤ `ENOUGH_AVAILABLE`. **`health::rules::swap_growth_counts(&MemorySample)`**:
  the 70% of the Mac and, off macOS, the same 4,000 MB. So with more than that available
  no swap rule makes a computer amber, whatever its size.

### 3.4 Memory on Linux

| Field | Source |
| --- | --- |
| `total`, `used`, `pressure_pct` | `/proc/meminfo`: `MemTotal`, `MemTotal − MemAvailable`, `100 − 100 × MemAvailable / MemTotal`; the whole computer, limits of a container are ignored |
| `swap_used`, `swap_total` | `/proc/swaps` without `/dev/zram*`; used minus `Zswapped` (saturating): `rules_linux::on_disk` |
| `swapouts_total` | `SwapoutMeter` over `pswpout` of `/proc/vmstat` × page size; `counts` = `rules_linux::pswpout_counts`: no zram device in `/proc/swaps`, and `swapouts_count` of §3.3 |
| available memory with ZFS | if `/proc/spl/kstat/zfs/arcstats` exists: `min(MemTotal, MemAvailable + (size − c_min))`, saturating. `used`, `pressure_pct` and the level use this value, because ZFS gives its cache back but `MemAvailable` does not know it |
| pressure (PSI) | `/proc/pressure/memory`: `avg10` of `some` and `full` |
| types in `rules_linux.rs` | `MemInfo { total, available, swap_total, swap_free, zswapped: u64 }`, `Psi { some_avg10, full_avg10: f32 }`, `Swaps { disk_total, disk_used: u64, zram: bool }` |
| its parsers of a `&str` | `parse_meminfo -> Option<MemInfo>` (`None` without `MemTotal` or `MemAvailable`), `parse_psi -> Option<Psi>`, `parse_swaps -> Swaps` (columns read from the right), `parse_arcstats -> Option<(u64, u64)>` (`size`, `c_min`; `None` if one is missing, and then `MemAvailable` is used alone), `parse_pswpout -> Option<u64>`, `parse_stat -> Vec<[u64; 4]>` (§3.5) |
| its level | `level(m: &MemInfo, psi: Option<Psi>) -> PressureLevel` |

zram and zswap keep pages in memory, so they are not "the disk as extra memory".
`pswpout` is one number for all devices, so with a zram device no swap-out counts;
growth of a disk swap still does. This can miss a signal but never invents one.

- **Lines.** Warn line = `min(10% of MemTotal, 1,600 MB)`; critical line =
  `min(5% of MemTotal, 800 MB)`.
- **With PSI.** It counts only while available ≤ `min(25% of MemTotal, ENOUGH_AVAILABLE)`.
  **Warn**: `some ≥ 10` then, or available at or below the warn line and (no swap or
  `SwapFree ≤ 10%`). **Critical**: `full ≥ 10` then, or available at or below the critical
  line and (no swap or `SwapFree ≤ 5%`). `SwapTotal` and `SwapFree` include zram here: a
  full zram also means no room is left.
- **Without PSI** (no file, `EOPNOTSUPP`, `EACCES`, unknown format): available at or below
  the warn or the critical line, whatever the swap. After one failed read PSI is not
  tried again in this run. One info line names the mode in use.
- `thresholds::linux`: `WARN_PSI_SOME_AVG10` 10.0 (systemd's default, 200 ms in 2 s; the
  medium level of low-memory-monitor), `CRITICAL_PSI_FULL_AVG10` 10.0 (its critical
  level; systemd-oomd kills at 60 for 30 s, so red comes well before), `WARN_LEFT_PCT`
  10 and `CRITICAL_LEFT_PCT` 5 (the two lines of earlyoom: ask to end, then kill);
  `WARN_LEFT_MAX` 1,600 MB and `CRITICAL_LEFT_MAX` 800 MB (our judgement: with no cap a
  64 GB computer without swap is red with 3 GB free); `PSI_MAX_AVAILABLE_PCT` 25 (PSI also
  counts one container at its own limit and re-reads during a big copy; with a quarter of
  the memory free, or 4 GB, the computer is not short of it).

### 3.5 CPU

`CpuMeter { baseline: Option<Vec<[u64; 4]>>, last_pct: Option<f32> }` has
`rebaseline(rows)` and `read(rows) -> f32` and behaves as `CpuReader` today: below 50
ticks per core the last value stays (0.0 if none) and so does the baseline; a changed
number of rows keeps the value and replaces the baseline. A column below its baseline
counts as 0 (`iowait` of Linux may go back).

| System | Rows, in ticks of 10 ms |
| --- | --- |
| Windows | `GetSystemTimes`, one row: `[user, kernel − idle, idle, 0]` (kernel time includes idle time), divided by `available_parallelism()` so that 50 ticks are 0.5 s. Task Manager also weighs clock speed and can differ. Above 64 logical processors only one group may count |
| Linux | each `cpuN` row of `/proc/stat` (100 ticks per second): `[user, system + irq + softirq, idle + iowait, nice]`. Interrupts are busy time, as on macOS. `steal` is left out |

### 3.6 Disk

Off macOS both disk jobs call `volume::read()` and fill `capacity`, `available` and
`real_free`. The last two are always equal, so the "actually free" wording cannot
appear.

| System | Volume |
| --- | --- |
| Windows | the drive of `GetSystemWindowsDirectoryW`, with `GetDiskFreeSpaceExW` (free for this user, total) |
| Linux | `statvfs` of `std::env::home_dir()`: `f_blocks × f_frsize`, `f_bavail × f_frsize`. No home folder: `Err`, so no disk sample and no storage level |

| Constants (enter / exit) | macOS, Windows | Linux |
| --- | --- | --- |
| `STORAGE_LOW_AVAILABLE` / `STORAGE_LOW_EXIT_AVAILABLE` | 25 / 30 GB | **10 / 12 GB** |
| `STORAGE_CRITICAL_AVAILABLE` / `STORAGE_CRITICAL_EXIT_AVAILABLE` | 10 / 15 GB | **3 / 5 GB** |
| `STORAGE_CRITICAL_REAL_FREE` / `STORAGE_CRITICAL_EXIT_REAL_FREE` | 5 / 7 GB | **1 / 2 GB** |

Sizes are shown in decimal GB on the three systems. Windows writes "GB" too but divides by
1,024, so 100 GB here is 93 GB there; `docs/test-preview.md` says so (see §6).

Windows needs room for updates and page file, like macOS. Linux updates need little and
small system disks are common; its numbers are our judgement. The six constants of today
get `#[cfg(not(target_os = "linux"))]`, and on Linux `pub use self::linux::{…}` gives
the same names. So the storage rules do not change, and the forecast aims at 3 GB on Linux.

### 3.7 Sleep, power, uptime, local day

| Function | Windows | Linux |
| --- | --- | --- |
| `system::time_asleep() -> Option<Duration>` | `GetTickCount64` − `QueryUnbiasedInterruptTime` (100 ns units) | `CLOCK_BOOTTIME` − `CLOCK_MONOTONIC` |
| low power, in `system::read` | `GetSystemPowerStatus`: `SystemStatusFlag == 1` | `/sys/firmware/acpi/platform_profile`, trimmed, is `low-power`, `cool` or `quiet`: the names that [power-profiles-daemon](https://gitlab.freedesktop.org/upower/power-profiles-daemon) writes for the power saver of the desktop, by what the firmware offers; no file is normal: `false` |
| uptime (counts sleep, as on macOS) | `GetTickCount64 / 1000` | first number of `/proc/uptime` |
| `set_utility_qos() -> i32`, 0 = success; also used by the updater; a failure is only logged | `SetThreadInformation(ThreadPowerThrottling)`, `EXECUTION_SPEED` | `setpriority(PRIO_PROCESS, 0, 5)`: there, the calling thread |
| `forecast_io::local_day(unix)`, `None` = no point that day, as today | `FileTimeToSystemTime`, `SystemTimeToTzSpecificLocalTime(None, …)` | `tzset()` first, so a changed time zone is seen, then `localtime_r` |

There is no window and no D-Bus listener for sleep. `SleepWatch::slept(&mut self,
asleep: Option<Duration>, overdue: Duration) -> bool` is true when that time grew by 5 s
or more since the last call, or when the worker woke more than `MAX_SNAPSHOT_GAP` (60 s)
late. 5 s is above the 16 ms steps of the tick count and below the 10 s gap that breaks
the engine's streaks. The second rule covers Modern Standby and a frozen process, where
the clocks may agree; the engine drops its windows after such a gap anyway. The first
call sets the baseline.

In `worker::run`, off macOS, this is asked after every `recv_timeout`, with `overdue` =
now − deadline. When true, `worker.step(Event::DidWake, Duration::ZERO, &state)` runs
first: new epoch, next read in 1 s, new baselines for CPU and swap-outs. A `Due` event
is then dropped; any other still runs. So the first sample after a wake has a new
`epoch`, on which SPEC-0035 relies.

### 3.8 App in front

When `Sample.front_known` is false the rule "an app is heavy in the background" (R6) is
off; "the processor is busy" (R5) stays and still names the top app.
`Runaway::add_front(&mut self, pids: &[i32], known: bool)`: one unknown sample since the
last process snapshot makes `observe` treat every app as in front. So R6 cannot start,
an active one ends after its normal 3 min, and `cpu_hot_apps` is still filled. The flag
is cleared with the set of pids.

`frontmost::known(&FrontSource) -> bool` fills the field; on macOS it always returns
`true`. Off macOS `run_fast` first calls `frontmost::poll(&Arc<FrontSource>)`, and the
tracker starts as unknown. A poll ends in one of three ways: a **pid** (pushed as today,
known), **nobody** in front (no window: the last answer stays), or **cannot say** (unknown
until the next pid).

| System | How |
| --- | --- |
| Windows, on the sampler thread | `GetForegroundWindow`, `GetWindowThreadProcessId`. Then `WTSQuerySessionInformationW` (`WTSSessionInfoEx`): unless `SessionFlags` is "unlocked", cannot say. On the lock screen the window in front is that of `LockApp.exe`, while the app that was in front works on (`rules_windows::front_in_session`). For the class `ApplicationFrameWindow` (store apps) the pid is that of its first child window from another process (`EnumChildWindows`); none: cannot say. The function is `store_app_pid(hwnd) -> Option<u32>` in `src/top_windows.rs`; SPEC-0032 §3.6 uses it too |
| Linux on X11 | `poll` posts a job with `glib::idle_add_once`, at most one at a time; the next tick uses its answer. On the GTK main thread, between `gdk_error_trap_push` and `gdk_error_trap_pop_ignored`: `gdk_screen_get_active_window` (null: nobody), then `gdk::property_get` of `_NET_WM_PID` (`CARDINAL`, 8 bytes per value). No pid, a `/proc/<pid>` that is not ours (a sandbox reports its inner pid), or `gtk::is_initialized_main_thread() == false`: cannot say. Not `x11-dl`: a second connection needs an error handler for the whole program, because Xlib's default one ends it |
| Linux on Wayland, or no `DISPLAY` | always "cannot say", and one info line. Decided once at start by the pure `is_wayland(session_type: Option<&str>, wayland_display: Option<&str>) -> bool`, from `XDG_SESSION_TYPE` and `WAYLAND_DISPLAY`. GDK is not asked, because SPEC-0033 runs Breathbar through XWayland, which sees only some windows |

### 3.9 Causes

Same tables as today: `DICTIONARY`, `PRESENCE_NAMES`, `PRESENCE_ORDER`. "Yours" is
matched on a row's program and is certain. "Seen" is a process of the system row that
started after Breathbar's first snapshot, shown as "Probably". Services that always run
(`SearchIndexer`, `MsMpEng`, `snapd`) are not listed as "seen": they say nothing.

| Cause | Windows | Linux |
| --- | --- | --- |
| `SystemUpdate` | seen: `tiworker`\*, `trustedinstaller`\*, `mousocoreworker`\*, `setuphost`\* | seen: `packagekitd`, `dnf5daemon-server`, `flatpak-system-helper`, `apt`\*, `apt-get`\*, `dpkg`\*, `unattended-upgr`\*, `dnf`\*, `dnf5`\*, `rpm-ostree`\*, `pacman`\*, `zypper`\* |
| `Antivirus` | seen: `mpcmdrun` | – |
| `SearchIndex` | seen: `searchprotocolhost`, `searchfilterhost` | yours: `localsearch-3`, `tracker-miner-fs-3`, `baloo_file`; both: `localsearch-extractor-3`, `tracker-extract-3`, `baloo_file_extractor` |
| `Maintenance` | seen: `mscorsvw`, `compattelrunner`\*, `defrag`\* | seen: `updatedb.plocate`\*, `updatedb.mlocate`\*, `mandb`\*, `fstrim`\*, `dkms`\* |
| `CloudSync` | yours: `onedrive`\* | – |
| `Backup` | seen: `wbengine`\* | yours: `restic`\*, `borg`\*, `duplicity`\*; seen: `timeshift`\* |

- \* = from memory or only seen in search results; the others are in vendor documents or
  build files. None was seen running. The testers look for them (a box in
  `docs/test-preview.md`); a name nobody could confirm is removed before a public release,
  not before the merge, because no package exists yet at step 4. A wrong name only loses a
  label; no level depends on it.
- `PRESENCE_ORDER` is the order of the table, without causes that have no "seen" name.
  Windows names are written in lower case with `.exe` and compared exactly, because
  SPEC-0032 gives keys and names in lower case. Linux cuts a process name at 15 bytes,
  so a longer one is listed in both forms (`dnf5daemon-server`, `dnf5daemon-serv`).

### 3.10 Texts

New base keys, never used on macOS (English / pt-BR): `cause.searchIndex` Search
indexing / Indexação da busca; `cause.antivirus` Antivirus scan / Verificação do
antivírus; `cause.systemUpdate` System update / Atualização do sistema;
`cause.maintenance` System maintenance / Manutenção do sistema; `cause.cloudSync` Cloud
sync / Sincronização com a nuvem; `cause.backup` Backup running / Backup em andamento.

Overrides (SPEC-0030 §3.5). `app.system` and `apps.systemNote` are in SPEC-0032.

| Key | `windows.` | `linux.` |
| --- | --- | --- |
| `verdict.sentence.memory` | Not enough memory: open apps need more than your PC has free. / Falta memória: os apps abertos precisam de mais do que o PC tem livre. | …your computer has free. / …o computador tem livre. |
| `verdict.sentence.swap` | Not enough memory: your PC is using the disk as extra memory. / Falta memória: o PC está usando o disco como memória extra. | …your computer is… / …o computador está… |
| `verdict.sentence.swapping` | Your PC is using the disk as extra memory. / O PC está usando o disco como memória extra. | Your computer is… / O computador está… |
| `verdict.sentence.diskFull` | The disk is full: only {free} left. Your PC may freeze and cannot update. / O disco está cheio: restam só {free}. O PC pode travar e não consegue se atualizar. | The disk is full: only {free} left. Programs may stop working or fail to save. / O disco está cheio: restam só {free}. Programas podem parar de funcionar ou não conseguir salvar. |
| `reason.thermal.lowPower` | Power saving is on: your PC runs slower on purpose / Economia de energia ativa: o PC fica mais lento de propósito | …your computer runs… / …o computador fica… |
| `reason.uptime.long` | Your PC hasn't been restarted for {days} days. Restarting usually helps / O PC não é reiniciado há {days} dias. Reiniciar costuma ajudar | Your computer has been on for {days} days. Restarting usually helps / O computador está ligado há {days} dias. Reiniciar costuma ajudar |

On the list "never shown there" of SPEC-0030 §3.5: `tray.reason.hot`, `tray.short.hot`,
`verdict.sentence.{hot,hotCritical}`, `reason.thermal.{hot,hotCritical,warm}` and
`cause.{spotlight,photos,icloud,timeMachine,macosUpdate}`.

### 3.11 Existing tests and documents

- macOS only: `sampler/live_tests.rs`, `health/tests/live.rs`, dictionary tests with Mac
  names, the last assert of `disk_only_wake_keeps_the_fast_time` (elsewhere one job
  fills the disk sample). macOS and Linux: `matches_date_command`, `dst_new_york`.
- 15 tests hold literal GB and fail with the Linux bands (measured on a Mac with the six
  constants changed). They get `cfg(not(target_os = "linux"))`; AC-5 covers Linux.
- `health-model.md`, `metrics-collection.md` and `test-preview.md` (AC-11 to AC-14)
  change in the same pull request.

| Module | The 15 tests |
| --- | --- |
| `health` | `forecast::tests::trend_vectors`; `thresholds::tests::values_match_the_health_model` (storage lines only); `tests::notify_fields::thermal_and_storage_never_clear`; `tests::report::forecast_since_and_critical_gate`; `tests::thermal_storage::{ac8_band_machine, ac8_engine_storage}` |
| `panel_dto` | `health::tests::fixtures_follow_the_rules`; `storage::tests::{critical_by_available_is_not_real_free, critical_by_real_free, json_keys_and_words, low_level}` |
| `tray` | `metric::tests::real_free_case_shows_real_free`; `view::tests::real_free_case`; `view::tests::health_reasons::{tooltip_forecast_suffix, tooltip_forecast_hidden_while_storage_critical}` |

## 4. Acceptance criteria

"All" = automated in CI on macOS, Windows and Linux.

- [x] AC-1 (macOS, CI): SPEC-0030 §3.2 holds; `front_known` is true in every sample; the
      Mac tables have no new cause.
- [x] AC-2 (all): the Windows level is right on both sides of each limit of §3.3, for 4,
      8, 16 and 64 GB; so is the Linux level (§3.4), with and without PSI, and with and
      without swap. Windows: 16 GiB with 1.7 GiB of commit left (limit 17.8) and 4.5 GiB
      available is Normal; 8 GiB with 0.3 GiB of commit left (limit 7.8) is Warn. Linux:
      64 GB with 40 GB available, `some` 60 and `full` 25 is Normal, as with 15 GB, and
      128 GB with 10 GB; 8 GB with 0.9 GB available, 45 and 20 is Critical; without swap
      and with quiet PSI, 64 GB is Normal at 3.1 GiB, Warn at 1.4 and Critical at 0.7, and
      32 GB is Normal at 3.1 GiB. With more than 4 GB available swap growth is no reason,
      on 32, 64 and 128 GB.
- [x] AC-3 (all): the parsers read files with disk swap, zram, both, zswap, no swap, and
      a file name with a space; without `MemAvailable` the answer is `None`. `arcstats` is
      read from a real sample, and gives `None` without `c_min`.
      `is_wayland` is right for set, empty and missing inputs.
- [x] AC-4 (all): swap-outs count from 80% in use and up to 4 GB available, never at 79%,
      with more available or with a zram device; those that do not count never appear later
      as a jump; a first, missing or backward read adds nothing. CPU rows give the known
      percentage, also with a backward `iowait`, a changed number of cores or a delta below
      0.5 s.
- [x] AC-5: (all) the constants of both systems equal the health model; (Linux, CI) the
      storage bands enter and leave at 10/12, 3/5 and 1/2 GB.
- [x] AC-6: (all) `SleepWatch` is false on the first call, below 5 s and at 60 s late,
      true at 5 s and above 60 s late; (Windows, Linux, CI) a wake raises the epoch by
      one before the next sample.
- [x] AC-7 (all): with `front_known = false` a hot app starts no R6, an active R6 ends
      after its hold, and R5 still appears with its culprit. A window in front of a locked
      Windows session, or of one whose state is not known, gives `front_known = false`.
- [x] AC-8 (Windows, Linux, CI): the real collectors run on the runner: total > 0,
      `used ≤ total`, CPU 0 to 100, `available ≤ capacity`, uptime > 0, heat `Nominal`;
      no PSI is accepted. On Windows `local_day(now)` equals the date of `GetLocalTime`.
- [x] AC-9 (all): no table has a name twice; every "seen" cause has a place in the
      order; Windows names are lower case; each Linux name above 15 bytes has its short
      form.
- [x] AC-10 (all): the texts of §3.10 pass the rules of SPEC-0030 §3.5, and every cause
      has a text in both languages in Rust and in React.
- [ ] AC-11 (real computers): memory in use agrees with Task Manager or the system monitor
      within 5%, and CPU within 10 points under a steady load. Free disk agrees within 1%:
      on Windows with the **bytes** in File Explorer › This PC › the drive › Properties, on
      Linux with `df -B1`.
- [ ] AC-12 (real computers): after 10 minutes of sleep the log has one "resumed" line,
      and no level or notification appears because of the sleep.
- [ ] AC-13 (real computers): with browser tabs opened until the computer feels slow the
      icon turns amber or red; in a day of normal use it stays calm. The calibration
      lines go into §7.
- [ ] AC-14 (real Linux): on X11 a heavy app in front gets no "in the background"
      reason, and about 6 minutes after it was minimised it does. On Wayland the reason
      never appears.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | `sampler::worker::tests::front_is_always_known_on_macos`, `health::tests::causes_rank::mac_has_no_new_cause`, `sampler::maths::tests::columns_match_libc`, `git diff` | partly |
| AC-2 | `sampler::rules_windows::tests::{available_limits, commit_limits}`, `sampler::rules_linux::tests::levels`, `health::tests::memory::swap_growth_with_memory_to_spare` | yes |
| AC-3 | `sampler::rules_linux::tests::{parsers, wayland}` | yes |
| AC-4 | `sampler::meters::tests::{when_swapouts_count, swapouts, cpu}`, `sampler::rules_windows::tests::cpu_row`, `sampler::rules_linux::tests::{swap_on_a_disk, stat_rows}` | yes |
| AC-5 | `health::thresholds::tests::{windows,linux}_values_match_the_health_model`, `health::tests::linux_bands` | yes |
| AC-6 | `sampler::meters::tests::sleep`, `sampler::worker::tests::a_wake_raises_the_epoch` | yes |
| AC-7 | `health::tests::cpu::{unknown_front_keeps_r6_quiet, front_becoming_unknown_ends_r6}`, `sampler::rules_windows::tests::locked_session` | yes |
| AC-8 | `sampler::live_other_tests`, `forecast_io::tests::windows_local_day` | yes |
| AC-9, AC-10 | `health::causes_{windows,linux}::tests`, `i18n::tests`, `src/lib/reasons.test.ts` | yes |
| AC-11 to AC-14 | steps in [`docs/test-preview.md`](../test-preview.md) | no |

## 6. Risks and open questions

**Checked on 2026-12-25, on a Mac.** Every Windows and Linux call named here type-checks
for its system with these crates and features, clippy included. The levels, parsers,
meters, `maths.rs`, the six causes in Rust and the change in `runaway.rs` were written
as a trial: their tests passed, no existing test of those areas broke, and clippy found
no dead code. **No real desktop was used**, only the computers of CI. GDK's active window was read in its
source, not tried.

- **The levels are not calibrated.** The numbers come from other programs and from
  judgement; AC-13 decides if they stay. The likely error: amber too often on 8 GB.
- Not known: whether `Pages Output` and the page file figure include pages that Windows
  only compresses. If so, swap-outs count too much: the calibration line shows it, and
  `SWAPOUT_MIN_LOAD_PCT` is the number to change.
- Linux may move idle pages to a disk swap with memory left. It counts only from 80% in
  use and up to 4 GB available, as on Windows, and alone is at most amber.
- PSI cannot tell a computer that is short of memory from one container, or service with a
  memory limit, that waits at its own limit. With a quarter of the memory or 4 GB available
  that is ruled out. With less, such a container can still make the icon amber or red; the
  calibration line then shows a high `full_max` beside a large `available_min`.
- Should Breathbar show disk sizes in the unit of Windows on Windows? Many tests hold
  decimal texts, so it is a change of its own. Decide with the testers' answers, before a
  public release.
- Not known: the Windows clocks in Modern Standby (hence the 60 s rule); whether the
  "Energy saver" of Windows 11 24H2 sets `SystemStatusFlag`; whether "Shut down" with
  Fast Startup keeps the uptime (the text is right in both cases); the cost of a PDH
  read each tick.
- While Windows is locked no app is called a background app; the 5 minutes start again
  after signing in. Not known: how long the question about the lock takes (`live_ci` prints
  it), and whether some computer answers "unknown" (the log says so once).
- Known limits. Linux: a power saver that only changes the CPU driver is not seen, nor a
  full `/` beside a separate home; a home on a network drive that hangs would stop the
  sampler; free space on btrfs is an estimate; on ZFS a change of capacity resets the
  forecast. Windows: a 64 GB disk will often be amber, which is honest, because updates
  fail there.

## 7. Verification

On 2026-12-25, on a Mac and on the Windows and Linux computers of CI (Windows Server 2025,
Ubuntu 24.04 with Xvfb). These are real systems, but servers without a person, a desktop or
other apps: what needs those is open.

| AC | Result | Evidence |
| --- | --- | --- |
| AC-1 | Pass | `front_is_always_known_on_macos`, `mac_has_no_new_cause`, `columns_match_libc`; SPEC-0030 §3.2 with the numbers in the pull request |
| AC-2 | Pass | `rules_windows::tests::{available_limits, commit_limits}`, `rules_linux::tests::levels`: both sides of every limit, and every computer of the criterion. `memory::swap_growth_with_memory_to_spare` expects "no reason" only off macOS; it and all other tests passed on the Mac with that `cfg` removed for a moment |
| AC-3 | Pass | `rules_linux::tests::{parsers, swap_files, arcstats, wayland}`. `arcstats` is a [real sample](https://forum.proxmox.com/threads/arcstat-py-confusing-output.42584/); the other files are made up in the documented format |
| AC-4 | Pass | `meters::tests::{when_swapouts_count, swapouts, cpu}`, `rules_windows::tests::cpu_row`, `rules_linux::tests::{swap_on_a_disk, stat_rows}` |
| AC-5 | Pass | the constants on all systems; `linux_bands` on Linux in CI |
| AC-6 | Pass | `meters::tests::sleep`; `a_wake_raises_the_epoch` on both systems in CI |
| AC-7 | Pass | `health::tests::cpu::{unknown_front_keeps_r6_quiet, front_becoming_unknown_ends_r6}`, `rules_windows::tests::locked_session`. A real lock screen: box in [`docs/test-preview.md`](../test-preview.md) |
| AC-8 | Pass | in CI: `sampler::live_other_tests` on both, `forecast_io::tests::windows_local_day` |
| AC-9 | Pass | `causes_{windows,linux}::tests::tables_are_consistent` |
| AC-10 | Pass | `i18n::tests::every_cause_has_a_text_in_both_locales`, `reasons.test.ts`, `locales.test.ts` |
| AC-11 to AC-14 | Real computers | boxes in [`docs/test-preview.md`](../test-preview.md) |

26 parts of the rules were changed one at a time (limits, caps, columns, baselines, the
flag of the unknown app in front, the lock): at least one test failed every time.

**With a second source, on the CI computers** (`sampler::live_ci`): memory, commit and page
files against `GetPerformanceInfo` and Windows' management data; the swap-out counter
between two reads of ours; `free`, `df`; the processor under a load that the test makes;
the clocks, which must not drift apart; the priority of one thread only. For X11 a test
plays the window manager and shows a window with our pid, with none, with a foreign one,
no window, and a window that is gone. Some only print: the app in front of Windows, the time
that the question about the lock takes, and which names of §3.9 exist there as files.

**macOS before and after:** `cargo test` 609 and 639 passed, 16 ignored both times;
`quit::live` 3 of 3; `scripts/check-sampler.sh` gives the same 13 PASS and 2 FAIL ("app"
memory, which moves between the two reads on a busy Mac, and "thermal", which expects a
cool one).

What they gave: total memory, commit, page files, swap and the size of the drive were equal to
the byte. Available memory and free space differed by at most 64 KB, because two reads are
moments apart. A load on all cores read 99.9 % and 100 %. One read of the swap-out counter
took 0.1 ms, the question about the lock 1.7 ms.
Some of these Linux computers have their swap in zram, others in a file: both are read right.

**Not proven:** X11 with a real window manager, a real lock screen, sleep, the levels
themselves, and the names marked \*.

## 8. Implementation log

**2026-12-25.**

- **Two files more than §3.1 had.** `calibration.rs` keeps the extremes between two lines
  of the log, so that a short peak is not lost; `pdh_windows.rs` holds the only handle
  that has to be closed.
- **The counter wraps.** `Pages Output/sec` counts in 32 bits. After 2^32 pages it starts
  again, which `SwapoutMeter` sees as a backward read: nothing is added.
- **The pid of an X11 window** is checked against `/proc/<pid>/status` on the sampler
  thread, not on the GTK thread: that one only asks GDK.
- **Performance counters** need a special group only outside a desktop session
  ([Microsoft](https://learn.microsoft.com/en-us/dotnet/api/system.diagnostics.performancecounter.-ctor)).
  If a computer refuses, the log says "no swap-out numbers in this run", and the other
  rules work.
- **`steal`.** On a busy virtual machine the processor figure is the share of the time that
  the machine got, so it can read 100% while the host gives it little.
- **A name can be in two places.** The extractors of the Linux search index are listed as
  "yours" and "seen", as §3.9 says; `check_tables` allows that inside one cause only.

- **Python programs.** `borg` and `duplicity` are often scripts, so their row can carry the
  name of Python instead. Then the label is lost, nothing else.

**Files that macOS compiles, outside tests:** `runaway.rs` (the flag `front_unknown`, never
set there), `engine.rs` (passes `front_known`, asks `swap_growth_counts`), `rules.rs` (that
function: on macOS the same 70% as before), `thresholds.rs` (`cfg` on six constants,
modules that it does not compile), `sampler/mod.rs` and `maths.rs` (`cfg_attr` lines that
only spoke to the other systems are gone; new `mod` lines with `cfg`), `front_tracker.rs`
and `worker.rs` (`cfg` for the other systems; the log line of a failed priority keeps its
words on macOS).

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-25 | §3.1: `sampler/calibration.rs` and `pdh_windows.rs` | See §8 |
| 2026-12-25 | §3.3, §3.4: `ENOUGH_AVAILABLE`, 4 GB: with more available, PSI, swap-outs and (off macOS) swap growth do not count | With shares alone a container at its own limit made a 64 GB computer red with 15 GB free, and a backup made it amber with 12 GB free |
| 2026-12-25 | §3.7: `cool` and `quiet` are the power saver too | power-profiles-daemon writes them where the firmware has no `low-power`, as on ASUS laptops |
| 2026-12-25 | §3.8: a locked Windows session is "cannot say", asked with `WTSQuerySessionInformationW` | The lock screen has a window of its own (`LockApp.exe`, says the [source of NVDA](https://github.com/nvaccess/nvda/blob/master/source/utils/security.py)): the app that was in front would be a "background" app after 5 minutes |
| 2026-12-25 | AC-4: what decides which swap-outs count is in pure functions | Only the readers had it, which no test reached |
| 2026-12-25 | §3.11: 14 of the 15 tests get `cfg_attr(target_os = "linux", ignore = …)` instead of `cfg(not(target_os = "linux"))`; `values_match_the_health_model` keeps a `cfg` on its storage lines | With `cfg` seven test files also need one on their imports and helpers. This is one line per test, and Linux lists them as ignored |
