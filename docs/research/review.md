# Skeptical review of the research

> Research snapshot from 2026-12-19 used to write the product and architecture docs. An independent review that verified and corrected the other research notes; its corrections are reflected in the ADRs. It is kept for traceability and is **not** maintained; the docs in `docs/product` and `docs/architecture` are the source of truth.

BREATHBAR: SKEPTICAL REVIEW OF THE THREE REPORTS (checked 2026-12-19 on macOS 27.0.1, Apple Silicon)

## Checked and correct
- **Crate versions:** these are the current latest on crates.io:
  - sysinfo 0.40.5, mach2 0.8.1, libproc 0.15.0, dispatch2 0.3.1, jwalk 0.9.0
  - starship-battery 0.12.0, tauri-plugin-notification 2.8.1, tauri-plugin-positioner 2.4.0
- **sysinfo 0.40.5 source:**
  - `rust-version = "1.95"`.
  - `System::new()`, `new_all()` and `new_with_specifics()` all return `Result<Self, Error>`.
  - `MINIMUM_CPU_UPDATE_INTERVAL` is 200 ms.
  - `used_memory` = (internal − purgeable + wire + compressor) × page.
  - `Process::memory()` is `pti_resident_size` (RSS).
  - Disks use `kCFURLVolumeAvailableCapacityForImportantUsageKey`.
- **sysctls, all readable without root:** `kern.memorystatus_vm_pressure_level` (1 here), `kern.memorystatus_level` (73 here), `vm.swapusage`, `hw.perflevel0.logicalcpu`, `hw.pagesize` = 16384.
- **Hover events:** tray-icon 0.28.0 emits `TrayIconEvent::Enter` and `Leave` on macOS through an NSTrackingArea. The rich hover card (UX v2) is therefore feasible.
- **Autostart:** `MacosLauncher` is only `LaunchAgent` (the default) or `AppleScript`.

## (a) Claims that are wrong, outdated or need fixing

1. **Versions are behind.** Pacebar's lock (tauri 2.11.2, tray-icon 0.23.1, autostart 2.5.1) is not what Breathbar should start on. Latest is:
   - tauri 2.13.1
   - tray-icon 0.28.0, which changed five minor versions. Re-check pacebar's 22 pt `with_inner_tray_icon` / `setSize` hack against it.
   - tauri-plugin-autostart 2.7.0
2. **Notifications (both reports are wrong).** tauri-plugin-notification 2.8.1 on macOS uses notify-rust 4.18 and then mac-notification-sys 0.6.16. Its `objc/notify.m` uses the deprecated **NSUserNotification** API (22 references) and has no UNUserNotificationCenter.
   - So "UNUserNotificationCenter respects Focus" does not apply to the plugin.
   - There is no proper authorization request, and no action buttons ("[Sair do Docker] [Ignorar hoje]").
   - Recommendation: v1 uses plain body-only notifications via the plugin. If actions are needed, write a small objc2 bridge (`objc2-user-notifications`, `UNUserNotificationCenter`). It only works in a signed bundle with a stable bundle id.
3. **Autostart via LaunchAgent is dated.** It writes a plist to `~/Library/LaunchAgents` with an absolute path. That breaks if the app is moved, and it shows as a generic "Background Items Added" entry.
   - Recommendation: `SMAppService.mainAppService().register()` via `objc2-service-management` (macOS 13+). This is the modern Login Items API, it shows under the app's name, and it is a few lines of Rust.
4. **Pacebar's keep-alive pattern is wrong for Breathbar.** Pacebar disables App Nap, WebKit inactive scheduling and `backgroundThrottling` only because its polling runs in JS.
   - Breathbar should sample in Rust, update the tray title and tooltip from Rust, and emit events only while the panel is visible.
   - Do NOT copy `app_nap.rs`, `webkit_config.rs` or `backgroundThrottling:"disabled"`. A health monitor that defeats App Nap will itself show up as a background energy user.
   - Rust timers on a std thread don't need that hack. Use `QOS_CLASS_UTILITY`.
5. **Root-owned processes are invisible.** `proc_pid_rusage`, `proc_pidinfo` and responsible-pid calls fail with EPERM for root and other-user processes. That includes **kernel_task and WindowServer** (`_windowserver`).
   - The UX ideas "kernel_task high CPU means throttling" and "WindowServer: too many windows" cannot be measured per process without privileges. sysinfo returns 0 or a stale value for them.
   - For the thermal signal, use `NSProcessInfo.thermalState`.
   - Compute the "System" bucket as total used minus the sum of visible apps (for both memory and CPU).
   - Unverified: whether `/usr/bin/top` sees root process stats unprivileged (Stats shells out to it). Test before relying on it.
6. **Storage metric: the two reports disagree.**
   - macos-apis says warn on statfs free; UX says warn on the important-usage figure.
   - Recommendation: base thresholds on `…ForImportantUsageKey`. It matches Finder and System Settings, and macOS purges snapshots and caches on demand, so statfs-based warnings would contradict what the user sees in Finder.
   - Use statfs free only as a hard floor (< 5 GB real free means critical: swap and updates fail).
   - "Purgeable = important − statfs free" is an approximation; label it "about".
7. **Force quit "only if not responding" has no public API.** Activity Monitor uses the private CGS `_CGSEventAppUnresponsive*`.
   - Recommendation: offer "Forçar saída" when `terminate()` hasn't taken effect after about 5 s. Don't promise "Not responding" detection.
8. **Smaller fixes:**
   - **UX "Downloads older than 90 days":** this needs the Downloads TCC prompt, plus a purpose string in Info.plist (`NSDownloadsFolderUsageDescription`).
   - **tauri-plugin-positioner:** redundant. Pacebar's `position_panel_at_tray_icon` already handles multiple monitors and scale factors.
   - **Docs wording:** an ad-hoc signature (`APPLE_SIGNING_IDENTITY "-"`) is not just "Gatekeeper warnings". On macOS 15+ the Control-click > Open bypass is gone. Users must go to System Settings > Privacy & Security > "Open Anyway" after the first launch fails, which is too hard for a non-expert audience.
   - **Context line:** "small Swift bits" in the project brief is wrong. Pacebar has no app Swift; all native code is Rust and objc2.
   - **FDA deep link:** `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles` still works on recent versions, but re-test it on 26 and 27 because the anchors have changed before.
   - **Not checked (taken from the report):** the dispatch2 memorypressure source API and `tmutil thinlocalsnapshots` without admin. Polling the sysctl every 5 s is simpler; prefer it for v1.

## (b) Key risks and open decisions

1. **Sandbox: none.** Distribute outside the Mac App Store, Developer ID-signed, hardened runtime, notarized. A sandbox blocks cross-process inspection, storage scanning, quitting other apps and the private responsibility SPI. MAS distribution is effectively ruled out because of that SPI.
2. **Signing and notarization: mandatory, not optional.** Three reasons:
   - **TCC grants are tied to the code signature.** An ad-hoc signed app's designated requirement is its cdhash, so the **Full Disk Access grant is lost on every update**. A stable Developer ID signature fixes this.
   - **Homebrew 5.0** (Nov 2025) removed `--no-quarantine` and requires casks to be signed and notarized. Failing casks were scheduled for removal by Sept 2026. I could not confirm that the removal actually happened, so check homebrew-cask.
   - **The macOS 15+ Gatekeeper flow** described above.

   Cost: $99/yr Apple Developer Program. In CI, use tauri-action with the `APPLE_API_KEY`, `APPLE_API_ISSUER` and `APPLE_API_KEY_PATH` trio. App Store Connect API keys are preferable to app-specific passwords.
3. **Distribution:** a GitHub Releases DMG plus a tauri updater `latest.json` (minisign), and a Homebrew cask once the app is notarized. Build aarch64 only. Optionally add x86_64 later; Intel needs a separate `host_processor_info` path and has no perflevels.
4. **Full Disk Access: optional and progressive.**
   - The core value (memory, CPU, disk free) works without it.
   - Ask for it only from the storage section: "N GB em lugares que não consigo ver".
   - Detect it by trying to open a TCC-protected path (for example `~/Library/Safari`).
   - Under `tauri dev`, TCC attributes access to the terminal, so test FDA only with signed builds (pacebar's `dev-sign-run.sh` helps).
5. **Private API** (`responsibility_get_pid_responsible_for_pid`): accept it. Resolve it with `dlsym`, and fall back to the outermost `.app` path, then the ppid walk.
6. **Breathbar's own footprint (credibility risk).** WKWebView adds a WebContent process (tens of MB). Breathbar will see it in its own lists, attributed to itself through the responsible pid.
   - Measure Breathbar's own footprint and show it honestly.
   - Consider destroying the webview, or at least letting it throttle, while the panel is hidden.
   - Sampling: system-wide stats every 5 s; the process walk only while the panel is open, or every 30 s; coalesce timers.
7. **Telemetry:** none. Drop Aptabase and the local HTTP server, and set a strict CSP (pacebar has `csp: null`).
8. **Dependency pinning:** tauri-nspanel is a git branch dependency (v2.1). Pin it with `rev =` and watch its compatibility with tauri 2.13 and tray-icon 0.28.
9. **Placement under the notch and menu-bar hiding.** On notched MacBooks, status items can be hidden behind the notch. On macOS 26+, users can hide menu-bar items in System Settings.
   - Keep the title short, or icon only by default.
   - Provide a fallback: open the panel on relaunch (`RunEvent::Reopen`) or via a global shortcut.
   - Test on macOS 26 and 27: Liquid Glass and transparent menu bar affect contrast for coloured, non-template icons.
10. **Destructive actions** (Trash, DerivedData, simctl): v1 should only show items in Finder and deep-link to System Settings > Storage. Add cleanup later, always via `trashItemAtURL` and with confirmation.

## (c) Missing from the reports
- **GPU:** total GPU utilisation is available from IOKit `IOAccelerator` `PerformanceStatistics` ("Device Utilization %"), unprivileged. There is no public per-process GPU API. Optional for v1.
- **Uptime:** `kern.boottime`, as a "restart may help" reason after many days. Many app or WindowServer leaks are fixed by a restart, which is honest advice.
- **Login and background items** as a slowness cause: not readable without root (`sfltool dumpbtm` needs root). Skip it and link to System Settings > General > Login Items.
- **Disk I/O pressure** (sysinfo already collects it via `proc_pid_rusage` v2) and **network:** not needed for v1, but explicitly descope them.
- **Scanning hazards:**
  - Don't descend into `~/Library/CloudStorage` (File Provider) or `~/Library/Mobile Documents`. Listing them can trigger on-demand materialisation; evicted ("dataless") files report allocated size 0.
  - Skip network, external and Time Machine volumes.
  - Expect TCC prompts for Desktop, Documents, iCloud Drive and removable volumes the moment you scan `~`. Exclude those folders until the user opts in.
- **Swap location** (`/System/Volumes/VM`) is part of "System Data". Most of "System Data" can't be explained. Say so instead of guessing.
- **Event-driven refresh:** `NSWorkspace` `didWake` and screens-sleep notifications, plus `NSProcessInfoThermalStateDidChangeNotification` / `NSProcessInfoPowerStateDidChangeNotification` for Low Power Mode. Also `NSWorkspace.frontmostApplication`, which the runaway-app rule needs for "not frontmost".
- **CI:** pacebar's CI doesn't build Rust. Add a macos-latest job with `cargo fmt`, `cargo clippy` and `cargo test`. Design the metrics code as pure functions (heuristics, hysteresis, formatting) over injected samples so it's unit-testable without a Mac. Note that sysinfo's MSRV is 1.95, so pin `rust-toolchain.toml`.
- **i18n source of truth:** the tray and notification strings come from Rust, so keep one JSON catalog that both Rust and React load.

Sources:
- [Homebrew Acceptable Casks](https://docs.brew.sh/Acceptable-Casks)
- [What Homebrew 5.0.0 means (Workbrew)](https://workbrew.com/blog/what-homebrew-5-0-0-means-for-your-mac-fleet)
- Crate sources downloaded from crates.io into (local scratch copy) and (local scratch copy) (sysinfo 0.40.5, tauri-plugin-autostart 2.7.0, tauri-plugin-notification 2.8.1, mac-notification-sys 0.6.16, tray-icon 0.28.0).
