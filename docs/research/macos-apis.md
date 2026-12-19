# macOS metrics APIs from Rust

> Research snapshot from 2026-12-19 used to write the product and architecture docs. How to collect each metric without root. It is kept for traceability and is **not** maintained; the docs in `docs/product` and `docs/architecture` are the source of truth.

Breathbar metrics research for macOS 14+ on Apple Silicon, collected from Rust without root.

How I checked: I read pacebar's src-tauri/Cargo.toml. I read the source of sysinfo 0.40.5, libc 0.2.191, objc2-foundation/objc2-app-kit 0.3.2, dispatch2 0.3.1 and mach2 0.8.1. I also ran sysctl, vm_stat and a responsible-pid test on this M5 Mac. Points I could not check are marked "unverified".

## 0. Stack and crates
pacebar (package name still "openusage") already uses these:
- tauri 2 with features macos-private-api, tray-icon, image-png
- tauri-nspanel (git, branch v2.1)
- objc2 0.6, block2 0.6
- objc2-foundation 0.3 and objc2-app-kit 0.3. app-kit already has the NSRunningApplication, NSWorkspace and NSImage features.
- core-foundation 0.10, libc 0.2, tokio, tauri-plugin-store, tauri-plugin-autostart, tauri-plugin-updater, tauri-plugin-log
- edition 2024

Crates to add (latest versions on crates.io today):
- **sysinfo 0.40.5**
  - Its MSRV is 1.95.
  - `System::new_all()` now returns a `Result`, which is a breaking change.
- **mach2 0.8.1**: `host_statistics64`, `host_processor_info`, `vm_statistics64`. libc 0.2.191 also has `HOST_VM_INFO64`, `proc_pid_rusage`, `rusage_info_v4` and `proc_pidpath`.
- **libproc 0.15.0**: optional; libc covers it.
- **dispatch2 0.3.1**: `DispatchSource` and the memorypressure source type.
- **objc2-foundation 0.3.2** with features NSURL, NSProcessInfo, NSNotification, NSFileManager, NSValue (NSNumber).
- **jwalk 0.9.0**: parallel directory walk.
- **starship-battery 0.12.0**: optional battery.
- **tauri-plugin-notification 2.8.1**
- **tauri-plugin-positioner 2.4.0**: optional, to place the panel under the tray icon.

**Sandbox recommendation:** ship it **outside the App Sandbox** as a Developer ID-signed, notarized, hardened-runtime app, as pacebar, Stats and iStat Menus do.
- In the sandbox, the app cannot read sizes of folders outside its own container unless the user picks each folder (security-scoped bookmarks).
- Inspecting other processes is restricted in the sandbox (unverified for each call).
- Running `tmutil` and similar helpers is impractical.
- Everything below works non-sandboxed **without root**. The one limit: per-process details of root or other users' processes fail with EPERM and should go into one "System" bucket.

## 1. CPU
- **Total CPU** (cheap, no process walk): call `host_processor_info(mach_host_self(), PROCESSOR_CPU_LOAD_INFO, ...)` from mach2.
  - It returns ticks per core (user/system/idle/nice). Take the difference between two samples. Free the returned array with `vm_deallocate`.
  - Alternative: `sysinfo` `refresh_cpu_usage()` then `global_cpu_usage()`. Samples must be at least `MINIMUM_CPU_UPDATE_INTERVAL` (200 ms on Apple) apart; the first reading is junk.
  - Performance and efficiency core counts: sysctl `hw.perflevel0.logicalcpu` (P) and `hw.perflevel1.logicalcpu` (E).
- **Per-process CPU**: use `sysinfo` `refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cpu().with_memory())`, then `p.cpu_usage()`.
  - Like Activity Monitor, 100% means one full core. For non-experts, divide by the logical CPU count to show "% of the whole Mac".
- **DIY alternative**: `proc_listallpids` + `proc_pid_rusage(pid, RUSAGE_INFO_V4)` and take the difference of `ri_user_time + ri_system_time`.
  - **Gotcha:** on Apple Silicon these times are in mach absolute-time units, not ns. Multiply by `mach_timebase_info` numer/denom (125/3 on Apple Silicon). sysinfo already does this.

## 2. System memory
**Breakdown** with `host_statistics64(HOST_VM_INFO64)` from mach2 (`vm_statistics64`). Page size is 16 KiB on Apple Silicon (`vm_kernel_page_size` / `sysctl hw.pagesize`). These are the community-reverse-engineered Activity Monitor formulas:
- App Memory = (internal_page_count − purgeable_count) × page
- Wired = wire_count × page
- Compressed = compressor_page_count × page (memory occupied by the compressor)
- Memory Used = App + Wired + Compressed. **sysinfo's `used_memory()` uses exactly this formula** (src/unix/apple/system.rs).
- Cached Files = (external_page_count + purgeable_count) × page
- Total = sysctl `hw.memsize`

**Swap:** sysctl `vm.swapusage` (struct `xsw_usage` {xsu_total, xsu_avail, xsu_used}) via `libc::sysctlbyname`, or sysinfo `used_swap()`. Also watch `swapouts` and `compressions` rates: rising swapouts mean real lag.

**Memory pressure (the key "is my Mac struggling" signal):**
- `sysctlbyname("kern.memorystatus_vm_pressure_level")` returns an int: 1 = normal, 2 = warn, 4 = critical (same values as `DISPATCH_MEMORYPRESSURE_NORMAL/WARN/CRITICAL`). It reads 1 on this Mac now. No root needed.
- `kern.memorystatus_level` is the "System-wide memory free percentage" that `memory_pressure -Q` prints (75 here). Use `100 − level` as a 0–100 pressure gauge.
- **Activity Monitor's pressure colour** is the kernel memorystatus pressure level: green = normal, yellow = warn, red = critical. The graph height tracks how much the kernel is relying on compression and swap, which is close to `100 − kern.memorystatus_level`.
  - Apple does not document this; it is the accepted interpretation and matches `memory_pressure`.
  - Rule for the UI: use the kernel level for colour, never "used/total". A Mac can be 95% "used" and still green, because cached files count as used.
- **Event-driven option:** `dispatch_source_create(DISPATCH_SOURCE_TYPE_MEMORYPRESSURE, 0, NORMAL|WARN|CRITICAL, queue)` through dispatch2 (`DispatchSource`, `_dispatch_source_type_memorypressure`).
  - The handler reads `dispatch_source_get_data`, so the app wakes on changes instead of polling.
  - Polling the sysctl every 5 s is also nearly free.

## 3. Per-process memory (RSS vs Activity Monitor's "Memory" column)
sysinfo's `Process::memory()` on macOS is `pti_resident_size` (RSS, from proc_pidinfo PROC_PIDTASKINFO). RSS differs from Activity Monitor because it:
- counts shared framework and dyld-cache pages in every process,
- excludes compressed and swapped pages,
- includes clean file-backed pages that can be reclaimed.

Activity Monitor's **Memory** column is `phys_footprint` (dirty + compressed + IOKit/GPU-accounted memory), which is what Xcode and jetsam use. Read it yourself:
```rust
let mut ri = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
let r = unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, ri.as_mut_ptr() as *mut _) };
if r == 0 { let ri = unsafe { ri.assume_init() };
  footprint = ri.ri_phys_footprint;               // AM "Memory"
  cpu_ns = (ri.ri_user_time + ri.ri_system_time) * numer / denom; // mach units on AS
  energy hint: ri.ri_billed_energy / ri.ri_interrupt_wkups / ri.ri_pkg_idle_wkups
}
```
Returns -1/EPERM for root or other users' processes; add those to "System".

Recommendation: let sysinfo do CPU and process enumeration, then make one `proc_pid_rusage` call per process for the footprint. It is one cheap syscall each, and sysinfo already makes a v2 call for disk I/O.

## 4. Grouping helpers into apps, names and icons
- **Responsible pid (best):**
  - `extern "C" { fn responsibility_get_pid_responsible_for_pid(pid: i32) -> i32; }` is a private SPI exported from libSystem. Activity Monitor and Stats use it.
  - Verified here: same-user XPC helpers map to their responsible process (e.g. SandboxHelper → avconferenced). Other users' pids return -1.
  - It is private API: fine outside the Mac App Store. Resolve it with `dlsym` so a missing symbol fails gracefully.
- **Fallback:** take `proc_pidpath(pid)` and cut the path at the **outermost** `*.app/` component. For example, `/Applications/Google Chrome.app/Contents/Frameworks/.../Google Chrome Helper (Renderer).app/...` becomes `Google Chrome.app`. Also walk ppid (sysinfo `parent()`) up to launchd as a last resort.
- **Names and icons:** objc2-app-kit `NSRunningApplication::runningApplicationWithProcessIdentifier(pid)`, then `localizedName()`, `bundleIdentifier()`, `bundleURL()`, `icon()`, `activationPolicy()` (Regular = visible app).
  - `NSWorkspace::sharedWorkspace().runningApplications()` lists the GUI apps.
  - For a bundle path without a running instance, use `NSWorkspace::iconForFile(path)`.
  - To send an icon to React, convert `NSImage` → `TIFFRepresentation` → `NSBitmapImageRep` → PNG (`representationUsingType:NSBitmapImageFileTypePNG`) → base64. Cache by bundle id.
  - These AppKit calls must run on the main thread (`MainThreadMarker`; Tauri `run_on_main_thread`).
- Show friendly names for system processes (kernel_task, WindowServer, mds_stores, backupd and similar) with a "macOS is doing X" explanation.

## 5. Disk free space
- `statfs("/System/Volumes/Data")`: `f_blocks*f_bsize` is total and `f_bavail*f_bsize` is free right now. Free **excludes** purgeable space. All APFS volumes in a container share free space.
- `NSURLVolumeAvailableCapacityForImportantUsageKey` (Int64) is what Finder and About This Mac show as "Available".
  - It **includes purgeable space**: iCloud-evictable files, caches, local Time Machine snapshots.
  - `...ForOpportunisticUsageKey` is the more conservative figure.
  - Also useful: `NSURLVolumeTotalCapacityKey`, `NSURLVolumeAvailableCapacityKey`.
- **sysinfo 0.40 `Disks::new_with_refreshed_list()` → `available_space()` already uses `kCFURLVolumeAvailableCapacityForImportantUsageKey`**, falling back to statfs. Purgeable = importantAvailable − statfs free.
- Warn using statfs free (real headroom), and show "+X GB macOS can free automatically".
- Warning thresholds: warn below 10% or 20 GB, critical below 5% or 10 GB. macOS itself degrades badly near 5–10 GB free: swap, updates and snapshots need room.
- objc2 snippet:
```rust
let url = NSURL::fileURLWithPath(ns_string!("/"));
let mut v: Option<Retained<AnyObject>> = None;
url.getResourceValue_forKey_error(&mut v, unsafe { NSURLVolumeAvailableCapacityForImportantUsageKey })?;
let bytes = v.and_then(|o| o.downcast::<NSNumber>().ok()).map(|n| n.longLongValue());
```

## 6. Finding what uses storage
**Sizing method:**
- Sum allocated size (`st_blocks*512`), not `st_size`. This matters for sparse files such as Docker.raw.
- Use `lstat` (don't follow symlinks), skip other devices (`st_dev`), and count each hard link once (dev+ino set).
- APFS clones are counted twice, the same as Finder.
- Fastest options: `getattrlistbulk` (one syscall per directory batch, ATTR_FILE_ALLOCSIZE) or jwalk 0.9 (rayon parallel). Run at background priority (`setpriority(PRIO_DARWIN_THREAD, 0, PRIO_DARWIN_BG)` or `pthread_set_qos_class_self_np(QOS_CLASS_UTILITY)`), cache results, and re-scan on demand or daily.

**Known heavy locations and how to clean them:**

| Location | How to clean |
|---|---|
| `~/Library/Caches` | safe-ish |
| `~/Library/Developer/Xcode/DerivedData` (18 GB on this Mac) | safe to delete |
| `~/Library/Developer/Xcode/Archives`, `~/Library/Developer/Xcode/iOS DeviceSupport` | |
| `~/Library/Developer/CoreSimulator/Devices` and `/Library/Developer/CoreSimulator/Volumes` (runtimes) | `xcrun simctl delete unavailable` |
| `node_modules` | bounded search under ~/ (skip ~/Library), depth limit |
| `~/Library/Containers/com.docker.docker/Data/vms/0/data/Docker.raw` | sparse; report allocated size |
| `~/Library/Application Support/MobileSync/Backup` (iOS backups) | |
| `~/Downloads` | |
| `~/.Trash` | |
| `~/Library/Mail` | |
| `~/Library/Messages/Attachments` | |
| Photos library | |
| `~/Movies` | |
| Homebrew `$(brew --cache)` | |
| `~/.npm`, `~/.cargo/registry`, `~/.gradle` | |
| `~/Library/Group Containers` | |

**Time Machine local snapshots:**
- `tmutil listlocalsnapshots /` works without root.
- `tmutil thinlocalsnapshots / <bytes> 4` asks macOS to free space. Whether it or `deletelocalsnapshots` needs admin varies by version (unverified).
- Snapshot size is not exposed per snapshot. Infer it from the purgeable figure in section 5.

**Privacy (TCC) and Full Disk Access:**
- Without FDA, reads fail with EPERM: ~/.Trash, Mail, Messages, MobileSync backups, Safari, and other apps' `~/Library/Containers` and Group Containers (Sonoma added an "access data from other apps" prompt).
- Desktop, Documents and Downloads trigger separate prompts per folder, plus purpose strings `NSDesktopFolderUsageDescription` and similar in Info.plist.
- Plan: show "N GB in places Breathbar can't see — grant Full Disk Access" and deep-link with `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles`.
- Detect FDA by trying to open `~/Library/Containers/com.apple.stocks` or `~/Library/Safari`. There is no API for it.
- Never auto-delete. Move to Trash with `NSFileManager trashItemAtURL`.

## 7. Thermal and throttling
- `NSProcessInfo::processInfo().thermalState()` returns Nominal, Fair, Serious or Critical (objc2-foundation, verified). Subscribe to `NSProcessInfoThermalStateDidChangeNotification`.
- `isLowPowerModeEnabled()` reports Low Power Mode, which caps performance.
- Serious or Critical means the Mac is being throttled now: show "Your Mac is hot and slowing itself down."
- `pmset -g therm` usually records nothing on Apple Silicon. Real frequency and temperature need `powermetrics` (root) or private IOHID/SMC sensor APIs; skip them for v1.

## 8. Battery (optional)
- starship-battery 0.12 (IOKit AppleSmartBattery): percentage, state, time to empty, cycle count, health.
- Alternative: `IOPSCopyPowerSourcesInfo` via objc2-io-kit or core-foundation.
- Being on battery plus Low Power Mode is a good "why is it slow" hint.

## 9. Polling cost and intervals
| What | Cost | Interval |
|---|---|---|
| Pressure, VM stats, swap, total CPU (sysctl / host_* calls) | microseconds | every 2–5 s; better, a dispatch pressure source plus a 5 s timer |
| Full process refresh | 600–900 processes on a typical Mac; roughly 5–20 ms CPU (estimate) | every 3–5 s only while the panel is open; every 15–30 s in the background, or only when pressure or CPU is high |
| statfs | cheap | 60 s |
| Important-usage key | a few ms, may touch purgeable accounting | 5 min, plus on wake |
| Directory scans | heavy | on demand or daily, background QoS |

- For the process refresh, use `ProcessRefreshKind::nothing().with_cpu().with_memory()`. Never use `everything()`: cmd, environ, cwd and exe (KERN_PROCARGS2) are expensive.
- Keep one long-lived `System` (diffs need history) and pass `remove_dead_processes = true`.
- Pause or slow the timers on sleep and screen lock (`NSWorkspace` `willSleep` / `didWake`).
- Avoid waking the WebView: push updates through Tauri events only when values change, and update the tray title/tooltip from Rust.

## 10. Quitting apps
- Normal quit: `NSRunningApplication::terminate()` sends a Quit Apple Event, so the app can ask to save. No Automation/TCC prompt in practice (outside the sandbox; not separately verified).
- Force quit: `forceTerminate()` (SIGKILL) only after confirmation, and only if `terminate` did not work within about 5 s or the app is not responding.
- Both return bool and only work on the same user's apps. Root or other users' processes are not possible without privileges.
- Background (non-GUI) user processes: `libc::kill(pid, SIGTERM)`, then SIGKILL after confirmation.
- Never kill individual helpers; quit the parent app. Keep a denylist: Finder, Dock, WindowServer, loginwindow, SystemUIServer, kernel_task, Breathbar itself.
- In the sandbox, terminating other apps needs Apple-event entitlements and is unreliable: another reason not to sandbox.

## 11. Notifications
- tauri-plugin-notification 2.8.1: on Rust, `app.notification().builder().title(..).body(..).show()`; on JS, `sendNotification` from `@tauri-apps/plugin-notification`. Add the capability `notification:default`.
- On macOS it goes through notify-rust / mac-notification-sys and needs a bundled, signed app with a bundle identifier. Under `tauri dev` notifications may show as Terminal or not at all. Desktop action buttons are limited.
- Debounce: notify once per state transition (pressure to critical sustained over 60 s, disk below threshold, thermal Serious), with a cooldown such as 6–24 h. Remember the last state in tauri-plugin-store.

The sysinfo, libc and objc2 claims above come from reading the crate source in (local scratch copy) (sysinfo src/unix/apple/system.rs, macos/process.rs, disk.rs).
