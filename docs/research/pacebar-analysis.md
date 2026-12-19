# Pacebar architecture analysis

> Research snapshot from 2026-12-19 used to write the product and architecture docs. Analysis of [ThizeTools/pacebar](https://github.com/ThizeTools/pacebar) (MIT), the reference project. It is kept for traceability and is **not** maintained; the docs in `docs/product` and `docs/architecture` are the source of truth.

Pacebar (ThizeTools/pacebar) architecture analysis. Repo: MIT, default branch main, last push 2026-12-09. Fork of robinebers/openusage. Sources: gh api contents/trees.

## 1. Folder layout
- `src/` React frontend
  - `main.tsx`: picks the root component from the window label (`settings` → `SettingsWindowApp`, otherwise `App`). Forwards console.error/warn to `@tauri-apps/plugin-log`.
  - `App.tsx`: composes the hooks.
  - `components/`: shadcn-style `ui/` on Base UI, plus `app/app-shell.tsx`, `app/app-content.tsx`, `settings/`, `widget-tab/`, `accounts/`.
  - `hooks/app/use-*.ts`: one hook per domain (panel, probe, tray-icon, settings-bootstrap, ...).
  - `lib/`: pure logic (`settings.ts`, `refresh-policy.ts`, `tray-tooltip.ts`, `menubar-widget-image.ts`, ...).
  - `stores/` (zustand), `pages/`, `settings-window/`, `test/setup.ts`.
  - Every file has a colocated `*.test.ts(x)`.
- `src-tauri/`
  - `src/main.rs` only calls `openusage_lib::run()`. All work is in `lib.rs`.
  - Modules: `panel.rs`, `tray.rs`, `macos_dock.rs`, `app_nap.rs`, `webkit_config.rs`, `settings_window.rs`, `widget.rs`, `log_path.rs`, `config.rs` (proxy), `bundle_rename.rs`, `taskbar/{mod,mac,dock,dock_owners,win,paint,backdrop}.rs`, `plugin_engine/` (rquickjs JS sandbox), `accounts/`, `local_http_api/`.
  - Also `capabilities/default.json`, `.cargo/config.toml`, `build.rs`.
- `plugins/<provider>/{plugin.js,plugin.json,icon.svg,plugin.test.js}`: domain-specific, not needed for Breathbar.
- `scripts/`: `release.mjs` (version bump), `build-release.*`, `install-mac-local.sh`, `dev-sign-run.sh`, `readme-shots/` (vite harness with Tauri API stubs for screenshots).
- `docs/`: `app-state-architecture.md`, `releasing.md`, `capture-logs.md`, ...
- AI-agent dirs: `.agents/skills/{tauri-v2,tauri-development,release-tag}`, symlinked into `.claude/skills` and `.cursor/skills`.
- No Swift in the app. The only Swift files are `scripts/readme-shots/extract-icons.swift` and `extract-wallpapers.swift` (screenshot tooling). All native macOS code is Rust via objc2.

## 2. Tray icon and popover panel (macOS)
**Tray icon** (`tray.rs`)
- Built with `TrayIconBuilder::with_id("tray")`, `.icon_as_template(true)` (monochrome `icons/tray-icon.png` loaded as a bundle resource), `.tooltip("Pacebar")`.
- No tray menu. Left or right click both toggle the panel, with a 250 ms debounce (`LAST_TRAY_CLICK` mutex). Quit is a button inside the panel.

**Panel window**
- `tauri.conf.json` window `main`: 400x500, `decorations:false`, `transparent:true`, `shadow:false`, `alwaysOnTop`, `skipTaskbar`, `visible:false`, `backgroundThrottling:"disabled"`. `app.macOSPrivateApi: true`. Cargo feature `macos-private-api`.
- Converted to an NSPanel with crate `tauri-nspanel` (git `ahkohd/tauri-nspanel` branch v2.1, lock 2.1.0).
- Macro `tauri_panel!{ panel!(OpenUsagePanel{config:{can_become_key_window:true, is_floating_panel:true}}) panel_event!(...window_did_resign_key) }`.
- `panel::init` (called from the frontend via `invoke("init_panel")`) sets:
  - `set_has_shadow(false)` and `set_opaque(false)`
  - `set_level(PanelLevel::MainMenu.value()+1)`
  - `CollectionBehavior::new().can_join_all_spaces().full_screen_auxiliary()`, so the panel shows over full-screen apps
  - `StyleMask::empty().nonactivating_panel()`

**Hide on blur**
- macOS: the `window_did_resign_key` handler calls `panel.hide()`. Esc also hides it (frontend keydown → `invoke("hide_panel")`).
- Windows/Linux: `WindowEvent::Focused(false)` → hide after a 200 ms delay, using a generation counter so a tray click can cancel it.

**Positioning** (`position_panel_at_tray_icon`)
- Reads `tray.rect()` and finds the monitor that contains the icon center.
- Converts physical to logical px per monitor scale factor.
- Centers the panel x on the icon. Panel y = icon bottom − 6 pt nudge.
- Flips y against the primary monitor's logical height and calls `msg_send![panel, setFrameTopLeftPoint:]` on the main thread (direct if `MainThreadMarker::new()` is Some, otherwise `run_on_main_thread` plus an mpsc wait).

**Height and show behaviour**
- The frontend sizes the panel height to its content: `ResizeObserver` → `getCurrentWindow().setSize(new PhysicalSize(...))` → `invoke("reposition_panel")`. Max height is 80% of the monitor (fallback 600 px).
- On show: `panel.show_and_make_key()`, reposition, emit `panel:anchor` "top" and `tray:navigate` "home" (always reopens on the home view).

**No Dock icon / activation policy**
- In setup: `app.set_activation_policy(tauri::ActivationPolicy::Accessory)`.
- `macos_dock.rs` switches to Regular (msg_send `setActivationPolicy:0`) only while the separate Settings window is visible, so it gets a Dock icon and Cmd-Tab entry. On close it goes back to Accessory.
- Settings close is intercepted with `CloseRequested` → `api.prevent_close()` + hide.
- `RunEvent::Reopen` brings Settings to the front. A custom app menu adds Cmd-W "Close Window".

**Transparency and vibrancy**
- No window vibrancy, no window-vibrancy crate. The window is transparent and the CSS draws everything.
- `app-shell.tsx` uses a `bg-transparent` wrapper, a `.tray-arrow` div (arrow pointing at the tray, `ARROW_OVERHEAD_PX = 37`), and an opaque card with `rounded-xl border shadow-lg bg-settings-bg`. Native shadow is disabled to avoid a gray border.
- NSVisualEffectView is used only behind the custom menu bar widget image (`taskbar/mac.rs` backdrop).

**Background keep-alive** (needed so polling continues while the panel is hidden)
- `app_nap.rs`: `NSProcessInfo beginActivityWithOptions: 0x00FFFFFF & !(1<<20)` (UserInitiatedAllowingIdleSystemSleep), with the token leaked on purpose.
- `webkit_config.rs`: on macOS 14+, `WKPreferences.setInactiveSchedulingPolicy(WKInactiveSchedulingPolicy::None)` through `window.with_webview`.
- Plus `backgroundThrottling: "disabled"` in the conf. A Rust unit test asserts this conf value.

## 3. Dynamic tray title and icon
- Rust owns the icon and title. The frontend owns only the tooltip (`use-tray-icon.ts`: `TrayIcon.getById("tray")` → `setTooltip`, debounced and coalesced).
- The menu bar widget is rendered in the frontend to a base64 PNG (`lib/menubar-widget-image.ts`, canvas). It is sent with `invoke("taskbar_widget_update", { payload })` to `taskbar::TaskbarPayload { menuBarImage, menuBarBackdrop, tooltip, ... }` and stored in a static `Mutex<State>`.
- `mac::notify()` → `run_on_main_thread(apply)` → one of three displays:
  - Image: `tray.set_icon_with_as_template(Some(img), false)` + `set_title(None)`, then resize the NSImage to 22 pt via `with_inner_tray_icon` → `ns_status_item().button(mtm).image().setSize` (tray-icon forces 18 pt).
  - Title: template icon + `tray.set_title(Some(text))`.
  - Default.
- `LAST_APPLIED` dedupe skips no-op updates.
- Menu bar dark/light comes from `NSStatusBarButton.effectiveAppearance().bestMatchFromAppearancesWithNames([Aqua, DarkAqua])`. It is polled every 3 s on a thread and emitted as the `menubar:appearance` event. The async command `menu_bar_appearance` returns it.
- **Simpler option for Breathbar:** the plain `tray.set_title("72%")` path with a template icon, or `set_icon_with_as_template` with a colored PNG.

## 4. IPC pattern
- **Commands:** `#[tauri::command]` registered in one `generate_handler!` in `lib.rs`, for example `init_panel`, `hide_panel`, `toggle_panel`, `reposition_panel`, `start_probe_batch`, `list_plugins`, `get_cached_probe_outputs`, `get_log_path`, `open_settings_window`, `taskbar_widget_update`, `menu_bar_appearance`.
- **DTOs:** `#[derive(Serialize)] #[serde(rename_all="camelCase")]`. JS must send camelCase args (AGENTS.md memory: Tauri converts to snake_case, and snake_case from JS silently fails to match).
- **Long work:** the command returns at once (`ProbeBatchStarted { batchId, pluginIds }`). Workers run in `tauri::async_runtime::spawn_blocking` with `catch_unwind` and stream results with `app_handle.emit("probe:result", ...)` and `emit("probe:batch-complete", ...)`.
- **Frontend side** (`use-probe-events.ts`): `listen<T>(...)` in `useLayoutEffect` with a "listeners ready" promise, filtered by active batchId.
- **Other events:** `panel:anchor`, `tray:navigate`, `menubar:appearance`.
- **Shared state:** `app.manage(Mutex<AppState>)`, read via `tauri::State<'_, Mutex<AppState>>`.
- **Capabilities** (`capabilities/default.json`, windows `["main","settings"]`):
  - `core:default`, `core:tray:default`, `core:image:default`, `core:menu:default`
  - fine-grained `core:window:allow-*` (set-size, set-position, show, hide, set-focus, start-dragging, ...)
  - `opener:default`, `store:default`, `updater:default`, `autostart:default`
  - `process:allow-restart`, `process:allow-exit`
  - `aptabase:allow-track-event`, `clipboard-manager:allow-write-text`
- `security.csp: null` (consider setting a CSP).

## 5. State management (zustand 5)
- Three source-of-truth stores (`docs/app-state-architecture.md`):
  - `app-ui-store`: activeView, showAbout, showQuitConfirm, updateReady
  - `app-plugin-store`
  - `app-preferences-store`: themeMode, startOnLogin, menubarIconStyle, widget...
- Each store follows the pattern `create<T>(set => ({...initialState, setters, resetState}))`.
- Derived view models are computed in domain hooks and passed as props. Rule: no effect-based mirroring of derived values into a store. Uses `useShallow`.

## 6. Polling and scheduling
- Frontend-driven. `lib/refresh-policy.ts` (pure) has `REFRESH_INTERVAL_MS = 5 min` and failure backoff 5 min doubling, capped at 1 h. Backoff state is persisted (`refresh-backoff-store.ts`).
- `use-probe-auto-update.ts` uses chained `setTimeout` (not setInterval) and exposes `autoUpdateNextAt`.
- Rust has a few background threads (`std::thread::spawn` loops): appearance poll every 3 s, daily analytics rollover.
- Runtime is a tokio multi-thread runtime created manually in `run()` (`Runtime::new()` + `enter()`).

## 7. Settings persistence
- `tauri-plugin-store`, file `settings.json` in app data.
- Frontend: `new LazyStore("settings.json")` in `src/lib/settings.ts`, with typed `loadX`/`saveX` pairs (`store.get` / `store.set` / `store.save()`), exported `DEFAULT_*` constants, and validation of stored values.
- Legacy key migration in `migrateLegacyTraySettings`.
- Rust reads the same store via `app_handle.store("settings.json")` (log level key `logLevel`, analytics day key).

## 8. Autostart
- `tauri-plugin-autostart` 2.5.1, `tauri_plugin_autostart::Builder::new().build()` (default MacosLauncher, which is LaunchAgent).
- Frontend `use-settings-bootstrap.ts` / `use-settings-window.ts`: `isEnabled()` then `enable()` / `disable()`, synced to the `startOnLogin` pref. Default is false.

## 9. Updater
- `tauri-plugin-updater`, registered in setup via `app.handle().plugin(...)`.
- `tauri.conf.json`: `bundle.createUpdaterArtifacts: true`, `plugins.updater.pubkey` (minisign), endpoint `https://github.com/ThizeTools/pacebar/releases/latest/download/latest.json`.
- `src/hooks/use-app-update.ts`: `check()` on start, then every 15 min, and again on panel show if the last check is older than 5 min.
- Timeouts: 30 s for the check, 10 min for the download. Retry backoff 1/2/4/8/15 min.
- Downloads in the background. When done, the UI shows "x.y.z is ready" with a Restart button that calls `relaunch()` from `@tauri-apps/plugin-process`.

## 10. Logging
- `tauri-plugin-log` targets: Stdout plus `LogDir{file_name:None}`, `max_file_size(10_000_000)`.
- Global level is Trace with `level_for` set to Warn for hyper and reqwest, Info for tao and tauri_plugin_updater.
- Runtime filter: `log::set_max_level` from the stored `logLevel`, default Error.
- `get_log_path` command (`app_log_dir()/<productName>.log`), and `docs/capture-logs.md`.
- Redaction helper `plugin_engine::host_api::redact_log_message` is used for paths.

## 11. Analytics (privacy-relevant)
- Sends `app_started` once per UTC day (gate key `analytics.daily_active_day` in settings.json), plus a thread that sleeps until UTC midnight and sends again.
- No opt-in or opt-out UI was found. The frontend `track()` wrapper (`src/lib/analytics.ts`, invokes `plugin:aptabase|track_event`) has no call sites.
- Other privacy-relevant items:
  - Local HTTP API on `127.0.0.1:6736` with `Access-Control-Allow-Origin: *` (any web page in a browser can read it).
  - Dock overlay needs Accessibility permission.
  - `csp: null`.
- **Recommendation for Breathbar:** drop analytics or make it opt-in. Don't ship the local HTTP server.

## 12. Testing
- Vitest 4 configured inside `vite.config.ts` (`test:` block):
  - environment jsdom, setup `src/test/setup.ts` (jest-dom/vitest, cleanup, mocks for ResizeObserver and matchMedia, `vi.mock("@aptabase/tauri")`)
  - include `src/**/*.test.{ts,tsx}` and `plugins/**/*.test.js`
  - `clearMocks`, `mockReset`, `restoreMocks` all on
  - coverage v8 with global thresholds of 90% for branches, lines, functions and statements
- Testing Library: react 16, user-event 14, dom 10.
- Rust: `#[cfg(test)]` unit tests inside modules (pure helpers split out, such as `should_track_daily_active`, `is_click`, `png_dimensions`, `backdrop_from_payload`), dev-dep `serial_test` 3.4.0.
- Cargo tests are not run in CI.

## 13. CI and release
**ci.yml** (PR to main, ubuntu-latest)
- `oven-sh/setup-bun@v2` (bun latest), `bun install`, `bun run build` (`tsc && vite build`), `bun run test`.
- No Rust build, clippy, fmt or cargo test. No lint step.

**publish.yml** (on tag `v*`, `permissions: contents: write`)
- Matrix: windows-latest; macos-latest `--target aarch64-apple-darwin`; macos-latest `--target x86_64-apple-darwin`.
- Toolchain: `dtolnay/rust-toolchain@stable`, `swatinem/rust-cache@v2` (workspaces `./src-tauri -> target`), setup-bun.
- Checks: tag must match `^v\d+\.\d+\.\d+$`, and the versions in tauri.conf.json, Cargo.toml and package.json must all equal the tag.
- Optional Apple cert import into a temporary `build.keychain` (secrets `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `KEYCHAIN_PASSWORD`).
- `tauri-apps/tauri-action@v0` with `includeUpdaterJson: true`, env `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and `APPLE_SIGNING_IDENTITY` (default `-` = ad-hoc).
- **No notarization** (no APPLE_ID, APPLE_PASSWORD or APPLE_TEAM_ID). Ad-hoc builds trigger Gatekeeper warnings, and Keychain re-prompts after updates.
- Final step polls `gh release view` for `latest.json` and `.sig` assets (6 tries x 15 s). Parallel matrix builds merge `latest.json` safely.

**Release flow** (`docs/releasing.md`): `bun scripts/release.mjs X.Y.Z` bumps package.json, tauri.conf.json, Cargo.toml and Cargo.lock → commit → tag → push tag.

**Other repo config**
- `dependabot.yml`: npm and cargo, weekly, 5 PRs each.
- `bunfig.toml`: `[install] minimumReleaseAge = 604800` (7-day supply-chain delay, worth copying).
- `.cargo/config.toml`: runner `scripts/dev-sign-run.sh` signs dev binaries with a stable identity, so Keychain/TCC prompts don't repeat.
- Also present: labeler and stale workflows, issue templates, CODEOWNERS.

**Recommendation for Breathbar:** aarch64-only matrix entry; add notarization env (`APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`, or the `APPLE_API_KEY` trio); add `cargo test` and `cargo clippy` to CI on macos-latest.

## 14. Conventions (AGENTS.md; CLAUDE.md only says "Read AGENTS.md")
- Concise language. Don't over-engineer (built for 2-5 users).
- Files under about 400 LOC; split when bigger.
- Add a regression test for bugs.
- Use `trash` for deletes; never delete without approval.
- New features only if small or absolutely necessary.
- Errors: explicit result types for expected issues. For unexpected ones, fail loud (throw / console.error + toast). No silent fallbacks.
- Visual PRs need before/after screenshots.
- IPC args are camelCase from JS.
- Research via skills first, then web.

CONTRIBUTING: no feature creep, one PR per concern, no new deps without justification, `bun run build && bun run test` before a PR.

No biome, eslint or prettier config exists. Linting is only `tsc` strict (`noUnusedLocals`, `noUnusedParameters`, `noFallthroughCasesInSwitch`).
- tsconfig: target ES2020, moduleResolution bundler, path alias `@/*` → `src/*` (also in vite `resolve.alias`). Tests are excluded from tsc.
- Vite: port 1420 strictPort, `TAURI_DEV_HOST`, HMR 1421, ignores `src-tauri`.
- shadcn `components.json` style `base-vega`, iconLibrary lucide, Tailwind 4 via `@tailwindcss/vite` (`@import "tailwindcss"; @import "tw-animate-css"; @custom-variant dark (&:is(.dark *)); @theme inline {...}` with CSS variables).

## 15. Exact versions

### npm (package.json range → bun.lock resolved)
| Package | Range | Resolved |
| --- | --- | --- |
| react / react-dom | ^19.1.0 | 19.2.4 |
| zustand | ^5.0.11 | 5.0.11 |
| tailwindcss, @tailwindcss/vite | ^4.1.18 | 4.1.18 |
| @tauri-apps/api | ^2.11.0 | 2.11.0 |
| @tauri-apps/cli | ^2.10.0 | 2.10.0 |
| plugin-autostart | ^2.5.1 | 2.5.1 |
| plugin-log | ^2.8.0 | 2.8.0 |
| plugin-opener | ^2 | 2.5.3 |
| plugin-process | ^2.3.1 | 2.3.1 |
| plugin-store | ^2.4.2 | 2.4.2 |
| plugin-updater | ^2.10.0 | 2.10.0 |
| @base-ui/react | ^1.1.0 | 1.1.0 |
| vite | ^8.0.5 | 8.0.14 |
| vitest | ^4.1.0 | 4.1.7 |
| typescript | ~6.0.2 | 6.0.2 |

Ranges only (resolved versions not checked): @dnd-kit/core ^6.3.1, @dnd-kit/sortable ^10.0.0, @dnd-kit/utilities ^3.2.2, class-variance-authority ^0.7.1, clsx ^2.1.1, lucide-react ^1.7.0, tailwind-merge ^3.4.0, @vitejs/plugin-react ^6.0.1, @vitest/coverage-v8 ^4.1.0, jsdom ^29.0.1, tw-animate-css ^1.4.0, @types/react ^19.1.8, @types/react-dom ^19.1.6, @types/node ^25.1.0. Override: picomatch 4.0.4.

### Cargo (edition 2024; lib name `openusage_lib`, crate-type staticlib/cdylib/rlib)
| Crate | Cargo.toml | Cargo.lock |
| --- | --- | --- |
| tauri (features macos-private-api, tray-icon, image-png) | 2 | 2.11.2 |
| tauri-build | 2 | 2.6.2 |
| tray-icon | (transitive) | 0.23.1 |
| tao | (transitive) | 0.35.0 |
| wry | (transitive) | 0.55.0 |
| tauri-plugin-store | 2.4.3 | 2.4.3 |
| tauri-plugin-log | 2 | 2.8.0 |
| tauri-plugin-updater | 2 | 2.10.1 |
| tauri-plugin-process | 2 | 2.3.1 |
| tauri-plugin-autostart | 2.5.1 | 2.5.1 |
| tauri-plugin-opener | 2 | 2.5.4 |
| tauri-plugin-clipboard-manager | 2.3.2 | 2.3.2 |
| tauri-nspanel (git v2.1) | git | 2.1.0 |
| objc2 | 0.6 | 0.6.4 |
| objc2-foundation | 0.3 | 0.3.2 |
| objc2-app-kit | 0.3 | 0.3.2 |
| tokio (rt-multi-thread, macros) | 1 | 1.52.3 |
| serde | 1 | 1.0.228 |
| reqwest (blocking, socks) | 0.13 | 0.13.4 |
| rusqlite (bundled) | 0.37 | 0.37.0 |

- Declared only (lock not checked): objc2-web-kit 0.3 (WKPreferences/WKWebView), block2 0.6, core-foundation 0.10, serde_json 1, time 0.3.47, dirs 6, log 0.4, libc 0.2, base64 0.22, uuid 1, regex-lite, aes-gcm, sha2, rquickjs 0.12, serial_test 3.4.0 (dev).
- objc2-app-kit features: NSStatusItem, NSStatusBarButton, NSAppearance, NSVisualEffectView, NSPanel, NSWindow, NSScreen, NSWorkspace, NSRunningApplication, NSImage, NSEvent, and others.
- Domain-specific, skip for Breathbar: rquickjs, aes-gcm, rusqlite, reqwest.
- For Breathbar metrics, add something like `sysinfo` (process CPU/mem, disks) or `libproc`/`mach2`. Pacebar has no system-metrics code.

## 16. Trademark and branding constraints (TRADEMARK.md)
- "OpenUsage" name and logo are trademarks of Robin Ebers. MIT covers code only.
- Forks must pick a different name, remove the OpenUsage logo and branding, and state that they are not official or affiliated.
- Don't use "OpenUsage" in names, domains or social handles.
- Pacebar's own name and icon are not covered by this file, but don't reuse them either.

Identifiers still carrying Pacebar/OpenUsage branding, to rename if any code is copied:
- tauri.conf.json `identifier` "com.sunstory.openusage", `productName` "Pacebar", window titles
- Cargo package and lib names `openusage` / `openusage_lib`
- npm name "openusage"
- `OpenUsagePanel` / `OpenUsagePanelEventHandler`
- tooltip "Pacebar", menu "Pacebar"
- updater pubkey and endpoint
- `icons/`, `public/icon.png`, `src/components/pacebar-icon.tsx`
- `bundle_rename.rs` (OpenUsage migration, drop it)

Code reuse is fine under MIT if the copyright notice is kept in LICENSE.

## 17. Most reusable pieces for Breathbar
- `panel.rs` (macOS parts), `tray.rs`, `macos_dock.rs`, `app_nap.rs`, `webkit_config.rs`, `settings_window.rs`
- `capabilities/default.json`
- `use-panel.ts` (auto-height + reposition + Esc), `use-app-update.ts`, `lib/settings.ts` (LazyStore pattern), zustand store pattern
- `vite.config.ts` test/coverage block, `test/setup.ts`
- `publish.yml` (add notarization), `bunfig.toml`, `dependabot.yml`

Key files: `src-tauri/src/{lib.rs,panel.rs,tray.rs,macos_dock.rs,app_nap.rs,webkit_config.rs,taskbar/mac.rs}`, `src-tauri/tauri.conf.json`, `src/hooks/app/{use-panel.ts,use-tray-icon.ts}`, `src/hooks/use-app-update.ts`, `.github/workflows/publish.yml`.
