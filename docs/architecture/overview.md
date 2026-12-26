# Architecture overview

Breathbar is a Tauri 2 app. **Rust owns everything that runs all the time**
(sampling, health engine, menu bar item, notifications). **React only renders the
panel and settings while they are visible.** This split is the main difference from
Pacebar, whose polling lives in JavaScript (see
[ADR-0003](decisions/0003-rust-owns-sampling.md)).

## Stack

| Layer | Choice | Notes |
| --- | --- | --- |
| Shell | Tauri 2.13 (`tray-icon`, `image-png`; `macos-private-api` comes with tauri-nspanel) | Tauri 3 is alpha; stay on 2.x |
| Panel window | `tauri-nspanel` 2.1.x from crates.io | Non-activating NSPanel, like Pacebar |
| Native APIs | `objc2`, `objc2-foundation`, `objc2-app-kit`, `objc2-core-graphics`, `objc2-service-management`, `libc`, `mach2` | No Swift |
| Metrics | `sysinfo` (process list, per-process CPU time) + direct `sysctl` / `host_statistics64` / `proc_pid_rusage` | see [metrics collection](metrics-collection.md) |
| Storage scan | `getattrlistbulk`, background QoS ([SPEC-0018](../specs/SPEC-0018-category-scanner.md) §3.2) | see [storage scanning](storage-scanning.md) |
| Plugins | `tauri-plugin-log`, `-notification`, `-updater` | No `-process`: the updater relaunches with `AppHandle::request_restart` (SPEC-0022 §3.1-6). `-updater` is registered only when the build has a minisign pubkey and runs from a bundle (SPEC-0022 §3.3); no WebView has an `updater:*` permission. Autostart via `SMAppService`, not the plugin. No `-opener`: System Settings and Activity Monitor open through `system_links.rs` (`NSWorkspace`, a closed list of targets, SPEC-0012). No `-store`: settings are a typed `settings.json` written atomically with `std::fs` (SPEC-0013 §3.2), like the disk history (SPEC-0008), the scan cache (SPEC-0018) and the notification state (SPEC-0015, notify-state.json); all four use `atomic_file.rs` |
| Frontend | React 19, TypeScript (strict), Tailwind CSS 4, Zustand 5, Base UI / shadcn-style components, lucide icons | |
| Tooling | Bun, Vite, Vitest + Testing Library, `cargo fmt` / `clippy` / `test` | `rust-toolchain.toml` pinned (sysinfo MSRV 1.95) |

## Repository layout

```text
breathbar/
├── src/                      # React (panel + settings windows)
│   ├── main.tsx              # picks root component by window label
│   ├── app/                  # panel shell, footer (footer-links.tsx); sections/<section>/
│   │                         #   (SPEC-0009), e.g. sections/top-apps/ (SPEC-0011),
│   │                         #   sections/storage/ (SPEC-0012; category list and scan
│   │                         #   line, SPEC-0020)
│   ├── root.tsx              # pickRoot(label) + Root (LocaleProvider fed by the settings store)
│   ├── settings-window/      # Settings window (SPEC-0013)
│   ├── components/ui/        # small design-system primitives
│   ├── hooks/                # one hook per domain (use-panel, use-panel-feed, use-login-item, ...)
│   ├── lib/                  # pure logic: formatting, i18n, ipc types
│   ├── stores/               # zustand stores (panel, settings, app icons, quit, update)
│   ├── styles/               # tokens.css (every colour token), panel.css, section CSS
│   ├── dev/                  # browser preview (dev server only, never bundled)
│   └── test/                 # setup.ts, fixtures/*.json (shared with Rust tests)
├── src-tauri/
│   ├── src/
│   │   ├── main.rs           # calls breathbar_lib::run()
│   │   ├── lib.rs            # setup, plugin registration, command handler
│   │   ├── panel.rs          # NSPanel creation, show/hide/toggle (adapted from Pacebar)
│   │   ├── panel_state.rs    # why the panel hides, open/closed state (shared with other systems, SPEC-0030)
│   │   ├── panel_geometry.rs # pure positioning maths (unit-tested)
│   │   ├── panel_dto.rs      # PanelSnapshot envelope + panel_dto/{health,apps,storage,storage_scan,usage}.rs
│   │   │                     #   (pure; apps.rs: top-apps rows, orders, processes, SPEC-0011;
│   │   │                     #   usage.rs: the cards' "used / total", levels (SPEC-0025) and reasons (SPEC-0029))
│   │   ├── icons/            # app icons for the panel: get_app_icons, cache, AppKit render (SPEC-0011);
│   │   │                     #   names live in processes/
│   │   ├── panel_feed.rs     # health:update while open, get_snapshot, debug fixture mode
│   │   ├── system_links.rs   # open_system_settings { pane } / open_activity_monitor (NSWorkspace, SPEC-0012),
│   │   │                     #   open_project_page (SPEC-0016)
│   │   ├── tray/             # status item: icon, title, tooltip, a11y label (SPEC-0006/0013);
│   │   │                     #   view.rs (pure TrayView), metric.rs (modes C/D titles, SPEC-0017),
│   │   │                     #   palette.rs (glyph and title colours), title_style.rs (AppKit font
│   │   │                     #   and coloured title), native.rs (the other AppKit calls),
│   │   │                     #   state.rs, glyph.rs, publisher.rs
│   │   ├── dock.rs           # activation policy switching for the settings window (SPEC-0013; onboarding removed in SPEC-0026)
│   │   ├── app_windows.rs    # what a normal window needs (only Settings since SPEC-0026): Dock policy, Reopen, ready fallback (SPEC-0016)
│   │   ├── login_item/       # launch at login: SMAppService status/register/unregister, debug fake (SPEC-0016)
│   │   ├── settings/         # Settings model, settings.json file, apply chain (SPEC-0013)
│   │   ├── settings_window.rs # the `settings` window: open, ready, close, sizes (SPEC-0013)
│   │   ├── atomic_file.rs    # write_atomic: tmp + sync_all + rename (settings, disk history,
│   │   │                     #   scan cache, notification state)
│   │   ├── state.rs          # AppState: latest sample, processes, health report, storage scan, access state
│   │   ├── sampler/          # metric collectors (macOS-specific, thin)
│   │   │   ├── mod.rs        # Sample struct, messages, spawn
│   │   │   ├── schedule.rs   # the scheduler (pure)
│   │   │   ├── worker.rs     # the sampler thread: loop, jobs, errors
│   │   │   ├── observers.rs  # sleep/wake, thermal and power notifications
│   │   │   ├── maths.rs      # CPU tick and swap-out maths (pure)
│   │   │   ├── memory.rs     # pressure, vm stats, swap
│   │   │   ├── cpu.rs
│   │   │   ├── disk.rs
│   │   │   ├── frontmost.rs  # frontmost apps: NSWorkspaceDidActivateApplication
│   │   │   │                 #   observer + frontmostApplication seed (SPEC-0007)
│   │   │   ├── front_tracker.rs # the list of pids in front (no AppKit)
│   │   │   ├── system.rs     # thermal, low power, uptime
│   │   │   └── system_types.rs # SystemRead, now_unix
│   │   ├── processes/        # process snapshot (SPEC-0005): sysinfo + phys_footprint,
│   │   │                     #   app grouping (pure aggregate.rs: sums and order;
│   │   │                     #   group.rs/paths.rs/hosts.rs: which app a process belongs to),
│   │   │                     #   Info.plist names (bundle.rs), FFI (ffi.rs)
│   │   ├── health/           # PURE (no objc2/libc/tauri/fs/clock, SPEC-0007 AC-19):
│   │   │                     #   engine, windows, rules, causes, ranking, forced,
│   │   │                     #   thresholds; forecast/ = SPEC-0008 history + trend
│   │   ├── forecast_io.rs    # the forecast's impure side: localtime_r, history file
│   │   ├── notify/           # notifications (SPEC-0015): policy, ledger, text,
│   │   │                     #   focus (pure); store (notify-state.json), deliver
│   │   │                     #   (tauri-plugin-notification, dry run in debug)
│   │   ├── storage_scan/     # category scanner (SPEC-0018, M5)
│   │   ├── privacy.rs        # Full Disk Access and path gate (SPEC-0019): privacy/{fda,gate,hooks,nofollow}.rs
│   │   │                     #   (FDA probe, the gate every scan path passes, Downloads opt-in and relaunch hooks)
│   │   ├── storage_actions/  # reveal_in_finder { category } (pure reveal plan) and rescan_storage (SPEC-0020)
│   │   ├── quit/             # quit/force quit (SPEC-0014, M4): deny-list, planner and
│   │   │                     #   state machine (pure), tracker, OS layer (os_types.rs:
│   │   │                     #   its traits; os.rs: the only
│   │   │                     #   proc_pidinfo/kill/NSRunningApplication caller)
│   │   ├── updater/          # in-app updater (SPEC-0022, M6): availability (env.rs),
│   │   │                     #   schedule + state machine (pure), plugin source, thread
│   │   ├── i18n/             # loads ../locales/*.json; format.rs (bytes, percent), names.rs
│   │   └── commands.rs       # most #[tauri::command]s; the rest live in their feature module (see IPC)
│   ├── capabilities/{main,settings}.json
│   └── tauri.conf.json
├── locales/                  # pt-BR.json, en.json (shared by Rust and React)
├── site/                     # the website (SPEC-0028): own Vite root, reuses src/ for the live demo
├── scripts/                  # checks, install.sh, signing, local e2e; release/ = release steps (SPEC-0021)
├── packaging/                # public signing certificate, release-notes text, Homebrew cask template
├── docs/                     # this documentation
└── .github/workflows/        # ci.yml, release.yml, signing-check.yml (SPEC-0024), site.yml (SPEC-0028)
```

## Windows and Linux

The code above is that of macOS, and its files keep their names. Where another system
needs its own code, `#[cfg_attr(target_os = "…", path = "…")]` on the `mod` line picks a
sibling file with the same public items, or a `cfg` at the caller leaves a call out
(SPEC-0030 §3.3). Many siblings are still stubs: they answer "unknown", "not supported" or
an empty list, never an invented value, and say in a comment which spec fills them.

| Area | macOS only | Windows and Linux | Spec |
| --- | --- | --- | --- |
| Memory, processor, disk, power, clocks | `sampler/{memory,cpu,disk,qos,system,frontmost,observers}.rs`, `sysctl.rs` | `sampler/{memory,cpu,volume,qos,system,frontmost}_{windows,linux}.rs`, `collect_error.rs`; pure: `rules_{windows,linux}.rs`, `meters.rs` | 0031 |
| Local date | `localtime_r` in `forecast_io.rs`, on Linux too | `local_day_windows.rs` | 0031 |
| Known temporary causes | the table in `health/causes.rs` | `health/causes_{windows,linux}.rs` | 0031 |
| Programs and their names | `processes/{sampler,ffi,bundle,group}.rs`, the list in `hosts.rs` | `processes/{sampler,hosts}_{windows,linux}.rs`, `ffi_windows.rs`; pure: `classify_{windows,linux}.rs`, `nt_windows.rs`, `procfs_linux.rs`, `desktop_linux.rs`, `place.rs` | 0032 |
| Closing a program | `quit/os.rs`, the list in `deny.rs` | `quit/{os,deny}_{windows,linux}.rs` | 0032 |
| Icons of programs | `icons/render.rs` | `icons/render_{windows,linux}.rs` | 0032 |
| Windows on the screen | – | `top_windows.rs`, `x11.rs` | 0030, 0032 |
| Panel | `panel.rs`, the position below the menu bar in `panel_geometry.rs` | `panel_window.rs`; pure: `panel_click.rs`, `panel_geometry_desktop.rs` | 0033 |
| Icon near the clock | `tray/{native,title_style}.rs` | `tray/native_{windows,linux}.rs`, `menu.rs`, `host_linux.rs`; pure: `host.rs`, `tooltip.rs`, `pixels.rs` | 0033 |
| Start of the app | Dock and Reopen (`dock.rs`) | `dock_none.rs`, `start.rs`, `session_linux.rs`; one Breathbar at a time | 0033 |
| Storage scan | `storage_scan/parse.rs`, the readers in `walk.rs` and the table in `catalog.rs` | `storage_scan/{reader,os,catalog}_{windows,linux}.rs`, `parse_windows.rs` | 0034 |
| What may be read | `privacy/{fda,gate,nofollow}.rs` | `privacy/{fda,gate}_other.rs`, `bases.rs`, `nofollow_{windows,linux}.rs` | 0034 |
| Opening other programs | `NSWorkspace` in `system_links.rs` and `storage_actions/` | `links_{windows,linux}.rs`, `links_rules.rs` | 0034 |
| Launch at login | `SmAppService` in `login_item/service.rs` | `login_item/service_{windows,linux}.rs`; pure: `run_key.rs`, `autostart.rs` | 0035 |
| Language of the system | `i18n/mod.rs` | `i18n/languages_{windows,linux}.rs` | 0030 |

- Texts: the objects `windows` and `linux` of `locales/*.json` replace single texts. Rust
  chooses by `cfg`, React by `src/lib/os.ts`.
- Configuration: `tauri.windows.conf.json` and `tauri.linux.conf.json` are merged over the
  base file, each only on its system.
- The files of the app that describe one computer (disk history, scan cache, notification
  state) are in `local_state_dir`; on Windows the settings are in the folder that follows
  the user.
- Checks: the CI jobs `Windows` and `Linux`; from a Mac, `scripts/check-other-systems.sh`.

## Data flow

```mermaid
flowchart LR
    subgraph Rust core
        S[Sampler thread<br/>utility QoS] -->|Sample| H[Health engine<br/>pure]
        H -->|HealthReport| T[Tray: icon, title,<br/>tooltip, a11y]
        H -->|events| N[Notification policy]
        H -->|HealthReport| C[(Latest state<br/>Mutex)]
        P[Process snapshot<br/>top apps] --> C
    end
    subgraph WebView - only while visible
        UI[React panel]
    end
    C -->|"get_snapshot (command)"| UI
    C -->|"health:update (event, panel open only)"| UI
    UI -->|"quit_app, open_settings, ..."| A[Commands]
```

1. A **sampler thread** wakes on a schedule, collects a `Sample`, and calls the
   `TrayPublisher`, which owns the **health engine** and SPEC-0008's disk
   forecaster. Each tick runs **observe → save → step → render**: the forecaster
   records the daily disk point (saved to `disk-history.json` through
   `forecast_io.rs` when it changed), then `HealthEngine::step` runs, then the tray
   renders (SPEC-0007 §3.10).
2. The engine returns a `HealthReport { verdict, since, dims, reasons,
   cpu_hot_apps, forecast, runaways, leading }` (dimensions carry `clearing`,
   SPEC-0015 §3.2; `leading` is each card's own reason, SPEC-0029 §3.4), stored in
   `AppState.health`.
3. Rust updates the **tray** only when the rendered output changed (dedupe).
4. The **notification policy** (pure, `notify::policy`) reads the engine's real
   report (never the forced one) and decides whether to notify; the publisher
   saves `notify-state.json` when it changed and posts through
   `tauri-plugin-notification` (SPEC-0015).
5. The latest report + top-apps snapshot live in a `Mutex<AppState>`.
6. Rust creates, positions, shows and hides the panel itself and tracks whether it
   is visible ([SPEC-0002](../specs/SPEC-0002-menu-bar-and-panel.md)). On
   `panel:will-show`, React calls `get_snapshot`; Rust emits `health:update` (a
   `PanelSnapshot`) **only while the panel is visible**
   ([SPEC-0009](../specs/SPEC-0009-panel-shell-and-tokens.md) §3.2).

## Sampling schedule

| What | Panel closed | Panel open |
| --- | --- | --- |
| Memory pressure, VM stats, swap, total CPU, thermal | every 5 s | every 2 s |
| Process list (CPU + footprint, grouped per app) | every 30 s, or every 5 s while `elevate_processes` (level not OK because of memory, CPU or thermal; never for storage alone) | every 2 s |
| Disk free (`statfs`) | every 60 s | every 10 s |
| Disk "available" (important usage key) | every 5 min + on wake | on open |
| Storage category scan (M5) | daily, background QoS | on demand |

All slower jobs run on the fast tick's wake-ups: every period is a multiple of the
fast period, and after a transition each job is snapped back onto the fast grid
([SPEC-0004 §3.6](../specs/SPEC-0004-sampler-and-collectors.md#36-scheduler-samplerschedulers-pure) rule 3).

Timers pause on system sleep and resume on wake (`NSWorkspace` notifications).
Thermal and power state changes are event-driven (`NSProcessInfo` notifications).

## IPC

- Commands are `#[tauri::command]` in `commands.rs` or in the module that owns the
  feature (`system_links.rs`, `icons/`, `privacy/hooks.rs`, `storage_actions/`,
  `updater/`), all registered in one `generate_handler!` in `lib.rs`. Arguments
  from JS are **camelCase** (Tauri converts them).
- DTOs: `#[derive(Serialize)] #[serde(rename_all = "camelCase")]`, mirrored by
  TypeScript types in `src/lib/ipc.ts`.
- Events: `health:update`, `panel:will-show`, `panel:shown`, `panel:hidden`, `settings:changed` (payload `SettingsView`, to every WebView; SPEC-0013), `update:changed` (payload `UpdateStatus`, to every WebView; SPEC-0022), `login-item:changed` (payload the login state, `"on"`/`"off"`/`"needsApproval"`/`"unavailable"`, to every WebView; SPEC-0016).
- Capabilities: `capabilities/main.json` (window `main`), `capabilities/settings.json` (window `settings`) (the `onboarding` window and capability were removed in SPEC-0026); the panel cannot call `set_settings`. Every WebView capability grants `notification:allow-is-permission-granted` only (the plugin's injected script asks it at load); no WebView can post a notification (SPEC-0015 §3.10). Events are unchanged by SPEC-0015.

Command surface:

| Command | Purpose |
| --- | --- |
| `get_snapshot` | `PanelSnapshot \| null`: `{ seq, atUnix, health, apps, storage, usage }` (`storage.scan`: SPEC-0020's category list and scan state, no paths; `usage`: memory used and total, CPU %, and the held memory and CPU levels that colour them in the card headers, SPEC-0025, with each card's leading reason and its "easing" flag, SPEC-0029) from the shown (forced or real) report; `null` before the first report. Fetched on `panel:will-show`; `health:update` carries the same type — M3 (SPEC-0009) |
| `get_app_icons { keys }` | Icons of the panel's app rows as 40 px PNG `data:` URLs, rendered on the main thread from Rust's own snapshot (no path from JS), cached; ≤ 16 keys — M3 (SPEC-0011) |
| `hide_panel` | Hide the panel (Esc) — M0 |
| `set_panel_height { height }` | Panel height follows content; Rust clamps and keeps the top edge — M0 |
| `quit_breathbar` | Quit the app (Quit button, Cmd-Q) — M0 |
| `quit_app { key, force }` | Quit one app row: the WebView sends only the row key; Rust resolves the pids from its own snapshot and re-checks owner, start time and the deny-list. `terminate()` on the main thread for the app's own `NSRunningApplication` instances, `SIGTERM` per pid otherwise; `force` only after `stillRunning`/`failed`. Returns `"sent"`/`"gone"`, rejects with `"denied"`/`"unknownApp"`/`"notOwned"`/`"tooEarly"`/`"noApp"`/`"failed"`. On Windows and Linux the call also carries `seq`, the snapshot that was on screen, and acts on nothing without it (SPEC-0032 §3.9). Panel window only — M4 (SPEC-0014) |
| `reveal_in_finder { category }` | "Mostrar no Finder" on a storage row: a category id (closed enum), never a path. Rust takes that category's paths from the latest good scan (the allow-list), gates each with `privacy::gate` on a fresh `AccessContext` (FDA re-probed) before any `lstat`, keeps existing non-symlink paths under the home, and selects them (or opens dot-named folders) in at most 3 Finder windows on the main thread; then the panel hides (`Handoff`). Rejects with `"notScanned"`/`"gone"`/`"notOpened"`/`"mainThreadUnavailable"`; fixture mode is always `notScanned`. Panel window only — M5 (SPEC-0020) |
| `rescan_storage` | "Verificar de novo": SPEC-0018's `request_rescan(User)` (the configured scan, never a wider scope), returns `{ startedAtUnix, outcome: "started"\|"alreadyRunning"\|"tooSoon" }`; fixture mode answers `tooSoon` and sends nothing. Panel window only — M5 (SPEC-0020) |
| `open_system_settings { pane }` | `pane: "storage" \| "fullDiskAccess" \| "filesAndFolders"` (closed enum; the last two from SPEC-0019). Opens System Settings with `NSWorkspace` on the main thread; on success the panel hides (`HideReason::Handoff`); rejects with `"notOpened"` / `"mainThreadUnavailable"` — M3 (SPEC-0012) |
| `open_activity_monitor` | Launches or brings forward Activity Monitor (footer link); same behaviour — M3 (SPEC-0012) |
| `allow_downloads` | Turns on the Downloads opt-in (`scanDownloads`) through the settings apply chain and runs the one prompt-causing open of `~/Downloads`. Panel window only — M5 (SPEC-0019) |
| `relaunch_breathbar` | Relaunches Breathbar so a new Full Disk Access grant applies (FDA applies only after a relaunch). Panel window only — M5 (SPEC-0019) |
| `get_settings` | `SettingsView { settings: { language, textSize, displayMode, trayMetric, notificationsEnabled, mutedApps, scanDownloads, scanNodeModules, autoCheckUpdates }, locale, revision }`: the settings and the effective locale; the Settings window before its first render, the panel again on `panel:will-show` — M3 (SPEC-0013; replaces SPEC-0006's `get_locale`) |
| `set_settings { patch }` | Strict partial change (`SettingsPatch`), saved atomically, then tray, windows and `settings:changed`; rejects with `"save"`. Settings window only — M3 (SPEC-0013) |
| `set_app_muted { key, muted }` | Mutes or unmutes one app's notifications: the WebView sends only the row key; Rust takes the name from its own snapshot (muting a key not in it → `"unknown"`, 100 entries → `"full"`, save failure → `"save"`). Same apply chain as `set_settings`. Panel and Settings window — M4 (SPEC-0015) |
| `open_settings` / `close_settings` / `settings_ready` | Open (panel gear, Cmd-,), close (Cmd-W) and show-after-first-render of the `settings` window; the Dock icon follows it — M3 (SPEC-0013) |
| `get_login_item` / `set_login_item { enabled }` | `"on"`/`"off"`/`"needsApproval"`/`"unavailable"` read from `SMAppService.mainAppService` (macOS is the source of truth; nothing stored); set rejects with `"signature"`/`"failed"`/`"unavailable"`; event `login-item:changed`. Settings window — M4 (SPEC-0016) |
| `open_login_items_settings` | System Settings › Login Items (`SMAppService.openSystemSettingsLoginItems`), from the approval note's button — M4 (SPEC-0016) |
| `get_app_info` / `open_project_page` | The "Sobre" group: `{ version }`, and the repository page opened with `NSWorkspace` (constant URL in Rust). Settings window only — M4 (SPEC-0016) |
| `get_update_status` | `UpdateStatus` (`{ state: "unavailable", why }`, `idle { last }`, `checking`, `downloading { version }`, `ready { version, installError }`, `installing { version }`); panel on bootstrap and `panel:will-show`, Settings — M6 (SPEC-0022) |
| `check_for_updates` / `apply_update` | "Procurar agora" (Settings only) and "Reiniciar para atualizar" (panel and Settings; only in `ready`); both reject with `"notReady"` when there is nothing to do. The check, download, verification and install all run in Rust — M6 (SPEC-0022) |

## Threads and energy

- Sampler runs on a dedicated `std::thread` at `QOS_CLASS_UTILITY`; storage scans at
  `QOS_CLASS_BACKGROUND`.
- **No** App Nap disabling, **no** `backgroundThrottling: "disabled"`, **no** WebKit
  inactive-scheduling override (all three exist in Pacebar for its JS polling; we
  don't need them).
- App Nap may stretch the sampler's timers in a windowless accessory app. If
  measurements in M1 show ticks drifting far beyond schedule, use the narrowest
  `NSProcessInfo.beginActivity` option for the sampler only — never the blanket
  opt-out Pacebar uses. Document the result in the devlog.
- One long-lived `sysinfo::System`, refreshed with
  `ProcessRefreshKind::nothing().with_cpu()` — never `everything()`, and not
  `.with_memory()` (that is RSS; memory is `phys_footprint`, ADR-0004). CPU % is
  computed by Breathbar from `accumulated_cpu_time()` deltas (SPEC-0005 §3.3).

## Security and privacy

- Strict CSP with no remote origin. The updater's request is made by Rust
  (`tauri-plugin-updater`, SPEC-0022), so `connect-src` stays
  `ipc: http://ipc.localhost`; the only network call is a `GET` of GitHub's
  `releases/latest/download/latest.json` and the asset it names.
- No telemetry, no local HTTP server, no analytics plugin
  ([ADR-0005](decisions/0005-no-telemetry.md)).
- Capabilities file grants only what the windows use.
- Quit/force-quit and future cleanups require confirmation and a deny-list.

## Testing

| Layer | How |
| --- | --- |
| `health`, `notify` policy, formatting, forecast | Pure Rust unit tests with synthetic sample streams (`cargo test`), run in CI |
| Collectors | Thin wrappers; smoke tests that run on macOS CI (values are in plausible ranges) |
| React | Vitest + Testing Library, colocated `*.test.tsx`; Tauri API mocked |
| Manual | Accuracy checklist vs Activity Monitor and Finder (NFR-3) at M1, M3 and M5 |
