# SPEC-0016: Launch at login and onboarding

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending); onboarding part superseded by [SPEC-0026](SPEC-0026-remove-onboarding.md) (2026-12-21) |
| Milestone | M4 |
| Requirements | FR-60, FR-64, FR-1 (Dock icon only while a window is open), FR-61 (language choice in onboarding), FR-66 (Reopen while onboarding is open), NFR-1, NFR-4, NFR-5, NFR-6, NFR-9 (launch at login with the release signature), NFR-10 |
| Related ADRs | [ADR-0009](../architecture/decisions/0009-launch-at-login-smappservice.md), [ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md), [ADR-0007](../architecture/decisions/0007-languages.md) |
| Depends on | SPEC-0013 (settings file, `SettingsState`, `apply::set`, `settings:changed`, the `settings` window, `dock.rs`, the save queue, `pickRoot`, `settings.css`, `capabilities.test.ts`), SPEC-0012 (`system_links.rs`: synchronous main-thread helper, `OpenError`, `HideReason::Handoff`), SPEC-0010 (`LevelShape`), SPEC-0009 (`Button`, tokens, `useT`), SPEC-0006 (`tray.level.*` keys, `Catalog`). **Merge order**: after SPEC-0013. **Soft order with SPEC-0015 and SPEC-0017**: merge order among them is free; the last of 0015/0016/0017 to merge pins the full `to_json(default)` golden string (canonical field order, §3.7) and retunes `height_for` for the tallest state (§3.7, §3.12). With SPEC-0015 they also share `settings::apply::update` (one signature, §3.7), the TS `SettingsPatch` `Pick`, the hand-written `Settings::default()`, `notify::focus` tracking of the onboarding window (§3.8) and the `notification:allow-is-permission-granted` grant in `onboarding.json` (§3.5); whichever merges first introduces a shared piece and the second reuses it. `is_available` reads the Info.plist bundle id, which SPEC-0015's main-bundle swizzle does not touch, and runs before SPEC-0015's `set_application` call (§3.2). Owner checks AC-20/AC-24/AC-25 need the owner present (AC-24/AC-25 also SPEC-0024's certificate); the code does not |
| Branch / PR | `spec/0016-launch-at-login-and-onboarding` / #32 |
| Created / Done | 2026-12-20 / — |

## 1. Summary

Breathbar can open by itself when the user logs in (FR-60). It is off by
default and offered in two places: a switch in the Settings window and the same
switch in a one-screen onboarding shown on first launch (FR-64). The switch
drives `SMAppService.mainAppService` (register, unregister, status) through
`objc2-service-management`, so macOS lists Breathbar under its own name in
System Settings › General › Login Items & Extensions (named "Login Items"
before macOS 15) ([ADR-0009](../architecture/decisions/0009-launch-at-login-smappservice.md)).
macOS stays the source of truth: Breathbar stores no "launch at login" flag of
its own and re-reads the status whenever a window gains focus, so a change made
in System Settings shows up. When macOS says the item needs the user's approval,
the UI says so in plain words and offers a button that opens Login Items.

The onboarding window explains what Breathbar does (the three states with their
icons, one sentence each), promises that nothing leaves the Mac, offers the
launch-at-login switch and the language, and ends with "Começar", which closes
it and opens the panel under the menu bar icon so the user sees where Breathbar
lives. A persisted `onboarded` flag in SPEC-0013's settings file makes it a
first-launch-only screen. The Settings window also gains the "Sobre" group that
SPEC-0013 left to this spec.

## 2. Scope

**In scope**
- `login_item` module: status mapping, idempotent register/unregister, error
  classification, availability, a debug fake (§3.1–§3.4).
- Commands `get_login_item`, `set_login_item`, `open_login_items_settings`, event
  `login-item:changed` (§3.5).
- Signature behaviour (ad-hoc vs self-signed) and its verification; the
  LaunchAgent fallback, specified but built only if verification fails (§3.6).
- `Settings.onboarded`, `settings::apply::mark_onboarded` (§3.7).
- The `onboarding` window, its commands and capability; `app_windows.rs` so the
  Dock, the panel's hide rule and Reopen work with two possible windows (§3.8, §3.9).
- Frontend: shared login-item switch, onboarding screen, the Settings window's
  "Início de sessão" and "Sobre" groups, `get_app_info`, `open_project_page`
  (§3.10–§3.12).
- Strings in pt-BR and English (§3.13).

**Out of scope**
- Creating the self-signed certificate and signing releases (SPEC-0024).
- A "start hidden / show panel at login" option: Breathbar is a menu bar app and
  starts with no window either way.
- Detecting whether this launch came from login (no public API; not needed).
- Notification permission in onboarding: tauri-plugin-notification uses
  `NSUserNotification` and asks nothing ([review](../research/review.md) (a)2; SPEC-0015).
- A multi-page tour. UX §5 asks for one screen.

## 3. Design

### 3.1 Dependency (`src-tauri/Cargo.toml`, macOS target)

```toml
# Launch at login (SPEC-0016, ADR-0009): SMAppService.mainAppService.
objc2-service-management = { version = "0.3.2", default-features = false, features = [
  "std", "SMAppService", "SMErrors", "objc2", "objc2-foundation",
] }
```

Justification: the only binding to `SMAppService`; same objc2 family and version
line as `objc2-foundation`/`objc2-app-kit` 0.3.2 already in `Cargo.lock`. With
these features it pulls no crate that is not already locked (`objc2` 0.6.5,
`objc2-foundation` 0.3.2; checked with `cargo tree` in a scratch project).
`objc2-core-foundation`, `objc2-security` and `block2` stay off (only the
deprecated `kSMErrorDomain*` statics, `SMLoginItem` and the async unregister
need them).

API used (crate 0.3.2, `src/generated/SMAppService.rs`): `SMAppService::mainAppService()
-> Retained<SMAppService>`; `registerAndReturnError(&self) -> Result<(), Retained<NSError>>`;
`unregisterAndReturnError(&self) -> Result<(), Retained<NSError>>`; `status(&self)
-> SMAppServiceStatus` (`NotRegistered` 0, `Enabled` 1, `RequiresApproval` 2,
`NotFound` 3); `SMAppService::openSystemSettingsLoginItems()`; static
`SMAppServiceErrorDomain`. `src/generated/SMErrors.rs`: `kSMErrorInvalidSignature`
3, `kSMErrorLaunchDeniedByUser` 11, `kSMErrorAlreadyRegistered` 12 (`c_uint`).
All are `unsafe fn` with no `MainThreadMarker` parameter (the header has no
main-actor annotation), so they may run on a worker thread.

### 3.2 Model (`src-tauri/src/login_item/mod.rs`, pure)

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LoginState { On, Off, NeedsApproval, Unavailable }   // "on" | "off" | "needsApproval" | "unavailable"

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LoginItemError { Signature, Failed, Unavailable }     // "signature" | "failed" | "unavailable"

pub struct RawError { pub sm_domain: bool, pub code: isize }  // NSError domain == SMAppServiceErrorDomain?, code

pub fn map_status(raw: isize) -> LoginState;
pub fn needs_call(desired: bool, before: LoginState) -> bool;
pub fn classify(desired: bool, err: Option<RawError>, after: LoginState)
    -> Result<LoginState, LoginItemError>;
pub fn is_available(bundle_path: &str, bundle_id: Option<&str>, expected_id: &str) -> bool;
```

- **`map_status`**: 1 → `On`; 2 → `NeedsApproval`; 0 and 3 → `Off`; any other
  value → `Off` with `warn!`. **`NotFound` means "off" for the main app**:
  on this Mac (macOS 27.0.1) a never-registered main app reports
  `NotFound` (3), not `NotRegistered`, both as a bare binary and as an ad-hoc
  signed `.app` opened through LaunchServices (scratch experiment, §6 Evidence).
- **`needs_call`**: enable → call `register` unless `before == On`; disable → call
  `unregister` only if `before ∈ {On, NeedsApproval}`. **Unregistering an
  unregistered main app is an error** on this Mac (`SMAppServiceErrorDomain`
  code 1, "Operation not permitted", not `kSMErrorJobNotFound`), so "off when
  already off" must not call it.
- **`classify`** (`after` is the status re-read after the call):

  | desired | error | `after` | result |
  | --- | --- | --- | --- |
  | on | any | `On` | `Ok(On)` |
  | on | any | `NeedsApproval` | `Ok(NeedsApproval)` (covers `kSMErrorLaunchDeniedByUser`) |
  | on | none or `AlreadyRegistered` (12) | `Off` (after the re-read below) | `Err(Failed)` + `error!("login item: register returned no error but status is {raw}")` |
  | either | `sm_domain` and 3 | not the desired state | `Err(Signature)` |
  | either | other | not the desired state | `Err(Failed)` |
  | off | any | `Off` | `Ok(Off)` |
  | off | none | `On`/`NeedsApproval` | `Ok(after)` + `warn!` |

  Codes are interpreted only when `sm_domain` is true (the domain seen in the
  experiment); every error is logged with domain and code anyway.
  **Register "succeeded" but status still off**: when desired is on, `register`
  returned no error or `AlreadyRegistered`, and `after` is `Off`, `apply::set`
  (§3.3) re-reads the status once after `REREAD_DELAY = 300 ms` (a sleep on the
  command's thread-pool thread, never the main thread) and passes that second
  reading to `classify`. If it is still `Off`, the result is `Err(Failed)`, so
  the UI shows `loginItem.error` and the button: launch at login did not take
  effect and the user must learn it (FR-60; AGENTS.md "no silent fallbacks").
  `classify` stays pure; the delay lives in `apply::set`.
- **`is_available`**: the running bundle path ends in `.app` and its bundle
  identifier equals `app.config().identifier`. Under `bun tauri dev` the binary
  runs from `target/debug/`, `NSBundle.mainBundle` is not an app bundle, and the
  state is `Unavailable`: no SMAppService call is made. Read once in `setup`
  through `NSBundle::mainBundle().bundlePath()` and
  `objectForInfoDictionaryKey(ns_string!("CFBundleIdentifier"))` downcast to
  `NSString` (`Retained::downcast`, objc2 0.6.5 `src/rc/retained.rs:325`), **not**
  `bundleIdentifier()` (`objc2-foundation` 0.3.2 `NSBundle.rs:39,156,376-378`;
  features `NSBundle`/`NSString` already enabled). Reason: SPEC-0015's
  `notify_rust::set_application` swaps `-[NSBundle bundleIdentifier]`
  process-wide, and when Launch Services does not know the id the main bundle
  then reports `com.apple.Terminal` (SPEC-0015 §3.6 "Attribution");
  `objectForInfoDictionaryKey:` is not swapped and keeps returning the
  Info.plist value. The read also runs in `setup` **before** SPEC-0015's
  `set_application` call (belt and braces); whichever of 0015/0016 merges
  second checks that order. AC-2 has the case.

### 3.3 Service and state (`login_item/service.rs`, `login_item/apply.rs`)

```rust
pub trait LoginService: Send + Sync {
    fn status(&self) -> isize;
    fn register(&self) -> Result<(), RawError>;
    fn unregister(&self) -> Result<(), RawError>;
}
pub struct SmAppService;                 // real: mainAppService(), logs domain/code on error
#[cfg(debug_assertions)] pub struct FakeService { status: Mutex<isize>, mode: FakeMode }

pub struct LoginItemState { svc: Box<dyn LoginService>, available: bool, lock: Mutex<()> }  // managed
pub fn get(app: &AppHandle) -> LoginState;
pub fn set(app: &AppHandle, enabled: bool) -> Result<LoginState, LoginItemError>;
```

- **`get`**: `Unavailable` if `!available`, else `map_status(svc.status())`.
- **`set`**: `!available` → `Err(Unavailable)`. Otherwise, holding `lock` (so
  the Settings and onboarding windows can't interleave calls): `before = get`;
  if `needs_call`, call `register`/`unregister`; `after = get`; for an enable
  whose call returned no error or `AlreadyRegistered` while `after == Off`,
  sleep `REREAD_DELAY` and `after = get` again (§3.2); `classify`. On
  `Ok(s)` with `s != before`: `info!("login item: {before:?} → {s:?}")` and
  `app.emit("login-item:changed", s)`. On `Err`: `error!("login item: {op}
  failed (domain={d}, code={c})")` and emit the re-read state, so every window
  shows the truth. Never called at launch: nothing registers without a user
  action (FR-60 "off by default"); `setup` only reads availability and builds
  the service (AC-3 checks 0 register/unregister calls). The re-read delay is
  injected (`LoginItemState { reread_delay, .. }`) so tests use 0.
- **Debug fake** (`cfg(debug_assertions)`, read once in `setup`; release builds
  ignore it): `BREATHBAR_LOGIN_ITEM=off|on|approval|unavailable|fail` replaces
  `SmAppService` with an in-memory `FakeService` starting in that state
  (`approval`: register keeps status 2; `fail`: register/unregister return
  `RawError { sm_domain: true, code: 1 }`; `unavailable` sets `available =
  false`). `info!("login item: fake service ({mode})")`. The agent's screen
  checks use it so they never touch the real Login Items list (§4). The only
  check that touches it is AC-20, which runs with the owner present.

### 3.4 Opening Login Items

`open_login_items_settings` calls `SMAppService::openSystemSettingsLoginItems()`
through SPEC-0012's synchronous main-thread helper (`system_links.rs`, §3.8
there) and returns `Result<(), OpenError>` (`MainThreadUnavailable` on timeout;
the API returns nothing, so there is no `NotOpened`). Apple's header says the
API is meant for exactly this: after a prompt the user confirms. It is called
only from the button, never automatically. `info!("login item: opened Login
Items")`. The window that called it stays open; when the user comes back, the
window's `focus` handler re-reads the status (§3.10).

### 3.5 IPC

| Command | Args (JS) | Returns | Windows |
| --- | --- | --- | --- |
| `get_login_item` | — | `LoginState` | `settings`, `onboarding` |
| `set_login_item` | `{ enabled: boolean }` | `LoginState` or error `"signature"`/`"failed"`/`"unavailable"` | `settings`, `onboarding` |
| `open_login_items_settings` | — | `()` or `OpenError` | `settings`, `onboarding` |
| `get_app_info` | — | `{ version: string }` (`app.package_info().version`, tauri 2.13.1 `src/app.rs:985`) | `settings` |
| `open_project_page` | — | `()` or `OpenError` | `settings` |
| `onboarding_ready` | — | — | `onboarding` |
| `finish_onboarding` | `{ showPanel: boolean }` | — | `onboarding` |

| Event | Payload | Sent to |
| --- | --- | --- |
| `login-item:changed` | `LoginState` | all WebViews |

- All are `#[tauri::command(async)]` (thread pool, as SPEC-0013 §3.5):
  `register` is a synchronous XPC call and must not block the main thread.
- `open_project_page` lives in `system_links.rs` as a closed target, like
  SPEC-0012's: the URL `https://github.com/guilhermeeng99/breathbar` is a
  constant in Rust, `PROJECT_URL = env!("CARGO_PKG_REPOSITORY")` (`Cargo.toml`
  `repository`, line 7), opened with `NSWorkspace.openURL`. A unit test pins it
  (AC-9). It opens the user's browser; Breathbar itself makes no
  network call (ADR-0005) and the CSP is unchanged.
- **ACL.** `build.rs` `AppManifest` gains the seven commands.
  `capabilities/settings.json` gains `allow-get-login-item`,
  `allow-set-login-item`, `allow-open-login-items-settings`,
  `allow-get-app-info`, `allow-open-project-page`. New
  `capabilities/onboarding.json` (windows exactly `["onboarding"]`):
  `core:event:allow-listen`, `core:event:allow-unlisten`, `allow-get-settings`,
  `allow-set-settings`, `allow-get-login-item`, `allow-set-login-item`,
  `allow-open-login-items-settings`, `allow-onboarding-ready`,
  `allow-finish-onboarding`, `allow-quit-breathbar`, and, once SPEC-0015 is in,
  `notification:allow-is-permission-granted` (tauri-plugin-notification injects
  its init script into every WebView and calls `is_permission_granted` at load;
  SPEC-0015 §3.10 grants it to every WebView capability file; whichever of
  0015/0016 merges second adds it here). `main.json` (the panel)
  gets none of the seven commands. No `core:default`, no `core:window:*`.

### 3.6 Signature: ad-hoc, self-signed, fallback

Apple's header: "Apps that use SMAppService APIs must be code signed"; a bundle
that is not properly signed gets `kSMErrorInvalidSignature`. What Breathbar has:

| Build | Signature today | Expected for SMAppService |
| --- | --- | --- |
| `bun tauri build --debug` (no identity configured) | linker-signed ad-hoc only: `Identifier=breathbar`, `Info.plist=not bound`, `Sealed Resources=none` (`codesign -dv`, 2026-12-20) | unknown; may fail with code 3 |
| same bundle re-signed `codesign --force --deep -s -` | ad-hoc, sealed, identifier = bundle id; designated requirement = cdhash (changes every build) | should register; may not survive an update (new cdhash) |
| release, SPEC-0024 certificate | `identifier "io.github.guilhermeeng99.breathbar" and certificate root = H"…"`, stable across builds; the exact value is `expected_dr` in `scripts/lib/signing.sh`, checked by `scripts/check-signature.sh` (SPEC-0024 §3.7) | should register and survive updates |

- The **re-signed ad-hoc** debug bundle is checked with the owner present
  (AC-20; it changes the real Login Items list, see §6). The release path is
  checked by the owner once SPEC-0024 exists (AC-24, AC-25).
  Whether the linker-only debug bundle works is recorded but does not decide
  anything.
- **Fallback, built only if AC-24 or AC-25 fails** (ADR-0009, ADR-0011): a
  second `LoginService` implementation, `LaunchAgentPlist`, selected by a
  `const BACKEND` in `login_item/mod.rs`, with a §9 entry explaining why:
  - writes `~/Library/LaunchAgents/io.github.guilhermeeng99.breathbar.plist`
    atomically (`atomic_file::write_atomic`) with `Label` = the bundle id,
    `ProgramArguments` = `["/usr/bin/open", "-b", "io.github.guilhermeeng99.breathbar"]`
    (LaunchServices finds the app wherever it was moved, unlike the absolute path
    tauri-plugin-autostart writes) and `RunAtLoad` = true; launchd reads it at the
    next login, so no `launchctl` call;
  - disable deletes that one file (our own file, created by this feature);
  - status: file missing → `Off`; present → `SMAppService::statusForLegacyURL(url)`
    (same crate, macOS 13+) mapped with `map_status`, so a plist the user switched
    off in Login Items still reads `NeedsApproval`;
  - on switching backend, `setup` unregisters the other one once if it reports
    `On`, so the user never gets two entries.
  Not implemented up front: SMAppService is expected to work with a real
  (self-signed) signature, and the fallback shows as a generic background item.
- **Updates (M6)**: Apple's header says a changed executable should be
  re-registered. If AC-25 shows the item stops working after an update, the fix
  is "at launch, if status is `On` and the version differs from the last one
  seen, unregister + register" (§6), not the fallback.

### 3.7 The `onboarded` flag (changes to SPEC-0013 §3.1–§3.3)

- `Settings` gains `#[serde(default)] pub onboarded: bool` (default `false`),
  declared **last**. It is serialised in `SettingsView` (TS `Settings.onboarded: boolean`;
  `isSettingsView` requires a boolean) but is **not** in `SettingsPatch`: its
  `deny_unknown_fields` rejects `{"onboarded": true}`, so no window can set it
  through `set_settings`. In TS, `SettingsPatch` becomes
  `Partial<Pick<Settings, PatchKey>>` (SPEC-0015 §3.7; whichever of 0015/0016
  merges first introduces it), and `PatchKey` never includes `"onboarded"`, so
  `saveSettings({ onboarded: true })` does not compile.
- **Canonical field order** (shared with SPEC-0015 §3.7 and SPEC-0017 §3.5;
  declaration order = JSON order): `language`, `textSize`, `displayMode`,
  `trayMetric` (0017), `notificationsEnabled`, `mutedApps` (0015), `onboarded`
  (this spec). A field whose spec has not merged is absent. If SPEC-0016 merges
  right after SPEC-0013, `to_json(default)` is exactly
  `{"version":1,"language":"system","textSize":"normal","displayMode":"a","onboarded":false}`;
  with all three in, it is
  `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"onboarded":false}`.
  The last of 0015/0016/0017 to merge pins the full string in SPEC-0013 AC-1's
  test. If SPEC-0015 is in, `Settings::default()` is hand-written and this spec
  adds `onboarded: false` to it. A file without the field (every M3 build) loads as
  `false`: no version bump, onboarding shows once. There are no public releases
  before v1.0, so no migration is needed.
- `apply.rs`: `set` is refactored into the shared function (same signature as
  SPEC-0015 §3.7; whichever of 0015/0016 merges first introduces it, the
  second reuses it unchanged):
  ```rust
  pub enum UpdateError<E> { Rejected(E), Save }
  pub fn update<E>(app: &AppHandle, f: impl FnOnce(&Settings) -> Result<Settings, E>)
      -> Result<SettingsView, UpdateError<E>>;
  ```
  It runs SPEC-0013 §3.3's steps unchanged after the closure (`Err(e)` →
  `Err(Rejected(e))`, nothing saved or emitted). `set` is
  `update::<Infallible>(app, |s| Ok(s.merged(patch)))` with `Save` mapped to
  `SettingsError::Save`, and the new `mark_onboarded(app)` is
  `update::<Infallible>(app, |s| Ok(Settings { onboarded: true, ..s.clone() }))`.
  Same value → no save, no emit. Step 9's `info!` logs `Settings` through
  SPEC-0015's redacting `Debug` once that spec is in (no muted-app keys or
  names). Step 6 (window title in the new language) also retitles the
  `onboarding` window with `onboarding.title`.
- **Degradation**: a corrupt file moved aside (SPEC-0013 §3.2) → defaults →
  onboarding shows again, which is right. `path = None` (no app data dir) →
  onboarding shows every launch; logged by SPEC-0013's `error!` already.

### 3.8 Windows and the Dock (`app_windows.rs`, `onboarding.rs`, changes to SPEC-0013 §3.6–§3.7)

`app_windows.rs` (new, < 80 lines) holds what both normal windows share:

```rust
pub const LABELS: [&str; 2] = ["onboarding", "settings"];          // focus order
pub fn any_open(app: &AppHandle) -> bool;                          // replaces settings_window::is_open
pub fn focus_first_open(app: &AppHandle) -> bool;                  // replaces settings_window::focus_if_open
pub fn policy_after_close(open: &[&str], closing: &str) -> Policy; // pure: Regular if another label is open
```

- **Dock**: SPEC-0013's `dock::hide(app)` becomes
  `dock::release(app, closing, panel_next: bool)`: it goes `Accessory` only when
  `policy_after_close` says no other window remains; otherwise
  `debug!("dock: kept Regular ({other} open)")`. After going `Accessory` it
  applies SPEC-0013 §3.6's `NSApp.hide(None)` rule (app active, panel not
  visible) only when `!panel_next`. `panel_next` is true only for onboarding's
  Destroyed with `show_panel_after_close` (step 5): there the app is active and
  the panel not yet visible, so `NSApp.hide` would hand activation to the
  previous app asynchronously; that app could take key status after
  `panel::show`'s `unhideWithoutActivation` + `show_and_make_key`
  (`src-tauri/src/panel.rs:222-227`) and the panel's resign-key observer
  (`panel.rs:160`) would hide it again (`HideReason::ResignedKey`). The decision
  is a pure function, `dock::should_hide_app(active, panel_visible, panel_next)`,
  unit-tested (AC-5). `dock::show` is unchanged and idempotent. So Settings
  opened from the panel while onboarding is open keeps one Dock icon until both
  are closed.
- **Panel hide rule** (SPEC-0013 §3.7): `… && !app_windows::any_open(app)`.
- **Reopen** (`lib.rs`): `if !app_windows::focus_first_open(app) { panel::reopen(app) }`.

**Onboarding window** (`onboarding.rs`, < 200 lines), same pattern as SPEC-0013's
settings window. Its window events also go to SPEC-0015's
`notify::focus::on_window_event` once that spec is in (`focus::TRACKED` becomes
`app_windows::LABELS`), so a notification fired while onboarding is focused is
`Drop(AppActive)` rather than "delivered" with no banner (macOS shows no banner
for the frontmost app); whichever of 0015/0016 merges second wires it:

1. **When**: at the end of `setup`, after the tray and panel exist, if
   `!settings.onboarded`: `run_on_main_thread(onboarding::open)`.
   `info!("onboarding: shown (first launch)")`.
2. **Open**: `dock::show`; `WebviewWindowBuilder::new(app, "onboarding",
   WebviewUrl::App("index.html".into()))` with `.title(onboarding.title)`,
   `.inner_size(ONBOARDING_WIDTH, height_for(text_size))`, `.resizable(false)`,
   `.maximizable(false)`, `.minimizable(false)`, `.center()`, `.visible(false)`,
   `.theme(None)`. `ONBOARDING_WIDTH = 480`; heights start at 560 / 620 / 690 pt
   and are tuned so pt-BR fits without a scrollbar (AC-19); since the owner's
   Mac check they are 665 / 780 / 990 and "Começar" sits in a footer outside
   the scrolling content (§8). Build error →
   `error!`, `dock::release(app, "onboarding", false)`, and the flag stays `false` (shown next launch).
3. **Ready**: `onboarding_ready` shows and focuses it (activates the app; fine on
   a first launch the user started). Same 1.5 s fallback and `warn!` as
   SPEC-0013 §3.6, sharing its code.
4. **Finish**: `finish_onboarding { showPanel }` stores `show_panel_after_close`
   and calls `window.close()`. "Começar" sends `true`; Cmd-W sends `false`.
5. **Destroyed** (any way of closing, red button included): spawn a thread for
   `settings::mark_onboarded` (an fsync'd save must not run on the main thread);
   `dock::release(app, "onboarding", show_panel_after_close)`; then, if
   `show_panel_after_close`, `panel::reopen(app)` so the panel appears under the
   icon and stays open (AC-13).
   `info!("onboarding: done (panel={showPanel})")`.

Closing without "Começar" still counts as seen: the user dismissed it, and a
screen that returns every launch would nag. Cmd-Q quits the app; if the process
exits before the save, onboarding returns next launch (acceptable, documented).

### 3.9 Frontend wiring

- `src/root.tsx`: `pickRoot("onboarding")` → `OnboardingApp`.
- `src/styles/settings.css`: its `:root[data-window="settings"]` selectors also
  match `[data-window="onboarding"]` (opaque `--bb-card`, scroll container). No
  new CSS file, no inline style (CSP unchanged).
- SPEC-0013's save queue and `pending` logic move from `settings-app.tsx` into
  `src/hooks/use-settings-editor.ts` (no behaviour change), and the language
  `<fieldset>` into `src/settings-window/language-fieldset.tsx`. Both windows use
  them. Groups added by SPEC-0015 (notifications) and SPEC-0017 (tray metric)
  go into the refactored `settings-app.tsx` as siblings in UX §4 order; whichever
  of those specs merges after this one rebases onto the extracted hook, and if
  one merges first, this spec's PR moves its group along with the refactor.

### 3.10 Login-item switch (`src/lib/login-item.ts`, `src/hooks/use-login-item.ts`, `src/components/login-item-switch.tsx`)

```ts
export type LoginState = "on" | "off" | "needsApproval" | "unavailable";
export type LoginItemError = "signature" | "failed" | "unavailable";
export function isLoginState(v: unknown): v is LoginState;
export function getLoginItem(): Promise<LoginState>;
export function setLoginItem(enabled: boolean): Promise<LoginState>;
export function openLoginItemsSettings(): Promise<void>;
```

`useLoginItem()` → `{ state, busy, error, failures, toggle, openSettings }`:
reads on mount, on the window's `focus` event (the user may come back from
System Settings), and on `login-item:changed`. An invalid reply →
`console.error` and `state = "unavailable"` (documented degradation; the switch
is then disabled). `busy` is also true until the first read answers, and
`toggle` is ignored while `busy`. A read that started before a change or a
`login-item:changed` is dropped when it answers (code review fix, §8);
`failures` keys the error line.

```text
[■] Abrir ao iniciar sessão
    O Breathbar abre sozinho quando você entra no Mac.
    ── needsApproval: ──────────────────────────────
    O macOS está impedindo que o Breathbar abra sozinho. Ative-o nos
    Ajustes do Sistema, em Itens de Início de Sessão.
    [ Abrir Itens de Início de Sessão ]
```

- `<input type="checkbox" role="switch">` inside its `<label>`; `checked` iff
  `state === "on"`; `disabled` while `busy` or `unavailable`; `aria-describedby`
  points at the hint and, when shown, the approval note. `aria-busy` while busy.
- `needsApproval`: the note and a `Button` that calls `openSettings`. The switch
  stays unchecked; switching it on calls `register` again (harmless) and the
  note remains until the user approves.
- `unavailable`: the hint becomes `loginItem.unavailable`.
- Error: a `role="alert"` line with `loginItem.error` and the same "Abrir Itens
  de Início de Sessão" button; the next successful change clears it. `signature` and
  `failed` show the same text (the user can't act differently); the code is in
  the log.
- Visible `:focus-visible` ring and `--bb-hit` targets, as SPEC-0013.

### 3.11 Onboarding screen (`src/onboarding-window/onboarding-app.tsx`)

```text
┌ Bem-vindo ao Breathbar ──────────────────────────┐
│ Bem-vindo ao Breathbar                     (h1)  │
│ O Breathbar fica na barra de menus, no alto da   │
│ tela, e diz em palavras simples por que o Mac    │
│ está lento.                                      │
│ O ícone muda conforme o Mac está:                │
│  ○✓ Tudo certo  Está tudo bem. Nada pesando.     │
│  ◐  Pesado      Algo está pesando: memória, …    │
│  ●! Crítico     O Mac está sobrecarregado ou …   │
│ Tudo fica no seu Mac. O Breathbar não envia nada │
│ sobre você nem sobre o seu Mac para a internet.  │
│ [ ] Abrir ao iniciar sessão (§3.10)              │
│ Idioma (•) Sistema ( ) Português ( ) English     │
│ Você pode mudar isso depois em Ajustes.          │
│                                   [ Começar ]    │
└──────────────────────────────────────────────────┘
```

- **Structure**: `h1` (`onboarding.title`); intro `p`; a `<ul>` of three states,
  each `<li>` with SPEC-0010's `LevelShape` (`aria-hidden`, level colour token)
  and the level word from `tray.level.*` in bold, then its sentence, so the
  states are told apart by shape and word, never colour alone (NFR-5); the
  privacy sentence; the switch (§3.10); `LanguageFieldset` (§3.9), which saves
  `{ language }` at once, and the whole window re-renders in that language
  (SPEC-0013 `settings:changed`); the later hint; the primary `Button`
  "Começar".
- **Defaults**: the switch shows the real status (off on a fresh Mac, FR-60);
  language shows the current setting (Sistema).
- **Keyboard**: Tab order switch → language → Começar. Return on "Começar"
  (native button). Cmd-W → `finish_onboarding({ showPanel: false })`; Cmd-Q →
  `quit_breathbar`; Esc does nothing.
- **Initial focus**: the `h1` (`tabIndex={-1}`) is focused before
  `onboarding_ready`, so VoiceOver starts reading at the top; the `window`
  `focus` rule of SPEC-0013 §3.10 applies.
- **Ready**: `onboarding_ready` once after the first render (module flag,
  StrictMode-safe).
- `<html lang>` follows the effective locale (SPEC-0013 §3.9).

### 3.12 Settings window additions (`settings-app.tsx`, `about-section.tsx`)

UX §4 order: display, text size, language, notifications (SPEC-0015), then:
- **"Início de sessão"** `<fieldset>` with the switch of §3.10.
- **"Sobre"** (`src/settings-window/about-section.tsx`): "Breathbar", "Versão
  {version}" from `get_app_info` (fetched once on mount; on failure the line is
  omitted with `console.error`), "Código aberto, licença MIT.", and a link-style
  `Button` "Ver o código no GitHub" → `open_project_page`; failure shows
  `about.error` in a `role="alert"` line.

`height_for` in SPEC-0013 §3.6 is re-tuned so the longer window still fits
without a scrollbar (SPEC-0013 AC-15 re-run). Whichever of SPEC-0015/0016/0017
merges last retunes it for the tallest state (metric group, notifications
group, login row, "Sobre").

### 3.13 Strings (both catalogs; parity test applies)

| Key | pt-BR | en |
| --- | --- | --- |
| `onboarding.title` | Bem-vindo ao Breathbar | Welcome to Breathbar |
| `onboarding.intro` | O Breathbar fica na barra de menus, no alto da tela, e diz em palavras simples por que o Mac está lento. | Breathbar lives in the menu bar at the top of your screen and tells you, in plain words, why your Mac feels slow. |
| `onboarding.statesIntro` | O ícone muda conforme o Mac está: | The icon changes with how your Mac is doing: |
| `onboarding.state.ok` | Está tudo bem. Nada pesando agora. | All is well. Nothing heavy right now. |
| `onboarding.state.strained` | Algo está pesando: memória, processador ou disco. Clique no ícone para ver o quê. | Something is heavy: memory, processor or disk. Click the icon to see what. |
| `onboarding.state.critical` | O Mac está sobrecarregado ou o disco está quase cheio. O painel mostra o motivo e o que você pode fazer. | Your Mac is overloaded or the disk is almost full. The panel shows why and what you can do. |
| `onboarding.privacy` | Tudo fica no seu Mac. O Breathbar não envia nada sobre você nem sobre o seu Mac para a internet. | Everything stays on your Mac. Breathbar sends nothing about you or your Mac to the internet. |
| `onboarding.later` | Você pode mudar isso depois em Ajustes. | You can change this later in Settings. |
| `onboarding.start` | Começar | Get started |
| `loginItem.legend` | Início de sessão | Login |
| `loginItem.label` | Abrir ao iniciar sessão | Open at login |
| `loginItem.hint` | O Breathbar abre sozinho quando você entra no Mac. | Breathbar opens by itself when you log in. |
| `loginItem.needsApproval` | O macOS está impedindo que o Breathbar abra sozinho. Ative-o nos Ajustes do Sistema, em Itens de Início de Sessão. | macOS is keeping Breathbar from opening by itself. Turn it on in System Settings, under Login Items. |
| `loginItem.openSettings` | Abrir Itens de Início de Sessão | Open Login Items |
| `loginItem.unavailable` | Disponível só no app instalado. | Only available in the installed app. |
| `loginItem.error` | Não consegui mudar isso. Tente de novo ou ative nos Ajustes do Sistema, em Itens de Início de Sessão. | Couldn't change that. Try again, or turn it on in System Settings, under Login Items. |
| `about.legend` | Sobre | About |
| `about.version` | Versão {version} | Version {version} |
| `about.license` | Código aberto, licença MIT. | Open source, MIT license. |
| `about.source` | Ver o código no GitHub | View the source on GitHub |
| `about.error` | Não consegui abrir o link. | Couldn't open the link. |

The strings name no pane path: the pane is "Login Items & Extensions" / "Itens
de Início de Sessão e Extensões" since macOS 15 (read from
`/System/Library/ExtensionKit/Extensions/LoginItems.appex` `Localizable.loctable`
on macOS 27.0.1, 2026-12-20; `InfoPlist.loctable` still has the short display
name "Login Items" / "Itens de Início") and was "Login Items" on macOS 14, which
NFR-8 still supports. "Itens de Início de Sessão" / "Login Items" is the common
prefix of both names; the button takes the user there.
Level words reuse SPEC-0006's `tray.level.*`; language options reuse SPEC-0013's
`settings.language.*`. Rust uses only `onboarding.title`, listed in
`onboarding::KEYS` for SPEC-0006's key test. The privacy sentence stays true
when M6 adds update checks (they send nothing about the user); the updater spec
re-reads it.

### 3.14 Logging

`info!`: `login item: {from:?} → {to:?}`, `login item: opened Login Items`,
`login item: fake service ({mode})`, `onboarding: shown (first launch)`,
`onboarding: done (panel=…)`. `warn!`: unknown status, unregister returned no error but status still on,
ready fallback. `error!`: register/unregister failure with domain and code,
`login item: register returned no error but status is {raw}`, window
build failure, `mark_onboarded` save failure. `debug!`: `dock: kept Regular`.
No paths or user data.

### 3.15 Files

| File | Approx. lines | Content |
| --- | --- | --- |
| `src-tauri/src/login_item/mod.rs` | < 160 | types, `map_status`, `needs_call`, `classify`, `is_available` |
| `src-tauri/src/login_item/service.rs` | < 150 | `LoginService`, `SmAppService`, debug `FakeService` |
| `src-tauri/src/login_item/apply.rs` | < 120 | `LoginItemState`, `get`, `set`, `open_login_items_settings` |
| `src-tauri/src/login_item/tests.rs` | < 250 | AC-1–AC-3 |
| `src-tauri/src/onboarding.rs` | < 200 | open, ready, finish, destroyed, sizes, `KEYS` |
| `src-tauri/src/app_windows.rs` | < 80 | §3.8 |
| `settings/{mod,file,apply,tests}.rs`, `dock.rs`, `notify/focus.rs` (if SPEC-0015 is in), `settings_window.rs`, `system_links.rs`, `panel.rs`, `lib.rs`, `commands.rs`, `build.rs`, `Cargo.toml` | edits | §3.5–§3.8 |
| `capabilities/settings.json`, `capabilities/onboarding.json` | edit / new | §3.5 (plus the SPEC-0015 grant if it is in) |
| `src/lib/login-item.ts` / `.test.ts` | < 60 / < 80 | §3.10 |
| `src/hooks/use-login-item.ts` / `.test.ts` | < 80 / < 150 | §3.10 |
| `src/components/login-item-switch.tsx` / `.test.tsx` | < 120 / < 200 | §3.10 |
| `src/onboarding-window/onboarding-app.tsx` / `.test.tsx` | < 200 / < 250 | §3.11 |
| `src/settings-window/about-section.tsx` / `.test.tsx` | < 70 / < 90 | §3.12 |
| `src/settings-window/language-fieldset.tsx`, `src/hooks/use-settings-editor.ts` | < 80 / < 120 | moved from SPEC-0013 |
| `src/settings-window/settings-app.tsx`, `src/root.tsx`, `src/lib/settings.ts`, `src/styles/settings.css`, `src/lib/capabilities.test.ts` | edits | §3.7, §3.9, §3.12 |
| `locales/pt-BR.json`, `locales/en.json` | +21 keys each | §3.13 |

**Docs to update** (implementation PR): ADR-0009 consequences (result of the
signature check; fallback used or not); requirements.md FR-1 ("…except while
the Settings or onboarding window is open"); overview (layout: `login_item/`,
`onboarding.rs`, `app_windows.rs`; the `dock.rs` comment becomes "activation
policy switching for the settings and onboarding windows"; IPC table; Plugins row already says
"Autostart via `SMAppService`"); UX §4 (rows "Abrir ao iniciar sessão" and
"Sobre" as built) and §5 (language choice, "Começar" opens the panel, closing
counts as seen); SPEC-0013 (§3.1 `onboarded`, AC-1 string, `update`,
`dock::release`, `app_windows`, `settings.json` capability, extracted
editor hook); SPEC-0012 (`open_project_page` in `system_links.rs` and its
`acl_lists_commands` test); owner checklist (AC-20, AC-23–AC-26); specs README; roadmap M4 checkbox
and exit criterion; devlog; `CHANGELOG.md`.

## 4. Acceptance criteria

Screen checks use the debug bundle (`bun tauri build --debug`), a scratchpad
`BREATHBAR_SETTINGS` file and `BREATHBAR_LOGIN_ITEM=<fake mode>` unless said
otherwise, computer-use screenshots and the log, as in SPEC-0013 §4. Once
SPEC-0015 is in, a debug bundle stays in notification dry run with an in-memory
ledger unless `BREATHBAR_NOTIFY_LIVE=1` and `BREATHBAR_NOTIFY_STATE` are set
(SPEC-0015 §3.6); these checks set neither, so they post no banner and never
touch the real `notify-state.json`.

- [x] AC-1: `map_status` (Rust): 0 and 3 → `Off`, 1 → `On`, 2 → `NeedsApproval`,
      7 → `Off`. `needs_call`: enable from `On` → false, from `Off`/
      `NeedsApproval` → true; disable from `Off` → false (regression for the
      code-1 error, §3.2), from `On`/`NeedsApproval` → true.
- [x] AC-2: `classify` covers every row of §3.2's table, including code 3 with
      `sm_domain: false` → `Failed`, and enable with no error (and with
      `AlreadyRegistered`) but `after = Off` → `Err(Failed)`. `is_available`: `/x/Breathbar.app` + matching
      id → true; `/x/target/debug` → false; wrong id → false. The setup read
      goes through a small `BundleInfo` seam (path, Info.plist id,
      `bundleIdentifier()`) so it can be faked: with a fake whose
      `bundleIdentifier()` reports `com.apple.Terminal` (as after a failed
      SPEC-0015 `set_application`) and whose Info.plist id is the config id,
      the availability read is true; `rg 'bundleIdentifier\(' src-tauri/src`
      finds no call outside that seam's tests. `LoginState` and
      `LoginItemError` serialise as the camelCase strings of §3.2.
- [x] AC-3: `apply::set` with a counting fake service: enable from off → one
      `register`, returns `On`, one `login-item:changed`; enable when on → no
      call, no event; disable from `NotFound` → no `unregister`, `Ok(Off)`; a
      failing register → `Err(Failed)` and an event with the re-read state;
      a register that succeeds while the fake's status stays 3 → the status is
      read a second time after the (test: 0 ms) delay, then `Err(Failed)`, an
      `error!` line and an event with the re-read state (`Off`); a fake whose
      status turns 1 on the second read → `Ok(On)`; unavailable →
      `Err(Unavailable)` with no call. Running the launch path (`setup`'s
      login-item part: availability + service construction) with a counting
      fake makes 0 `register`/`unregister` calls and logs no
      `login item: … → …` line (FR-60 "off by default").
- [x] AC-4: Settings (Rust): default `onboarded` is false; `to_json(default)`
      ends with `,"onboarded":false}` (last field, §3.7 canonical order), and
      SPEC-0013 AC-1's exact golden is the one for the fields present (the full
      §3.7 string once 0015/0016/0017 are all in); a file without `onboarded` loads as false;
      `SettingsPatch` rejects `{"onboarded":true}`; `mark_onboarded` saves,
      bumps the revision and emits once, and a second call does nothing.
- [x] AC-5: `app_windows::policy_after_close`: closing `settings` with
      `onboarding` open → `Regular`; closing the last one → `Accessory`. The panel's
      "hide the app" predicate is false while either window is open (`panel::tests`).
      `dock::should_hide_app(active, panel_visible, panel_next)`: true only for
      `(true, false, false)`; `(true, false, true)` (onboarding "Começar") → false.
      Once SPEC-0015 is in: `notify::focus::TRACKED` equals
      `app_windows::LABELS`, and an onboarding `Focused(true)` makes
      `focus::app_active()` true (SPEC-0015 AC-5 has the policy side,
      `Drop(AppActive)`).
- [x] AC-6: `login-item.ts` / `useLoginItem` (Vitest): valid states pass, other
      values → `console.error` and `unavailable`; the hook reads on mount, on a
      window `focus` event and on `login-item:changed`; `toggle` while busy is
      ignored.
- [x] AC-7: `LoginItemSwitch` (Vitest, both locales): `role="switch"` with the
      label; checked only for `on`; clicking calls `set_login_item` with
      `{ enabled: true }` / `{ enabled: false }` and is disabled while pending;
      `needsApproval` shows the note (in `aria-describedby`) and a button calling
      `open_login_items_settings`; `unavailable` disables it with its hint; a
      rejection shows the `role="alert"` error with the button.
- [x] AC-8: `OnboardingApp` (Vitest, both locales): `h1` text; three list items
      with `LevelShape` `data-shape` ok/strained/critical and the `tray.level.*`
      words; the privacy sentence; the switch unchecked when the state is `off`;
      choosing English calls `set_settings` with `{ patch: { language: "en" } }`
      only and a `settings:changed` re-renders in English; "Começar" calls
      `finish_onboarding` with `{ showPanel: true }`, Cmd-W with
      `{ showPanel: false }`, Cmd-Q `quit_breathbar`; the `h1` has focus before
      `onboarding_ready`, which is called once under StrictMode.
- [x] AC-9: Settings window (Vitest): the "Início de sessão" and "Sobre" groups
      follow the language group; the version line shows `get_app_info`'s
      version; the source button calls `open_project_page`; its failure shows
      `about.error`. SPEC-0013 AC-7 still passes with the extracted editor hook.
      `pickRoot("onboarding")` is the onboarding app. Rust
      (`system_links::tests`): `PROJECT_URL` is exactly
      `https://github.com/guilhermeeng99/breathbar` (and equals
      `env!("CARGO_PKG_REPOSITORY")`); SPEC-0012's `acl_lists_commands` test
      includes `open_project_page`.
- [x] AC-10: `capabilities.test.ts`: `onboarding.json` has windows exactly
      `["onboarding"]` and exactly the permissions of §3.5 (including
      `notification:allow-is-permission-granted` once SPEC-0015 is in); `settings.json` gains
      exactly the five of §3.5; `main.json` has none of the seven new commands;
      SPEC-0013 AC-11's invariants (every `allow-*` maps to a `build.rs`
      command, every command granted somewhere, no `core:default`/`core:window:*`)
      still hold.
- [x] AC-11: The parity test passes with the 21 keys of §3.13;
      `onboarding.title` is in `onboarding::KEYS`.
- AC-12 (**dropped** 2026-12-21, SPEC-0026, not passed) (part: window, title, `Foreground`, log seen; flash and centring: owner): First launch (screen): with no settings file, the onboarding window
      appears centred within 2 s of launch, titled "Bem-vindo ao Breathbar", no
      white flash; the Dock shows Breathbar and `lsappinfo` prints
      `type="Foreground"`; the log has `onboarding: shown (first launch)`.
- AC-13 (**dropped** 2026-12-21, SPEC-0026, not passed): "Começar" (screen): the window closes, within 1 s the Dock icon is
      gone (`type="UIElement"`), the panel is open under the menu bar icon and
      still open 3 s later (no `panel: hidden (ResignedKey)` in the log), the
      settings file has `"onboarded":true`. Quit and relaunch: no onboarding.
- AC-14 (**dropped** 2026-12-21, SPEC-0026, not passed): Red close button on a fresh file: the window closes, no panel opens,
      the file has `"onboarded":true`. Same with Cmd-W.
- AC-15 (**dropped** 2026-12-21, SPEC-0026, not passed): Language (screen): choosing English in onboarding changes its text
      and window title at once; the tray tooltip is English.
- [ ] AC-16: Login-item states (screen, fake service): `off` → switching on shows
      it checked and the log has `login item: Off → On`; with Settings opened from
      the panel while onboarding is open, Settings shows it on too (event); `approval` → the
      note and button appear, and the button opens System Settings at Login
      Items & Extensions (screenshot; record the pane's on-screen name in §7); `unavailable` → disabled with its hint; `fail` → the error line.
      (Since SPEC-0026 all of it is checked in Settings only.)
- AC-17 (**dropped** 2026-12-21, SPEC-0026, not passed): Two windows (screen): onboarding open, open Settings from the panel:
      one Dock icon; close Settings → icon stays; close onboarding → icon gone,
      `type="UIElement"`. Reopen (`open Breathbar.app`) with onboarding open
      focuses it and shows no panel.
- AC-18 (**dropped** 2026-12-21, SPEC-0026, not passed): Keyboard only (screen): Tab reaches the switch, the language radios
      and "Começar" in that order with a visible focus ring; Space toggles the
      switch; arrows change the language; Return on "Começar" finishes.
- [ ] AC-19: Sizes (screen): onboarding and Settings show no clipped text at
      Normal / Grande / Muito grande in pt-BR and English; each window fits the
      work area (`fitted_height`) and, where `height_for` exceeds it, the
      content scrolls and every group is reachable. (The onboarding half is
      dropped, SPEC-0026. Since SPEC-0025 Settings is 720 × 520, 820 × 580 or
      920 × 640 pt, with a sidebar.)
- [ ] AC-20 (**owner check**, owner present; the agent may drive it once the
      owner says go in chat): real SMAppService with the ad-hoc signature. Run it
      **after** AC-24–AC-26 when SPEC-0024 is available, otherwise whenever the
      owner chooses (§6 explains the ordering risk). Steps:
      1. `sfltool dumpbtm | grep -A8 io.github.guilhermeeng99.breathbar` →
         record (expected: nothing).
      2. Copy the debug bundle to the session scratchpad and re-sign it
         `codesign --force --deep -s -`; launch it without the fake.
      3. Settings: switch on → state `on`. Expected side effects: a macOS
         "Login Item Added" / background-item notification, and an entry
         "Breathbar" in System Settings › General › Login Items & Extensions
         while on (screenshot). Switch off → `off` and the entry is gone.
      4. Also record what the un-re-signed debug bundle does (`get_login_item`
         and one enable attempt, then disable).
      5. Cleanup: unregister (switch off) if still on, quit Breathbar,
         `/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -u <scratch copy>`,
         delete the scratch copy.
      6. `sfltool dumpbtm | grep -A8 io.github.guilhermeeng99.breathbar` again →
         record. Any leftover record (ad-hoc signer, disposition) goes into §7
         and an owner-checklist line.
      Record the error domain/code if any step fails.
- AC-21 (**dropped** 2026-12-21, SPEC-0026, not passed): Memory (NFR-1): after closing onboarding and waiting 60 s, the
      WebContent process count is back to the panel-only baseline and the total
      footprint is within +10 MB of it (method of SPEC-0013 AC-21).
- [x] AC-22: `cargo clippy`, `cargo test`, `bun run typecheck`, `bun run test`
      pass; the only new crate is `objc2-service-management` with the features of
      §3.1 and no new transitive crate in `Cargo.lock`; no new npm package; every
      file in §3.15 under 400 lines.
- AC-23 (**dropped** 2026-12-21, SPEC-0026, not passed) (**owner check**): VoiceOver reads the onboarding top to bottom
      (heading, states with their words, privacy, switch with its hint, language,
      button) and the approval note when shown; light and dark look right; the
      wording of §3.13 reads naturally (design choice).
- [ ] AC-24 (**owner check**, needs SPEC-0024): first run
      `sfltool dumpbtm | grep -A8 io.github.guilhermeeng99.breathbar` and record
      it (a leftover ad-hoc record from AC-20 is noted, §6). A bundle signed with
      the project certificate, in `/Applications`: switch on, log out and in → Breathbar
      starts and the menu bar icon appears; Login Items shows "Breathbar" with its
      icon. Fails → §3.6 fallback, spec updated.
- [ ] AC-25 (**owner check**, needs SPEC-0024): replace that app with a second
      build signed with the same certificate: the switch still reads on, and
      Breathbar starts at the next login. Fails → §3.6 "Updates" rule.
- [ ] AC-26 (**owner check**): with the item on, switch Breathbar off in System
      Settings › General › Login Items & Extensions, then focus Breathbar's Settings: it shows the
      approval note (or "off"; record which), and the button opens Login Items.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1–AC-3 | `cargo test login_item::` | yes |
| AC-4 | `cargo test settings::` | yes |
| AC-5 | `cargo test app_windows:: panel::` | yes |
| AC-6–AC-9 | Vitest: `login-item.test.ts`, `use-login-item.test.ts`, `login-item-switch.test.tsx`, `onboarding-app.test.tsx`, `about-section.test.tsx`, `settings-app.test.tsx`, `root.test.tsx` | yes |
| AC-10, AC-11 | `capabilities.test.ts`, `locales.test.ts`, SPEC-0006 key test | yes |
| AC-12–AC-19 | debug bundle, fake service, screenshots, `lsappinfo`, log | agent |
| AC-20 | re-signed debug bundle, real SMAppService, System Settings screenshot, `sfltool dumpbtm` before/after, `lsregister -u` | owner present (agent may drive on the owner's go) |
| AC-21 | `footprint`, `pgrep` | agent |
| AC-22 | CI, `cargo tree`, `wc -l` | yes |
| AC-23–AC-26 | owner | no |

## 6. Risks and open questions

- **`NotFound` for an unregistered main app.** Apple documents `NotFound` as "an
  error occurred", but it is what this Mac returns before the first
  registration. Mapping it to `Off` keeps the switch usable. If `register`
  returns no error but the status stays `NotFound` (the likeliest silent
  failure), `set` re-reads once after 300 ms and then reports `Err(Failed)`
  (§3.2), so the user is told instead of seeing the switch flip back.
- **Ad-hoc vs self-signed.** Not verified for registration during spec writing:
  registering changes the user's Login Items, which research must not do. AC-20
  (ad-hoc) and AC-24/AC-25 (self-signed) decide it; the fallback is ready in §3.6.
- **AC-20 is an owner-present check, not an autonomous one.** Registering is
  undone by unregistering, but not cleanly: macOS posts a user-visible
  notification; Background Task Management keeps its own record keyed by bundle
  id and signer (here an ad-hoc cdhash with no team or certificate), and
  unregistering may not remove it; the scratch copy stays known to
  LaunchServices for the production bundle id until `lsregister -u`, so
  `open -b` / Reopen could resolve to it. Doing that on the owner's Mac while
  the owner is away is a system-settings change the research brief forbids and
  the process doc does not clearly allow, so AC-20 waits for the owner, lists
  the side effects and the full cleanup, and records `sfltool dumpbtm` before
  and after. A leftover ad-hoc BTM record could make AC-24–AC-26 show a
  duplicate or stale entry or inherit `NeedsApproval`; hence AC-20 runs after
  them when possible, and AC-24 starts by recording `sfltool dumpbtm`.
- **Onboarding "Começar" and app hiding** (review finding marked uncertain;
  decided). SPEC-0013's `dock::hide` hides the app when it is active and the
  panel is not visible, which is exactly the state right after "Começar"; the
  panel could then flash and close when the previous app's activation lands
  (§3.8). Not observed yet (nothing is built), but the guard is cheap, so
  `dock::release` takes `panel_next` and skips `NSApp.hide` in that one case
  (pure predicate in AC-5; AC-13 checks the panel stays open for 3 s). If AC-13
  still shows the panel closing, the follow-up is to show the panel before
  releasing the Dock icon.
- **Error domain.** Only one error was observed (`SMAppServiceErrorDomain`,
  code 1). If register errors arrive in another domain, they are classified
  `Failed` (same UI text), and AC-20 records the domain for a follow-up.
- **Approval state after switching off in System Settings.** Whether macOS then
  reports `RequiresApproval` or `NotRegistered` for the main app is unknown;
  AC-26 records it. Both map to a correct UI.
- **Onboarding at login.** If the settings file is lost while launch at login is
  on, onboarding appears at login. Rare and harmless (it shows the switch on).
- **Updater (M6).** A re-registration on version change may be needed (§3.6);
  AC-25 tells.
- **Contract changes** to SPEC-0013: `Settings.onboarded` (declared last) and the AC-1 string,
  `apply::update` (signature shared with SPEC-0015), `dock::release(app, closing, panel_next)`, `app_windows` replacing
  `settings_window::{is_open, focus_if_open}`, extracted editor hook and language
  fieldset, `settings.json` capability additions, re-tuned `height_for`.
  SPEC-0012: `open_project_page` and `PROJECT_URL` added to `system_links.rs`,
  `acl_lists_commands` extended. requirements.md FR-1 now names both windows.
- **Shared pieces with SPEC-0015** (merge order free): `update`'s signature,
  the TS `PatchKey`, the hand-written `Default`, `focus` tracking of the
  onboarding window, the `onboarding.json` notification grant, and the
  `is_available` read order. A change to any of them must be mirrored in
  SPEC-0015.
- **Task brief vs SPEC-0013**: the brief mentions `tauri-plugin-store` settings;
  SPEC-0013 replaced the plugin with its own `std::fs` file, which this spec
  extends.

**Evidence** (2026-12-20, macOS 27.0.1, Apple Silicon): `objc2-service-management`
0.3.2 (latest on crates.io; `cargo info`), read from
`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/objc2-service-management-0.3.2`:
`Cargo.toml` features, `src/generated/SMAppService.rs` (methods and header text
quoted in §3.1, §3.6), `src/generated/SMErrors.rs` (codes). Scratch project in
the session scratchpad (not the repo), with the features of §3.1: builds against
`objc2` 0.6.5 / `objc2-foundation` 0.3.2 with no other crate; `mainAppService().status()`
→ `SMAppServiceStatus(3)` for a bare binary and for an ad-hoc signed `.app`
(bundle id `test.scratch.smapp`, opened with `open`); `unregisterAndReturnError()`
on that unregistered app → `Err`, domain `SMAppServiceErrorDomain`, code 1,
"Operation not permitted", status unchanged. No registration, no keychain, no
certificate was created; the test bundle was deleted. `codesign -dv` of the
repo's current debug bundle (§3.6). tauri 2.13.1 `PackageInfo`/`package_info`
(`src/app.rs:985`, tauri-utils 2.11.1 `src/lib.rs:50`); `objc2-foundation` 0.3.2
`NSBundle.rs:39,156,361`, `NSError.rs:202,206`. Pane name: `LoginItems.appex`
`Localizable.loctable` (en "Login Items & Extensions", pt_BR "Itens de Início
de Sessão e Extensões"), read with `plutil`, nothing changed. `sfltool`
(`/usr/bin/sfltool`, verb `dumpbtm`) and `lsregister` (LaunchServices.framework
`Support/`) exist on this Mac; neither was run against Breathbar.

## 7. Verification

```bash
(cd src-tauri && cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked)
npx -y bun@1.4.5 install --frozen-lockfile && npx -y bun@1.4.5 run typecheck && npx -y bun@1.4.5 run test && npx -y bun@1.4.5 run build
npx -y bun@1.4.5 tauri build --debug
S=<scratchpad>/run0016; APP=src-tauri/target/debug/bundle/macos/Breathbar.app
open -n --env BREATHBAR_SETTINGS=$S/settings.json --env BREATHBAR_LOGIN_ITEM=off \
  --env BREATHBAR_DISK_HISTORY=$S/disk-history.json --env BREATHBAR_SCAN_HOME=$S/home \
  --env BREATHBAR_SCAN_CACHE=$S/cache "$APP"
lsappinfo info -only ApplicationType "$(lsappinfo find pid=<pid>)"
grep -E "login item|onboarding|dock:" ~/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log
```

Results (2026-12-20, macOS 27.0.1):
- `cargo test`: 404 passed (16 ignored live tests), including
  `login_item::tests` (AC-1–AC-3), `settings::tests` (AC-4),
  `app_windows::tests`, `dock::tests`, `panel::tests` (AC-5),
  `system_links::tests` (AC-9 Rust side), `i18n::tests` (AC-11 key test).
  `clippy -D warnings` and `fmt --check` clean.
- Vitest: 42 files, 667 tests (AC-6–AC-11). `typecheck` and `build` clean.
- AC-22: `cargo tree -p objc2-service-management` builds only `objc2` 0.6.5 and
  `objc2-foundation` 0.3.2 (both already locked). `Cargo.lock` gains the
  crate and, as a lock-only entry, `objc2-security` 0.3.2: Cargo locks every
  optional dependency regardless of features, so it is never compiled
  (`cargo tree -i objc2-security` prints nothing). No npm package. Every file
  of §3.15 is under 400 lines (largest new: `login_item/tests.rs` 330).
- AC-12 (part): the debug bundle with a missing scratch settings file logged
  `login item: fake service (off)` → `onboarding: shown (first launch)` →
  `dock: Regular` within 20 ms of `started`; `lsappinfo` printed
  `type="Foreground"`; the window "Welcome to Breathbar" (English: the system
  language of this Mac) was 480 × 610 pt at (615, 220), content as §3.11
  (screenshot of the agent's own window). The agent could not click into it
  (another Space, behind a full-screen app; no full-screen control taken), so
  AC-13–AC-19 and AC-21 are owner checks with exact steps in
  `docs/owner-checklist.md`. The instance was killed before closing the window,
  so the scratch file never got `onboarded`; the real `settings.json`, the
  real disk history, the home folder and Login Items were never touched.
- Heights (dev preview, `?window=onboarding|settings&login=…`, measured with
  `scrollHeight`): onboarding at 480 pt, switch off: pt-BR 597 / 713 / 919,
  en 597 / 687 / 835 → `height_for` 610 / 725 / 930. Settings at 440 pt with
  mode C, a two-line error line, the login row and "Sobre": pt-BR 848 / 998 /
  1154, en 829 / 976 / 1103 → 860 / 1010 / 1165.
- Pane name for AC-16: not recorded (owner check).

## 8. Implementation log

- **Done:** `login_item/{mod,service,apply,tests}.rs` (pure mapping,
  `needs_call`, `classify`, `is_available` + `BundleInfo` seam; real
  `SmAppService`, `MainBundle`, debug `FakeService`; `LoginItemState` with the
  injected re-read delay and an `emit` callback so AC-3 runs without an
  `AppHandle`); `app_windows.rs`; `dock::release`/`should_hide_app`;
  `onboarding.rs`; `settings::apply::{update, UpdateError, mark_onboarded}`
  and `SettingsState::change`; `Settings.onboarded`; seven commands, build.rs
  manifest, `capabilities/onboarding.json`, five grants in `settings.json`;
  frontend `login-item.ts`, `use-login-item.ts`, `LoginItemSwitch`,
  `OnboardingApp`, `AboutSection`, extracted `use-settings-editor.ts`,
  `language-fieldset.tsx`; 21 strings per locale; dev preview gains
  `?window=onboarding` and `?login=<state>`.
- **Deviations:**
  - `src/settings-window/radio-group.tsx` (new, 54 lines): the `Group`
    component moved out of `settings-app.tsx` so `LanguageFieldset` can reuse
    it without importing the Settings app.
  - The onboarding window also resizes on a text-size change made in Settings
    while it is open (spec: retitle only); cheap and keeps AC-19 true.
  - AC-2's `rg 'bundleIdentifier\(' src-tauri/src`: besides the seam
    (`MainBundle::bundle_identifier`, used only to `warn!` when it differs from
    the Info.plist id), it also finds `processes/bundle.rs` and `quit/os.rs`,
    which read other apps' bundles (`NSBundle(path)` / `NSRunningApplication`),
    not the main bundle. The test instead pins that `login_item/mod.rs`,
    `apply.rs` and `lib.rs` never call it and `service.rs` calls it once.
  - The `error!("login item: register returned no error but status is {raw}")`
    line is logged by `LoginItemState::set` (it knows the raw status);
    `classify` stays pure. AC-3 asserts the result and the event, not the log
    line.
  - `Cargo.lock` gains `objc2-security` as a lock-only entry (see §7).
  - `height_for` (both windows) is clamped by the existing `fit` to the work
    area; at Grande/Muito grande the Settings window is taller than most laptop
    screens and scrolls there (owner decision listed in AC-19's checklist
    line).
- **Problems → solutions:**
  - `system_links::acl_lists_commands` asserted that `settings.json` had no
    `allow-open-*`; SPEC-0016 grants `allow-open-login-items-settings` and
    `allow-open-project-page` there. The test now checks the panel-only
    targets stay out of `settings.json` and that `open_project_page` is
    granted only to Settings.
  - `SettingsState::update(patch)` was SPEC-0013's chain entry point; it became
    `change<E>(f)` (the shared fallible closure under the lock) with a
    test-only `update(patch)` wrapper so SPEC-0013's tests keep their shape.
  - The Browser pane's `preview_start` wanted a `launch.json` outside the
    worktree; the agent ran Vite itself on port 14216 and attached to it.
- **Follow-ups:** SPEC-0015 (merging in parallel) must add
  `notification:allow-is-permission-granted` to `onboarding.json`, feed
  onboarding window events to `notify::focus` (`TRACKED = app_windows::LABELS`),
  add `onboarded: false` to its hand-written `Default`, keep `PatchKey`
  without `"onboarded"`, reuse `apply::update`/`UpdateError` unchanged, call
  `set_application` after the `LoginItemState::launch` read in `setup`, pin
  the full `to_json(default)` golden and retune `height_for` with the
  notifications group.
- **Merge with SPEC-0015 and SPEC-0019** (rebased onto both, 2026-12-20; both
  merged first, so the follow-ups above were done here):
  - Field order: SPEC-0019 §3.7 (written after this spec) puts its opt-ins
    right after `onboarded`, so `onboarded` is no longer last:
    `… trayMetric, notificationsEnabled, mutedApps, onboarded, scanDownloads,
    scanNodeModules`. Golden:
    `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"onboarded":false,"scanDownloads":false,"scanNodeModules":false}`.
    AC-4's test now checks `"mutedApps":[],"onboarded":false,"scanDownloads"`
    instead of "last"; hand-written `Default` and redacting `Debug` list
    `onboarded`; `merged` keeps it; TS `PatchKey` still excludes it.
  - Apply chain: SPEC-0015/0019 had merged `update<E>` with SPEC-0019's
    testable `update_with` (step 8a); this spec's `SettingsState::change` is
    that `SettingsState::apply` (same contract), its `onboarding::on_settings_changed`
    joined steps 4–8 (`app_steps`) and takes `&Settings` (no longer `Copy`);
    `mark_onboarded` maps errors through the shared `save_error`; one
    `UpdateError<E>` (this spec's `Clone, Copy` derive kept).
  - `notify::focus::TRACKED = &app_windows::LABELS`; `onboarding.rs` feeds its
    window events to `notify::focus::on_window_event` (test
    `onboarding_focus_counts`); `onboarding.json` grants
    `notification:allow-is-permission-granted` (capabilities test: 11
    permissions; settings.json 14). `LoginItemState::launch` (the
    `is_available` read) stays first in `setup`, before
    `notify::deliver::setup_live`. Setup reads `onboarded` from the managed
    state (the loaded `Settings` moved into it).
  - Settings: SPEC-0015's `is_open` replaced by `window(app).is_none()`
    (moved to `app_windows`); `settings-app.tsx` keeps this spec's refactor
    (`useSettingsEditor`, `RadioGroup`, `LanguageFieldset`) and adds
    "Notificações" after "Idioma" and "Armazenamento" after "Início de
    sessão", before "Sobre"; the save error line moves after
    "Armazenamento" (the last group saved through `set_settings`);
    `pick` takes `string | boolean`.
  - `height_for` (Settings) re-measured with every group (dev preview, 440 pt,
    pt-BR, mode C, 3 muted apps, `login=needsApproval`, one-line error):
    1261 / 1563 / 1815 pt, plus one error line → 1290 / 1595 / 1850 (the
    largest of the three specs' needs, now additive). Every size clamps on a
    1440x900 screen with the Dock and scrolls.
- **Code review fixes (2026-12-20)** (independent review of the diff against
  `main` after the merge; Rust login-item mapping, `classify`, the launch
  path, onboarding-once, settings integrity, Dock/activation and the ACLs
  held up):
  - The switch started as an enabled, unchecked "off" until `get_login_item`
    answered, so a quick click acted on a guess (an item that was on got
    `enabled: true`, a no-op, while the user meant to switch it off) →
    `useLoginItem` reports `busy` until the first read answers and `toggle`
    is ignored until then. Regression tests `is disabled until the first read
    answers` (login-item-switch.test.tsx) and `toggle before the first read
    does nothing` (use-login-item.test.ts).
  - `get_login_item` is not serialised with `set_login_item` in Rust (only
    `set` takes the lock), so a focus read that started before a change, or
    before the other window's `login-item:changed`, could answer last and
    put the old state back → a generation counter bumped by every change
    (start and end) and every valid event; a read applies only if nothing
    happened since it started (and never while a change is in flight).
    Regression test `a read that answers after a change or an event is
    dropped`.
  - Two failed changes in a row kept the same `role="alert"` element, so
    VoiceOver announced only the first (the bug SPEC-0013's code review fixed
    for the save line) → `failures` count as the alert's `key`. Regression
    test `each failure remounts the alert`.
  - Not changed: quitting with Cmd-Q while onboarding is open may exit before
    the background `mark_onboarded` save finishes, so onboarding can show
    again next launch; §3.8 counts closing (button, Cmd-W, Começar) as seen,
    not quitting.
- **Owner's Mac check fix (2026-12-20):** on the signed release build in
  `/Applications` (macOS 27, English, Normal text size) the "Welcome to
  Breathbar" window (480 × 610 pt) cut the bottom ~10 pt of "Get started"
  and showed no bottom padding.
  - Cause: the window was sized to the preview's measured content (597 pt)
    with only 13 pt to spare, and the button was the last item of the
    scrolling content: any extra height pushed it under the bottom edge,
    and the overlay scrollbar gave no hint. The real window's content was
    about 610 + 10 (cut) + 16 (padding) ≈ 636 pt, ~39 pt more than the
    preview; the new 48 pt margin covers that.
    The preview itself still measures 597 pt in both Chromium and a
    WKWebView on macOS 27, so the exact source of the difference was not
    reproduced outside the app.
  - Fix: "Get started" moved into a footer (`.onboarding-actions`) outside
    the scroll container: `main.onboarding-window` is a flex column, the
    content (`.settings-scroll`, `min-height: 0`) takes the rest and
    scrolls, the footer (`flex: none`, padding `0.75rem 1.25rem 1rem`, a
    separator line on top) never does. The button is always whole and keeps
    its bottom padding at any height, including when `fit` clamps the
    window to a short screen. Tab order unchanged (switch → language →
    Get started).
  - Heights re-measured (dev preview with mocked IPC, `?window=onboarding&lang=…&text=…&login=…`,
    480 pt wide, scroll container `scrollHeight` + footer `offsetHeight`;
    Chromium in the Browser pane and an offscreen `WKWebView` gave the same
    numbers):

    | Text size | en (off) | pt-BR (off) | en / pt-BR `needsApproval` | `height_for` |
    | --- | --- | --- | --- | --- |
    | Normal | 613 | 613 | 692 / 692 | 610 → **665** |
    | Grande | 705 | 731 | 796 / 845 | 725 → **780** |
    | Muito grande | 856 | 940 | 958 / 1068 | 930 → **990** |

    `height_for` = max of the two locales with the switch off + 48 pt
    (`HEIGHT_MARGIN`), rounded up to 5 pt; `unavailable` is the same as off
    or shorter. The approval note (`needsApproval`, after a user action) and
    a save-error line are taller: there the content scrolls and the footer
    stays. On a 1440 × 900 screen with the Dock, Grande and Muito grande are
    clamped to 772 pt and scroll.
  - Regression tests: Rust `heights_leave_a_margin_above_the_measured_content`
    (every size ≥ measured + 48) and the `fit` value at Normal (665);
    Vitest `%s: the start button is in a footer outside the scrolling
    content` (pt-BR and en) and `the footer never shrinks and the content
    scrolls above it` (settings.css rules).

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M4 planning. Decisions: macOS is the source of truth for launch at login (no stored flag); `NotFound` = off and no `unregister` when already off (observed behaviour); fake service for screen checks so the agent never touches Login Items except the reversible AC-20; LaunchAgent fallback specified, built only if the self-signed checks fail; `onboarded` in SPEC-0013's settings file, not settable through `set_settings`; closing onboarding in any way counts as seen; "Começar" opens the panel; language choice added to UX §5; "Sobre" group delivered here as SPEC-0013 planned |
| 2026-12-20 | Revised after independent review | AC-20 moved to the owner checklist (owner present; agent may drive on the owner's go): a real registration posts a notification, leaves a Background Task Management record keyed to an ad-hoc signer and a LaunchServices entry for the production bundle id, which could skew AC-24–AC-26, so it is not a reversible autonomous step; AC-20 now lists the side effects, records `sfltool dumpbtm` before/after, cleans up with `lsregister -u` and deleting the copy, runs after AC-24–AC-26 when possible, and AC-24 records `sfltool dumpbtm` first (§3.3, §3.6, §4, §5, §6). Register with no error but status still off → re-read after 300 ms, then `Err(Failed)` with `error!` instead of a silent `Ok(Off)` (§3.2, §3.3, AC-2, AC-3). Strings no longer hard-code the pane path (renamed "Login Items & Extensions" in macOS 15; verified in `LoginItems.appex`); button "Abrir Itens de Início de Sessão" (§1, §3.10, §3.13, AC-16, AC-26). `dock::release(app, closing, panel_next)` skips `NSApp.hide` when the panel is about to show (uncertain finding, decided in §6; AC-5 predicate, AC-13 "stays open 3 s"). Soft merge order with SPEC-0015/0017 for the `to_json` golden, `height_for` and the refactored `settings-app.tsx` (header, §3.7, §3.9, §3.12). DR wording `certificate root` per SPEC-0024 (§3.6). Docs to update gains requirements.md FR-1, overview `dock.rs` comment, SPEC-0012. New checks: 0 register/unregister calls at launch (AC-3), `PROJECT_URL` pinned and `open_project_page` in `acl_lists_commands` (AC-9) |
| 2026-12-20 | Cross-spec consistency pass (M4) | `is_available` reads the Info.plist id (`objectForInfoDictionaryKey("CFBundleIdentifier")`, objc2-foundation 0.3.2 `NSBundle.rs:376-378`, downcast via objc2 0.6.5 `retained.rs:325`) before SPEC-0015's `set_application`, not `bundleIdentifier()` which SPEC-0015's swizzle can turn into `com.apple.Terminal`; AC-2 fakes that case (§3.2, header). `update` now has SPEC-0015's shared fallible signature `update<E>(app, FnOnce(&Settings) -> Result<Settings, E>) -> Result<SettingsView, UpdateError<E>>`, `set`/`mark_onboarded` use `Infallible` (§3.7). Canonical field order shared with 0015/0017: `onboarded` declared last; AC-4 checks it is last instead of one exact string; full golden given; hand-written `Default` gains `onboarded` if SPEC-0015 is in; TS `SettingsPatch` is the shared `Pick<…, PatchKey>` without `onboarded`. `onboarding.json` grants `notification:allow-is-permission-granted` once SPEC-0015 is in (§3.5, AC-10). Onboarding window events feed SPEC-0015's `notify::focus` (§3.8, AC-5) so a notification during onboarding is `Drop(AppActive)`. §4 preamble notes debug bundles stay in notification dry run. Step 9 logs through SPEC-0015's redacting `Debug`. §6 lists the shared pieces | Verified cross-spec review findings (SPEC-0015/0017) |
| 2026-12-20 | Implemented; status In progress (owner checks pending) | AC-1–AC-11 and AC-22 verified, AC-12 in part (§7); AC-13–AC-19 and AC-21 moved to the owner checklist (the agent could not interact with its window); AC-20, AC-23–AC-26 owner. Deviations in §8: `radio-group.tsx`, onboarding resize on text size, AC-2's `rg` scope, `error!` in `apply`, lock-only `objc2-security`, heights 610/725/930 and 860/1010/1165 |
| 2026-12-20 | Code review fixes | `useLoginItem`: busy (switch disabled) until the first status read; stale `get_login_item` reads dropped after a change or `login-item:changed` (generation counter); the login error line remounts per failure (`failures` key) so VoiceOver re-announces it. Each with a regression test (§8). Merge with SPEC-0015/0019 recorded in §8 |
| 2026-12-20 | Owner Mac check: "Get started" clipped | "Get started" moved to a footer outside the scrolling content; heights re-measured in the dev preview (613 / 731 / 940 pt) and set to 665 / 780 / 990 (+48 pt margin); regression tests in Rust and Vitest (§8) |
| 2026-12-21 | AC-19: "no scrollbar" replaced by "fits the work area, content scrolls where `height_for` exceeds it, every group reachable" | Docs refresh: Settings heights (1500 / 1860 / 2170 since SPEC-0022) clamp to the work area on most screens |
| 2026-12-21 | Onboarding part superseded by [SPEC-0026](SPEC-0026-remove-onboarding.md) | Owner decision: no welcome window; first launch only shows the menu bar icon, everything to configure is in Settings. The onboarding window, its commands and capability, the `onboarded` field and the `onboarding.*` keys are gone; `dock::release` lost `panel_next`. AC-8, AC-10 (onboarding part), AC-12–AC-15, AC-17, AC-18, AC-19 (onboarding part), AC-21 and AC-23 are dropped; launch at login (AC-1–AC-3, AC-6, AC-7, AC-9, AC-16, AC-20, AC-24–AC-26) is unchanged |
| 2026-12-24 | The ACs that SPEC-0026 dropped lose their box and say so in §4 (AC-12 to AC-15, AC-17, AC-18, AC-21, AC-23; the onboarding halves of AC-16 and AC-19). AC-8 and the onboarding part of AC-10 stay ticked as history. A hint for AC-24, not proof, waiting for the owner: on the installed 1.0.1 the log has `login item: Off → On` (2026-12-23) and `Breathbar 1.0.1 started` within 3 minutes of both restarts of 2026-12-24; but it also started about a minute after a restart on 2026-12-23, before the switch was on | An open box on a removed window looked like pending work. Post-release audit: checks must match the UI that ships |
