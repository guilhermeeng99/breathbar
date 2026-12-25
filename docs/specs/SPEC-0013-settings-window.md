# SPEC-0013: Settings window v1

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending); the window layout (one column) superseded by [SPEC-0025](SPEC-0025-visual-refresh.md): a sidebar with pages (2026-12-21) |
| Milestone | M3 |
| Requirements | FR-61, FR-62, FR-63 (settings window side), FR-3 (choose A or B; C and D shown greyed until SPEC-0017), FR-1 (Dock icon only while Settings is open), FR-18 (the settings button), FR-66 (Reopen while Settings is open), NFR-1, NFR-4, NFR-5, NFR-6, NFR-10 |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md), [ADR-0007](../architecture/decisions/0007-languages.md) |
| Depends on | SPEC-0002 (panel, `HideReason`, Reopen), SPEC-0006 (`Locale`, `pick_locale`, `Catalog`, `I18n`, `TrayState`, `DisplayMode`, `get_locale`/`loadLocale`, which this spec replaces), SPEC-0007 (`tray::render(app, state, report)`), SPEC-0009 (Zustand; `src/lib/i18n-context.tsx` `LocaleProvider`/`useT`/`useLocale`; `src/lib/text-size.ts` `TextSize`/`applyTextSize`; `src/styles/tokens.css` and `panel.css`; `Button` and `icons.ts` `Settings`; `panel-footer.tsx` and the `footer.settings` key; `src/dev/preview.ts`; `tray::shown_report`; fetch on `panel:will-show`), SPEC-0010, SPEC-0011, SPEC-0012. **Merge order**: SPEC-0009 first, then SPEC-0010, 0011 and 0012 (any order; additive DTO fields and fixtures), then **this spec, last** |
| Branch / PR | `spec/0013-settings-window` / #26 |
| Created / Done | 2026-12-20 / implemented 2026-12-20 (on-screen checks pending, §7) |

## 1. Summary

A small Settings window, opened from a gear button in the panel, with three
choices from the [UX spec §4](../product/ux-spec.md#4-settings-window):
"Exibição na barra de menus" (modes A and B; C and D greyed until M4),
"Tamanho do texto" (Normal / Grande / Muito grande) and "Idioma" (Sistema /
Português (Brasil) / English). A change applies at once, with no Save button: the
menu bar title, tooltip and accessibility label redraw in the new mode and
language, and the panel and the window re-render in the new language and text
size. Settings live in a small versioned JSON file in the app data folder,
written atomically by Rust. While the window is open Breathbar shows a Dock icon
and a Cmd-Tab entry (FR-1); closing the window destroys its WebView and makes the
app menu bar–only again. Rust stays the single owner of settings: the WebViews
read them with `get_settings`, change them with `set_settings`, and hear about
changes through `settings:changed`.

## 2. Scope

**In scope**
- `Settings { language, textSize, displayMode }`, defaults, the settings file
  (`settings.json`, `std::fs`, atomic write, corrupt-file handling) (§3.1, §3.2).
- The effective locale (setting or system) and live language switching for the
  tray, the panel and the Settings window (§3.3, §3.4).
- Display mode A/B as a setting. It replaces `BREATHBAR_TRAY_MODE` (SPEC-0006
  §3.10) (§3.4).
- Text size: root font size × 1.0 / 1.15 / 1.3 in both windows (§3.8).
- Commands `get_settings`, `set_settings`, `open_settings`, `close_settings`,
  `settings_ready`; event `settings:changed`; a second capability file for the
  `settings` window (§3.5).
- The `settings` window: created on demand, Dock icon and activation policy,
  focus, close, Reopen, keyboard (§3.6, §3.7).
- Frontend: bootstrap by window label, settings store, Settings UI, the panel's
  gear button and Cmd-, (§3.8–§3.10).
- Every string in pt-BR and English (§3.11).

**Out of scope**
- Notifications on/off and muted apps (FR-51, SPEC-0015), "Abrir ao iniciar
  sessão" (FR-60, SPEC-0016) and "Sobre" (version, links, license; added with
  SPEC-0016). They are the other rows of UX §4 and join this window in M4.
- Modes C and D, the mode-C metric and the notch warning for D (SPEC-0017).
- A theme setting: FR-63 says the theme follows the system, so there is none.
- Following a change of the **system** language while the app runs. "Sistema"
  is resolved at launch, as in SPEC-0006 (§6).
- An app menu (Edit, Window). The window has no text field (§3.7).
- `tauri-plugin-store` (decision in §3.2).

## 3. Design

### 3.1 Settings model (`src-tauri/src/settings/mod.rs`, pure)

> SPEC-0017 adds `displayMode` `"c"`/`"d"` and `trayMetric` (§3.5 there); the
> rejection examples now use `"e"`.

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LanguagePref {
    #[default] #[serde(rename = "system")] System,
    #[serde(rename = "pt-BR")] PtBr,
    #[serde(rename = "en")] En,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextSize { #[default] Normal, Large, Xlarge }   // "normal" | "large" | "xlarge"

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)] pub language: LanguagePref,
    #[serde(default)] pub text_size: TextSize,
    #[serde(default)] pub display_mode: DisplayMode,   // tray::view::DisplayMode
}

/// The `set_settings` input: only the fields being changed. Strict: unknown
/// fields and unknown values are rejected; a missing field means "unchanged".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsPatch {
    pub language: Option<LanguagePref>,
    pub text_size: Option<TextSize>,
    pub display_mode: Option<DisplayMode>,
}
impl Settings { pub fn merged(self, patch: SettingsPatch) -> Settings; }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView { pub settings: Settings, pub locale: Locale, pub revision: u64 }

pub fn effective_locale(pref: LanguagePref, system: Locale) -> Locale;
```

- **`DisplayMode`** (SPEC-0006 §3.6) gains `Default` (= `A`, FR-3), `Serialize`
  and `Deserialize` with `#[serde(rename_all = "lowercase")]`: `"a"` | `"b"`.
  SPEC-0017 adds `"c"` and `"d"`. A payload with `"c"` is rejected by
  deserialisation before the command body runs, so the M3 rule "C and D are not
  selectable" holds in Rust, not only in the UI. `tray::DEFAULT_MODE` is removed;
  `DisplayMode::default()` replaces it.
- **`effective_locale`**: `System` → `system`; `PtBr` → `Locale::PtBr`; `En` →
  `Locale::En`. `system` is SPEC-0006's `pick_locale(languages)` result, computed
  once in `setup` (including the debug `BREATHBAR_LOCALE` override, which keeps
  acting as the system language).
- **`revision`** counts accepted changes in this run (0 at launch). The frontend
  ignores a view whose revision is lower than the one it holds, so two quick
  changes can't arrive out of order (§3.9).
- **Defaults**: `{ language: "system", textSize: "normal", displayMode: "a" }`.
- **`Settings` vs `SettingsPatch`.** `#[serde(default)]` on `Settings` serves
  the file parser only (§3.2: later specs add fields without a version bump).
  The command input is `SettingsPatch`, which has no `serde(default)` and
  `deny_unknown_fields`, so a malformed payload is rejected instead of resetting
  the missing fields to defaults. A patch carries only the field the user
  changed, so two quick changes in different groups can't overwrite each other
  (§3.3, §3.10).

### 3.2 The settings file (`settings/file.rs`)

**Decision: a typed struct written with `std::fs`, not `tauri-plugin-store`.**
The overview planned the plugin and the M3 contract named it. Reading
`tauri-plugin-store` 2.5.1 (the current 2.x; 3.0 is alpha) shows two problems for
this use:
- `StoreBuilder::build` ignores load errors: `let _ = store_inner.load();`
  (`src/store.rs:233-235`). A corrupt file silently becomes the defaults and is
  overwritten on the next save. AGENTS.md forbids silent fallbacks.
- `save` is `fs::write(&self.path, bytes)` (`src/store.rs:318-323`), not atomic:
  a crash mid-write leaves a truncated file.

The plugin would also add `tokio` timers for auto-save and a JS command surface
that Breathbar would not grant anyway (Rust owns settings). SPEC-0008 already
writes its history with `std::fs`, atomically. So: **no new dependency**. The
overview's Plugins row loses `-store` (Docs to update).

```json
{ "version": 1, "language": "system", "textSize": "normal", "displayMode": "a" }
```

```rust
pub const FILE_NAME: &str = "settings.json";
pub fn to_json(s: &Settings) -> String;                                 // pure, adds "version": 1
pub fn from_json(text: &str) -> Result<Settings, SettingsFileError>;    // pure
pub fn load(path: &Path) -> Result<Settings, LoadError>;                 // NotFound → Ok(default)
pub fn save(path: &Path, s: &Settings) -> std::io::Result<()>;          // atomic
```

- **Path**: `app.path().app_data_dir()?.join("settings.json")`
  (`~/Library/Application Support/io.github.guilhermeeng99.breathbar/`, tauri
  2.13.1 `src/path/desktop.rs:251`), next to SPEC-0008's `disk-history.json`.
  Debug builds only: `BREATHBAR_SETTINGS=<path>` replaces it, so the agent's
  checks never touch the real file.
- **Format rules.** Missing fields take their default (later specs add fields
  without a version bump). Unknown fields are ignored. `version` ≠ 1, invalid
  JSON or an unknown value (`"displayMode": "c"`, `"textSize": "huge"`) is a
  `SettingsFileError`.
- **Load** in `setup`. A missing file means defaults, and no file is written
  until the first change. A file that fails `from_json` is renamed to
  `settings.bad.json` (replacing an older one) and the defaults are used, with
  `error!("settings: file unreadable ({e}), moved aside")`. Any other I/O error,
  or `app_data_dir()` failing, logs `error!`, uses the defaults and sets
  `path = None`: changes then apply for this run only (documented degradation,
  as in SPEC-0008 §3.6).
- **Save**: `create_dir_all` on the parent, write `settings.json.tmp`,
  `sync_all`, `rename` over the real file. SPEC-0008's `forecast_io` has the
  same steps: whichever spec lands second moves them into one helper,
  `src-tauri/src/atomic_file.rs` (`write_atomic(path, bytes)`), used by both.

### 3.3 Settings state and the apply chain (`settings/apply.rs`)

```rust
pub struct SettingsState {                      // managed
    inner: Mutex<Current>,                      // { settings, revision }
    path: Option<PathBuf>,
    system: Locale,
}
pub fn get(app: &AppHandle) -> SettingsView;
pub fn set(app: &AppHandle, patch: SettingsPatch) -> Result<SettingsView, SettingsError>;
```

`set` runs these steps; the first three hold `inner`, so concurrent calls are
serialised and each merges into the latest value:
1. `next = current.merged(patch)`; `next == current` → return the current view. Nothing is saved, nothing is
   emitted, no log line.
2. `path` is `Some` → `save`. On error: `error!("settings: save failed ({e})")`,
   return `Err(SettingsError::Save)`. **Nothing changes**: state, tray and
   windows keep the old settings, and the UI says so (§3.10).
3. Store `next`, `revision += 1`, build the view; unlock.
4. `I18n::set_current(view.locale)` (§3.4).
5. `tray::set_prefs(app, mode, locale)` (§3.4).
6. If the language changed and the `settings` window exists: `set_title` with
   `settings.window.title` in the new locale.
7. If the text size changed and the window exists: `set_size` to the height for
   that size (§3.6).
8. `app.emit("settings:changed", view)` to every WebView.
8a. (SPEC-0019 §3.7) `privacy::hooks::on_settings_changed(app, old, new)`:
   `scanDownloads` `false → true` spawns one open of `~/Downloads` (the macOS
   prompt appears right after the click) and then a rescan;
   `scanNodeModules` `false → true` requests a rescan. Other transitions do
   nothing. Both `set_settings` and the panel's `allow_downloads` reach it.
9. `info!("settings: {old:?} → {new:?}")` (no user data in these values).

Steps 4–8a never fail the command: an error in each is logged with `error!` and
the next step still runs, because the file already holds the new value.
`inner` is never held while calling AppKit or emitting. It is held during the
file save (step 2), which is fine: the commands run off the main thread (§3.5).

`SettingsError` serialises as a string code (`"save"`), so the frontend can
tell it apart from a rejected payload (Tauri's own deserialisation message).

### 3.4 Locale and tray (changes to SPEC-0006)

- **`I18n`** becomes `I18n { current: RwLock<Locale> }` with `I18n::current()`
  and `set_current(locale)`. `setup` manages it with the **effective** locale.
  SPEC-0015's notifications read `current()` when they are built.
- **`TrayState`**: `mode` and `locale` move from plain fields into the mutex
  that already holds `last`, together with a generation counter:
  `inner: Mutex<TrayInner { mode, locale, epoch: u64, last: Option<TrayView> }>`.
  `render` reads `mode`, `locale` and `epoch` and computes `tray_view` and
  `diff` **under that lock**; the `TrayDiff` it posts carries that `epoch`.
  `tray_view` is pure and takes microseconds, and the lock still never covers
  AppKit or the post to the main thread.
- **Stale diffs are dropped.** Holding the lock orders the `last` updates, not
  the AppKit applies: a sampler tick that computed its diff under the old
  language may post it after the change's diff, or the change's diff may run
  inline on the main thread before an already queued one (tauri-runtime-wry
  2.14.0 `send_user_message`, `src/lib.rs:243-252`). Since `last` already holds
  the new view, later diffs would never repaint the stale title or label. So
  `apply` first takes the lock briefly and drops a diff whose `epoch` ≠
  `inner.epoch`, with `debug!("tray: stale diff dropped")`; `last` is left
  alone. Within one epoch, SPEC-0006 §3.7's rules are unchanged.
- **`tray::set_prefs(app, mode, locale)`** stores both, increments `epoch`, sets
  `last = None`, then calls `tray::refresh(app)`: lock `SharedAppState`, clone,
  unlock, and call `render(app, &clone, clone.health.as_ref())` (SPEC-0007
  §3.10; `render` applies SPEC-0009's `tray::shown_report`, so
  `BREATHBAR_FORCE_LEVEL` is honoured). It runs on the command's worker thread
  (§3.5), so the refresh is always queued with `run_on_main_thread`, never
  applied inline. So the menu bar changes at once, not at the next tick (≤ 5 s).
  Its `RenderOutcome` is dropped: only the sampler feeds `set_elevated`, and a
  mode or language change can't change the level.
- **`setup` order** (SPEC-0006 §3.7, steps 1–2 become):
  1. `system = pick_locale(...)`; `BREATHBAR_FORCE_LEVEL` read as before;
     `BREATHBAR_TRAY_MODE` is **gone**;
  2. resolve the settings path, `load` (§3.2), `locale =
     effective_locale(settings.language, system)`;
     `manage(SettingsState)`, `manage(I18n { current: locale })`;
  3. onwards unchanged, with `TrayState` built from `settings.display_mode`
     and `locale`.
- **`get_locale` and `src/lib/locale.ts` (`loadLocale`) are removed**: the
  effective locale now comes in `SettingsView` (`get_settings`), which the
  bootstrap already needs (§3.9). Their `build.rs` and capability entries go too.

### 3.5 IPC and permissions

| Command | Args (JS) | Returns | Called from |
| --- | --- | --- | --- |
| `get_settings` | — | `SettingsView` | both windows (bootstrap; the panel also on `panel:will-show`) |
| `set_settings` | `{ patch: SettingsPatch }` | `SettingsView` or error `"save"` | `settings` |
| `open_settings` | — | — | `main` (gear, Cmd-,) |
| `close_settings` | — | — | `settings` (Cmd-W) |
| `settings_ready` | — | — | `settings` (first render) |

| Event | Payload | Sent to |
| --- | --- | --- |
| `settings:changed` | `SettingsView` | all WebViews (`Emitter::emit`, tauri 2.13.1 `src/lib.rs:976`) |

- `build.rs` app manifest (`AppManifest`): add the five commands; remove
  `get_locale`. Every command listed there is granted in exactly the
  capabilities below (AC-11); no remote origin, no new plugin.
- `capabilities/main.json` (windows `["main"]`): add `allow-get-settings`,
  `allow-open-settings`; remove `allow-get-locale`. **The panel cannot call
  `set_settings`.**
- New `capabilities/settings.json` (windows `["settings"]`): `core:event:allow-listen`,
  `core:event:allow-unlisten`, `allow-get-settings`, `allow-set-settings`,
  `allow-close-settings`, `allow-settings-ready`, `allow-quit-breathbar`. No
  `core:default`, no `core:window:*`: show, focus, size and close happen in
  Rust. Capabilities match windows by label, so a window created at runtime
  with the label `settings` gets exactly this set.
- **CSP**: unchanged. Same `index.html`, same bundle, no inline styles (text
  size uses a `data-` attribute, §3.8), no new origin. `freezePrototype` stays.
- **Threads.** All five commands are `#[tauri::command(async)]` on plain
  `fn`s, so they run on Tauri's thread pool, not the main thread (tauri-macros
  2.8.1 `src/command/wrapper.rs:116`, `:256` "sync_threadpool"). The fsync'd save
  in `set_settings` therefore never blocks the main thread, and the tray
  refresh is always queued (§3.4). Anything that touches a window is posted with
  `app.run_on_main_thread`, so all window work is serialised on the main thread
  and two quick `open_settings` calls can't build two windows (the posted job
  checks `get_webview_window("settings")` first). On the main thread,
  tauri-runtime-wry runs window creation inline (`send_user_message`,
  tauri-runtime-wry 2.14.0 `src/lib.rs:243-260`), so this does not deadlock.

### 3.6 The `settings` window and the Dock (`settings_window.rs`, `dock.rs`)

**Open** (`open_settings`, on the main thread):
1. `panel::hide(app, HideReason::OpenSettings)` (new reason, §3.7).
2. If `get_webview_window("settings")` exists: `unminimize`, `show`,
   `set_focus`; `debug!("settings window: focus existing")`; done.
3. `dock::show(app)`: `AppHandle::set_activation_policy(Regular)` (tauri 2.13.1
   `src/app.rs:769`; tao 0.38.0 calls `NSApp.setActivationPolicy`,
   `src/platform/macos.rs:426-437`). `info!("dock: Regular")`.
4. Build:

```rust
WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("index.html".into()))
    .title(catalog.t(locale, "settings.window.title", &[]))
    .inner_size(SETTINGS_WIDTH, height_for(settings.text_size))
    .resizable(false).maximizable(false).minimizable(true)
    .center()
    .visible(false)            // shown by settings_ready, after the first render
    .theme(None)               // follows the system (FR-63)
    .build()
```

   (tauri 2.13.1 `src/webview/webview_window.rs`: `new` :101, `center` :507,
   `maximizable` :548, `minimizable` :559, `inner_size` :869, `resizable` :901,
   `title` :908, `visible` :934, `theme` :945.) On error: `error!`, `dock::hide`,
   return.
5. `on_window_event`: `WindowEvent::Destroyed` → `dock::hide(app)`;
   `info!("settings window: closed")`.
6. Fallback: a thread sleeps 1.5 s, then posts "show and focus if not visible"
   with `warn!("settings window: no ready signal, shown anyway")`. A broken
   frontend must not leave an invisible window with a Dock icon.

**Ready** (`settings_ready`): if not visible, `show` and `set_focus`
(`:2379`, `:2432`; `set_focus` activates the app, which is right for a normal
window); `info!("settings window: opened")`. Showing after the first render avoids
a white flash in dark mode.

**Test hooks** (`cfg(debug_assertions)` only, read once in `setup`; release
builds ignore them), so the guards above can be exercised on screen (AC-20):
- `BREATHBAR_SETTINGS_NO_READY=1`: `settings_ready` is ignored
  (`debug!("settings window: ready ignored (test hook)")`), so only the 1.5 s
  fallback can show the window.
- `BREATHBAR_SETTINGS_FAIL_BUILD=1`: step 4 returns an error without calling
  `build()`, exercising the `error!` + `dock::hide` path.

**Size.** `SETTINGS_WIDTH = 440`. `height_for(TextSize)` is a three-entry table,
starting at 400 / 450 / 500 pt and tuned during implementation so that the pt-BR
layout (the longer one) fits with no scrollbar at each size (AC-15). Retuned by
SPEC-0017 (640 / 735 / 855) and SPEC-0019, whose "Armazenamento" fieldset makes
it 765 / 925 / 1092 (SPEC-0019 §7, after its code review: Normal fits a 1440x900
screen with the Dock; Grande and Muito grande clamp and scroll there); `fitted_height` clamps it to the work area. A text-size
change while the window is open calls `set_size` (`:2404`). The content is also a
scroll container, as a safety net.

**Close.** The red button, or Cmd-W → `close_settings` → `window.close()`
(`:2389`). The window is **destroyed**, not hidden: its WebView goes away, which
keeps the closed-state memory of NFR-1 (Settings is rare). Whether WebKit's
WebContent process really goes away with it is checked on screen (AC-21). The
hidden `main` panel window still exists, so closing Settings never triggers Tauri's exit on last
window.

**`dock::hide(app)`**: `set_activation_policy(Accessory)`;
`info!("dock: Accessory")`. Then, if `NSApp.isActive()` and the panel is not
visible, `NSApp.hide(None)`, the same technique `panel::hide` uses (SPEC-0002
changes log). An accessory app with no window would otherwise keep keyboard focus,
and the app the user came from would not get it back (AC-13).

### 3.7 Panel and app integration

- **Gear button.** `src/app/settings-button.tsx`: SPEC-0009's `Button`
  primitive (`src/components/ui/button.tsx`, the same variant SPEC-0009 gives
  the Quit button next to it) with the `Settings` icon from
  `src/components/ui/icons.ts` (`aria-hidden`) and the visible text
  `footer.settings` "Ajustes" / "Settings" (key owned by SPEC-0009 §3.11), as in
  UX §3's footer (`⚙ Ajustes … Sair`). Click → `invoke("open_settings")`.
  `panel-footer.tsx` (SPEC-0009 §3.8) places it at the left of its last row.
  Hit target from the primitive (`--bb-hit`, ≥ 28 px).
- **Cmd-,** in the panel's key handler (`use-panel.ts`) calls `open_settings`,
  the macOS shortcut for settings.
- **`HideReason::OpenSettings`** in `panel.rs`. `hide` must not call
  `NSApp.hide(None)` for it, and also not for Esc or Toggle while the settings
  window exists: today `hide` hides the whole app when it is active (to give
  activation back after a Reopen), which would also hide the Settings window.
  New rule: `reason ∉ {ResignedKey, OpenSettings, Handoff} && NSApp.isActive()
  && !settings_window::is_open(app)`. `Handoff` is SPEC-0012's reason (§3.8
  there, merged before this spec): after a successful `open_system_settings` or
  `open_activity_monitor` the opened app takes activation itself, so it stays
  in the skip set (SPEC-0012 AC-8, AC-15).
- **Reopen** (`lib.rs`): `RunEvent::Reopen { .. }` →
  `if !settings_window::focus_if_open(app) { panel::reopen(app) }`. A Dock-icon
  click while Settings is open (also a Reopen) then brings Settings forward,
  as Mac apps do. With Settings closed, FR-66 is unchanged.
- **Panel shown while Settings is open** (the user clicks the menu bar icon):
  allowed. The panel floats above it and hides on a click outside as usual.

### 3.8 Text size and the window's styles

UX §4: root `rem` × 1.0 / 1.15 / 1.3. The mechanism is SPEC-0009's: the
`html[data-text-size=…]` rules in `src/styles/tokens.css` (15 / 17.25 /
19.5 px) and `applyTextSize(size)` in `src/lib/text-size.ts`. This spec only
supplies the value: `applyDocumentPrefs` (§3.9) calls
`applyTextSize(view.settings.textSize)` in both windows. It adds no size rule
of its own.

- **Contract with SPEC-0009–0012** (already in their drafts): text sizes, line
  heights and the spacing that should grow with text use `rem`. Fixed geometry
  stays in `px`: the 360 pt card width, the arrow, the shadow margins and
  hairlines. The panel's height then follows through SPEC-0009's natural-height
  `ResizeObserver` → `set_panel_height`.
- **Settings window styles**: new `src/styles/settings.css`, imported from
  `src/styles.css` after `panel.css`, scoped to `:root[data-window="settings"]`:
  opaque `--bb-card` background on `html, body`, `--bb-fg` text, and a
  `.settings-scroll` container (`overflow-y: auto`, full height) as the safety
  net of §3.6. Tokens and contrast pairs come from `tokens.css` unchanged.
- **Scoping SPEC-0009's shell rules**: `panel.css`'s `html, body { background:
  transparent; overflow: hidden }` (and any other document-level shell rule)
  becomes `:root[data-window="main"], :root[data-window="main"] body`, so it
  does not apply to the settings document. `data-window` is set before the
  first render (§3.9), and both windows are hidden at that moment.
- A `data-` attribute, not an inline style: the CSP's `style-src 'self'` stays
  as it is.

### 3.9 Frontend bootstrap and store

`src/lib/settings.ts`:

```ts
import type { TextSize } from "./text-size";           // SPEC-0009
export type LanguagePref = "system" | "pt-BR" | "en";
export type DisplayMode = "a" | "b";                 // "c" | "d": SPEC-0017
export type Settings = { language: LanguagePref; textSize: TextSize; displayMode: DisplayMode };
export type SettingsPatch = Partial<Settings>;
export type SettingsView = { settings: Settings; locale: Locale; revision: number };
export const DEFAULT_SETTINGS: Settings;
export function isSettingsView(value: unknown): value is SettingsView;
export async function loadSettings(fallback?: readonly string[]): Promise<SettingsView>;
export async function saveSettings(patch: SettingsPatch): Promise<SettingsView>;
```

- `loadSettings` calls `get_settings` and validates the result. On a rejection or
  an invalid value it logs `console.error` and returns
  `{ settings: DEFAULT_SETTINGS, locale: pickLocale(fallback), revision: -1 }`
  (documented degradation, as SPEC-0006's `loadLocale` was). `revision: -1`
  marks the view as **degraded**: the panel still renders with it, the Settings
  window does not offer it for editing (§3.10).
- `saveSettings(patch)` calls `set_settings({ patch })` with only the changed
  field.
- **Store** `src/stores/settings-store.ts` (Zustand, from SPEC-0009):
  `{ view: SettingsView; receive(view) }`. `receive` keeps the view with the
  higher `revision` and drops older ones (a degraded view, −1, is replaced by
  any real one). Selectors: `selectLocale`, `selectSettings`, `selectDegraded`.
- **Locale reaches components through SPEC-0009's `LocaleProvider`** (option
  kept from SPEC-0009 §3.6, which this spec amends only in where the value
  comes from): `src/root.tsx` exports `pickRoot(label)` and a `Root` component
  that renders `<LocaleProvider locale={useSettingsStore(selectLocale)}>` around
  the picked app. `useT()`/`useLocale()` and every component keep reading the
  context; nothing else reads the store's locale. `PanelApp` has no `locale`
  prop.
- **`src/main.tsx`**, all before the first render, so StrictMode's double
  effects can't duplicate any of it. It replaces SPEC-0009's `await
  loadLocale()` step:
  1. `label = getCurrentWindow().label` (`@tauri-apps/api` 2.13.0
     `window.js:109-114`: reads window metadata, no IPC, no permission);
  2. `view = await loadSettings()`; `useSettingsStore.getState().receive(view)`;
  3. `applyDocumentPrefs(view, label)`: `<html lang>` = `view.locale`,
     `data-window` = label, and SPEC-0009's `applyTextSize(view.settings.textSize)`;
     `useSettingsStore.subscribe` keeps `lang` and the text size in step after
     that;
  4. `listen("settings:changed", e => isSettingsView(e.payload) && receive(e.payload))`
     (it lives as long as the WebView);
  5. render `<Root label={label}/>`: `pickRoot("main")` → `PanelApp`,
     `"settings"` → `SettingsApp`; any other label throws (fail loudly).
- **Browser preview** (SPEC-0009 §3.4, `src/dev/preview.ts`, dev server only):
  instead of passing a locale, it seeds the settings store with
  `receive({ settings: { ...DEFAULT_SETTINGS, textSize, language }, locale,
  revision: 0 })` from `?text=` and `?lang=` (locale = `?lang=` or
  `pickLocale(navigator.languages)`), calls `applyDocumentPrefs(view, "main")`
  and renders `<Root label="main"/>`. `?window=settings` renders the Settings
  window the same way (its `invoke`s fail and show the error line; layout only).
- **Hidden panel.** The panel's WebView may be suspended while hidden, so a
  `settings:changed` it gets while Settings is open may only run when it wakes.
  So the panel also re-reads settings on `panel:will-show` (the hook where
  SPEC-0009 already fetches the snapshot): `loadSettings().then(v => v.revision
  >= 0 && receive(v))`. The revision rule makes the event and the re-read
  order-independent. AC-16 checks the first frame after reopening. This needs
  no change to SPEC-0002's `panel:will-show` payload.

### 3.10 Settings UI (`src/settings-window/`)

> SPEC-0017 §3.6 enables C and D, adds the mode C metric group and the notch
> note, removes `settings.display.soon`, and retunes `height_for`.

```text
┌ Ajustes do Breathbar ───────────────────────┐
│ Exibição na barra de menus                  │
│  (•) Só o ícone                             │
│  ( ) Ícone e uma palavra quando algo pesa   │
│  ( ) Ícone e um número — em breve  (dimmed) │
│  ( ) Texto compacto — em breve     (dimmed) │
│ Tamanho do texto                            │
│  (•) Normal  ( ) Grande  ( ) Muito grande   │
│ Idioma                                      │
│  (•) Sistema                                │
│  ( ) Português (Brasil)                     │
│  ( ) English                                │
└─────────────────────────────────────────────┘
```

- **Order and wording** follow UX §4: display, text size, language. Each group
  is a `<fieldset>` with a `<legend>` and native `<input type="radio">` inside
  its `<label>`: plain elements (no Base UI), with Tab between groups and arrow
  keys within a group for free, and the names VoiceOver needs.
- **Immediate apply.** Choosing an option calls `saveSettings({ [field]: value })`
  with **only that field** (a `SettingsPatch`). Saves are serialised in the
  window: one `set_settings` in flight at a time, the next one chained after
  it, so two quick changes of the same group reach Rust in the order chosen.
  The radios show `pending ?? view.settings`, where `pending` is the last
  requested value of each field: the chosen option is checked at once (so
  native arrow-key selection behaves normally) and `pending` is cleared when the
  queue drains. On error, that field's `pending` is dropped, so the option
  saved in Rust is checked again, and a `role="alert"` line shows
  `settings.error.save`. The next successful change clears it.
- **Degraded load.** If the window's `loadSettings` returned a degraded view
  (`revision < 0`), every radio is `disabled` and a `role="alert"` line shows
  `settings.error.load` instead of offering defaults that are not the real
  settings. A later `settings:changed` with a real view enables them.
- **C and D** are `disabled` radios whose label ends in `settings.display.soon`
  ("em breve"). VoiceOver reads them as dimmed. SPEC-0017 enables them.
- **Keyboard**: Cmd-W → `close_settings`; Cmd-Q → `quit_breathbar` (there is no
  app menu, SPEC-0002 §3.1). Esc does nothing (a normal window, not a popover).
  Visible `:focus-visible` ring (2 px `--bb-focus`, as SPEC-0009's primitives),
  hit targets ≥ `--bb-hit`. Native radios give Tab between groups and arrows
  within a group in WebKit; jsdom does not implement that, so it is checked on
  screen (AC-22), not in Vitest.
- **Initial focus**: before calling `settings_ready`, `SettingsApp` focuses the
  checked radio of the first group (display mode). A `window` `focus` listener
  does the same if `document.activeElement` is `body`, so opening with Cmd-,
  from the keyboard always lands on a control.
- **Ready**: `SettingsApp` calls `settings_ready` once after its first render,
  guarded by a module-level flag, so StrictMode can't call it twice.
- **Look**: opaque window background from `src/styles/settings.css` (§3.8,
  `--bb-card`); light and dark follow `prefers-color-scheme`; contrast pairs are
  SPEC-0009's tokens (`--bb-fg`/`--bb-muted` on `--bb-card`, already in its
  contrast test). The disabled text uses `--bb-muted`.
- `html` and `lang` follow the effective locale, so VoiceOver pronounces each
  language correctly.

### 3.11 Strings (`settings.*` prefix, owned by this spec)

| Key | pt-BR | en |
| --- | --- | --- |
| `settings.window.title` | Ajustes do Breathbar | Breathbar Settings |
| `settings.display.legend` | Exibição na barra de menus | Menu bar display |
| `settings.display.a` | Só o ícone | Icon only |
| `settings.display.b` | Ícone e uma palavra quando algo pesa | Icon, plus a word when something is heavy |
| `settings.display.c` | Ícone e um número | Icon and a number |
| `settings.display.d` | Texto compacto | Compact text |
| `settings.display.soon` | {option} — em breve | {option} — coming soon |
| `settings.textSize.legend` | Tamanho do texto | Text size |
| `settings.textSize.normal` | Normal | Normal |
| `settings.textSize.large` | Grande | Large |
| `settings.textSize.xlarge` | Muito grande | Extra large |
| `settings.language.legend` | Idioma | Language |
| `settings.language.system` | Sistema | System |
| `settings.language.ptBR` | Português (Brasil) | Português (Brasil) |
| `settings.language.en` | English | English |
| `settings.error.save` | Não consegui salvar essa mudança. Tente de novo. | Couldn't save that change. Try again. |
| `settings.error.load` | Não consegui ler seus ajustes. Feche esta janela e abra de novo. | Couldn't read your settings. Close this window and open it again. |

The gear button's label is SPEC-0009's `footer.settings` (Ajustes / Settings);
this spec adds no duplicate key for it.
Language names are autonyms in both catalogs, so a user can always find their
own language. Rust uses only `settings.window.title`; it is listed in
`settings::KEYS` for SPEC-0006's key test.

### 3.12 Logging

`info!`: `settings: loaded {settings:?}` (setup), `settings: {old:?} → {new:?}`,
`dock: Regular|Accessory`, `settings window: opened|closed`. `debug!`:
`settings window: focus existing`, `tray: stale diff dropped`, `settings
window: ready ignored (test hook)`. `warn!`: the ready fallback. `error!`: bad
file moved aside, save failed, window build failed, any failed step of §3.3.
Settings values are logged through a redacting `Debug` (SPEC-0015 §3.7: the muted apps appear as a count, never keys or names), so they may appear at `info!`.

### 3.13 Files

| File | Approx. lines | Content |
| --- | --- | --- |
| `src-tauri/src/settings/mod.rs` | < 160 | types, defaults, `effective_locale`, `SettingsView`, `KEYS` |
| `src-tauri/src/settings/file.rs` | < 150 | `to_json`, `from_json`, `load`, `save`, bad-file move, debug path override |
| `src-tauri/src/settings/apply.rs` | < 150 | `SettingsState`, `get`, `set` (§3.3) |
| `src-tauri/src/settings/tests.rs` | < 300 | AC-1–AC-4 |
| `src-tauri/src/settings_window.rs` | < 220 | open, focus, ready, close, fallback, sizes, `is_open`, `focus_if_open` |
| `src-tauri/src/dock.rs` | < 60 | `show`, `hide` |
| `src-tauri/src/atomic_file.rs` | < 60 | `write_atomic`, if SPEC-0008 has not created it |
| `i18n/mod.rs`, `tray/mod.rs`, `tray/view.rs`, `panel.rs`, `lib.rs`, `commands.rs`, `build.rs` | edits | §3.4–§3.7 |
| `capabilities/main.json`, `capabilities/settings.json` | edits / new | §3.5 |
| `src/lib/settings.ts` / `.test.ts` | < 90 / < 120 | types, `loadSettings`, `saveSettings` |
| `src/stores/settings-store.ts` / `.test.ts` | < 60 / < 100 | store, revision rule, document prefs |
| `src/root.tsx` / `.test.tsx` | < 50 / < 80 | `pickRoot`, `Root` (`LocaleProvider` from the store) |
| `src/settings-window/settings-app.tsx` / `.test.tsx` | < 200 / < 250 | UI, keys, ready |
| `src/app/settings-button.tsx` / `.test.tsx` | < 50 / < 60 | gear button (`Button`, `icons.ts`) |
| `src/app/panel-footer.tsx` | edit | places the gear (SPEC-0009 §3.8) |
| `src/lib/i18n-context.tsx` / `.test.tsx` | edit | no API change; test: provider fed by the store re-renders `useT()` users (AC-8) |
| `src/dev/preview.ts` | edit | seeds the settings store (§3.9) |
| `src/lib/capabilities.test.ts` | < 80 | AC-11 |
| `src/styles/settings.css` | < 60 | new, §3.8 |
| `src/styles/panel.css` | edit | scope document rules to `data-window="main"` |
| `src/main.tsx`, `src/hooks/use-panel.ts`, `src/hooks/use-panel-feed.ts`, `src/styles.css` | edits | bootstrap, Cmd-,, re-read on `panel:will-show`, `@import "./styles/settings.css"` |
| `locales/pt-BR.json`, `locales/en.json` | +17 keys each | §3.11 |
| removed: `src/lib/locale.ts` / `.test.ts`, `get_locale` | — | §3.4 |

**Docs to update** (in the implementation PR): overview (layout:
`settings/`, `settings_window.rs`, `dock.rs`; Plugins row without `-store`; IPC
table: the five commands, `get_locale` removed, `settings:changed` payload);
SPEC-0006 §3.9–§3.10 pointers to this spec; SPEC-0009 §3.4/§3.6 (bootstrap
uses `loadSettings` instead of `loadLocale`; preview seeds the settings store;
`panel.css` document rules scoped to `data-window="main"`); SPEC-0006 §3.7
(`TrayInner.epoch`, stale-diff drop); UX §4 (the M3 rows, C/D "em breve",
immediate apply, Cmd-W); owner checklist (§4 owner checks, including AC-25's
release-build checkpoint); specs README;
devlog; roadmap M3 checkbox.

## 4. Acceptance criteria

The agent runs the on-screen checks with the debug app
(`bun tauri build --debug`, `src-tauri/target/debug/bundle/macos/Breathbar.app`),
`BREATHBAR_SETTINGS` pointing at a scratchpad file, screenshots through computer
use, and the log at `~/Library/Logs/io.github.guilhermeeng99.breathbar/`.
"**Owner check**" items go to the owner checklist and do not block the next spec.

- [x] AC-1: `from_json`/`to_json` (Rust): defaults are
      `{system, normal, a}`; round trip; `{"version":1}` alone → defaults;
      unknown field ignored; `version` 2, `"displayMode":"c"`, `"textSize":"huge"`,
      `"language":"fr"` and truncated JSON → error; `to_json(default)` is exactly
      `{"version":1,"language":"system","textSize":"normal","displayMode":"a"}`.
- [x] AC-2: `effective_locale` for all 3 × 2 cases (§3.1).
- [x] AC-3: File (temp dir): missing → defaults and no file created; `save` then
      `load` → equal; no `.tmp` left; corrupt file → moved to
      `settings.bad.json`, defaults returned; `save` into a read-only directory →
      `Err`.
- [x] AC-4: `set` (with a test path): same value or empty patch → no save, no
      revision change; new value → saved, revision + 1; two patches in
      different fields (`{displayMode:"b"}` then `{textSize:"large"}`) → both
      in the saved object; a failing save → `Err(Save)` and state, revision and
      file unchanged; `SettingsError::Save` serialises as `"save"`.
      `SettingsPatch` deserialisation: `{}` → all `None`; `{"displayMode":"c"}`,
      `{"textSize":"huge"}` and an unknown field `{"theme":"dark"}` → error.
- [x] AC-5: Tray (Rust): with `TrayInner` holding a view in mode B / pt-BR /
      Strained, `set_prefs(A, En)` resets `last`, increments `epoch`, and the
      next diff has `title: Some(None)` and an English tooltip and label. A diff
      built at epoch N and applied after `set_prefs` (epoch N+1) is dropped and
      leaves `last` unchanged (the apply step is split into a pure
      `accept_diff(inner, diff) -> bool` so it is testable without AppKit).
      `render` computes the view under the `TrayState` lock (review).
- [x] AC-6: `loadSettings` (Vitest): a valid view is returned; a rejection,
      `null`, `{ settings: { displayMode: "c" } }` or a missing `revision` →
      `console.error` and defaults with `pickLocale(fallback)`.
- [x] AC-7: `SettingsApp` (Vitest, both locales): three fieldsets in UX order
      with the §3.11 legends and labels; C and D disabled with "— em breve" /
      "— coming soon"; choosing B calls `set_settings` with `{ patch:
      { displayMode: "b" } }` only, and B is checked at once; choosing B and then
      Grande before B's reply → two calls, the second sent only after the first
      resolves, with `{ textSize: "large" }` only, and both end up checked; on
      rejection A is checked again and the `role="alert"` line shows the §3.11
      text; with a degraded view (`revision: -1`) every radio is disabled and
      `settings.error.load` is shown; the checked display radio has focus before
      `settings_ready`; Cmd-W calls `close_settings`, Cmd-Q `quit_breathbar`;
      `settings_ready` is called exactly once under StrictMode.
- [x] AC-8: Store (Vitest): `receive` drops a lower revision and replaces a
      degraded one; a `settings:changed` event updates the store, `<html lang>`
      and `data-text-size` (through `applyTextSize`); a component using
      SPEC-0009's `useT()` under `Root` re-renders in the other language
      without remounting; a `panel:will-show` re-read with a higher revision is
      applied, one with a lower revision is not.
- [x] AC-9: Panel (Vitest): the gear button is a `Button` with the `footer.settings`
      text "Ajustes" / "Settings" and calls `open_settings`; Cmd-, does too;
      `pickRoot("main")` is the panel, `pickRoot("settings")` the Settings
      window, `pickRoot("x")` throws.
- [x] AC-10: Parity test passes with the 17 new keys of §3.11 (no
      `settings.open`); `settings.window.title` is in `settings::KEYS`;
      `get_locale` and `loadLocale` no longer exist (`rg` finds no use).
- [x] AC-11: `capabilities.test.ts` (invariants, valid whatever SPEC-0009…0012
      added): `settings.json` has windows exactly `["settings"]` and permissions
      exactly {`core:event:allow-listen`, `core:event:allow-unlisten`,
      `allow-get-settings`, `allow-set-settings`, `allow-close-settings`,
      `allow-settings-ready`, `allow-quit-breathbar`}; `main.json` has windows
      exactly `["main"]`, contains `allow-get-settings` and `allow-open-settings`,
      and contains none of `allow-set-settings`, `allow-close-settings`,
      `allow-settings-ready`, `allow-get-locale`; neither file has
      `core:default` or any `core:window:*`; every `allow-*` maps to a command in
      `build.rs`'s `AppManifest`, and every command there is granted in at least
      one file. It coexists with SPEC-0012's `system_links::tests::acl_lists_commands`
      (which checks only its two commands) and replaces nothing.
- [ ] AC-12: Open (screen): clicking "Ajustes" hides the panel and shows one
      window titled "Ajustes do Breathbar", centred, with no white flash. The
      Dock shows Breathbar;
      `lsappinfo info -only ApplicationType "$(lsappinfo find bundleid=io.github.guilhermeeng99.breathbar)"`
      prints `type="Foreground"`; the log has `dock: Regular` and
      `settings window: opened` and no `no ready signal` line. Opening again
      (icon → Cmd-,) leaves one window (`focus existing`).
- [ ] AC-13: Close (screen): with TextEdit frontmost before opening, the red
      button closes the window; within 1 s the Dock icon is gone, `lsappinfo`
      prints `type="UIElement"`, the log has `settings window: closed` and
      `dock: Accessory`, and `lsappinfo front` is TextEdit. Same with Cmd-W.
- [ ] AC-14: Mode (screen): with `BREATHBAR_FORCE_LEVEL=strained`, choosing B
      shows "Pesado" next to the icon within 1 s (menu bar screenshot); choosing A
      removes it within 1 s. After quitting and relaunching, B is still chosen and
      the file is `{"version":1,…,"displayMode":"b"}`.
- [ ] AC-15: Text size (screen): Grande and Muito grande make the Settings
      window and the panel text visibly larger (screenshots: body text height
      ratio 1.15 and 1.3 ± 0.05 against Normal); the panel grows in height and
      keeps its top edge; the Settings window shows no clipped text at any
      size in pt-BR and in English; the window fits the work area
      (`fitted_height`) and, where `height_for` exceeds it, the content
      scrolls and every group is reachable.
- [ ] AC-16: Language (screen): choosing English changes the window text and
      title at once; hovering the icon shows the English tooltip; the next panel
      opening is English **on its first frame** (screenshot right after the
      click). "Sistema" with `BREATHBAR_LOCALE=pt-BR` brings all three back to
      pt-BR.
- [ ] AC-17: Interplay (screen): with Settings open, clicking the icon shows
      the panel; Esc hides it and Settings stays visible (regression for the
      `NSApp.hide` rule, §3.7). `panel::tests`: the "hide the app" predicate is
      false for `ResignedKey`, `OpenSettings` and `Handoff`, and for any reason
      while the settings window is open; SPEC-0012's AC-8 and AC-15 (Reopen
      path leaves System Settings / Activity Monitor frontmost) still pass. `open Breathbar.app` with Settings open brings
      Settings forward and does not show the panel; with Settings closed it shows
      the panel (FR-66).
- [ ] AC-18: Corrupt file (screen + log): a `BREATHBAR_SETTINGS` file containing
      `{` → the app starts with defaults, `settings.bad.json` appears next to it,
      the log has the `moved aside` error; the next change writes a valid file.
- [ ] AC-19: Cmd-Q in Settings quits the app (process gone, log has no panic).
- [ ] AC-20: Guards (screen + log, debug bundle): with
      `BREATHBAR_SETTINGS_NO_READY=1`, clicking Ajustes still shows the window
      within about 2 s, the log has `settings window: no ready signal, shown
      anyway`, and closing it logs `dock: Accessory` and `lsappinfo` prints
      `type="UIElement"`. With `BREATHBAR_SETTINGS_FAIL_BUILD=1`, clicking
      Ajustes shows no window, the log has the build `error!` and `dock:
      Accessory`, no Dock icon remains and `lsappinfo` prints `type="UIElement"`.
- [ ] AC-21: Memory (NFR-1, screen + `footprint`): with the panel closed, record
      the total footprint of Breathbar plus its WebKit WebContent/Networking
      helpers (measured as SPEC-0009 AC-24 does) and the count of WebContent
      processes. Open Settings, close it, wait 60 s and measure again: the
      WebContent count is back to the baseline and the total is within +10 MB of
      the baseline and below 150 MB.
- [ ] AC-22: Keyboard only (screen): from the open panel, Cmd-, opens Settings
      with focus on the selected sidebar page, **Geral** (was, until SPEC-0025 on
      2026-12-21: the checked display radio); Up/Down change the page. Using only Tab, Shift-Tab, arrows
      and Space, change display mode, text size and language: each change
      applies (menu bar, text size, language), the focus ring is visible on the
      focused control in each screenshot, and focus stays in the group after a
      change. Cmd-W then closes the window and `lsappinfo front` is the app that
      was frontmost before.
- [x] AC-23: `cargo clippy`, `cargo test`, `bun run typecheck`, `bun run test`
      pass; no new crate in `Cargo.toml` and no new npm package (Zustand,
      lucide-react come from SPEC-0009); every file in §3.13 under 400 lines.
- [ ] AC-24 (**owner check**): VoiceOver in Settings: each legend and option is
      read (C and D included, enabled since SPEC-0017), the error line is
      announced; light and dark look right; the Dock icon while open looks
      right.
- [ ] AC-25 (**owner check**, M3 exit checkpoint, roadmap M3): a release
      (non-debug) `bun tauri build` bundle, built locally and not published,
      launches on the owner's Mac from `src-tauri/target/release/bundle/macos/`;
      the menu bar icon appears, the panel opens with live data in every
      section (memory, processor, storage; until SPEC-0025: verdict, reasons,
      top apps, storage), and the gear opens
      Settings, where a change applies. This is the only M3 check of a release
      build (debug-only hooks such as fixture mode, `BREATHBAR_FAKE_DISK` and
      the settings test hooks compiled out, production CSP bundle).

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1–AC-4 | `cargo test settings::` | yes |
| AC-5 | `cargo test tray::` + review | yes / review |
| AC-6 | `src/lib/settings.test.ts` | yes |
| AC-7 | `src/settings-window/settings-app.test.tsx` | yes |
| AC-8 | `src/stores/settings-store.test.ts`, `src/root.test.tsx`, `i18n-context.test.tsx`, `use-panel-feed.test.ts` | yes |
| AC-9 | `src/app/settings-button.test.tsx`, `use-panel.test.ts`, `src/root.test.tsx` | yes |
| AC-10 | `locales.test.ts`, SPEC-0006 key test, `rg` | yes |
| AC-11 | `src/lib/capabilities.test.ts` | yes |
| AC-12–AC-20, AC-22 | debug bundle on screen, `lsappinfo`, log (§7 commands) | agent, manual |
| AC-21 | debug bundle, `footprint`, `pgrep` | agent |
| AC-23 | CI + `wc -l` | yes |
| AC-24 | owner | no |
| AC-25 | owner (release bundle on the owner's Mac) | no |

## 6. Risks and open questions

- **Store plugin dropped (contract change).** The M3 contract and the overview
  named `tauri-plugin-store`. §3.2 gives the evidence for `std::fs` instead.
  SPEC-0015 (cooldowns, muted apps) and SPEC-0016 add their fields to this file
  or their own, with the same atomic helper.
- **Three text sizes, not two.** The M3 contract said normal/large; UX §4 and
  FR-62 say Normal / Grande / Muito grande. This spec follows the product docs.
- **Hidden panel and events.** A suspended panel WebView may apply
  `settings:changed` late, so the panel also re-reads `get_settings` on
  `panel:will-show` (§3.9). If AC-16 still shows the old language on the first
  frame (the reply arriving after the frame), the fallback is to add
  `SettingsView` to the `panel:will-show` payload (SPEC-0002 contract change).
- **Review decisions (2026-12-20).** Tray race closed with an `epoch` on
  `TrayInner` and the commands moved off the main thread (§3.4, §3.5).
  `set_settings` takes a strict `SettingsPatch` plus serialised saves in the
  window (option "patch" of the review, combined with ordering), not
  whole-object writes; a degraded load disables the controls. Locale: SPEC-0009's
  `LocaleProvider` is kept and fed from the settings store (option (a)), so
  SPEC-0010…0012's `useT()` is unchanged. Text size, tokens, the gear's
  `Button`/icon and the `footer.settings` key are SPEC-0009's; this spec adds
  only `settings.css` and the `data-window` scoping. Build-failure hook
  (optional in the review) is included in AC-20 because it costs one `if`.
- **Activation policy switching.** Going Accessory → Regular → Accessory at
  runtime is what Pacebar does, but focus hand-back is fiddly: AC-13 checks it.
  tao's `set_dock_visibility` (`TransformProcessType`, with a 1 s debounce
  against duplicate Dock icons) is the fallback if `setActivationPolicy` leaves a
  Dock icon behind.
- **`set_size` and the top edge.** Whether AppKit keeps the top-left fixed when
  the content size changes is checked on screen (AC-15). If the window jumps,
  compute the frame as `panel.rs` does.
- **No app menu while Regular.** The menu bar shows only the app name. Cmd-W and
  Cmd-Q are handled in the WebView. The first spec with a text field adds an Edit
  menu (SPEC-0002 §3.1).
- **System language at runtime** is still read once, at launch (SPEC-0006).

**Evidence** (2026-12-20; crate sources in
`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f`, versions from
`Cargo.lock`): tauri 2.13.1 `AppHandle::set_activation_policy`
(`src/app.rs:769`), `RunEvent::Reopen` (`src/app.rs:279`), `WindowEvent::Destroyed`
(`src/app.rs:111-124`), `WebviewWindowBuilder` and `WebviewWindow` methods
(lines in §3.6), `Emitter::emit` (`src/lib.rs:976`), `app_data_dir`
(`src/path/desktop.rs:251`); tauri-runtime-wry 2.14.0 inline main-thread
messages (`src/lib.rs:243-260`) and `set_activation_policy` (`:2813`); tao
0.38.0 `set_activation_policy_at_runtime` (`src/platform/macos.rs:426-437`) and
`set_dock_visibility` (`src/platform_impl/macos/dock.rs`);
`tauri-plugin-store` 2.5.1 (crates.io, 2026-11-10; read from the `.crate` in the
scratchpad, not added to the project) `src/store.rs:233-235` and `:318-323`;
`@tauri-apps/api` 2.13.0 `window.js:109-114`; `lsappinfo` reports
`type="Foreground"` for Finder and `"UIElement"` for Control Center on this Mac.

## 7. Verification

Run 2026-12-20 in the worktree, on this Mac (system language en-US).

```bash
npx -y bun@1.4.5 install --frozen-lockfile
npx -y bun@1.4.5 run typecheck            # clean
npx -y bun@1.4.5 run test                 # 33 files, 519 tests pass (AC-6–AC-11)
npx -y bun@1.4.5 run build                # bundle has no mockIPC/startPreview
(cd src-tauri && cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings)
(cd src-tauri && cargo test --locked)     # 275 pass, 12 ignored (AC-1–AC-5, AC-17 predicate)
npx -y bun@1.4.5 tauri build --debug      # Breathbar.app bundle
APP=src-tauri/target/debug/bundle/macos/Breathbar.app
open -n --env BREATHBAR_SETTINGS=<scratchpad>/settings.json --env BREATHBAR_FORCE_LEVEL=strained "$APP"
```

| AC | Result |
| --- | --- |
| AC-1–AC-4 | `settings::tests` (13 tests), incl. exact default JSON, read-only dir save `Err`, failed save leaves state, revision and file unchanged |
| AC-5 | `tray::state::tests`: `set_prefs(A, En)` on a B / pt-BR / Strained `TrayInner` → `last = None`, epoch 1, next diff `title: Some(None)` and the English tooltip/label; an epoch-0 diff after `set_prefs` is rejected by `accept_diff` and `last` is unchanged. `render` builds the view inside `TrayInner::step` under the lock (review) |
| AC-6–AC-9 | `settings.test.ts`, `settings-app.test.tsx` (pt-BR and en), `settings-store.test.ts`, `root.test.tsx`, `i18n-context.test.tsx`, `use-panel-feed.test.ts`, `use-panel.test.ts`, `settings-button.test.tsx` |
| AC-10 | Parity passes; `settings.test.ts` asserts 17 `settings.*` keys in each catalog, no `settings.open`, and no `get_locale`/`loadLocale` in any source; `settings::KEYS` joins the Rust key test; `rg get_locale src src-tauri/src` finds nothing |
| AC-11 | `src/lib/capabilities.test.ts` (5 tests) |
| AC-14 (part) | Relaunch with `{"version":1,…,"displayMode":"b"}` and `BREATHBAR_FORCE_LEVEL=strained`, `BREATHBAR_LOCALE=pt-BR`: log `settings: loaded Settings { … display_mode: B }` and `tray: apply … title=Some(Some("Pesado"))`. Choosing B/A in the window: **not run** (see below) |
| AC-16 (part) | Launch with `language: "en"`, `textSize: "xlarge"` and `BREATHBAR_LOCALE=pt-BR`: tooltip `Breathbar — Under strain …`, and the panel's first frame after Reopen is English at the extra-large size (screenshot). Switching in the window: **not run** |
| AC-17 (part) | `panel::tests::hide_the_app_predicate`; SPEC-0012's `handoff_…` test still passes; `open Breathbar.app` with Settings closed shows the panel |
| AC-18 (part) | File `{` → log `ERROR settings: file unreadable (invalid settings: EOF while parsing …), moved aside`, `settings.bad.json` next to it, defaults loaded. "The next change writes a valid file": covered by `settings::tests`, not on screen |
| AC-15 (part) | Window heights tuned in the dev-server preview (`?window=settings`, 440 pt wide): content incl. a two-line error line measures 443 / 533 / 602 pt in pt-BR (English is the same or shorter), so `height_for` is 450 / 540 / 610. On-screen ratios: **not run** |
| AC-23 | All checks above pass; no new crate or npm package; largest touched file `panel.rs` 383 lines |
| AC-25 (evidence, owner to confirm) | Evidence 2026-12-20: SPEC-0024 AC-10 (release `sign-local.sh` bundle run from /Applications on the owner's Mac: icon, panel with verdict, top apps and storage, Settings, modes A/B/C applied live). Differences from the AC's wording: run from `/Applications`, not `src-tauri/target/release/bundle/macos/`, and signed. The owner decides whether that run covers AC-25; until then it stays open |

**Not run on screen (AC-12, AC-13, AC-14 clicks, AC-15 ratios, AC-16 switching,
AC-17 interplay, AC-19–AC-22).** They need a click on the status item or the
panel's "Ajustes" button. The debug bundle is an accessory app (no Dock icon
until Settings opens), so the background computer-use tools cannot target it,
and the full-screen control request was not answered; synthesising clicks from
the shell would need an Accessibility (TCC) grant, which agents must not
trigger. They are in the owner checklist with the exact commands.

## 8. Implementation log

- **Done:** everything in §3.1–§3.13. Rust: `settings/{mod,file,apply,tests}.rs`,
  `settings_window.rs`, `dock.rs`, `atomic_file.rs` (now also used by
  `forecast_io::save`), `tray/state.rs` (+ tests), the five commands, the
  second capability file, `HideReason::OpenSettings`, Reopen → Settings first.
  Frontend: `lib/settings.ts`, `stores/settings-store.ts`, `root.tsx`,
  `settings-window/settings-app.tsx`, `app/settings-button.tsx`, Cmd-, in
  `use-panel.ts`, settings re-read on `panel:will-show`, `styles/settings.css`,
  `panel.css` document rules scoped to `data-window="main"`, preview seeding.
- **Deviations:**
  - `tray/mod.rs` was 350 lines: `TrayState`, `TrayInner`, `PostedDiff`,
    `accept_diff`, `parse_forced` moved to `tray/state.rs`. `TrayDiff` keeps
    its fields; the epoch travels in `PostedDiff { epoch, diff }`, and
    `accept_diff(inner, posted)` is the pure check AC-5 asks for. The pure
    `TrayInner::step(build)` does the view + diff + `last` update under the
    lock.
  - `HideReason::hides_app` takes `settings_open: bool` (the predicate stays
    pure and testable); `panel::hide` passes `settings_window::is_open(app)`.
  - `SettingsState::update` (steps 1–3) is separated from `apply::set` (steps
    4–9) so AC-4 runs without an `AppHandle`.
  - `height_for` is 450 / 540 / 610 instead of the 400 / 450 / 500 starting
    point (§3.6 allowed tuning): rows keep the `--bb-hit` minimum height and the
    error line must fit too.
  - `applyDocumentPrefs`, `followDocumentPrefs` and `listenSettingsChanged`
    live in `settings-store.ts` (§3.13 puts "document prefs" there); the store
    starts at revision −2 so the bootstrap's degraded −1 still replaces it.
  - `I18n::current()` has no caller until SPEC-0015 (`allow(dead_code)` outside
    tests, with a unit test).
  - The fail-build hook returns an `io::Error` ("BREATHBAR_SETTINGS_FAIL_BUILD
    test hook") wrapped in `tauri::Error`.
- **Fixture fix (same branch):** `snapshot-health-diskfull.json` and
  `snapshot-critical-long.json` had a `diskFull` reason with `byRealFree: true`
  and 3 GB while `storage.available` was 4 GB, which the engine never produces
  (`by_real_free` needs available ≥ 10 GB). Both now use the available wording
  (`byRealFree: false`, value 4 GB, `storage.byRealFree: false`);
  `why-section.test.tsx` expects "Disco cheio: 4,0 GB livres".
  `fixtures_follow_the_rules` gained `check_disk_rules` (it fails on the old
  file). Recorded in SPEC-0010 §9 and SPEC-0012 §8.
- **Problems → solutions:** (details in the devlog)
  - The settings window could not be driven on screen by the agent (accessory
    app, no full-screen approval) → layout measured in the dev-server preview,
    launch-time behaviour checked with `BREATHBAR_SETTINGS` files, the rest
    moved to the owner checklist.
  - `git checkout -B … origin/main` failed to write upstream config (shared
    `.git/config` locked by another worktree) → `--no-track`.
- **Code review fixes (2026-12-20):** a second failed save in a row was not
  announced (the `role="alert"` node stayed mounted with the same text, so no
  live-region update fired; §3.10/AC-24). `SettingsApp` now counts failures
  since the last success (`saveFailures`) and uses the count as the alert's
  `key`, so every failure remounts the node. Regression test: "a second
  failure in a row remounts the alert so it is announced again (AC-24)" in
  `settings-app.test.tsx`.
- **Follow-ups:** the on-screen ACs above; SPEC-0015 reads `I18n::current()`;
  SPEC-0016 adds rows to this window; SPEC-0017 enables C and D.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M3 planning. Decisions: `std::fs` settings file instead of `tauri-plugin-store` (silent load errors and non-atomic writes in 2.5.1); three text sizes per UX §4/FR-62; `get_locale` replaced by `get_settings`; window created on demand and destroyed on close; `revision` for event ordering; tray prefs under the `TrayState` lock |
| 2026-12-20 | Revised after independent review | Tray `epoch` drops stale diffs and settings commands run off the main thread (`#[tauri::command(async)]`); `set_settings` takes a strict `SettingsPatch`, saves serialised in the window, degraded load disables controls; locale through SPEC-0009's `LocaleProvider` fed by the settings store, `preview.ts` and `i18n-context` listed; text size via `applyTextSize`, new `settings.css`, `panel.css` scoped to `data-window="main"`; gear uses `Button`, `icons.ts` and `footer.settings` (`settings.open` removed, `settings.error.load` added); AC-11 as invariants; panel re-reads settings on `panel:will-show`; new ACs for the ready/build guards (AC-20), memory after close (AC-21) and keyboard-only use (AC-22); initial focus; merge order (0009 → 0010/0011/0012 → 0013) |
| 2026-12-20 | Cross-spec consistency pass (M3) | Hide-the-app predicate keeps SPEC-0012's `Handoff`: `reason ∉ {ResignedKey, OpenSettings, Handoff}`, with a `panel::tests` check and SPEC-0012 AC-8/AC-15 as regressions in AC-17; new owner AC-25 covers the roadmap's M3 checkpoint (a local release `bun tauri build` bundle runs on the owner's Mac) |
| 2026-12-20 | Implemented; status In progress (owner checks pending) | AC-1–AC-11 and AC-23 verified, AC-14/15/16/17/18 in part (§7); the click-driven on-screen ACs and AC-24/AC-25 are in the owner checklist. Deviations in §8 (tray split into `tray/state.rs`, `PostedDiff`, `hides_app(settings_open)`, heights 450/540/610). Same branch: SPEC-0010's two diskFull fixtures made engine-consistent |
| 2026-12-20 | Code review fixes | Repeated save failures re-announce the error: failure count as the alert `key` (§8), with a regression test |
| 2026-12-20 | SPEC-0019 contract delta (§3.10) | §3.3 gains step 8a (the Downloads and `node_modules` opt-in hooks); `height_for` retuned to 805 / 950 / 1145 for the "Armazenamento" fieldset (765 / 925 / 1092 after SPEC-0019's code review); the settings golden gains `"scanDownloads":false,"scanNodeModules":false` after `trayMetric` (SPEC-0015/0016 not merged yet, see SPEC-0019 §8) |
| 2026-12-20 | SPEC-0019 code review fixes | `height_for` 765 / 925 / 1092 (one-line storage notes): AC-15 holds at Normal on a 1440x900 screen with the Dock; Grande now clamps there too (scrolls), like Muito grande; step 8a is reached through `apply::set_with` (testable seam) |
| 2026-12-20 | Changed by SPEC-0015 | `Settings` gains `notificationsEnabled` (default true) and `mutedApps` (after `trayMetric`, canonical order shared with SPEC-0016/0017); it loses `Copy`, its derived `Default` (hand-written, every field) and derived `Debug` (redacting: `muted_apps: <n>`); `SettingsView` loses `Copy`. AC-1 golden: `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[]}`. `SettingsPatch` gains `notificationsEnabled`. §3.3 generalised to `apply::update<E>(app, FnOnce(&Settings) -> Result<Settings, E>) -> Result<SettingsView, UpdateError<E>>` (`SettingsState::apply` under the lock); `set` uses `Infallible`. §3.12 sentence amended. TS `SettingsPatch = Partial<Pick<Settings, PatchKey>>`. Capabilities: both files add `allow-set-app-muted` and `notification:allow-is-permission-granted`; `capabilities.test.ts` checks the exact set (9) and that `notification:*` is only that one. `height_for` 860 / 1010 / 1190 (measured with 3 muted apps) |
| 2026-12-20 | SPEC-0015 merged after SPEC-0019 | Golden `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"scanDownloads":false,"scanNodeModules":false}`; §3.3 is `apply::update_with` (steps 1–3, 4–8, 8a, 9) behind `update<E>`/`set`; `height_for` 990 / 1205 / 1410 (both groups; every size clamps on a 900 pt screen with the Dock). See SPEC-0015 §8 |
| 2026-12-20 | Changed by SPEC-0016 | `Settings.onboarded` (declared last; not in `SettingsPatch`), AC-1 golden `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","onboarded":false}`; §3.3 generalised to `apply::update<E>(app, f)` with `UpdateError<E>` (`set` and `mark_onboarded` use `Infallible`; `SettingsState::change` under the lock); `dock::hide` → `dock::release(app, closing, panel_next)`; `settings_window::{is_open, focus_if_open}` → `app_windows::{any_open, focus_first_open}` (the gear still focuses Settings itself); the ready fallback lives in `app_windows`; the save queue moved to `src/hooks/use-settings-editor.ts`, the radio group to `radio-group.tsx`, the language group to `language-fieldset.tsx`; `capabilities/settings.json` gains five permissions; `height_for` retuned to 860 / 1010 / 1165 pt (login and "Sobre" groups) |
| 2026-12-20 | SPEC-0016 merged after SPEC-0015 and SPEC-0019 | Golden `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"onboarded":false,"scanDownloads":false,"scanNodeModules":false}` (`onboarded` before SPEC-0019's opt-ins); fieldsets display, text size, language, "Notificações", "Início de sessão", "Armazenamento", "Sobre", save error line after "Armazenamento"; `height_for` 1290 / 1595 / 1850 (clamped and scrolling on most screens). See SPEC-0016 §8 |
| 2026-12-20 | Changed by SPEC-0022 (merged after SPEC-0019) | Full golden `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"onboarded":false,"scanDownloads":false,"scanNodeModules":false,"autoCheckUpdates":true}` (`autoCheckUpdates` last, default true, patchable); fieldset "Atualizações" between "Armazenamento" and "Sobre", the save error line now after it; `capabilities/settings.json` gains `allow-get-update-status`, `allow-check-for-updates`, `allow-apply-update` (17); `height_for` 1500 / 1860 / 2170. See SPEC-0022 §8 |
| 2026-12-21 | AC-15: "no scrollbar" replaced by "fits the work area (`fitted_height`), content scrolls where `height_for` exceeds it, every group reachable"; AC-24 follows SPEC-0017 (C/D enabled; the greyed "em breve" design choice removed); §7 points AC-25 at SPEC-0024 AC-10's release-bundle run for the owner to confirm | Docs refresh: `height_for` (1500 / 1860 / 2170 since SPEC-0022) clamps on most screens; SPEC-0017 removed the disabled options and `settings.display.soon` |
| 2026-12-24 | AC-22 starts on the sidebar and AC-25 names the three cards. In AC-15 "every group is reachable" now means every page of the sidebar | SPEC-0025 §3.2, §3.3. Post-release audit: checks must match the UI that ships |
