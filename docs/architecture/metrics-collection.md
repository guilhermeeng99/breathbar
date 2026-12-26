# Metrics collection

Where every number comes from, on macOS 14+ / Apple Silicon, without root and
outside the App Sandbox ([ADR-0002](decisions/0002-distribution-outside-app-store.md)).
Verified against crate sources and a live Mac on 2026-12-19 (see
[research](../research/macos-apis.md)). Items marked *unverified* must be confirmed
in the spec that implements them. Windows and Linux have
[a section of their own](#windows-and-linux).

## Crates

| Crate | Version (2026-12) | Used for |
| --- | --- | --- |
| `sysinfo` | 0.40.5, `default-features = false`, `features = ["system"]` (MSRV 1.95; constructors return `Result`) | process enumeration, start times, per-process CPU time |
| `libc` | 0.2.19x | `sysctlbyname`, `proc_pid_rusage`, `proc_pidpath`, `statfs`, `kill` |
| `mach2` | 0.8.x | `host_statistics64(HOST_VM_INFO64)`, `host_processor_info` |
| `objc2-foundation` / `objc2-app-kit` | 0.3.x | `NSProcessInfo`, `NSURL` resource keys, `NSBundle` (app names), `NSRunningApplication`, `NSWorkspace`, `NSImage` |
| `objc2-service-management` | 0.3.x | `SMAppService` (launch at login) |
| `objc2-core-graphics` | 0.3.x | `CGDisplayIsAsleep` (dark wakes, SPEC-0004 rule 10) |

## CPU

- **Total**: `host_processor_info(PROCESSOR_CPU_LOAD_INFO)` ticks per core, delta
  between samples (free the array with `vm_deallocate`). There is no second
  source: a failed read is logged and that tick keeps the previous sample; a delta
  that is too short (< 50 ticks per core, ~0.5 s) or unusable keeps the last value
  (0 if there is none) (`sampler/cpu.rs`).
- **Per process** ([SPEC-0005](../specs/SPEC-0005-process-snapshot.md) §3.3):
  `sysinfo` `refresh_processes_specifics(All, true,
  ProcessRefreshKind::nothing().with_cpu())` (`.with_cpu()` refreshes
  `accumulated_cpu_time()`; no `.with_memory()`, which is RSS). CPU % comes from
  Breathbar's own `accumulated_cpu_time()` deltas per `(pid, start_time)`, **not**
  `cpu_usage()`: in 0.40.5 that value is only updated when CPU time grew, so a
  stopped or idle process keeps its last non-zero value for ever. 100 = one core;
  Breathbar divides by the logical CPU count to show "% of the Mac". A process seen
  for the first time reads 0.
- **Gotcha**: if reading `proc_pid_rusage` times directly, they are mach absolute
  time units on Apple Silicon — multiply by `mach_timebase_info` (125/3).

## Memory (system)

`host_statistics64(HOST_VM_INFO64)` → `vm_statistics64`, page size via
`hw.pagesize` (16 KiB on Apple Silicon). Activity Monitor–style formulas:

| Value | Formula |
| --- | --- |
| App memory | (internal − purgeable) × page |
| Wired | wire_count × page |
| Compressed | compressor_page_count × page |
| Used | app + wired + compressed (same as `sysinfo::used_memory`) |
| Cached files | (external + purgeable) × page |
| Total | `hw.memsize` |

Swap: `sysctlbyname("vm.swapusage")` → `xsw_usage`. Swap-outs
([SPEC-0004](../specs/SPEC-0004-sampler-and-collectors.md) §3.2):

- `swapouts_total` — `vm_statistics64.swapouts × page`, cumulative **bytes** since
  boot. This is the health engine's swap input: it computes its windowed rates
  from it, so skipped or late ticks do not distort them.
- `swapouts_per_sec` — bytes per second since the previous fast tick (0.0 on the
  first tick and after wake). Display and logs only, never an engine input.

**Memory pressure** (primary signal):

- `kern.memorystatus_vm_pressure_level` → 1 normal, 2 warn, 4 critical. Same values
  as dispatch memory-pressure events; this is what Activity Monitor's pressure
  color reflects.
- `kern.memorystatus_level` → "free %"; Breathbar's pressure gauge = `100 − level`.
- Both readable without root; polling every 2–5 s costs microseconds. An
  event-driven `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE` source is a possible later
  optimization (*unverified* in `dispatch2`).

## Memory (per process)

`sysinfo`'s `Process::memory()` is **RSS**, which does not match Activity Monitor
(it counts shared framework pages, ignores compressed memory). Activity Monitor's
"Memory" column is **`phys_footprint`**:

```rust
let mut ri = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
let r = unsafe {
    libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, ri.as_mut_ptr() as *mut _)
};
if r == 0 {
    let ri = unsafe { ri.assume_init() };
    let footprint = ri.ri_phys_footprint; // bytes, matches Activity Monitor
}
```

Fails with `EPERM` for root and other users' processes (including `kernel_task` and
`WindowServer`). Those go into the **macOS (system)** bucket, computed as
`max(0, used − Σ readable footprints)` (used = app + wired + compressed), labelled "about".
It is a **lower bound**: footprints count compressed pages at their uncompressed
size, `used` counts the compressor at its compressed size, so under compression the
bucket shrinks and can read 0 (SPEC-0005 §6, AC-14).

## Grouping processes into apps

Implemented in [SPEC-0005](../specs/SPEC-0005-process-snapshot.md) (`processes/`,
pure `group.rs` / `paths.rs` / `hosts.rs`). Each app row also keeps its
per-process rows (`AppUsage.processes`: pid, file name, footprint, CPU) for the
panel's expanded view (FR-15, SPEC-0011 §3.2); a few tens of KB, refreshed with
the snapshot.

1. **Responsible PID** — `responsibility_get_pid_responsible_for_pid(pid)`, a
   private libSystem symbol used by Activity Monitor and Stats. Resolved once with
   `dlsym`; if missing (logged once at `info`), skip to (2). The host bundle is the
   **main bundle** of the responsible process's executable: for
   `<B>.app/Contents/MacOS/<file>`, `<B>.app`, climbing out of helper bundles
   (a bundle inside another `.app` whose parent directory is not `Applications`, so
   Simulator inside Xcode stays Simulator).
2. **Outermost `.app` in the executable path** — `proc_pidpath`, cut at the first
   `*.app/` component (`…/Google Chrome.app/…/Google Chrome Helper (Renderer).app/…`
   → `Google Chrome.app`).
3. **Parent chain** — only when the SPI is missing or fails: walk `ppid` up (stop at
   pid ≤ 1, 32 hops or a cycle). With the SPI, a process that disclaimed
   responsibility stays its own row.

**Keys are namespaced**, so two kinds never merge: `<bundle id>` (lower-case),
`bundle:<path>` (bundle without an id), `exe:<path>` (standalone process),
`name:<process name>` (no path), and `own:` + `exe:`/`name:` for own rows.

**Exception — terminals and IDEs.** It applies when the responsible app is a
terminal or IDE **and** the process's executable lies outside that app's bundle:

- executable inside some other `.app` → that app's **normal row** (main-bundle
  rule; e.g. `electron .` from Terminal is one "Electron" row, Xcode's `usr/bin/git`
  counts under Xcode);
- executable in no `.app` → its **own row**, keyed `own:exe:<path>` and named after
  the executable (`node`, `cargo`, `rustc`); all processes of that executable form
  one row;
- `.xpc` services attributed to the host → the responsible process's own row if it
  is one, otherwise an own row named after the XPC executable (in practice one
  shared `com.apple.WebKit.WebContent` row).

"Quit" on an own row targets **those pids** (SIGTERM per pid, then a confirmed
SIGKILL), never the host app; an app row can also hold pids the app did not launch,
which SPEC-0014 must quit per pid. Covered by tests in SPEC-0014.

Dev hosts (exact ids, ASCII case-insensitive, plus the prefix `com.jetbrains.`):
`com.apple.Terminal`, `com.googlecode.iterm2`, `dev.warp.Warp-Stable`,
`dev.warp.Warp-Preview`, `com.mitchellh.ghostty`, `net.kovidgoyal.kitty`,
`org.alacritty`, `com.github.wez.wezterm`, `co.zeit.hyper`, `org.tabby`,
`com.microsoft.VSCode`, `com.microsoft.VSCodeInsiders`,
`com.todesktop.230313mzl4w4u92` (Cursor), `com.google.antigravity`, `dev.zed.Zed`,
`dev.zed.Zed-Preview`, `com.google.android.studio`, `com.anthropic.claude-code`
(the Claude Code CLI host). Not listed: Xcode, Claude desktop.

**Names** come from the bundle's `Info.plist` on the sampler thread, never the main
thread: `NSBundle bundleWithPath` → `CFBundleDisplayName`, else `CFBundleName`, else
the file stem; localised for the system languages; inside an autorelease pool;
cached per bundle path for the app's lifetime (`NSBundle` caches each bundle for the
life of the process anyway), so names refresh only on restart.

**Icons** (SPEC-0011, `icons/`): `NSWorkspace::iconForFile(bundle_path)` rendered on
the main thread to a 40 px PNG `data:` URL via `NSBitmapImageRep`, requested lazily
by row key (≤ 16 per call; the path comes from Rust's own snapshot, never from JS)
and cached per key (cap 128).

### Processes on Windows and Linux

[SPEC-0032](../specs/SPEC-0032-windows-linux-processes-and-quit.md) §3.2 to §3.5 and §3.7.
The sums, the order of the rows and the CPU figure are those of the Mac
(`processes/aggregate.rs`); who reads and who groups is different. **No row was compared on
a real desktop yet**; `processes/live_ci_*.rs` compares the readings with a second source on
the CI computers.

| | Windows | Linux |
| --- | --- | --- |
| Every process | one `NtQuerySystemInformation` call, no handle | `/proc/<pid>/stat` |
| Memory | private working set, as Task Manager's Processes tab | resident − shared pages of `statm`, as GNOME's system monitor |
| Program | `QueryFullProcessImageNameW`, asked once per `(pid, start)` | the `exe` link; again at the next refresh and when the name changes (`exec`) |
| "Ours" | same session and user, no system account, not elevated unless Breathbar is | the uid of `status` is ours, and not 0; the cgroup is below our own user slice and is no container |
| CPU | user + kernel time, all processor groups | user + system ticks |
| If it fails | the documented calls (`CreateToolhelp32Snapshot`, `GetProcessTimes`, `GetProcessMemoryInfo`) for the rest of the run | the process is left out |

- **The Windows call may change**, says Microsoft. So the parser checks every offset, the
  build checks those that the `windows` crate knows, and at the start our own entry must
  agree with the documented calls. If neither way has the figure (a Windows without the
  update of September 2023), the panel says that the apps are unavailable: working set and
  commit are other numbers and never stand in.
- **A program can hide its path on Linux.** Chrome and Electron do it for the helpers that
  hold most of their memory. Owner and memory are still readable; the parent, or the systemd
  unit together with the name, says whose they are.
- `cmdline` and `environ` are never read. Logs hold counts, no names and no paths.

**Rows** (`classify_windows.rs`, `classify_linux.rs`): neither system has bundles or a
responsible process. The rules look at the parents (older than the child, or the pid was
reused), the install folder, the lists of terminals and editors, and on Linux the desktop
entries (`desktop_linux.rs`, `apps_linux.rs`) and the systemd unit (`units_linux.rs`). What
belongs to the system, or to another user, stays in the system row by subtraction, as on the
Mac. A program with a window of its own is never put in the row of the one that started it:
closing Outlook must not touch Word. A unit alone proves nothing, because what an app opens
stays in the unit of that app. "Quit" acts on the whole row, so without good evidence a
program gets a row of its own; so does each program that runs in a shared Python, Java or
Electron, and each virtual machine of QEMU (`runtime.rs`). What holds up two programs at
once, such as the first process of a Flatpak's sandbox, stays in the system row.

**Keys:** the entry id in lower case (Linux), `exe:<path>`, `name:<name>`, and `own:` for the
programs of a terminal or an editor. On Windows the path is in lower case, without version
folders, and with `%systemroot%`, so a muted app stays muted after an update.

**Cost:** ≤ 50 ms per refresh is the budget; one `info` line after 20 refreshes tells the
median.

## Disk

| Value | Source |
| --- | --- |
| Capacity | `NSURLVolumeTotalCapacityKey` on `/` |
| **Available** (Finder's number, includes purgeable) | `NSURLVolumeAvailableCapacityForImportantUsageKey` (`sysinfo` `Disk::available_space()` already uses it) |
| Real free | `statfs("/System/Volumes/Data")` → `f_bavail × f_bsize` |
| Purgeable (approx.) | available − real free; not shown since SPEC-0025 removed the disk bar |

## Thermal, power, uptime, frontmost app

- `NSProcessInfo::processInfo().thermalState()` + `NSProcessInfoThermalStateDidChangeNotification`.
- `isLowPowerModeEnabled()` + `NSProcessInfoPowerStateDidChangeNotification`.
- Uptime: `sysctl kern.boottime`.
- Frontmost app (runaway rule, SPEC-0007 §3.9): an observer for
  `NSWorkspaceDidActivateApplicationNotification` (`userInfo[NSWorkspaceApplicationKey]`
  → `NSRunningApplication.processIdentifier`) records every activation, seeded once
  with `NSWorkspace::sharedWorkspace().frontmostApplication()`. Each fast sample
  carries the current pid plus every pid activated since the previous one
  (`Sample.front_pids`), so short activations are not missed.
- Sleep/wake: `NSWorkspace` `willSleep` / `didWake` notifications. A sampler that
  is paused also asks `CGDisplayIsAsleep` before its 30 min safety net resumes it
  (SPEC-0004 rule 10).

## Quitting apps

SPEC-0014 (`src-tauri/src/quit/`).

- **Key-based command.** The WebView sends `quit_app { key, force }`, never a pid
  or a path. Rust takes the row's pids (with start time, `via_host`, ppid) from
  its own process snapshot, which can be newer than the panel: a row whose
  confirmation lists its processes is limited to those that the last snapshot
  sent to the panel named (SPEC-0014 §3.5). It then re-checks each one at the moment of acting with
  `proc_pidinfo(PROC_PIDTBSDINFO)`: not a zombie, `pbi_start_tvsec` equal to the
  recorded start (pid reuse guard), `pbi_uid == getuid()` (same user only).
- **Graceful:** `NSRunningApplication::terminate()` (on the main thread) for the
  pids that are the app's own instances (bundle id = key, or bundle URL =
  bundle path after `canonicalize` and dropping `/System/Volumes/Data`); the
  app may ask to save. Its helpers are left to exit with it. Processes of the
  row that the app did not start (terminal/IDE exception, `via_host`, and not a
  descendant of a GUI pid) get `SIGTERM`, and only those the confirmation listed.
  Own rows and rows with no GUI instance: `kill(pid, SIGTERM)` per pid. A row
  that looked like an app (executable in `Contents/MacOS`) but has no
  `NSRunningApplication`, e.g. Homebrew's Python, is answered `noApp` the first
  time; its next confirmation lists every process, and only then are they
  signalled (SPEC-0014 §3.5).
- **Watched pids:** for an app with GUI instances only those and the signalled
  extra pids decide "still running"; login-item helpers and in-bundle agents
  may outlive the app without blocking it or being force-killed.
- **Force:** only after a confirmation and only when Rust's tracker says the
  app is still running ≥ 5 s after the request (`stillRunning`/`failed`). There
  is no public "Not Responding" API, so we do not claim to detect it.
  `forceTerminate()` was observed to deliver `SIGTERM` (exit status 143, macOS
  27), so the GUI pids get `SIGKILL` 3 s later if still alive (thread
  `quit-escalate`), each re-checked with the filter immediately before the
  signal; other force targets (watched pids and their descendants) get `SIGKILL`.
- **Deny-list** (`quit/deny.rs`): Finder, Dock, SystemUIServer, loginwindow by
  bundle id or executable name, WindowServer, Breathbar (identifier or own
  pid), pid ≤ 1, anything under `/System/`, `/usr/libexec/`, `/usr/sbin/`,
  `/sbin/` except apps in `System/Applications/` or
  `System/Library/CoreServices/Applications/` (also inside a cryptex, so
  Safari stays quittable), and own rows of shared `.xpc` services.

### Quitting and icons on Windows and Linux

[SPEC-0032](../specs/SPEC-0032-windows-linux-processes-and-quit.md) §3.6 and §3.8 to §3.10.
The command, the times and the tracker are those of the Mac; `quit/os_windows.rs` and
`quit/os_linux.rs` are the only files that end a process there. **No app was closed on a
real desktop yet.**

| | Windows | Linux |
| --- | --- | --- |
| An app that can be asked | a visible window without an owner, not a tool window or a console (`top_windows.rs`) | an X11 window of this computer that accepts `WM_DELETE_WINDOW` (`x11.rs`); a Wayland window is not in the list |
| How it is asked | `WM_CLOSE`; never to a disabled window, which waits for its own dialog | `_NET_CLOSE_WINDOW` to the window manager |
| No such window | `TerminateProcess`, at once: the confirmation says so | `SIGTERM` |
| Force | `TerminateProcess` | `SIGKILL` |
| The pid cannot be another program | the open handle that was checked is the one that is used | the same with a pidfd |
| Never | not ours, another start time, a process that Windows calls critical, the list of `deny_windows.rs` | not ours, uid 0, another start time, the list of `deny_linux.rs` |
| Icon | the shell's image of the program or store app, on a thread of its own | `Icon=` of the desktop entry, from the GTK icon theme, on the main thread |

- **The click names its snapshot.** The page sends the `seq` that was painted, and Rust
  keeps what the last 4 said. With an unknown `seq` nothing is touched.
- **Not knowing is not "no".** If the windows cannot be listed the request fails; it does
  not go on as if the app had none. A process whose facts cannot be read is not ours.

## Windows and Linux

System values ([SPEC-0031](../specs/SPEC-0031-windows-linux-metrics.md)); processes and
quitting are in [SPEC-0032](../specs/SPEC-0032-windows-linux-processes-and-quit.md). The
files are `sampler/*_windows.rs` and `*_linux.rs`; what the numbers mean is in the pure
`rules_*.rs` and `meters.rs`. No call needs administrator rights (a normal desktop session
may read the performance counters of Windows). **No value was compared on a real desktop
yet**; `sampler/live_ci.rs` compares them with the systems' own tools on the CI computers.

| Value | Windows | Linux |
| --- | --- | --- |
| Total, used | `GlobalMemoryStatusEx`: total, total − available | `/proc/meminfo`: `MemTotal`, `MemTotal − MemAvailable`, plus what ZFS can give back (`arcstats`) |
| Level | from available memory and commit left | from `/proc/pressure/memory` and free memory and swap |
| Swap used, total | `EnumPageFilesW` × page size | `/proc/swaps` without zram, less `Zswapped` |
| Swap-outs | PDH `\Memory\Pages Output/sec`, the raw count of pages | `pswpout` of `/proc/vmstat`; none with a zram device |
| CPU | `GetSystemTimes`; kernel time includes idle time | `cpuN` rows of `/proc/stat`; `iowait` is idle, `steal` is left out |
| Disk | `GetDiskFreeSpaceExW` on the drive of Windows | `statvfs` on the home folder |
| Power saver | `GetSystemPowerStatus` | `/sys/firmware/acpi/platform_profile` = `low-power`, `cool` or `quiet` |
| Uptime, with sleep | `GetTickCount64` | `/proc/uptime` |
| Sleep noticed by | `GetTickCount64` − `QueryUnbiasedInterruptTime` | `CLOCK_BOOTTIME` − `CLOCK_MONOTONIC` |
| App in front | `GetForegroundWindow`; for store apps the program inside the frame; not known while the session is locked (`WTSQuerySessionInformationW`) | X11 only, through GDK on the GTK thread; the answer is that of the tick before |
| Low priority | efficiency mode of the thread | nice 5 for the thread |
| Local day | `SystemTimeToTzSpecificLocalTime` | `tzset`, `localtime_r` |

- **A failed read is never a number.** Memory, CPU and uptime skip the tick; page files,
  swap-outs and power saver count as none, with one log line per run.
- **Swap-outs that do not count never come back as a jump**: `SwapoutMeter` keeps its own
  total and only moves its baseline while less than 80% of the memory is in use or more
  than 4 GB are available, after a failed read and after a sleep.
- **Calibration line**: while the level is not normal, or when pages were swapped out, one
  info line at most every 10 minutes tells the extremes since the last one. It holds only
  numbers, and the limits of the health model are corrected with it.
- **Wayland** tells no program which app is in front, and through XWayland only some
  windows are seen. So the session decides (`XDG_SESSION_TYPE`, `WAYLAND_DISPLAY`), once.

## Out of scope for v1

GPU utilization (IOKit `IOAccelerator` "Device Utilization %" — possible later),
temperatures/fans (need private SMC APIs or root), network, disk I/O, battery health,
login/background items (need root).
