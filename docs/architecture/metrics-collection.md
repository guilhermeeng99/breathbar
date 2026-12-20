# Metrics collection

Where every number comes from, on macOS 14+ / Apple Silicon, without root and
outside the App Sandbox ([ADR-0002](decisions/0002-distribution-outside-app-store.md)).
Verified against crate sources and a live Mac on 2026-12-19 (see
[research](../research/macos-apis.md)). Items marked *unverified* must be confirmed
in the spec that implements them.

## Crates

| Crate | Version (2026-12) | Used for |
| --- | --- | --- |
| `sysinfo` | 0.40.x (MSRV 1.95; constructors return `Result`) | process enumeration, per-process CPU, total CPU fallback |
| `libc` | 0.2.19x | `sysctlbyname`, `proc_pid_rusage`, `proc_pidpath`, `statfs`, `kill` |
| `mach2` | 0.8.x | `host_statistics64(HOST_VM_INFO64)`, `host_processor_info` |
| `objc2-foundation` / `objc2-app-kit` | 0.3.x | `NSProcessInfo`, `NSURL` resource keys, `NSRunningApplication`, `NSWorkspace`, `NSImage` |
| `objc2-service-management` | 0.3.x | `SMAppService` (launch at login) |

## CPU

- **Total**: `host_processor_info(PROCESSOR_CPU_LOAD_INFO)` ticks per core, delta
  between samples (free the array with `vm_deallocate`). Fallback: `sysinfo`
  `global_cpu_usage()` (samples ≥ 200 ms apart; first reading is junk).
- **Per process**: `sysinfo` `refresh_processes_specifics(All, true,
  ProcessRefreshKind::nothing().with_cpu().with_memory())` → `cpu_usage()`
  (100% = one core). Breathbar divides by logical CPU count to show "% of the Mac".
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

## Grouping processes into apps

1. **Responsible PID** — `responsibility_get_pid_responsible_for_pid(pid)`, a
   private libSystem symbol used by Activity Monitor and Stats. Resolve with `dlsym`
   at runtime; if missing, skip to (2).
2. **Outermost `.app` in the executable path** — `proc_pidpath`, cut at the first
   `*.app/` component (`…/Google Chrome.app/…/Google Chrome Helper (Renderer).app/…`
   → `Google Chrome.app`).
3. **Parent chain** — walk `ppid` up to `launchd`.

**Exception — terminals and IDEs.** If the responsible app is a terminal or IDE
(Terminal, iTerm, VS Code, …) or the process's `proc_pidpath` lies outside that
app's bundle, the process is listed as its **own row**, named after its executable
(`node`, `cargo`, `ffmpeg`). "Quit" on that row targets that pid (SIGTERM, then a
confirmed SIGKILL) — never the host app. Covered by tests in SPEC-0014.

Names and icons: `NSRunningApplication::runningApplicationWithProcessIdentifier` →
`localizedName`, `bundleIdentifier`, `icon`. Without a running instance:
`NSWorkspace::iconForFile(bundle_path)`. Icons are converted to PNG (via
`NSBitmapImageRep`), base64-encoded, and **cached by bundle id**. AppKit calls run on
the main thread (`run_on_main_thread`).

## Disk

| Value | Source |
| --- | --- |
| Capacity | `NSURLVolumeTotalCapacityKey` on `/` |
| **Available** (Finder's number, includes purgeable) | `NSURLVolumeAvailableCapacityForImportantUsageKey` (`sysinfo` `Disk::available_space()` already uses it) |
| Real free | `statfs("/System/Volumes/Data")` → `f_bavail × f_bsize` |
| Purgeable (approx.) | available − real free (labelled "about") |

## Thermal, power, uptime, frontmost app

- `NSProcessInfo::processInfo().thermalState()` + `NSProcessInfoThermalStateDidChangeNotification`.
- `isLowPowerModeEnabled()` + `NSProcessInfoPowerStateDidChangeNotification`.
- Uptime: `sysctl kern.boottime`.
- Frontmost app (runaway rule): `NSWorkspace::sharedWorkspace().frontmostApplication()`.
- Sleep/wake: `NSWorkspace` `willSleep` / `didWake` notifications.

## Quitting apps

- Graceful: `NSRunningApplication::terminate()` (app may ask to save).
- Force: `forceTerminate()` only after a confirmation and only if the app is still
  running ~5 s after `terminate()`. There is no public "Not Responding" API, so we
  do not claim to detect it.
- Non-GUI user processes: `kill(pid, SIGTERM)`, then `SIGKILL` after confirmation.
- Only same-user processes. Deny-list: Finder, Dock, WindowServer, loginwindow,
  SystemUIServer, Breathbar.

## Out of scope for v1

GPU utilization (IOKit `IOAccelerator` "Device Utilization %" — possible later),
temperatures/fans (need private SMC APIs or root), network, disk I/O, battery health,
login/background items (need root).
