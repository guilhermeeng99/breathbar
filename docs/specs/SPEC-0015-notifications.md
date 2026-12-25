# SPEC-0015: Notifications

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending) |
| Milestone | M4 |
| Requirements | FR-50, FR-51; health-model "Notification policy"; UX §7 (and the §4 "Notificações" row, the §3.3 expanded row); NFR-1, NFR-2, NFR-4, NFR-5, NFR-6, NFR-7, NFR-9 (checked on a self-signed bundle), NFR-10 |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md), [ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md) |
| Depends on | SPEC-0002 (`panel::reopen`), SPEC-0006 (`Catalog`, `I18n`, `format_disk`, the tray's culprit display-name rule), SPEC-0007 (`HealthReport`, `Dims`, `Reason`, `cpu_hot_apps`, `TrayPublisher`; two additions in §3.2), SPEC-0008 (`atomic_file`/`forecast_io` move-aside helper), SPEC-0009 (`panel::is_visible`), SPEC-0010 (`verdict.sentence.*` keys), SPEC-0011 (app rows and their expansion; one change in §3.8), SPEC-0013 (settings file, `SettingsState` apply chain, `settings:changed`, the Settings window, both capability files). Implemented **after SPEC-0013** is merged. Shares one contract with SPEC-0014: SPEC-0011 rule 9 and the expanded region of an app row (§3.8 "Expanded region", same text as SPEC-0014 §3.1 item 2); either may merge first, and the second updates the other's `app-row.test.tsx` cases. **Soft order with SPEC-0016 and SPEC-0017**: merge order among them is free; they share the `Settings` field order, the hand-written `Default`, the TS `SettingsPatch` `Pick`, `settings::apply::update`, `focus.rs` window tracking and the `notification:allow-is-permission-granted` grant on every WebView capability (§3.6, §3.7, §3.10); whichever merges first introduces a shared piece and the next reuses it; the last of 0015/0016/0017 to merge pins the full `to_json(default)` golden and retunes `height_for` for the tallest state. SPEC-0016 §3.2 reads the Info.plist bundle id, which this spec's swizzle does not touch (§3.6 "Attribution"). Signed-bundle checks use SPEC-0024's `scripts/sign-local.sh --debug` (AC-20a) |
| Branch / PR | `spec/0015-notifications` / #31 |
| Created / Done | 2026-12-20 / — (implemented 2026-12-20; live delivery checks pending) |

## 1. Summary

Breathbar tells the user, rarely and calmly, when something needs attention
while the panel is closed: the disk is (almost) full, the Mac has been
overloaded for 2 minutes, or an app has been burning the processor in the
background. A pure Rust **notification policy** reads each `HealthReport` and
applies the health model's rules: which events notify, their hysteresis (re-arm),
their cooldowns on wall-clock time, a cap of 3 per 24 hours, and the user's
choices (notifications off, muted apps). Cooldowns and the cap survive restarts
in a small state file. Delivery uses `tauri-plugin-notification` 2.8.1, which on
macOS posts plain title + body notifications through the legacy
`NSUserNotificationCenter`. A click opens the panel. Focus and Do Not Disturb
are handled by macOS. The Settings window gains a "Notificações" group (on/off
and the muted apps list), and every app row in the panel's expanded view gets
"Não avisar sobre este app".

## 2. Scope

**In scope**
- `src-tauri/src/notify/`: the pure policy, its persisted ledger, the text of
  each notification, and delivery through the plugin (§3.3–§3.6).
- Two additions to SPEC-0007's report: `DimState.clearing` and
  `HealthReport.runaways` (§3.2).
- Settings: `notificationsEnabled`, `mutedApps`, the `set_app_muted` command
  (§3.7). Settings window group and the panel's mute toggle (§3.8).
- Catalog keys in both locales (§3.9). Capabilities and the ACL manifest (§3.10).
- Debug-only hooks for dry runs and test notifications (§3.6).
- Manual checks on a bundle: delivery, click, attribution, energy (§4).

**Out of scope**
- Action buttons ("Sair do Docker", "Ignorar hoje"): FR-52, P2.
- `UNUserNotificationCenter` (authorization prompt, interruption levels). It is
  the fallback if AC-14 or AC-20a/b fails (§6), in its own conditional future
  spec, with no number yet (§6 "Deprecated API").
- Any notification from the WebView: the JS API is not granted (§3.10).
- Sounds: notifications are silent (calm product; macOS still lets the user
  change the style).
- Notifications for Strained memory/CPU/thermal, spikes, recovery, or the disk
  forecast (health model).

## 3. Design

### 3.1 Data flow

```mermaid
flowchart LR
    S[Sampler tick] --> P[TrayPublisher::publish]
    P -->|step| E[HealthEngine]
    E -->|real HealthReport| R[tray render]
    E -->|real HealthReport| N[Notifier::observe]
    N -->|NotifyInput| Pol[NotifyPolicy::step<br/>pure]
    Pol -->|Deliver / Drop| N
    N -->|ledger changed| F[(notify-state.json)]
    N -->|title, body| D[deliver: plugin or dry run]
    D -.->|click 'tap'| Pan[panel::reopen]
```

`TrayPublisher` (SPEC-0007 §3.10) gains a `notifier: Notifier` field. After
`render`, on the sampler thread:

```rust
if let Some(r) = &report {   // the engine's report, never `shown_report`/forced
    let visible = panel::is_visible(&self.app);            // before any lock (SPEC-0009)
    let active = notify::focus::app_active();              // an atomic, no AppKit call (§3.6)
    let prefs = settings::apply::notify_prefs(&self.app);  // { enabled, muted keys }
    let known = state.latest.as_ref().is_some_and(|s| s.disk.is_some());
    self.notifier.observe(&self.app, r, known, visible, active, &prefs,
                          Instant::now(), sampler::system::now_unix());
}
```

`BREATHBAR_FORCE_LEVEL` therefore never notifies: the policy reads the real
report, as the engine's log lines do.

### 3.2 Additions to SPEC-0007's report

| Addition | Meaning | Why |
| --- | --- | --- |
| `DimState.clearing: bool` | True when the dimension's level is kept **only** by `EXIT_HOLD`: no active rule of that dimension at that level has `Eval::Holds` at this step (each has `clear_since` set). Thermal and storage: always `false` (no hold) | "Critical sustained 2 min" must count the live condition. A 30 s critical-pressure spike is held Critical for 3 more minutes; without this, it would notify after the cause had gone ("never for spikes") |
| `HealthReport.runaways: Vec<Runaway>` with `Runaway { key: String, name: String, since_wall: u64 }` | Every active R6 rule, untruncated, sorted by `key`; `name` is the `AppUsage.name`, `since_wall` the streak start (SPEC-0007 §3.5) | `reasons` keeps only 3 (§3.8 there), so a runaway can be ranked out behind memory, storage and thermal reasons |

`HealthReport::forced` (SPEC-0007 §3.10) copies `runaways` and sets `clearing:
false` on the dimensions it overrides. SPEC-0007's AC tests gain the cases in
AC-9. `Unknown` evaluations (SPEC-0007 §3.6) leave `clear_since` as it was, so
`clearing` stays what it was.

### 3.3 Events and the policy (`notify/policy.rs`, pure)

The health model's table, made exact. `now` is monotonic (`Instant`, awake time,
like the engine's windows); `wall` is Unix seconds (cooldowns and the cap, which
must survive sleep and restarts).

| Event | Fires when (armed) | Disarms | Re-arms | Cooldown (wall) |
| --- | --- | --- | --- | --- |
| `StorageLow` | storage level becomes `Low` and `storage_notified < Low` | `storage_notified = Low` | storage `Ok` **and** the disk is known → `storage_notified = None` | 24 h for `Low` |
| `StorageCritical` | storage level becomes `Critical` and `storage_notified < Critical` (from `Ok` or `Low`: "a worse level") | `storage_notified = Critical` | as above | 24 h for `Critical` |
| `Critical` | `live` has been true for **≥ 120 s** without a break, where `live = (memory.level = Critical ∧ ¬memory.clearing) ∨ thermal.level = Critical` | at once | memory **and** thermal levels ≠ Critical (held levels) continuously for **≥ 600 s** | 4 h |
| `Runaway { key }` | `key` appears in `report.runaways` | per key | `key` not in `report.cpu_hot_apps` continuously for **≥ 600 s** | 4 h per key |

Thresholds live in `notify::thresholds` (not `health::thresholds`, which holds
the health rules): `CRITICAL_SUSTAIN = 120 s`, `CRITICAL_REARM = 600 s`,
`RUNAWAY_REARM = 600 s`, `COOLDOWN_STORAGE = 86 400`, `COOLDOWN_CRITICAL =
14 400`, `COOLDOWN_RUNAWAY = 14 400`, `CAP = 3`, `CAP_WINDOW = 86 400`. The
health model's table is updated to name this module (Docs to update).

**Fire, then decide.** A fired event consumes its arm, then gets exactly one
outcome, checked in this order:

1. notifications off → `Drop(Disabled)`;
2. `Runaway` and its key is muted → `Drop(Muted)`;
3. the panel is visible → `Drop(PanelOpen)` (the user is looking at it);
4. Breathbar is the active app (`app_active`, §3.6) → `Drop(AppActive)`:
   `NSUserNotificationCenter` puts a notification from the frontmost app
   straight into Notification Center without a banner, because
   mac-notification-sys's delegate has no
   `userNotificationCenter:shouldPresentNotification:`
   (`objc/notify.m`, `NotificationCenterDelegate`). Recording it as delivered
   would spend the cooldown and a cap slot on a banner nobody saw;
5. its cooldown has not elapsed → `Drop(Cooldown)`;
6. `CAP` deliveries already recorded in the last `CAP_WINDOW` s → `Drop(Cap)`;
7. otherwise `Deliver`: the event's cooldown is set to `wall` and `wall` is
   added to the cap list.

Nothing is queued: a dropped event is not retried when the panel closes, the
cooldown ends or notifications are turned on. Only `Deliver` touches the
cooldowns and the cap. So the rule is predictable ("once per episode, at most"),
and a dropped event never turns into a late, stale notification (D2, D3).

**Several events in one step** are decided in the order `StorageCritical`,
`Critical`, `StorageLow`, `Runaway` (by key), each one seeing the cap left by
the ones before.

**Sustained and re-arm timers.** `live_since: Option<Instant>` is set on the
first step with `live` and cleared on any step without it; the event fires on
the first step where `now − live_since ≥ CRITICAL_SUSTAIN`. `calm_since` works
the same way for the re-arm. Per runaway key, `cool_since` starts when the key is
missing from `cpu_hot_apps` and is cleared when it is back. An entry is dropped
from the map once it is armed and its key is not in `runaways`.

**The disk must be known.** At launch the engine reports storage `Ok` before the
first disk read (SPEC-0007 §3.5, `disk = None`). The policy re-arms storage only
when `storage_known` is true, so a launch does not undo a persisted
`storage_notified` (D4).

**Clock jumps.** A recorded time later than `wall` (the clock moved back) is
clamped to `wall` when the ledger is loaded and at every step: the cooldown then
restarts from now and lasts at most one period. Never negative, never "forever".

```rust
pub struct NotifyInput<'a> {
    pub report: &'a HealthReport,
    pub storage_known: bool,
    pub panel_visible: bool,
    pub app_active: bool,         // a Breathbar normal window (Settings, onboarding) is focused (§3.6)
    pub enabled: bool,
    pub muted: &'a [String],      // MutedApp keys
    pub now: Instant,
    pub wall: u64,
}
pub enum Event {
    StorageLow { shown_free: u64 },                      // Reason.value of DiskLow
    StorageCritical { shown_free: u64, by_real_free: bool },
    Critical { reason: Option<Reason> },                 // §3.5 picks it
    Runaway { key: String, name: String, minutes: u64 }, // (wall − since_wall) / 60
}
pub enum DropReason { Disabled, Muted, PanelOpen, AppActive, Cooldown, Cap }
pub enum Outcome { Deliver(Event), Drop(Event, DropReason) }
pub struct StepResult { pub outcomes: Vec<Outcome>, pub ledger_changed: bool }

impl NotifyPolicy {
    pub fn new(ledger: Ledger) -> Self;
    pub fn step(&mut self, input: &NotifyInput) -> StepResult;
    pub fn ledger(&self) -> &Ledger;
}
```

`step` reads no clock, no settings and no file. A storage event's `shown_free`
comes from the `DiskLow` / `DiskFull` reason in the report (`value`, SPEC-0007
§3.8); storage reasons rank above CPU and thermal, so they are never truncated
while storage is not Ok. If it is missing anyway, the event uses `0` and
`text.rs` falls back to the body without a number (AC-7).

### 3.4 The ledger (`notify/ledger.rs`, pure; file I/O in `notify/deliver.rs`)

```json
{ "version": 1, "sent": [1797760800], "storageNotified": "low",
  "cooldowns": { "storageLow": 1797760800, "storageCritical": null,
                 "critical": null, "runaway": { "exe:/usr/bin/yes": 1797700000 } } }
```

- File `notify-state.json` next to `settings.json` in `app_data_dir()`. It is
  machine state, not a preference, so it is not in `settings.json` (D5; the
  health model said "settings store", SPEC-0013 §6 allowed either).
- `to_json` prunes `sent` entries older than `CAP_WINDOW` and runaway cooldowns
  older than `COOLDOWN_RUNAWAY`, so the file stays a few hundred bytes.
- `from_json`: missing fields take defaults; `version` ≠ 1, invalid JSON or an
  unknown `storageNotified` value is an error. Load: missing file → empty
  ledger; error → moved aside to `notify-state.bad.json`, empty ledger,
  `error!("notify: state unreadable ({e}), moved aside")` (SPEC-0013 §3.2's
  rule and helper). An empty ledger can at worst repeat one notification per
  event; the cap still holds within the run.
- Saved with `atomic_file::write_atomic` only when `ledger_changed` (a delivery,
  or `storage_notified` changing): a few times a day at most, on the sampler
  thread, like SPEC-0008's history. A failed save logs `error!` and keeps the
  in-memory ledger (documented degradation).
- Debug builds: `BREATHBAR_NOTIFY_STATE=<path>` replaces the path; without it
  the ledger lives in memory only and the real file is never read or written
  (§3.6 "Mode and state path").

Runaway keys contain paths (`exe:<path>`); the file is local, never sent
anywhere (ADR-0005), and keys never appear at `info` in the log.

### 3.5 Text (`notify/text.rs`, pure)

`render(event, locale, catalog) -> (String, String)` with UX §7's strings
(§3.9). Placeholders:
- `{available}`: `format_disk(shown_free, locale)` (SPEC-0006), the same "shown
  free" the panel and tray show.
- `{app}`: the culprit display name, the tray's rule moved to a shared
  `i18n::display_name(culprit_or_name, locale, catalog)` (cause label, then
  `app.system`, else the name cut to 32 characters + `…`). For `Runaway`, the
  same rule from `Runaway.key` and `Runaway.name` (`app_display_name`): a known
  macOS task is named by what it does ("Fotos analisando a biblioteca
  (temporário)"), not by its process name.
- `{minutes}`: integer, ≥ 5 (the runaway rule needs 5 min).
- `Critical` body `{reason}`: the first reason in `report.reasons` that is
  Critical and in the memory dimension (when memory is live) or else the thermal
  one, rendered with SPEC-0010's card sentences: `MemoryPressure` with `value`
  0/none → `verdict.sentence.memory`; `SwapGrowth`, `Swapping`, or
  `MemoryPressure` with `value` > 0 → `verdict.sentence.swap`; `Hot` →
  `verdict.sentence.hotCritical`. A memory reason with a culprit appends
  `notify.critical.culprit` ("Quem mais usa: {app}."). No such reason (ranked
  out) → `notify.critical.generic`.

`notify::KEYS` lists every key Rust uses here (the SPEC-0006 key test resolves
them in both locales).

### 3.6 Delivery (`notify/deliver.rs`)

**Plugin facts** (tauri-plugin-notification 2.8.1, notify-rust 4.19.0,
mac-notification-sys 0.6.16, read from the `.crate` files in the scratchpad;
none is in the project yet):
- macOS backend: notify-rust's default `nsusernotifications` module
  (`src/macos/mod.rs`; `UNUserNotificationCenter` only behind the opt-in
  `preview-macos-un` feature, which the plugin does not enable), which calls
  mac-notification-sys's `objc/notify.m`: `NSUserNotificationCenter
  deliverNotification:`. Deprecated since macOS 11, documented by notify-rust as
  "still works".
- **No authorization.** `request_permission` and `permission_state` always
  return `Granted` on desktop without asking (`desktop.rs:193-207`). Breathbar
  cannot know whether the user turned its notifications off in System Settings;
  the Settings window says so (§3.8).
- **Attribution.** Before each show, the plugin calls
  `notify_rust::set_application(identifier)` and ignores the result
  (`let _ =`, `desktop.rs:518-525`). That function is
  `mac_notification_sys::set_application(&str) -> NotificationResult<()>`
  (re-exported, notify-rust `src/macos/mod.rs:21`); it runs its body **once per
  process** (`Once`; later calls return `Err(AlreadySet)`, `src/lib.rs:147-158`).
  The body (`objc/notify.m:17-31`) first swaps `-[NSBundle bundleIdentifier]`
  (`installNSBundleHook`), then asks Launch Services
  (`LSCopyApplicationURLsForBundleIdentifier`) for the id: if LS knows it, the
  main bundle reports that id (in a bundle, Breathbar's own, so nothing changes)
  and the call returns `Ok`; if not, it returns `Err(CouldNotSet)` and the main
  bundle reports `com.apple.Terminal` for the rest of the run (`notify.h:29`),
  so notifications are attributed to Terminal or not shown.
  `objectForInfoDictionaryKey:` is not swapped and keeps returning the
  Info.plist's `CFBundleIdentifier`.
- **Breathbar sets it first and checks it.** In `setup`, in `Live` mode only,
  before the click handler and the sampler, and after SPEC-0016's `is_available`
  read when that spec has merged (belt and braces: that read uses the
  Info.plist key, below): `notify_rust::set_application(&config.identifier)`.
  `Ok` → `info!("notify: bundle id registered")`; `Err` →
  `warn!("notify: bundle id not known to Launch Services; attribution falls back")`.
  Because the body runs once, this call decides the swizzle for the whole run
  and the plugin's later calls are no-ops, so a failure is logged before any
  notification and before any other bundle-id-dependent code. This needs
  `notify-rust` as a direct macOS dependency (§3.11; the same 4.19 the plugin
  already resolves, no new crate in the tree). `DryRun` never calls it, so dev
  builds never install the swizzle. AC-14 checks attribution on a bundle.
- **SPEC-0016's `is_available`** compares the main bundle's id with the config
  id. After a failed `set_application`, `bundleIdentifier()` reads
  `com.apple.Terminal`, so SPEC-0016 §3.2 reads the Info.plist id with
  `objectForInfoDictionaryKey("CFBundleIdentifier")` (objc2-foundation 0.3.2
  `NSBundle.rs:376-378`, downcast to `NSString`), which the swizzle does not
  touch, and runs that read in `setup` before this spec's `set_application`
  call; SPEC-0016 AC-2 has the case (main bundle reporting `com.apple.Terminal`
  → still available). Whichever spec merges second checks the order in `setup`.
  No other code in the app may read `bundleIdentifier()` once this spec is in.
- **`tauri dev`.** `tauri::is_dev()` is `!cfg!(feature = "custom-protocol")`
  (tauri 2.13.1 `src/lib.rs:319`); then the plugin attributes notifications to
  `com.apple.Terminal`. Breathbar therefore never delivers in dev (below).
- **Signature.** `NSUserNotification` is keyed by bundle id, not by code
  signature. An ad-hoc debug bundle and a self-signed release bundle are expected
  to behave the same; AC-14 runs on the first, AC-20a/b on a **debug** bundle
  signed with the project certificate (`scripts/sign-local.sh --debug`,
  SPEC-0024 §3.5), so the debug-only hooks below exist; it carries the same
  designated requirement as a signed release bundle (SPEC-0024 AC-9).
- **Click.** With a Rust handler registered through `on_action`
  (`desktop.rs:248`), every notification is shown "tracked": a thread named
  `notification` per notification waits for the response, and a click on the
  body is reported as action `"tap"` (`desktop.rs:715-731`). Without a handler
  it is fire-and-forget.
- **Cost of tracking.** While a tracked notification is still delivered (in
  Notification Center), mac-notification-sys runs a 0.5 s main-run-loop timer
  (`tolerance` 0.1 s) that fetches `deliveredNotifications` on a global queue to
  detect dismissal (`notify.m`, `watchDismissal`/`pollDismissals`), until the user
  clicks or clears **every** tracked notification, which can take days. Each
  tracked notification also keeps one `notification` thread blocked until then
  (up to 3 a day, accumulating). AC-18 bounds CPU, idle wake-ups and threads;
  the fallback is to register no handler (a click then does nothing in
  Breathbar).
- **Frontmost app.** mac-notification-sys's `NotificationCenterDelegate`
  implements `didDeliver`, `didActivate` and `didDismissAlert` only, not
  `shouldPresentNotification`, so while Breathbar is the active app macOS shows
  no banner (the notification goes straight to Notification Center). Breathbar
  is active while one of its normal windows is focused: the Settings window
  (SPEC-0013 §3.6, `dock::show` sets `Regular` and focuses it) and, once
  SPEC-0016 is in, the onboarding window (SPEC-0016 §3.8 steps 2–3, shown on
  first launch, when a low disk can already fire `StorageLow`). Hence the
  policy's `Drop(AppActive)` (§3.3).
- **JS side.** The plugin injects `init-iife.js` into every WebView, which
  replaces `window.Notification` and calls `plugin:notification|is_permission_granted`
  at load (§3.10).

**Breathbar's delivery.**

```rust
pub struct Notifier { policy: NotifyPolicy, path: Option<PathBuf>, mode: DeliveryMode }
pub enum DeliveryMode { Live, DryRun }       // pure: delivery_mode(debug, is_dev, live_env, state_env)
impl Notifier {
    pub fn load(app: &AppHandle) -> Self;     // path, ledger, mode; in setup, before sampler::spawn
    pub fn observe(&mut self, app: &AppHandle, report: &HealthReport, storage_known: bool,
                   panel_visible: bool, app_active: bool, prefs: &NotifyPrefs,
                   now: Instant, wall: u64);
}
// notify/focus.rs: one AtomicU8 bitmask (a bit per tracked label), written from
// window events, read by the sampler.
pub const TRACKED: &[&str];                 // ["settings"]; app_windows::LABELS once SPEC-0016 is in
pub fn app_active() -> bool;                // mask != 0
pub fn on_window_event(label: &str, event: &WindowEvent);
```

- **Mode and state path** (`delivery_mode`, pure, unit-tested in AC-13a):
  - release builds: `Live`, ledger at the real `app_data_dir()` path;
  - `tauri dev` (`is_dev()`): `DryRun`;
  - debug **bundles** (not `is_dev()`, since bundles enable `custom-protocol`):
    `DryRun` **unless** `BREATHBAR_NOTIFY_LIVE=1` **and**
    `BREATHBAR_NOTIFY_STATE=<path>` are both set; `LIVE=1` without a state path
    logs `warn!("notify: live needs BREATHBAR_NOTIFY_STATE; dry run")` and stays
    `DryRun`;
  - in every debug build without `BREATHBAR_NOTIFY_STATE`, the ledger is kept
    **in memory only** (`path = None`): never loaded from or saved to the real
    `notify-state.json`.
  So the screen checks of SPEC-0014, SPEC-0016 and SPEC-0017, which launch
  debug bundles with only `BREATHBAR_SETTINGS` (and a runaway `yes` or a forced
  level), never post a banner on the owner's screen and never touch the real
  ledger. This spec's own delivery checks (AC-14…AC-18, AC-20a) set both
  variables, with the state file in the scratchpad.

- **`app_active`.** The sampler thread cannot ask AppKit (`NSApp.isActive`
  needs the main thread), so `focus.rs` keeps an `AtomicU8` with one bit per
  label in `TRACKED`: a tracked window's `WindowEvent::Focused(true)` sets its
  bit, `Focused(false)` and `Destroyed` clear it, other labels (`main`, the
  panel) are ignored; `app_active()` is "any bit set", so focus moving from
  onboarding to Settings never reads false in between. It is hooked into
  SPEC-0013's `on_window_event` for `settings` and SPEC-0016's onboarding window
  events (`onboarding.rs`); whichever of 0015/0016 merges second extends
  `TRACKED` to `app_windows::LABELS` and wires the onboarding hook. The panel
  is not tracked here: while it is focused it is also visible, and
  `Drop(PanelOpen)` already applies. After a notification click the panel
  opens (PanelOpen again); when it hides, SPEC-0009 hands activation back
  (`panel.rs`, `ns_app.hide`). The remaining gap (Breathbar active with no
  focused window, for a moment) is accepted (§6).

- `observe` runs the policy, saves the ledger when changed, then for each
  `Deliver`: `text::render` with `I18n::current()` (SPEC-0013 §3.4), then
  `app.notification().builder().title(t).body(b).show()`. No icon (the bundle's
  icon is used), no sound, no action type. `show` returns once the payload is
  prepared; the delivery runs on the plugin's thread, so the sampler never
  waits on AppKit. An `Err` logs `error!("notify: show failed ({e})")`; the
  event stays recorded (it was decided; retrying would break "at most once").
- **DryRun** logs `info!("notify: dry run {event}")` and shows nothing. It is
  still recorded, so cooldowns behave as in a real run.
- **Click.** In `setup`, after the plugin and before the sampler, if the mode is
  `Live`: `app.notification().on_action(move |a| if a.action_id() == "tap" {
  panel::reopen(&handle) })`. The handler runs on a background thread;
  `panel::show` already posts to the main thread (SPEC-0002). If macOS also
  sends a Reopen for the same click, `show` runs twice, which is harmless
  (AC-15 checks one panel).
- Plugin registration in `lib.rs`: `.plugin(tauri_plugin_notification::init())`
  after the log plugin.
- **Debug hook** `BREATHBAR_NOTIFY_TEST=storageLow|storageCritical|critical|runaway`,
  or a comma list of them (debug builds, read once in `setup`): 5 s after
  launch, posts one sample notification of each listed kind, 5 s apart (fixed values: 18 GB, 6 GB, the swap sentence with
  "Google Chrome", "yes" for 7 min) through the real delivery path, bypassing
  the policy and the ledger. It exercises text, attribution and click without
  stressing the Mac. It shows a banner only in `Live` mode (so with
  `BREATHBAR_NOTIFY_LIVE=1` and `BREATHBAR_NOTIFY_STATE`); in `DryRun` it logs
  `notify: dry run <event>`.

**Logging** (no app names, keys or paths at `info`):

| Level | Line |
| --- | --- |
| `info` | `notify: delivered <storageLow\|storageCritical\|critical\|runaway>` |
| `info` | `notify: dropped <event> (<disabled\|muted\|panelOpen\|appActive\|cooldown\|cap>)` |
| `info` | `notify: dry run <event>` · `notify: mode live\|dryRun` · `notify: bundle id registered` (setup) |
| `info` | `notify: click → panel` |
| `debug` | `notify: runaway <name> <minutes> min` · `notify: armed <event>` |
| `warn` | `notify: bundle id not known to Launch Services; attribution falls back` (setup) · `notify: live needs BREATHBAR_NOTIFY_STATE; dry run` (debug) |
| `error` | show failed, state unreadable, state save failed |

### 3.7 Settings (changes to SPEC-0013)

```rust
// settings/mod.rs: Settings gains two fields; it loses `Copy` (keeps Clone),
// its derived `Default` (replaced by a hand-written one) and its derived
// `Debug` (replaced by a redacting one, below).
#[serde(default = "default_notifications_enabled")]
pub notifications_enabled: bool,                             // default true
#[serde(default)] pub muted_apps: Vec<MutedApp>,             // default []

fn default_notifications_enabled() -> bool { true }
impl Default for Settings {
    fn default() -> Self {
        Settings { language: LanguagePref::default(), text_size: TextSize::default(),
                   display_mode: DisplayMode::default(),
                   // tray_metric: TrayMetric::default(),   if SPEC-0017 is in
                   notifications_enabled: default_notifications_enabled(),
                   muted_apps: vec![],
                   // onboarded: false,                     if SPEC-0016 is in
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]  // Debug by hand: `MutedApp { .. }`
#[serde(rename_all = "camelCase")]           // no deny_unknown_fields (below)
pub struct MutedApp { pub key: String, pub name: String }

// SettingsPatch gains (stays Copy): pub notifications_enabled: Option<bool>,
pub fn notify_prefs(app: &AppHandle) -> NotifyPrefs;  // { enabled, muted: Vec<String> }, brief lock
```

- **Canonical field order** (shared with SPEC-0016 §3.7 and SPEC-0017 §3.5;
  struct declaration order = JSON order): `language`, `textSize`,
  `displayMode`, `trayMetric` (0017), `notificationsEnabled`, `mutedApps`
  (this spec), `onboarded` (0016). A field whose spec has not merged yet is
  simply absent. With all three in, `to_json(default)` is exactly
  `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"onboarded":false}`.
  The last of 0015/0016/0017 to merge pins that full string in SPEC-0013 AC-1's
  test; earlier ones pin the string for the fields present at their merge.
- **The hand-written `Default` lists every field of `Settings`**, not only the
  ones above: if SPEC-0016 or SPEC-0017 merged first, it also sets `onboarded:
  false` / `tray_metric: TrayMetric::default()`; if they merge later, they add
  their field to it (struct-literal syntax makes a missing field a compile
  error, so this cannot be forgotten silently).
- **Redacted `Debug`.** `MutedApp` keys contain paths and names are app names,
  but SPEC-0013 logs whole `Settings` values at `info` (§3.3 step 9 `settings:
  {old:?} → {new:?}` and §3.12 `settings: loaded {settings:?}`), and SPEC-0016's
  `mark_onboarded` and SPEC-0017's field go through the same step. So
  `Settings`'s `Debug` is hand-written: every scalar field as derived, and
  `muted_apps: <n>` (the count only); `MutedApp`'s `Debug` prints
  `MutedApp { .. }`. SPEC-0013's step 9 and the `loaded` line stay as they are
  and become safe; SPEC-0013 §3.12's "Settings values contain no user data" is
  amended to "…are logged through a redacting `Debug`" (Docs to update). AC-8
  checks it.

- File (`version` stays 1; missing fields default): `"notificationsEnabled":
  true, "mutedApps": [{"key": "…", "name": "Docker"}]`. `from_json` errors on a
  `mutedApps` entry with an empty key, a key over 1024 bytes, a name over 64
  characters, a duplicate key, or more than `MAX_MUTED = 100` entries (Rust is
  the only writer, so a violation means a damaged file: SPEC-0013's move-aside
  rule applies). An unknown field inside an entry (say a later `mutedAt`) is
  ignored, as SPEC-0013 §3.2 ignores unknown fields at the top level, so a
  downgrade never moves the whole file aside.
- The default for notifications is **on**: the model's events are rare by
  design, and FR-51 asks for an off switch, not an opt-in. A derived `Default`
  would give `false` for the bool, and SPEC-0013 §3.2 uses `Settings::default()`
  for a missing file and after moving a damaged one aside; the hand-written
  `Default` above and the serde field default share one function, so all three
  paths (missing file, moved aside, old file without the field) give `true`.
  SPEC-0013's AC-1 golden string gains `"notificationsEnabled":true,"mutedApps":[]`
  in the canonical position above; if this spec merges right after SPEC-0013 it
  is
  `{"version":1,"language":"system","textSize":"normal","displayMode":"a","notificationsEnabled":true,"mutedApps":[]}`.
- `SettingsView` loses `Copy` too.
- **Frontend types** (`src/lib/settings.ts`, SPEC-0013 §3.9):
  ```ts
  export type MutedApp = { key: string; name: string };
  export type Settings = { language: LanguagePref; textSize: TextSize; displayMode: DisplayMode;
                           notificationsEnabled: boolean; mutedApps: MutedApp[] };
  export type PatchKey = "language" | "textSize" | "displayMode" | "notificationsEnabled";
  export type SettingsPatch = Partial<Pick<Settings, PatchKey>>;
  export async function setAppMuted(key: string, muted: boolean): Promise<SettingsView>;
  ```
  `SettingsPatch` is no longer `Partial<Settings>`: Rust's strict
  `SettingsPatch` has no `mutedApps`, so `saveSettings({ mutedApps })` must not
  compile. `PatchKey` mirrors Rust's `SettingsPatch` fields and is the one list
  later specs extend: SPEC-0017 adds `"trayMetric"`; SPEC-0016 never adds
  `"onboarded"`. Whichever of 0015/0016 merges first introduces the `Pick`
  (SPEC-0016 needs it too, so `saveSettings({ onboarded: true })` fails to
  compile); if SPEC-0017 is already in, `PatchKey` includes `"trayMetric"` from
  the start. `DEFAULT_SETTINGS` gains `notificationsEnabled: true, mutedApps: []`.
  `isSettingsView` also checks `notificationsEnabled` is a boolean and
  `mutedApps` an array of `{ key: string, name: string }`. A view without the
  two fields (an older Rust, impossible once both ship together) is invalid and
  takes SPEC-0013's degraded path, the same rule as any other missing field.
  `setAppMuted` invokes `set_app_muted` and validates the reply with
  `isSettingsView`; a rejection carries the `MuteError` string.
- **Mute command.** `set_app_muted { key, muted }` →
  `Result<SettingsView, MuteError>`, `#[tauri::command(async)]` like SPEC-0013's.
  `MuteError` serialises as `"unknown"` | `"full"` | `"save"`.
  - `muted: true`: the key must be an `AppUsage.key` in the current
    `AppState.processes` (Rust resolves the name; the WebView never supplies
    one, as with `get_app_icons`), else `Err(Unknown)`. A key that is empty
    or over `MUTED_KEY_MAX` bytes → `Err(Unknown)` too, so the writer never
    stores what the file check rejects. Already muted → the
    current view, nothing saved. 100 entries → `Err(Full)`. Otherwise append
    `{ key, name }` (name cut to 64 characters).
  - `muted: false`: removes the entry if present; absent → current view.
  - Both go through SPEC-0013 §3.3's chain, generalised to one shared function
    (the same signature in SPEC-0016 §3.7; whichever of 0015/0016 merges first
    introduces it, the second reuses it unchanged):
    ```rust
    pub enum UpdateError<E> { Rejected(E), Save }
    pub fn update<E>(app: &AppHandle, f: impl FnOnce(&Settings) -> Result<Settings, E>)
        -> Result<SettingsView, UpdateError<E>>;
    ```
    Under `inner`: `next = f(&current)`; `Err(e)` → `Err(Rejected(e))`, nothing
    saved, emitted or logged; `next == current` → the current view, no save;
    otherwise SPEC-0013 §3.3 steps 2–9 unchanged (save failure →
    `Err(UpdateError::Save)`, nothing changes). `set` is
    `update::<Infallible>(app, |s| Ok(s.merged(patch)))` with `Save` mapped to
    `SettingsError::Save`; `set_app_muted` uses `E = MuteError` (`Unknown`,
    `Full` from inside the lock) and maps `Save` to `MuteError::Save`. Step 9
    logs through the redacted `Debug` (`mutedApps: <n>`, no keys or names).
- The policy reads `notify_prefs` at each tick (§3.1): a change applies on the
  next tick (≤ 5 s); nothing else needs to listen.

### 3.8 UI

**Settings window** (`src/settings-window/notifications-group.tsx`, < 160
lines), a fourth `<fieldset>` after "Idioma", as UX §4 lists it:

```text
│ Notificações                                │
│  [x] Avisar quando algo precisar de atenção │
│      No máximo 3 avisos por dia. O macOS    │
│      também controla os avisos em Ajustes   │
│      do Sistema › Notificações.             │
│  Apps silenciados                           │
│   Docker                  [Voltar a avisar] │
│   (Nenhum app silenciado.)                  │
```

- Native checkbox; a change calls `saveSettings({ notificationsEnabled })`
  through the window's serialised queue (SPEC-0013 §3.10: `pending`, error line,
  degraded view disables it).
- The muted list is a `<ul>` with one row per `MutedApp` (name, then a `Button`
  "Voltar a avisar" with `aria-label` "Voltar a avisar sobre {app}"), which calls
  `set_app_muted({ key, muted: false })` and `receive`s the reply; on error the
  row stays and the group's `role="alert"` line shows `settings.error.save`.
  Empty list → `settings.notifications.mutedEmpty`. The list stays usable when
  notifications are off.
- `height_for` (SPEC-0013 §3.6) is retuned so that pt-BR fits at each text size
  with up to 3 muted apps, together with whatever SPEC-0016/0017 rows are
  already in (SPEC-0017's C metric group shown, SPEC-0016's "Início de sessão"
  and "Sobre" groups); the last of 0015/0016/0017 to merge retunes it for that
  tallest state. Longer lists scroll in `.settings-scroll`.

**Panel** (`src/app/sections/top-apps/mute-toggle.tsx`, < 80 lines):
- **Change to SPEC-0011 §3.1 rule 9** (the same text as SPEC-0014 §3.1 item 2,
  which owns the wording; both specs state it identically): **expandable ⇔ app
  row** (not an aggregate). Every app row is expandable, whatever its
  `processCount`, `canQuit`, deny-list or own-row status; the aggregate rows
  ("Outros apps", "macOS (sistema)") stay plain. A single-process app (`yes`,
  `node`) is a common runaway, and the notification has no buttons (FR-52 is
  P2), so this is the only place to mute it.
- **Expanded region.** The disclosure button's `aria-controls` points at one
  wrapper `<div id="x-…" hidden>` per row (replacing SPEC-0011's direct
  reference to the process `<ul>`). Inside it, top to bottom:
  1. SPEC-0014's `<div role="group" aria-label="Ações de {app}">` with the action
     bar or a confirmation and its `<p role="status">`: only if `canQuit`
     (absent until SPEC-0014 merges);
  2. SPEC-0011's process `<ul>`: only if `processCount ≥ 2` (unchanged);
  3. the mute toggle `<div class="mute-toggle">` (checkbox, then its alert
     line): always. It sits **outside** the "Ações de {app}" group, which
     holds quit actions only.

  | Row | Region holds |
  | --- | --- |
  | `canQuit`, ≥ 2 processes | actions → process list → toggle |
  | `canQuit`, 1 process | actions → toggle |
  | not `canQuit` (deny-listed: e.g. Finder, a system path, or a shared XPC own row), ≥ 2 processes | process list → toggle |
  | not `canQuit`, 1 process | toggle only |

  Own rows (`yes`, `node`, `cargo build`'s rustc) are usually `canQuit`
  (SPEC-0014 §3.3–§3.4: `SIGTERM` each target), so they take the `canQuit`
  rows of this table; only own rows denied by SPEC-0014's `SharedService` or
  `SystemPath` rules fall in the "not `canQuit`" rows.

  **Tab order:** row button → (Sair do {app}, or the confirmation's Cancelar
  then Sair/Forçar saída) → mute checkbox → next row button. The process list
  has no Tab stops (SPEC-0011). Up/Down still move between row buttons only
  (`data-nav-item`, SPEC-0009).
- **Test ownership.** Each spec owns its cases in `app-row.test.tsx`: SPEC-0014
  the action bar/confirmation cases, this spec the toggle cases and the
  rule-9 table above. Whichever merges second updates the first one's cases
  that its change breaks (for example SPEC-0014's "a one-process row without
  `canQuit` stays plain" becomes "expands to the toggle only") and adds the
  table's four combinations.
- The toggle is a native checkbox labelled `apps.mute.label` "Não avisar sobre
  este app", checked when the settings store's `mutedApps` has the row's key
  (the panel's store is fed by `settings:changed` and the `panel:will-show`
  re-read, SPEC-0013 §3.9). Changing it calls `setAppMuted(key, muted)`; one
  call in flight per row; on error it reverts and a `role="alert"` line under it
  shows the code's text: `"unknown"` → `apps.mute.errorUnknown`, `"full"` →
  `apps.mute.errorFull`, `"save"` and any unrecognised value →
  `apps.mute.errorSave`. It is a normal Tab stop inside the expanded region (not
  a `data-nav-item`), hit target `--bb-hit`, focus ring from SPEC-0009.

### 3.9 Strings (both locales, NFR-6)

| Key | pt-BR | en |
| --- | --- | --- |
| `notify.storageLow.title` | Disco quase cheio | Disk almost full |
| `notify.storageLow.body` | Restam {available} livres. Veja o que está ocupando espaço. | {available} left. See what is taking up space. |
| `notify.storageLow.bodyNoValue` | Veja o que está ocupando espaço. | See what is taking up space. |
| `notify.storageCritical.title` | Disco cheio | Disk full |
| `notify.storageCritical.body` | Restam só {available}. O Mac pode travar e não consegue se atualizar. | Only {available} left. Your Mac may freeze and cannot update. |
| `notify.storageCritical.bodyNoValue` | O Mac pode travar e não consegue se atualizar. | Your Mac may freeze and cannot update. |
| `notify.critical.title` | Seu Mac está sobrecarregado | Your Mac is overloaded |
| `notify.critical.culprit` | Quem mais usa: {app}. | Using the most: {app}. |
| `notify.critical.generic` | O Mac está sem folga e tudo pode ficar lento. | Your Mac has no room to spare, so everything may slow down. |
| `notify.runaway.title` | {app} está pesando | {app} is weighing on your Mac |
| `notify.runaway.body` | {app} usa o processador em segundo plano há {minutes} min. | {app} has been using the processor in the background for {minutes} min. |
| `settings.notifications.legend` | Notificações | Notifications |
| `settings.notifications.enabled` | Avisar quando algo precisar de atenção | Notify me when something needs attention |
| `settings.notifications.hint` | No máximo 3 avisos por dia. O macOS também controla os avisos em Ajustes do Sistema › Notificações. | At most 3 a day. macOS also controls them in System Settings › Notifications. |
| `settings.notifications.muted` | Apps silenciados | Muted apps |
| `settings.notifications.mutedEmpty` | Nenhum app silenciado. | No muted apps. |
| `settings.notifications.unmute` | Voltar a avisar | Notify again |
| `settings.notifications.unmuteLabel` | Voltar a avisar sobre {app} | Notify again about {app} |
| `apps.mute.label` | Não avisar sobre este app | Don't notify me about this app |
| `apps.mute.errorSave` | Não consegui salvar. Tente de novo. | Couldn't save. Try again. |
| `apps.mute.errorUnknown` | Este app não está mais aberto. | This app is no longer open. |
| `apps.mute.errorFull` | Limite de 100 apps silenciados. Libere algum em Ajustes. | You can mute up to 100 apps. Unmute one in Settings. |

All `apps.mute.*` keys are siblings under one `apps.mute` object, never a leaf
and a parent at once (the catalogs are nested JSON flattened to dotted keys,
SPEC-0006 §3.6).

The `Critical` body reuses SPEC-0010's `verdict.sentence.memory`, `.swap` and
`.hotCritical` unchanged. pt-BR titles and bodies are UX §7's, word for word.

### 3.10 Capabilities and ACL

- `build.rs` `AppManifest`: add `set_app_muted`.
- `capabilities/main.json`: add `allow-set-app-muted` and
  `notification:allow-is-permission-granted`.
- `capabilities/settings.json`: add the same two.
- **Every WebView capability file** grants `notification:allow-is-permission-granted`,
  because the plugin injects its init script into every WebView
  (`js_init_script` on the plugin builder, tauri-plugin-notification 2.8.1
  `src/lib.rs:345-349`) and the script calls `is_permission_granted` at load.
  That includes SPEC-0016's `capabilities/onboarding.json`: whichever of
  0015/0016 merges second adds the entry there, and SPEC-0016 AC-10's exact set
  for `onboarding.json` includes it once this spec is in. A WebView window added
  by a later spec gets it too.
- `notification:allow-is-permission-granted` exists only so the plugin's
  injected script does not leave an unhandled rejection at every page load; on
  desktop it returns `true` and has no effect (`commands.rs:9-20`). No other
  `notification:*` permission is granted, so no WebView can post a notification.
- SPEC-0013's `capabilities.test.ts` (its AC-11) is updated: the exact set for
  `settings.json` gains the two entries; every capability file lists
  `notification:allow-is-permission-granted`; plugin permissions
  (`notification:…`) are allowed only from the list
  `["notification:allow-is-permission-granted"]`.
- CSP unchanged (the init script is injected by Tauri with its hash; no origin).

### 3.11 Files

| File | Lines | Content |
| --- | --- | --- |
| `src-tauri/src/notify/mod.rs` | < 120 | types, `thresholds`, `KEYS`, re-exports |
| `src-tauri/src/notify/policy.rs` | < 320 | `NotifyPolicy::step` (§3.3) |
| `src-tauri/src/notify/ledger.rs` | < 200 | `Ledger`, `to_json`, `from_json`, prune, clamp |
| `src-tauri/src/notify/text.rs` | < 160 | `render` (§3.5) |
| `src-tauri/src/notify/deliver.rs` | < 240 | `Notifier`, `DeliveryMode`, `set_application` check, plugin call, click handler, test hook, file I/O |
| `src-tauri/src/notify/focus.rs` | < 60 | `TRACKED`, `app_active` bitmask, `on_window_event` (§3.6) |
| `src-tauri/src/notify/tests/{mod,storage,critical,runaway,cap,ledger,text}.rs` | < 300 each | `Script` builder + AC-1–AC-7 |
| `src-tauri/src/health/{mod,rules,engine,forced}.rs` | edits | §3.2 |
| `src-tauri/src/i18n/mod.rs`, `tray/view.rs` | edits | `display_name` moved |
| `src-tauri/src/settings/{mod,file,apply}.rs`, `commands.rs`, `tray/mod.rs` (publisher), `lib.rs`, `build.rs`, `Cargo.toml` | edits | §3.1, §3.6, §3.7 |
| `capabilities/main.json`, `capabilities/settings.json`, `capabilities/onboarding.json` (if SPEC-0016 is in) | edits | §3.10 |
| `src/lib/settings.ts` (+ test), `src/settings-window/notifications-group.tsx` (+ test), `settings-app.tsx`; `src-tauri/src/settings_window.rs` and, if SPEC-0016 is in, `onboarding.rs` (call `focus::on_window_event`) | new / edits | §3.6, §3.7, §3.8 |
| `src/app/sections/top-apps/mute-toggle.tsx` (+ test), `app-row.tsx`, `top-apps.ts` | new / edits | §3.8 |
| `src/lib/capabilities.test.ts` | edit | §3.10 |
| `locales/pt-BR.json`, `locales/en.json` | +22 keys each | §3.9 |

**New dependency:** `tauri-plugin-notification = "2.8"` (planned in the
overview's Plugins row; plain notifications without writing AppKit bridges).
It brings `notify-rust` 4.19 and `mac-notification-sys` 0.6.16 (with an
Objective-C file compiled by `cc`). `notify-rust = "4.19"` is also declared
directly under `[target.'cfg(target_os = "macos")'.dependencies]` (default
features, so it resolves to the plugin's copy; nothing new in `Cargo.lock`), only
for the setup `set_application` call (§3.6). No npm package (the JS API is not
used).

**Docs to update** (implementation PR): health model (notification section:
sustained = live condition, rolling 24 h cap, drop-not-queue, panel-open drops
consume the arm, the state file instead of the settings store, `notify::thresholds`);
UX §7 (en strings, the Settings hint, mute on every app row) and §3.3; overview
(layout `notify/`, IPC `set_app_muted`, events unchanged); SPEC-0007 §9
(`clearing`, `runaways`); SPEC-0011 §9 (rule 9); SPEC-0013 §9 (fields, `Copy`,
hand-written `Default`, redacting `Debug` and the §3.12 sentence, canonical
field order, AC-1 golden string, TS `SettingsPatch`/`PatchKey`, `update`,
capabilities); SPEC-0016 (if it merged first: `onboarding.json` grant, `focus`
hook in `onboarding.rs`, `TRACKED`); SPEC-0014 (if it merged first: its
`app-row.test.tsx` cases, §3.8); roadmap: M4 checkbox, a conditional
future-spec line ("UNUserNotificationCenter delivery; written only if SPEC-0015
AC-14 or AC-20 fails"), and exit criterion 3's build wording ("a bundle signed
with the project certificate (`scripts/sign-local.sh`, release or `--debug`;
same designated requirement, SPEC-0024 AC-9)") with "fallbacks applied or, for
notifications, the conditional UNUserNotificationCenter spec started"; owner checklist (AC-20b); specs README;
devlog; `CHANGELOG.md`.

## 4. Acceptance criteria

Policy tests use a `Script` (§5): a list of `(t_secs, report, flags)` steps with
expected outcomes, built from SPEC-0007's report types (no engine needed).

- [x] AC-1: Storage. Ok → Low delivers `StorageLow` once; staying Low for 48 h
      delivers nothing more; Low → Critical delivers `StorageCritical`;
      Critical → Low delivers nothing; Ok → Critical directly delivers only
      `StorageCritical`; Low → Ok → Low within 24 h → `Drop(Cooldown)`, after
      24 h → delivered; a step with storage Ok and `storage_known = false` does
      not re-arm; a ledger with `storageNotified: "low"` and a first report at
      Low delivers nothing.
- [x] AC-2: Critical. Memory Critical and live for 119 s → nothing; 120 s →
      `Critical`; an R2 30 s spike held by `EXIT_HOLD` (`clearing` true after
      30 s) → nothing over 4 min; thermal Critical for 120 s → delivered; storage
      Critical alone or memory Strained for an hour → never; after delivery,
      not-Critical for 599 s then live again for 10 min → nothing; 600 s → re-armed,
      fires again → `Drop(Cooldown)` before 4 h of wall time, delivered after.
- [x] AC-3: Runaway. A key entering `runaways` delivers with `minutes =
      (wall − since_wall) / 60`; staying → once; out of `cpu_hot_apps` for 599 s
      then back and runaway again → nothing; 600 s → re-armed; per-key 4 h
      cooldown; two keys are independent; a muted key → `Drop(Muted)` and the arm
      is consumed; a runaway absent from `reasons` (four higher reasons) is still
      delivered.
- [x] AC-4: Cap and order. The 4th delivery within 24 h → `Drop(Cap)`; 24 h after
      the first one it is allowed; one step firing `StorageCritical`, `Critical`
      and two runaways with 1 cap slot left delivers `StorageCritical` and drops
      the rest with `Cap`.
- [x] AC-5: Suppression. Panel visible → `Drop(PanelOpen)` with no cooldown and
      no cap entry, and no later delivery when the panel closes; `app_active`
      true (panel hidden) → `Drop(AppActive)` with no cooldown and no cap entry,
      and a later step with `app_active` false does not deliver it (the arm was
      consumed); panel visible and `app_active` both true → `PanelOpen`
      (order); notifications off → `Drop(Disabled)`, nothing recorded; recovery (any level going down)
      never fires; a ledger time later than `wall` is clamped to `wall` (cooldown
      ends one period later, not before). `focus` (unit test on
      `on_window_event` with synthetic events): `settings` `Focused(true)` →
      `app_active()`; `onboarding` `Focused(true)` (once `TRACKED` has it) →
      true, so a `StorageLow` firing while onboarding is focused →
      `Drop(AppActive)`; onboarding `Focused(false)` after settings
      `Focused(true)` → still true; `Destroyed` clears its bit; `main` events
      never change it.
- [x] AC-6: Ledger. Round trip; `to_json(default)` is exactly
      `{"version":1,"sent":[],"storageNotified":null,"cooldowns":{"storageLow":null,"storageCritical":null,"critical":null,"runaway":{}}}`;
      pruning; version 2, invalid JSON and `"storageNotified":"x"` → error; file
      (temp dir): missing → empty; corrupt → `notify-state.bad.json` + empty; save
      leaves no `.tmp`; `ledger_changed` is false on steps that deliver nothing
      and change no arm that is persisted.
- [x] AC-7: Text, both locales: each event's title and body exactly as §3.9
      (pt-BR equal to UX §7); `{available}` through `format_disk`
      (`18_400_000_000` → "18 GB"); the Critical body for `Swapping` + culprit
      "Google Chrome" is `verdict.sentence.swap` + " Quem mais usa: Google
      Chrome."; `Hot` → `hotCritical`; no reason → `generic`; a 40-character app
      name is cut to 32 + "…"; `shown_free` 0 → the `bodyNoValue` keys.
- [x] AC-8: Settings (Rust). `Settings::default().notifications_enabled` is
      true and `muted_apps` empty; missing file → enabled true; corrupt file
      (moved aside) → enabled true; old file without the new fields → `enabled`
      true, `mutedApps` []; `to_json(default)` contains
      `"notificationsEnabled":true,"mutedApps":[]` in the canonical position of
      §3.7 (after `"trayMetric":"memory"` if present, else after
      `"displayMode":"a"`; before `"onboarded"` if present), and SPEC-0013 AC-1's
      exact golden is the one for the fields present (the full §3.7 string once
      0015/0016/0017 are all in); `Settings::default()` equals
      `from_json("{\"version\":1}")` field for field (catches a field missing
      from the hand-written `Default`); with one muted app
      `{ key: "exe:/Users/x/bin/secret", name: "Secret" }`, `format!("{:?}")`
      of `Settings` contains `mutedApps: 1` (or `muted_apps: 1`) and neither
      the key nor the name, and a captured log of a language change through
      `set` (step 9) and of setup's `settings: loaded` has neither; a
      `mutedApps` entry with an extra field (`"mutedAt": 1`)
      loads and the field is ignored; each `mutedApps` violation in §3.7 → error; patch
      `{notificationsEnabled:false}` saves and bumps the revision;
      `set_app_muted` with a key not in the snapshot → `"unknown"`; with a
      snapshot key → appended with the snapshot's name; again → no save; 101st →
      `"full"`; unmute absent → no save; failing save → `"save"` and nothing
      changes; `notify_prefs` reflects the change; `update` with a closure
      returning `Err(e)` → `Err(Rejected(e))`, no save, no event, no revision
      bump.
- [x] AC-9: Engine additions. `clearing` is false while R2 holds, true during
      its exit hold, false again once Ok; thermal and storage never set it;
      `runaways` lists every active R6 (three apps, plus higher reasons) sorted by
      key, with `since_wall` = streak start; `forced` copies `runaways`.
- [x] AC-10: Settings window (Vitest, both locales): the fourth fieldset with
      §3.9 texts; toggling sends `{ patch: { notificationsEnabled: false } }`
      only; the muted list renders names, "Voltar a avisar" calls
      `set_app_muted` with `{ key, muted: false }`; empty text; a degraded view
      disables the group; error line on rejection. `settings.test.ts`:
      `DEFAULT_SETTINGS` has `notificationsEnabled: true, mutedApps: []`;
      `isSettingsView` accepts a full view and rejects `notificationsEnabled`
      not boolean, `mutedApps` not an array, and an entry without a string `key`
      or `name`; a `// @ts-expect-error` line `saveSettings({ mutedApps: [] })`
      keeps `bun run typecheck` honest (it fails if the line compiles).
- [x] AC-11: Panel (Vitest): every app row is a disclosure and the aggregate rows
      are not; a single-process row expands to the toggle only; the toggle's
      checked state follows `mutedApps`; a change calls `set_app_muted({ key,
      muted: true })`; a rejection reverts it and shows, per code, `"unknown"` →
      `apps.mute.errorUnknown`, `"full"` → `apps.mute.errorFull`, `"save"` and an
      unrecognised string → `apps.mute.errorSave`. The §3.8 region table: its four
      combinations render in the stated order (with SPEC-0014's group stubbed
      if it has not merged), the toggle is outside the "Ações de {app}" group,
      and Tab goes row button → quit control → checkbox → next row button.
- [x] AC-12: Catalog parity with the 22 new keys (no key is both a leaf and a
      parent, so every `apps.mute.*` key flattens); `notify::KEYS` resolves in both
      locales; the capabilities test (§3.10) passes; `set_app_muted` is in the
      manifest and granted in both files.
- [ ] AC-13: Dev (agent): `bun tauri dev` with a fake low disk
      (`BREATHBAR_FAKE_DISK`) logs `notify: mode dryRun` and `notify: dry run
      storageLow`, and no notification appears (screenshot of the screen corner).
- [x] AC-13a: `delivery_mode` (Rust, pure): release → `Live`; `is_dev` →
      `DryRun`; debug bundle with nothing set → `DryRun` and `path = None`; with
      `LIVE=1` only → `DryRun` plus the `warn!`; with `LIVE=1` and a state path →
      `Live` at that path; with a state path only → `DryRun` at that path. A
      debug bundle launched with only `BREATHBAR_SETTINGS` and
      `BREATHBAR_NOTIFY_TEST=storageLow` logs `notify: mode dryRun` and
      `notify: dry run storageLow`, shows no banner, and the real
      `~/Library/Application Support/io.github.guilhermeeng99.breathbar/notify-state.json`
      is not created or modified (`stat` before and after).

**Live bundle checks** (AC-14…AC-18, AC-20a) launch with `open -n --env
BREATHBAR_NOTIFY_LIVE=1 --env BREATHBAR_NOTIFY_STATE=<scratchpad>/notify-state.json
--env BREATHBAR_SETTINGS=<scratchpad>/settings.json [--env
BREATHBAR_NOTIFY_TEST=…] <app>`; without `LIVE=1` and the state path the build
stays in dry run (§3.6).

- [ ] AC-14: Delivery (agent, debug bundle `bun tauri build --debug`, the live
      environment above).
      Launch Services must know the bundle, so it is started with `open -n --env
      … src-tauri/target/debug/bundle/macos/Breathbar.app`
      (which registers it), never by running `Contents/MacOS/breathbar` from a
      shell. First record which copies are registered:
      `mdfind 'kMDItemCFBundleIdentifier == "io.github.guilhermeeng99.breathbar"'`
      and `lsregister -dump | grep -i breathbar` (`lsregister` under
      `/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/`;
      reading only), and the setup line `notify: bundle id registered` (not the
      `warn!`). Several registered copies are expected (the owner's
      `/Applications/Breathbar.app` from SPEC-0024 AC-10 / SPEC-0016 AC-24,
      `src-tauri/target/release/bundle/macos/`, `src-tauri/target/debug/bundle/macos/`).
      With `BREATHBAR_NOTIFY_TEST` set to each kind in turn, a banner
      appears titled as §3.9 in pt-BR with Breathbar's name and icon
      (screenshot), silent. Record whether macOS asked for permission first, and
      that System Settings › Notifications lists Breathbar (looked at, not
      changed). If no banner appears, conclude "§6 fallback" only after the log
      shows `bundle id registered` **and** the copy being tested is the one
      Launch Services resolves for the id (the path `lsregister -dump` lists for
      the id's application record matches the tested bundle; the process's path
      from `ps -o comm= -p <pid>` is inside it). Otherwise fix the setup: `lsregister -f
      <tested app>`, and `lsregister -u` only on copies under `src-tauri/target/`
      or the scratchpad (never `/Applications`, never deleting any copy the
      agent did not build in this session), then run again. Also: with the
      Settings window focused, `BREATHBAR_NOTIFY_TEST` is not policy-gated, so
      record whether a banner shows (expected: none, the §3.6 "Frontmost app"
      fact behind `Drop(AppActive)`).
- [ ] AC-15: Click (agent, debug bundle): clicking the banner, and separately its
      entry in Notification Center, shows the panel under the icon within 1 s
      (one panel, log `notify: click → panel`); clicking outside hides it and the
      previous app is frontmost again.
- [ ] AC-16: Storage end to end (agent, debug bundle): `BREATHBAR_FAKE_DISK` at
      20 GB available → one "Disco quase cheio" banner with "Restam 20 GB
      livres"; quit and relaunch with the same values → no banner, log
      `notify: dropped storageLow` is **not** written (not re-fired) and the
      state file has `"storageNotified":"low"`. Launched with `open -n --env …`
      as in AC-14. (The panel-open case is not run on screen: the fake disk is
      read at the first sample, before the panel can be opened, so it would be
      racy. AC-5 covers `PanelOpen` in the policy tests.)
- [ ] AC-17: Runaway end to end (agent, debug bundle): `yes > /dev/null` started
      from the agent's shell, never frontmost: after 5–6 min a banner "yes está
      pesando … há 5 min" or "há 6 min" (runaway is evaluated on snapshot steps
      only, SPEC-0007 §3.6, so the minute count can be one higher); then, in the panel, its expanded row's "Não avisar
      sobre este app" is checked, the settings file lists it, the Settings
      window shows it under "Apps silenciados"; with a fresh state file and `yes`
      restarted, after 5–6 min the log has `dropped runaway (muted)` and no
      banner; "Voltar a avisar" removes it. `yes` is killed at the end.
- [ ] AC-18: Energy (agent, debug bundle, NFR-1/NFR-2): with the panel closed,
      measure Breathbar's average CPU and idle wake-ups over 10 min
      (`top -l 61 -s 10 -pid <pid> -stats pid,cpu,idlew`) with no notification
      in Notification Center, then again with **three** tracked notifications
      (three `BREATHBAR_NOTIFY_TEST` launches of the same bundle are not one
      process, so the three come from one run: `BREATHBAR_NOTIFY_TEST` accepts a
      comma list, posted 5 s apart) left uncleared there. Record the thread
      count before and after (`ps -M <pid> | wc -l`). Pass: average CPU < 1%, CPU
      increase ≤ 0.1 percentage points, **and** idle wake-up increase ≤ 1/s;
      the thread count grows by at most 3 (one per tracked notification) and
      falls back once they are cleared. Failing any bound → register no click
      handler (fire-and-forget, a click does nothing), record it here and in
      UX §7.
- [ ] AC-19: Web Inspector on the debug bundle's panel, Settings window and,
      once SPEC-0016 is in, onboarding window: no console error from the
      plugin's init script; `window.__TAURI_INTERNALS__.invoke("plugin:notification|notify", …)`
      is rejected as not allowed.
- [ ] AC-20a (agent, optional): on a **debug** bundle signed with the project
      certificate (`scripts/sign-local.sh --debug`, SPEC-0024 §3.5; the
      debug-only hooks exist there and it carries the project designated
      requirement, SPEC-0024 AC-9), with the live environment above, AC-14 and
      AC-15 again (roadmap M4 exit criterion), only if the script's keychain
      probe and signing ran without any prompt. If any prompt appears, the agent
      does not answer it, stops, and leaves the whole check to AC-20b. A signed
      release bundle is not used for this check: it has no test hooks, and it
      would read the owner's real settings and state files.
- [ ] AC-20b (**owner check**, owner checklist only): on the signed debug bundle
      (as AC-20a),
      AC-14 and AC-15 if AC-20a was skipped; with Focus / Do Not Disturb on, a
      test notification shows no banner and waits in Notification Center;
      turning Breathbar off in System Settings › Notifications stops banners;
      the en strings and the default-on choice read well. The agent never
      toggles Focus, Do Not Disturb or notification permissions and never
      answers keychain prompts (Autonomous mode: system settings are owner
      actions).
- [x] AC-21: `cargo fmt`, `clippy -D warnings`, `cargo test`, `bun run
      typecheck`, `bun run test` pass; only `tauri-plugin-notification` added
      (plus the direct `notify-rust` line, with no new entry in `Cargo.lock`);
      every file in §3.11 under 400 lines.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1–AC-5 | `cargo test notify::tests::` (`storage.rs`, `critical.rs`, `runaway.rs`, `cap.rs`): table-driven `Script` cases with boundary steps at ±1 s / ±1 wall s | yes |
| AC-5 (`focus`), AC-13a (`delivery_mode`) | `cargo test notify::` (`focus.rs`, `deliver.rs` unit tests) | yes |
| AC-6 | `notify::tests::ledger` (pure + temp dir) | yes |
| AC-7 | `notify::tests::text` with `Catalog::embedded()` | yes |
| AC-8 | `cargo test settings::` | yes |
| AC-9 | `cargo test health::tests::` (new cases in `hysteresis.rs`, `report.rs`) | yes |
| AC-10, AC-11 | `notifications-group.test.tsx`, `mute-toggle.test.tsx`, `app-row.test.tsx` | yes |
| AC-12 | `locales.test.ts`, SPEC-0006 key test, `capabilities.test.ts` | yes |
| AC-13, AC-13a (screen part), AC-14–AC-19 | dev app / debug bundle on screen (live environment for AC-14–AC-18), log, `top`, Web Inspector | agent |
| AC-20a | agent on a `sign-local.sh --debug` bundle, only if signing needs no prompt | agent |
| AC-20b | owner checklist (Focus/DND, System Settings toggle, en strings, default on) | no |
| AC-21 | CI + `wc -l` | yes |

The `Script` builder (`notify/tests/mod.rs`): `Script::new().at(0, report(...))
.panel(true).wall_offset(86_400).expect(&[Deliver(StorageLow)])`; `now = base +
t`, `wall = W0 + t + offset`, so monotonic and wall time can diverge (sleep,
restarts with a loaded ledger).

## 6. Risks and open questions

- **Deprecated API.** `NSUserNotification` is deprecated since macOS 11. This
  Mac runs macOS 27.0.1. If AC-14 or AC-20a/b shows no banner, or attribution to
  another app, the fallback is a future spec, **"UNUserNotificationCenter
  delivery"**, conditional and with no number yet (in the
  roadmap's M4 list as conditional, Docs to update), using either
  notify-rust's `preview-macos-un` feature (feature unification would
  switch the plugin's backend too) or an `objc2-user-notifications` 0.3.2 bridge
  (in the registry). Both need a bundle with a stable id and an authorization
  request; the policy, ledger, text and UI here do not change. The roadmap's
  exit criterion "fallbacks applied if not" is then met for notifications by
  that spec being written and implemented; if the owner defers it,
  the exit criterion is reworded in the roadmap with the owner's decision
  recorded there (not by the agent alone).
- **No permission state.** The plugin always reports `Granted`, so Breathbar
  cannot show "notifications are off in System Settings". The Settings hint says
  where to look.
- **Tracking cost** (§3.6): measured by AC-18, with a defined fallback.
  Removing delivered notifications to stop the polling would need the
  deprecated `NSUserNotificationCenter` directly (objc2-foundation
  `NSUserNotification` feature); not done, since it also removes them from the
  user's Notification Center.
- **Main-bundle swizzle** (§3.6): process-wide, installed by Breathbar's own
  setup call in `Live` mode. In a registered bundle it returns Breathbar's own
  id. If Launch Services does not know the id, the main bundle reports
  `com.apple.Terminal` for the whole run; setup logs the `warn!` before any
  notification. SPEC-0016's `is_available` reads the Info.plist value
  (`objectForInfoDictionaryKey`), which the swizzle does not touch, before the
  setup call, and its AC-2 covers a main bundle reporting `com.apple.Terminal`
  (both now stated in SPEC-0016 §3.2).
- **App active** (§3.3, §3.6): `app_active` tracks the focus of Breathbar's
  normal windows (Settings, and onboarding once SPEC-0016 is in), a proxy for
  `NSApp.isActive` that the sampler can read without AppKit. Onboarding matters:
  on a first launch with a low disk, `StorageLow` fires during onboarding and,
  untracked, would be "delivered" with no banner, persist `storageNotified` and
  stay silent until storage returns to Ok.
  Decided (review finding, judged): a `Drop(AppActive)` outcome rather than an
  accepted risk, because a "delivered" event that showed no banner would spend
  the cooldown and a cap slot invisibly. Residual gap: Breathbar active with no
  focused window (for example right after the panel hides, before activation
  is handed back) can still lose one banner to Notification Center; it is
  rare and the notification still reaches Notification Center.
- **Expanded region shared with SPEC-0014** (§3.8): one rule-9 text, owned by
  SPEC-0014 §3.1 item 2 and repeated here word for word; the region order and
  Tab order are fixed here. A later change to either must update both.
- **Shared settings contract with SPEC-0016/0017** (§3.7): one `update`
  signature, one field order, one hand-written `Default` covering every field,
  one `PatchKey` list, a redacting `Debug`. Merge order is free; the first to
  merge introduces each piece and the later ones reuse and extend it. A change
  to any of them must be mirrored in the other two specs.
- **Debug bundles default to dry run** (§3.6): any debug bundle (including the
  other M4 specs' screen checks) posts nothing and keeps the ledger in memory
  unless `BREATHBAR_NOTIFY_LIVE=1` and `BREATHBAR_NOTIFY_STATE` are set, so
  agent checks never put banners on the owner's screen or touch the real
  `notify-state.json`.
- **Drop, don't queue** (D2): a storage Low entered while the panel is open is
  never notified until storage returns to Ok. Accepted: the user saw it.
- **Rolling 24 h cap** (D3) instead of a calendar day: no burst of 6 around
  midnight and no time zone. "No máximo 3 avisos por dia" is still true.
- **Muted keys contain paths** (`bundle:<path>`): moving an app to another folder
  unmutes it. Rare; the user can mute it again.
- **Sustained and sleep.** The 2-min and 10-min timers count awake time
  (`Instant`), like the engine's windows; cooldowns count wall time.

## 7. Verification

Run on 2026-12-20 in the worktree (macOS 27.0.1, Apple silicon).

```bash
npx -y bun@1.4.5 install --frozen-lockfile    # no changes (no npm package added)
npx -y bun@1.4.5 run typecheck                # ok (the @ts-expect-error line holds)
npx -y bun@1.4.5 run test                     # 40 files, 657 tests passed
npx -y bun@1.4.5 run build                    # ok
cd src-tauri
cargo fmt --check                             # ok
cargo clippy --all-targets --locked -- -D warnings   # ok
cargo test --locked                           # 441 passed, 16 ignored (live/manual)
cd ..
npx -y bun@1.4.5 tauri build --debug          # Breathbar.app (debug bundle)
```

| AC | Result |
| --- | --- |
| AC-1…AC-7 | `notify::tests::{storage,critical,runaway,cap,ledger,text}`, `notify::focus::tests`, `notify::test_hook::tests`: pass. Boundaries at 119/120 s, 599/600 s, 24 h ± 1 s, cap at `CAP_WINDOW − 1`/`CAP_WINDOW` |
| AC-5 (`focus`) | `settings` `Focused(true)` → active, `Focused(false)`/`Destroyed` clear, `main`/`onboarding` ignored with today's `TRACKED = ["settings"]`; the onboarding cases run on a two-label list (`["onboarding", "settings"]`), the list SPEC-0016 will install |
| AC-8 | `settings::tests::notify` (+ the SPEC-0013 tests with the new golden): pass. The step-9 and `settings: loaded` lines are checked through `apply::change_line` / `apply::loaded_line`, the exact strings the two `info!` calls log |
| AC-9 | `health::tests::notify_fields`: pass |
| AC-10, AC-11 | `notifications-group.test.tsx`, `settings.test.ts`, `mute-toggle.test.tsx`, `app-row.test.tsx`, `quit-controls.test.tsx` (SPEC-0014 cases updated): pass |
| AC-12 | `locales.test.ts` (parity), `i18n::tests::every_tray_key_resolves_in_both_locales` (now with `notify::KEYS`), `notify::tests::text::every_key_resolves_in_both_locales`, `capabilities.test.ts`: pass |
| AC-13 | **In part.** Not run under `bun tauri dev`; the same check ran on the debug bundle (also `DryRun`): with `BREATHBAR_FAKE_DISK=500:20:18` the log has `notify: mode dryRun` and one `notify: dry run storageLow` from the policy. No screen-corner screenshot (no screen capture permission requested). Dev run is an owner check |
| AC-13a | Pure part: `notify::deliver::tests` pass. Screen part on the debug bundle launched with `BREATHBAR_SETTINGS` (scratch), `BREATHBAR_NOTIFY_TEST=storageLow,critical` and scratch scan/history overrides: `notify: mode dryRun`, `notify: test hook active (2 notifications)`, `notify: dry run storageLow`, `notify: dry run critical`; `~/Library/Application Support/io.github.guilhermeeng99.breathbar/notify-state.json` absent before and after (the folder kept only its older `disk-history.json`, mtime unchanged). Relaunch with `BREATHBAR_NOTIFY_STATE=<scratch>` (still dry run): first run wrote `"storageNotified":"low"` and one `sent` entry; the second run logged no `notify:` event line (no re-fire) |
| AC-14…AC-18, AC-20a | **Not run** (owner checklist): the agent's rules for this run forbid posting a real notification on this Mac. The live environment, commands and pass criteria are in `docs/owner-checklist.md` (SPEC-0015 section) |
| AC-19 | Owner (Web Inspector needs clicks in the debug bundle); in the checklist |
| AC-20b | Owner checklist |
| AC-21 | All green above; `Cargo.lock` gains `tauri-plugin-notification` 2.8.1, `notify-rust` 4.19.0, `mac-notification-sys` 0.6.16 and their (mostly Linux/Windows-only) dependencies; the direct `notify-rust` line adds no second copy. Every file in §3.11 is under 400 lines (largest new: `notify/policy.rs` 249) |

Settings height (§3.8): measured in the dev preview at 440 pt, pt-BR, mode C
with the metric group, the notch note, 3 muted apps and a two-line error line:
851 / 1001 / 1183 pt (en 831 / 978 / 1128) → `height_for` 860 / 1010 / 1190.
`fitted_height` still clamps to the screen's work area.

## 8. Implementation log

- **Done:** §3.2 report additions (`DimState.clearing`, `HealthReport.runaways`,
  `RuleState::clearing`, `Runaway::all_clearing`); `i18n::names`
  (`display_name`, `fit_name`, moved from `tray/view.rs`, which re-exports
  `culprit_name`); `notify/` (`mod.rs` types and `thresholds`, `policy.rs`,
  `ledger.rs`, `text.rs`, `focus.rs`, `store.rs`, `deliver.rs`,
  `test_hook.rs`); `TrayPublisher` gains the `Notifier`; plugin registration,
  Live-only `set_application` + `on_action("tap")`, test hook in `setup`;
  Settings fields, hand-written `Default`, redacting `Debug`, `MutedApp`,
  validation, `SettingsPatch.notificationsEnabled`, shared `apply::update<E>`,
  `set_app_muted` (`settings/mute.rs`); capabilities and manifest; 22 catalog
  keys per locale; `notifications-group.tsx`, `mute-toggle.tsx`, every app row
  expandable; `height_for` retuned; dev preview `?muted=N`.
- **Deviations:**
  - `ledger::to_json(ledger, wall)` takes the wall time it prunes against
    (AC-6's default golden is `to_json(&Ledger::default(), W0)`); `pruned` and
    `clamp` are `Ledger` methods.
  - Extra files beyond §3.11 to keep each small: `notify/store.rs` (file I/O),
    `notify/test_hook.rs` (debug hook), `notify/deliver_tests.rs`,
    `settings/mute.rs`, `settings/tests_notify.rs`, `i18n/names.rs`,
    `health/tests/notify_fields.rs` (AC-9 instead of `hysteresis.rs`/`report.rs`,
    both near 300 lines), `src/test/mute-data.ts`. `notify/mod.rs` is 160 lines
    (target was < 120: the enums carry their `name()`s).
  - `delivery_mode(debug, is_dev, live, state, real)` also takes the real path
    and returns a `ModeChoice { mode, path, live_without_state }`, so the
    `warn!` is decided purely; a release build under `is_dev` (impossible in
    practice) is `DryRun`.
  - The state-level step is `SettingsState::apply<E>(f) -> Result<Update,
    UpdateError<E>>`; the app-level shared function is exactly §3.7's
    `apply::update<E>`. `SettingsState::update(patch)` stays, test-only.
  - `Critical` reason pick: with memory live and no Critical memory reason in
    `reasons`, the first Critical thermal reason is used when thermal is also
    Critical; otherwise `None` (generic body).
  - AC-11's Tab order is checked as the document order of the region's
    focusable controls (row buttons use SPEC-0009's roving `tabIndex`, so only
    one row button is a Tab stop at a time).
  - `focus::TRACKED` is `["settings"]` (SPEC-0016 not merged); `FocusMask` takes
    the label list as a parameter so AC-5's onboarding cases run now.
  - AC-13 ran on the debug bundle, not `tauri dev` (§7).
- **Problems → solutions:**
  - `cargo test` sorted runaway keys `own:node` after `exe:/usr/bin/yes` (byte
    order), not as the test first assumed → the test now expects `exe:…` first.
  - The notifications group's error line reuses `settings.error.save`, whose
    pt-BR text is "Não consegui salvar essa mudança. Tente de novo." (not the
    panel's `apps.mute.errorSave`) → test fixed to the catalog value.
  - `preview_start` needs a launch config outside the worktree → the dev server
    ran from the worktree's own `node_modules/.bin/vite --port 1435` and was
    stopped after measuring.
- **Follow-ups:** owner checks AC-13 (dev), AC-14…AC-20 (checklist); SPEC-0016,
  when it merges, adds `onboarded` to the hand-written `Default` and the golden,
  extends `focus::TRACKED` to `app_windows::LABELS`, hooks
  `focus::on_window_event` in `onboarding.rs`, grants
  `notification:allow-is-permission-granted` in `onboarding.json`, orders its
  `is_available` read before `notify::deliver::setup_live`, and retunes
  `height_for`; the conditional UNUserNotificationCenter spec only if
  AC-14/AC-20 fail.
- **Code review fixes (2026-12-20):**
  - `mute::next` accepted keys over `MUTED_KEY_MAX` (1024 bytes; e.g.
    `own:exe:` + a long `proc_pidpath` path) that `file::check_muted` rejects,
    so one mute could make the next launch move `settings.json` aside and reset
    every preference → `next` now returns `Err(Unknown)` for an empty or
    over-long key before appending. Regression test
    `a_key_the_file_cannot_hold_is_never_muted` (tests_notify.rs): a
    `MUTED_KEY_MAX + 1`-byte key and an empty key are rejected with nothing
    saved; a key of exactly `MUTED_KEY_MAX` bytes is saved and the file loads
    back equal.
- **Merge with SPEC-0019** (rebased onto it, 2026-12-20):
  - Field order: SPEC-0019's `scanDownloads`, `scanNodeModules` stay after
    `mutedApps` (SPEC-0019 §3.7 puts them after `onboarded`, which SPEC-0016
    inserts before them). Golden:
    `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"scanDownloads":false,"scanNodeModules":false}`.
    The hand-written `Default` and redacting `Debug` list both new fields;
    `PatchKey` gains them.
  - Apply chain: SPEC-0019's testable `set_with(state, patch, steps, hook)` and
    this spec's `update<E>` combined as `update_with<E>(state, f, steps, hook)`
    (steps 1–3 under the lock, 4–8, step 8a, 9); `update<E>` passes the real
    steps and `privacy::hooks::on_settings_changed`; `set` is
    `update::<Infallible>`; `set_with` stays (test-only) over `update_with`.
    `Settings` is no longer `Copy`, so the step 8a hook takes `&Settings`.
  - Capabilities: `main.json` keeps both sides (`allow-set-app-muted`,
    `notification:allow-is-permission-granted`, `allow-allow-downloads`,
    `allow-relaunch-breathbar`).
  - Fieldsets: "Notificações" then "Armazenamento" (still last until "Sobre").
    Settings catalog keys: 33 (21 + 7 + 5).
  - `height_for` re-measured with both groups (dev preview, 440 pt, pt-BR, mode
    C, 3 muted apps, one-line error): 964 / 1176 / 1377 pt, plus one error line
    → 990 / 1205 / 1410. SPEC-0019's "Normal not clamped on a 900 pt screen"
    test (`the_default_size_is_not_clamped_on_a_900_pt_screen`) is dropped:
    with the notifications group no size fits 772 pt, so all three clamp and
    scroll there (as SPEC-0015 already accepted for Normal).

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M4 planning. Decisions: D1 delivery through tauri-plugin-notification 2.8.1 (NSUserNotification backend, verified in the crate sources), click via `on_action("tap")` with an energy check and a no-handler fallback, dry run in `tauri dev`; D2 fired events consume their arm and are dropped, never queued (panel open, cooldown, cap, off, muted); D3 cap over a rolling 24 h; D4 storage re-arms only when the disk is known, `storageNotified` persisted; D5 cooldowns and cap in `notify-state.json`, preferences (`notificationsEnabled`, default on, and `mutedApps`) in SPEC-0013's `settings.json`; D6 "Critical sustained 2 min" counts the live condition through the new `DimState.clearing`; D7 `HealthReport.runaways` untruncated; D8 every app row expandable so single-process apps can be muted; D9 `set_app_muted` resolves names from Rust's snapshot; D10 only `notification:allow-is-permission-granted` granted to the WebViews |
| 2026-12-20 | Revised after independent review | Catalog keys `apps.mute.label` + sibling `apps.mute.errorSave/errorUnknown/errorFull` (no leaf-and-parent key; per-code panel errors; 22 keys); hand-written `Settings::default()` so notifications are on for a missing or moved-aside file, SPEC-0013 golden string updated; `MutedApp` drops `deny_unknown_fields` (downgrade-safe); TS `SettingsPatch` narrowed with `Pick`, `DEFAULT_SETTINGS`/`isSettingsView` extended and tested; rule 9 reconciled with SPEC-0014 (expandable ⇔ app row; region order actions → processes → toggle, toggle outside the actions group, Tab order, test ownership; header no longer says independent); setup calls `notify_rust::set_application` once and logs `warn!` on failure, `notify-rust` direct dependency, cross-spec note for SPEC-0016 marked as not yet there; `Drop(AppActive)` with `app_active` from Settings window focus (decided over accepted risk, §6); AC-14/§7 launch through `open -n --env` and check LS registration before any fallback; AC-16 panel-open sub-case moved to AC-5; AC-17 accepts 5 or 6 min; AC-18 bounds idle wake-ups and threads with 3 uncleared notifications; AC-20 split into agent AC-20a (no keychain prompt) and owner AC-20b (Focus/DND, System Settings, never toggled by the agent) | Independent review findings on SPEC-0015 (catalog nesting, Settings default, SPEC-0014 conflict, swizzle safety, LS registration, autonomy limits, frontmost-app banners, wake-ups, flaky ACs, TS patch type, error texts, settings downgrade) |
| 2026-12-20 | Cross-spec consistency pass (M4) | Shared `settings::apply::update<E>(app, FnOnce(&Settings) -> Result<Settings, E>) -> Result<SettingsView, UpdateError<E>>` with SPEC-0016 (first to merge introduces it); soft merge order with SPEC-0016/0017 adopted (header, §3.7, §3.8 `height_for`): canonical field order language, textSize, displayMode, trayMetric, notificationsEnabled, mutedApps, onboarded, full golden pinned by the last to merge, AC-8 checks the fields and their position instead of one exact string, hand-written `Default` must list every field (AC-8 compares it with `from_json("{\"version\":1}")`), TS `PatchKey` that SPEC-0017 extends and SPEC-0016 never extends with `onboarded`; redacting `Debug` for `Settings`/`MutedApp` so SPEC-0013's step 9 and `settings: loaded` lines never log keys or names (AC-8); `focus.rs` tracks every normal window (`TRACKED`, bitmask; onboarding included once SPEC-0016 is in; AC-5 case); `notification:allow-is-permission-granted` on every WebView capability including `onboarding.json`, AC-19 extended; SPEC-0016 §3.2 now reads the Info.plist id (cross-spec note resolved); debug bundles default to dry run with an in-memory ledger unless `BREATHBAR_NOTIFY_LIVE=1` and `BREATHBAR_NOTIFY_STATE` are set (§3.6, new AC-13a, live preamble for AC-14…AC-18); AC-20a/b on `scripts/sign-local.sh --debug`; AC-14's "exactly one copy" replaced by "the tested copy is the one Launch Services resolves", `lsregister -u` only on agent-built copies, never `/Applications`; §3.8 table no longer calls own rows non-quittable; notification fallback is conditional `SPEC-0025`, roadmap update listed | Verified cross-spec review findings (SPEC-0013/0014/0016/0017/0024, roadmap M4) |
| 2026-12-20 | Implemented; status In progress (owner checks pending) | AC-1…AC-12, AC-13a and AC-21 pass; AC-13 in part (debug bundle instead of `tauri dev`); AC-14…AC-20 not run by the agent (no real notification on this Mac) and moved to the owner checklist; deviations in §8 |
| 2026-12-20 | Code review fixes | §3.7 mute command: empty or over-`MUTED_KEY_MAX` keys → `Err(Unknown)`, so a saved file always passes the load check; §8 entry with regression test | Code review finding: a long-path mute saved a file the reader rejected, resetting all settings on relaunch |
| 2026-12-24 | §3.5: the runaway notification uses the cause label for known macOS tasks | Post-release audit: it said "mediaanalysisd está pesando", while the tray and the panel named the task |
| 2026-12-24 | The conditional `UNUserNotificationCenter` delivery was called SPEC-0025 in this spec. That number went to the [visual refresh](SPEC-0025-visual-refresh.md) on 2026-12-21, so the fallback is now "a future spec" with no number; the 2026-12-20 rows above keep the old name. Noted for AC-14: the log of the owner's Mac has 12 `notify: delivered` lines from the installed app (2026-12-20 to 2026-12-24); whether a banner was seen is still the owner's check | One number named two specs (post-release audit) |
| 2026-12-25 | Changed by [SPEC-0029](SPEC-0029-memory-level.md) §3.2: memory is Critical for swap-outs only while macOS also reports pressure, so a plain burst no longer leads to the `Critical` notification. Policy and texts unchanged; a policy test fed by the engine added | Owner decision D1 |
