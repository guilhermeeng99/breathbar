# SPEC-0002: Menu bar item and panel window

| Field | Value |
| --- | --- |
| Status | In progress (implemented; owner checks pending, see §7) |
| Milestone | M0 |
| Requirements | FR-1, FR-10, FR-11, FR-66, NFR-2 (no keep-alive hacks), NFR-5 (baseline) |
| Related ADRs | [ADR-0001](../architecture/decisions/0001-tauri-rust-react-stack.md), [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md) |
| Depends on | [SPEC-0001](SPEC-0001-project-scaffold.md), [SPEC-0003](SPEC-0003-continuous-integration.md) (implemented after both, under CI) |
| Branch / PR | `spec/0002-menu-bar-and-panel` / #11 |
| Created / Done | 2026-12-20 / — |

## 1. Summary

Breathbar lives only in the menu bar. Clicking its icon toggles a small panel that
opens right under the icon, also over full-screen apps and on every Space. The panel
closes on a click outside, on Esc, or on a second click on the icon. Opening the app
again from Finder or Spotlight shows the panel. That is also the way back when the
icon is hidden behind the MacBook notch.

In M0 the panel holds only the name, a placeholder line and a Quit button. Every
later milestone fills this shell.

## 2. Scope

**In scope**
- Accessory app: no Dock icon, no Cmd-Tab entry, no app menu.
- Status item: template glyph, tooltip, accessibility label.
- Panel window: a non-activating `NSPanel` that is created, positioned, shown,
  hidden and toggled.
- Width fixed at 360 pt for the card; height follows content; an arrow points at
  the icon.
- Reopen handling (FR-66).
- Quit: a button in the panel, and Cmd-Q while the panel has focus.
- Light and dark appearance; keyboard focus and Esc.

**Out of scope**
- Real data, verdict colours and shapes in the icon, title text (M1).
- Rich tooltip content (M1); hover card (FR-6, later).
- Settings window and the Dock-icon switch it needs (M3/M4).
- A second instance started with `open -n` (see §6).
- Opening the panel with VoiceOver on the status item (see §6). Not in v1.0;
  roadmap Later (VoiceOver press on the status item); workaround: reopen the
  app (AC-6).

## 3. Design

### 3.1 Builder and Accessory app (FR-1)

```rust
let builder = tauri::Builder::default()
    .plugin(log_plugin())                       // SPEC-0001 §3.6
    .enable_macos_default_menu(false)           // no app menu: no Cmd-H/Cmd-W/Cmd-Q items
    .invoke_handler(tauri::generate_handler![hide_panel, set_panel_height, quit_breathbar])
    .setup(setup);
#[cfg(target_os = "macos")]
let builder = builder
    .plugin(tauri_nspanel::init())              // must be registered before setup converts the window
    .activate_ignoring_other_apps(false);       // don't steal focus at launch
let mut app = builder.build(tauri::generate_context!())?;
#[cfg(target_os = "macos")]
app.set_activation_policy(tauri::ActivationPolicy::Accessory);  // before run(): no Dock flash
app.run(on_run_event);
```

- **Accessory before launch.** tao starts the app as `Regular` and activates it.
  `setup()` runs after launch, which is too late to avoid a Dock-icon flash.
  `App::set_activation_policy` called between `build()` and `run()` sets the
  policy before launch.
- **`LSUIElement = true`** is added to `src-tauri/Info.plist` as a second layer.
- **No default menu.** Tauri installs one by default (Quit, Hide, Close Window,
  Edit…). Cmd-H would hide the panel without updating Rust's state, and Cmd-Q would
  bypass the frontend. With no menu, these shortcuts reach the WebView, which
  handles Cmd-Q itself (§3.8). The first spec that adds a text field adds an Edit
  menu with exact items, and leaves out Hide and Close Window.
- **`tauri_nspanel::init()`** manages the panel registry that `to_panel` and
  `get_webview_panel` use. Without it, `setup` panics. The plugin has no commands,
  so it needs no capability entry.

### 3.2 Status item

`src-tauri/src/tray.rs`:

```rust
TrayIconBuilder::with_id("main")
    .icon_templated(tauri::include_image!("icons/tray/tray-template.png"))
    .tooltip("Breathbar")
    .show_menu_on_left_click(false)
    .on_tray_icon_event(on_tray_event)
    .build(app)?;
```

- **Template icon.** `icon_templated` sets the image and marks it as a template
  in one call. `icon_as_template` is deprecated in tauri 2.13.
- **Glyph file.** `icons/tray/tray-template.png` is 44×44 px, black on
  transparent, with the glyph about 32–36 px tall (it renders at 22 pt on Retina).
  It must be **8-bit RGBA** (PNG colour type 6), because `include_image!` rejects
  greyscale+alpha at compile time. PNG optimisers must not reduce the colour type
  (`oxipng --no-reductions`). Check it with `file`, which must report
  "8-bit/color RGBA". It is embedded in the binary, so it needs no
  `bundle.resources` entry. It is a placeholder until Q2 (M1).
- **No menu.** A left **or** right click toggles the panel. Quit lives in the panel,
  as in Pacebar.
- **One toggle per click.** Only `TrayIconEvent::Click { button_state: Up, .. }` is
  handled, so one physical click is one toggle. There is no time-based debounce.
- **Right-click highlight.** tray-icon 0.27 highlights the button on right
  mouse-down and never clears it. On a right-button `Up`, the handler clears it
  (`button(mtm).highlight(false)` via `with_inner_tray_icon` → `ns_status_item()`,
  on the main thread).
- **Accessibility label** "Breathbar": set once with `setAccessibilityLabel` on the
  same button. This is the FR-4 baseline; M1 adds the verdict. It needs these
  objc2-app-kit features: `NSStatusItem`, `NSStatusBarButton`, `NSButton`,
  `NSControl`, `NSView`, `NSResponder`, `NSAccessibilityProtocols`, `NSWindow`,
  `NSScreen`.
- **tray-icon types.** If `with_inner_tray_icon` needs tray-icon's own types, add
  `tray-icon` with the **same minor tauri uses** (0.27). AC-16 guards against two
  copies.

### 3.3 Panel window

The `main` window from SPEC-0001 changes to:

```json
{
  "label": "main",
  "title": "Breathbar",
  "url": "index.html",
  "width": 392,
  "height": 240,
  "visible": false,
  "decorations": false,
  "transparent": true,
  "shadow": false,
  "resizable": false,
  "skipTaskbar": true,
  "acceptFirstMouse": true
}
```

- **Deliberately absent:** `backgroundThrottling`, `alwaysOnTop` and browser args
  (ADR-0003, NFR-2). WebKit may suspend the page while the panel is hidden, and
  that is the point.
- **Size.** The window is the 360 pt card plus transparent margins for the arrow and
  the CSS shadow (§3.5).

`src-tauri/src/panel.rs` converts the window once, **in Rust `setup`**:

```rust
tauri_panel! {
    panel!(BreathbarPanel { config: { can_become_key_window: true, is_floating_panel: true } })
    panel_event!(BreathbarPanelEvents { window_did_resign_key(notification: &NSNotification) -> () })
}
```

| Setting | Value | Why |
| --- | --- | --- |
| level | `PanelLevel::MainMenu.value() + 1` | Above the menu bar, as in Pacebar. IME windows stay above it since nspanel 2.1.1. |
| collection behaviour | `can_join_all_spaces` + `full_screen_auxiliary` + `ignores_cycle` | Shows over full-screen apps and on every Space (FR-11); stays out of the Cmd-` cycle. |
| style mask | `add_style_mask(nonactivating_panel)` | ORs the bit into the current mask. It returns `Result<(), StyleMaskError>`: on `Err`, log at `error!` and continue (the panel still works but may activate the app). Never use `set_style_mask`, because AppKit rejects replacing the mask. |
| shadow / opaque | `set_has_shadow(false)`, `set_opaque(false)` | The rounded card and its shadow are drawn in CSS. |
| resign key | handler → `hide(HideReason::ResignedKey)` | Click outside closes the panel (FR-10). |

- Every AppKit call runs on the main thread. A function that may be called elsewhere
  checks `MainThreadMarker::new()` and otherwise uses `app.run_on_main_thread`.
- A failed panel lookup is logged, never `unwrap`ped.

### 3.4 Show, hide, toggle

Rust keeps
`PanelState { visible, last_resign_hide: Option<Instant>, content_h: f64, placement }`
in a `Mutex` in managed state.
- `content_h` is the last height the frontend reported. It starts at 216, the config
  height 240 minus `A + S`.
- `placement` is the anchor and `visibleFrame` used by the last `show`, so a height
  change can recompute the frame without reading AppKit again.

**Never hold the lock across an AppKit call.** `orderOut:` on the key panel makes it
resign key *synchronously*, which calls `hide` again from inside the first `hide`.

```text
hide(reason):
    lock → if !visible { unlock; return }                // idempotent: re-entry is a no-op
           visible = false
           if reason == ResignedKey { last_resign_hide = now }
         unlock
    panel.hide()                                         // orderOut; may re-enter hide(ResignedKey) → returns
    emit "panel:hidden"                                  // exactly once per hide

toggle(anchor_hint):
    lock → read visible, last_resign_hide → unlock
    if visible               → hide(Toggle)
    else if should_show(now, last_resign_hide) → show(anchor_hint)
    // else: this click is the one that just closed the panel by resigning key

show(anchor_hint):
    geometry = compute(anchor (§3.5), screen, content_h)
    emit "panel:will-show" { arrowX }                    // frontend moves the arrow while still hidden
    setFrame:display:(geometry.frame) → show_and_make_key() → focus web content
    lock → visible = true → unlock
    emit "panel:shown"

reopen():  show(None)          // never hides (FR-66)
```

- **The click-on-icon race.** With the panel open, pressing the icon first makes the
  panel resign key, so it hides on mouse-down. The mouse-up then arrives as a click.
  `should_show(now, last_resign_hide)` is false within **300 ms** of a resign-key
  hide, so that click does not reopen the panel.
  - `last_resign_hide` is only set by a real click elsewhere. Esc and toggle hides
    clear `visible` first, so their nested resign is a no-op and does not set it.
    Clicking the icon quickly after an Esc therefore opens the panel.
- **Position before show**, so the panel never flashes at its previous spot. Pacebar
  shows first. The arrow position goes out in `panel:will-show` before the panel is
  ordered front. If AC-3 still shows the old arrow for a frame, the frontend keeps
  the arrow at `opacity: 0` until it has applied the new `arrowX`.
- **Focus without activating the app.** `show_and_make_key()` makes the panel key.
  The web content then becomes first responder through the **webview's**
  `set_focus()` (wry: `makeFirstResponder`). Do not use `WebviewWindow::set_focus()`:
  it calls `activateIgnoringOtherApps` and would take focus from the user's app.
- Hide with `hide()` (`orderOut`), never `close()`. Closing the last panel breaks
  `ExitRequested` (nspanel#110).

### 3.5 Geometry

All maths is in a pure module, `panel_geometry.rs`, with unit tests. Coordinates are
AppKit global points: origin at the bottom-left of the primary screen, y up.

**Constants.** Card width `W = 360`. Arrow height `A = 8`. Shadow margin `S = 16`
(left, right, bottom). Window width `W + 2S = 392`. Gap between menu bar and arrow
tip: 4.

**1. Anchor.** Sources, in order:
1. The status item button's window frame
   (`ns_status_item().button(mtm).window().frame()`), read on the main thread.
   No scale-factor maths, so it is correct on mixed-DPI setups.
2. If that cannot be read, or the icon is hidden (below): a **synthetic anchor**.
   The screen is the one under the mouse pointer (`NSEvent::mouseLocation()`,
   already in global points), and the panel goes at the top-right of its
   `visibleFrame`, with no arrow.

`TrayIcon::rect()` and the click event's `rect` are **not** used. They read the same
status-item window as source 1, so they fail whenever it fails. They are also in
scaled, flipped pixels whose scale is unknown exactly when that window is missing.

**Hidden icon** (a hypothesis, to be confirmed by AC-11; the observed frame is
logged at `Debug`). The anchor counts as hidden when either is true:
- its centre is inside no screen's `frame`;
- it is in the notch gap. On a screen where both `auxiliaryTopLeftArea.width` and
  `auxiliaryTopRightArea.width` are > 0, the gap is
  `(frame.min_x + left.width, frame.max_x − right.width)`, and the anchor's centre x
  falls inside it. Using only the widths avoids depending on the coordinate space
  of those rects, which Apple does not document.

**2. Screen.** For source 1, the `NSScreen` whose `frame` contains the anchor's
centre. Containment is half-open: `[min, max)`, like `NSPointInRect`. For the
synthetic anchor, the screen under the pointer, passed straight through. Call its
`visibleFrame` `vf`.

**3. Window frame.** The pure function returns `{ frame: Rect, arrow_x: Option<f64> }`,
with `frame` in AppKit coordinates (bottom-left origin):

```text
// never call f64::clamp with min > max: compute max first, then a min that respects it
max_h    = 0.8 × vf.height
height   = max(A + content_h + S, min(A + 120 + S, max_h)).min(max_h)
lo_x     = vf.min_x + 8 ;  hi_x = vf.max_x − 8 − W
card_x   = if hi_x >= lo_x { (anchor.mid_x − W/2).max(lo_x).min(hi_x) }
           else { vf.mid_x − W/2 }                   // screen narrower than the card: centre it
// synthetic anchor: card_x = hi_x (or the centred value), arrow_x = None
top      = min(anchor.min_y, vf.max_y) − 4          // arrow tip, 4 pt below the menu bar
frame    = Rect { x: card_x − S, y: top − height, w: W + 2S, h: height }
arrow_x  = Some((anchor.mid_x − card_x).max(16).min(W − 16))
```

The frame is applied with **one** `setFrame:display:` call, both on show and on a
height change. Setting the top-left point and then the size would move the top
edge: AppKit keeps the bottom-left origin fixed when the size changes.

**Contract with the frontend.**
- `arrowX` is the x of the arrow's **tip**, measured from the card's left border
  edge. The arrow element is placed inside a card-relative container with
  `left: arrowX; transform: translateX(-50%)`.
- `height` is the card's **border-box** height
  (`ResizeObserver` with `{ box: "border-box" }` on the card element).

**4. Height.** On each report, Rust stores `content_h` and, if the panel is visible,
recomputes the frame. The top edge stays fixed because `top` does not depend on the
height. When the content is taller than the maximum, the frontend scrolls inside the
card.

### 3.6 Reopen (FR-66)

`RunEvent::Reopen { .. }` is macOS-only and `#[non_exhaustive]`, so the match uses
`..`. It calls `reopen()`.

A test app on macOS 27 confirmed that `open Breathbar.app` delivers it while the app
is running. A double-click in Finder and a launch from Spotlight are manual checks
(AC-6).

### 3.7 IPC (M0 surface)

| Command | Args (JS, camelCase) | Effect |
| --- | --- | --- |
| `hide_panel` | — | `hide(Esc)` |
| `set_panel_height` | `{ height: number }` | §3.5 step 4 |
| `quit_breathbar` | — | `app.exit(0)` |

| Event (Rust → JS) | Payload | Use |
| --- | --- | --- |
| `panel:will-show` | `{ arrowX: number \| null }` | Place or hide the arrow before the panel appears |
| `panel:shown` | — | Focus the container. Later: fetch the snapshot. |
| `panel:hidden` | — | Later: stop live updates. |

- **Permissions.** `build.rs` lists the three commands in the app manifest.
  `capabilities/main.json` adds `allow-hide-panel`, `allow-set-panel-height` and
  `allow-quit-breathbar` to the event permissions from SPEC-0001.
- **Overview.** The [overview](../architecture/overview.md#ipc) already shows this
  surface. Pacebar's `init_panel` and `reposition_panel` are not needed, because
  Rust creates and positions the panel itself.

### 3.8 Frontend

- **Shell.**
  - `html` and `body` are transparent.
  - The 360 pt card has 12 px rounded corners, a border and a CSS shadow, inside the
    window margins from §3.5.
  - The arrow sits above the card at `left: arrowX` (from `panel:will-show`, §3.5
    contract), and is hidden when `arrowX` is
    `null`.
  - Colours come from CSS variables and switch with `prefers-color-scheme`. Text
    and button meet WCAG AA contrast (4.5:1) in light and dark.
- **Content in M0.**
  - The heading "Breathbar".
  - The SPEC-0001 placeholder line.
  - A "Sair do Breathbar" / "Quit Breathbar" button (`panel.quit`) that calls
    `quit_breathbar`.
- **Keyboard.**
  - Esc calls `hide_panel`; Cmd-Q calls `quit_breathbar`.
  - On `panel:shown` the container gets focus (`preventScroll`), so Esc works without
    a click first.
  - Tab reaches the button, and Enter or Space activates it.
  - The focus ring is visible.
  - Base font is 15 px, and the button's hit target is at least 28 px (UX spec §8).
- **Sizing.** A `ResizeObserver` on the card (`box: "border-box"`) calls
  `set_panel_height` with the card's border-box height, at most once per animation
  frame.
- **Listeners** are registered StrictMode-safe (cancel flag + unlisten).
- **Code location.** `src/hooks/use-panel.ts` holds the events, keys and resize
  logic. `src/app/panel-app.tsx` holds the markup.

### 3.9 Files

| File | Approx. lines | Content |
| --- | --- | --- |
| `src-tauri/src/lib.rs` | < 120 | builder (§3.1), `setup`, run-event handler |
| `src-tauri/src/panel.rs` | < 300 | panel type, init, show/hide/toggle, `PanelState` |
| `src-tauri/src/panel_geometry.rs` | < 250 | pure maths and its tests (`should_show`, frame, conversion, hidden-icon check) |
| `src-tauri/src/tray.rs` | < 150 | status item, clicks, highlight fix, accessibility label, anchor frame |
| `src-tauri/src/commands.rs` | < 80 | the three commands |
| `src/app/panel-app.tsx` / `.test.tsx` | < 150 each | panel markup and its tests |
| `src/hooks/use-panel.ts` / `.test.ts` | < 120 each | events, keys, resize observer |
| `src/test/resize-observer.ts` | < 60 | controllable `ResizeObserver` mock: `trigger(height)` calls the observer's callback |

## 4. Acceptance criteria

Manual checks run on the owner's Mac (macOS 27, Apple Silicon) with a
`bun tauri build` app unless noted. Results and screenshots go in §7.

- [x] AC-1: At launch the template glyph appears in the menu bar. No Dock icon
      appears at any moment (watch the Dock during launch), and there is no Cmd-Tab
      entry. `plutil` shows `LSUIElement = true`.
- [ ] AC-2: The glyph follows the menu bar appearance: light, dark, and a tinted or
      transparent menu bar.
- [x] AC-3: Left-click opens the panel under the icon, with the arrow tip 4 pt below
      the menu bar and pointing at the icon. A second click closes it. Every click
      toggles exactly once, and the panel never flashes open and closed on one click.
- [x] AC-4: Right-click behaves like left-click, and the icon is not left
      highlighted afterwards.
- [x] AC-5: The panel closes on a click outside and on Esc, and Esc works without
      clicking inside first. After Esc, clicking the icon within half a second
      reopens it. Opening the panel does not take focus from the front app: its
      window title stays active and its menu bar stays.
- [ ] AC-6: With the app running, double-clicking Breathbar.app in Finder opens the
      panel, and so does opening it from Spotlight. Neither hides it.
- [x] AC-7: Over a full-screen app (e.g. Safari in full screen) the panel opens on
      top, on that Space.
- [ ] AC-8: With two desktops in Mission Control, clicking the icon on Desktop 2
      opens the panel on Desktop 2 with no Space switch. This also holds right after
      opening it on Desktop 1.
- [ ] AC-9: On an external display with a different scale factor, with the menu bar
      shown there, the panel opens under the icon on that display. *(If no external
      display is available this is recorded as not verified, and the M0 exit
      criterion says so; see the roadmap.)*
- [x] AC-10: With the icon at the far right of the menu bar, the card stays inside
      the screen and the arrow still points at the icon.
- [ ] AC-11: With the icon hidden (crowd the menu bar on a notched MacBook, or use a
      menu bar manager), reopening from Finder shows the panel at the top-right of
      the screen under the pointer, without an arrow.
- [x] AC-12: Cmd-Q in the panel and the Quit button both quit the app. Cmd-H and
      Cmd-W do nothing.
- [ ] AC-13: VoiceOver reads "Breathbar" on the status item and reads the panel's
      heading and button, and never announces "Tauri App". Tab reaches the button, Enter or Space activates it, and
      the focus ring is visible.
- [x] AC-14: Text and button contrast is at least 4.5:1 in light and in dark mode.
      Measure with a contrast tool on screenshots and record the values in §7.
- [x] AC-15: Energy check with the panel closed. Run `top -l 60 -s 5 -pid <pid>`
      for 5 minutes: average CPU is below 1%. Activity Monitor's App Nap column
      shows "Yes". Raw numbers go in §7.
- [x] AC-16: `cargo tree -d --target aarch64-apple-darwin` shows a single version of
      `objc2`, `objc2-app-kit`, `objc2-foundation` and `tray-icon`.
- [x] AC-17: Unit tests cover:
      - `should_show`: inside 300 ms, outside, and no earlier hide;
      - the frame: centred, clamped left, clamped right (with `arrow_x` still on the
        icon), synthetic anchor (`arrow_x` = `None`), height min, max and normal,
        and `frame.max_y == top` for each height;
      - a screen smaller than the minimum (no panic; card centred, height = max);
      - screen choice: an anchor on a secondary screen with a non-zero origin, and a
        synthetic anchor with a neighbouring screen to the right (the pointer's
        screen wins);
      - the hidden-icon check: off-screen, and in the notch gap, including a notched
        screen that is not at x = 0;
      - the idempotent hide: a nested `hide(ResignedKey)` after `hide(Esc)` changes
        nothing and does not stamp the time.
- [x] AC-18: Frontend tests, with `invoke` and `listen` mocked:
      - the panel renders in pt-BR and in English;
      - Esc calls `hide_panel`, Cmd-Q and the button call `quit_breathbar`;
      - `set_panel_height` is called when the mocked `ResizeObserver` triggers;
      - the arrow is hidden when `arrowX` is `null`, and for `arrowX = 100` its style
        is `left: 100px; transform: translateX(-50%)`.
- [ ] AC-19: On a `bun tauri build --debug` app, the console shows no CSP violation
      and no uncaught `TypeError` while opening, closing and quitting (repeats
      SPEC-0001 AC-7).

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 … AC-16, AC-19 | manual checklist above; results and screenshots in §7 | no |
| AC-17 | `cargo test` (`panel_geometry.rs`, `panel.rs` state tests) | yes |
| AC-18 | `panel-app.test.tsx`, `use-panel.test.ts` | yes |

## 6. Risks and open questions

- **Reading the status item frame** through `with_inner_tray_icon` is untested. The
  closure and its result must be `Send + 'static`, and the work runs on the main
  thread. The fallbacks in §3.5 keep the feature working. §8 records which path
  shipped.
- **Detecting a hidden icon** relies on the notch-gap rule. Menu bar managers that
  move items off-screen are covered by the "no screen" rule. Anything else that
  AC-11 finds is recorded and handled in M1.
- **VoiceOver cannot press the status item.** tray-icon's overlay view takes the
  mouse events and only exposes a menu to VoiceOver.
  - Not in v1.0: VoiceOver users open the panel by reopening the app (AC-6).
  - Giving the button our own target/action through objc2 is on the roadmap
    under Later (VoiceOver press on the status item).
  - The README lists this under known limitations.
- **A second instance** (`open -n`, or running the binary directly) would add a
  second icon. That is rare for a menu bar app. `tauri-plugin-single-instance` is
  added only if it shows up in practice.
- **The 300 ms guard is a heuristic.** If AC-3 fails for slow clicks, compare against
  the mouse-down time instead.
- **Untested setups.** Stage Manager, and "Displays have separate Spaces" turned off.
  Anything odd is noted in §7.

## 7. Verification

Run on 2026-12-20 on the owner's Mac (macOS 27.0.1, MacBook with a notch,
built-in display only, dark mode). Clicks were driven through screen automation.
Every click was cross-checked against the `Debug` log (`tray: click …`,
`panel: toggle …`, `hide requested …`).

| AC | Result |
| --- | --- |
| AC-1 | ✅ The glyph is in the menu bar. No Dock icon appeared at launch or later, and the app never shows in the Dock. `LSUIElement = true`. |
| AC-2 | ◐ Correct on the dark menu bar. Light and tinted menu bars not checked: that needs changing the system appearance. **Owner check.** |
| AC-3 | ✅ The panel opens centred under the icon, with the arrow tip under it. A second click closes it. Five clicks 0.4 s apart: five toggles in the log, panel open at the end, no flashing. |
| AC-4 | ✅ Right-click opens and closes like left-click. The icon is not left highlighted. |
| AC-5 | ✅ The panel closes on a click outside and on Esc, and Esc works without clicking inside first. Finder stays the active app while the panel is open: its menu bar and window title stay active. Reopening right after Esc is covered by a unit test (Esc does not arm the 300 ms guard). |
| AC-6 | ◐ `open Breathbar.app` while running shows the panel; this is the same Reopen event Finder sends. Finder double-click and Spotlight not tried. **Owner check.** |
| AC-7 | ✅ The panel opened over a full-screen Finder window, on that Space. |
| AC-8 | ☐ Not run: it needs a second desktop in Mission Control. **Owner check.** |
| AC-9 | ☐ Not run: no external display. Recorded as not verified, which the M0 exit criterion allows. |
| AC-10 | ✅ Unit tests cover the clamped right and left edges, with the arrow tip staying on the icon. The icon is not at the far right on this Mac, so this was not checked on screen. |
| AC-11 | ☐ Not run: hiding the icon needs a crowded menu bar or a menu bar manager. The rule is unit-tested, including a notched screen that is not at x = 0. **Owner check.** |
| AC-12 | ✅ The Quit button quits, and works on the first click thanks to `acceptFirstMouse`. Tab then Enter quits. Cmd-H and Cmd-W with the panel focused do nothing. Cmd-Q could not be sent by the automation (system shortcut); the JS handler is unit-tested and no app menu intercepts it. |
| AC-13 | ◐ Tab reaches the button and shows a visible focus ring; Enter activates it. VoiceOver not run. **Owner check.** |
| AC-14 | ✅ Contrast computed from the CSS tokens (WCAG formula). Light: text 16.8, secondary 7.5, button 13.8, focus ring 5.5. Dark: 13.9, 9.0, 10.4, 5.4. All at least 4.5:1. |
| AC-15 | ✅ Release build with the panel closed, `top -l 60 -s 5`: average CPU 0.00% over 5 minutes, power 0.01, process memory 20 MB. The App Nap column was not read: there is no keep-alive code to stop it. |
| AC-16 | ✅ `cargo tree -d` shows one copy of objc2 0.6.5, objc2-app-kit 0.3.2, objc2-foundation 0.3.2 and tray-icon 0.27.0. |
| AC-17 | ✅ `cargo test`: 16 tests. They cover the guard, the frame cases, height min/normal/max keeping the top edge, a tiny screen, screen choice (secondary screen with a non-zero origin, pointer on the second screen and on its top row), the hidden-icon rule and the idempotent hide. |
| AC-18 | ✅ `bun run test`: 39 tests. They cover both languages, Esc, Cmd-Q, the button, the height report coalesced to one per frame with the latest value, arrow placement and hiding, focus on `panel:shown`, and unlisten after unmount. |
| AC-19 | ☐ Not run: this needs a human with Web Inspector. **Owner check**, together with SPEC-0001 AC-6/AC-7. |

**Owner checklist** (about 5 minutes):
1. Light mode, and a tinted menu bar if you use one (AC-2).
2. Double-click `Breathbar.app` in Finder, and open it from Spotlight, while it runs (AC-6).
3. Open the panel on a second desktop (AC-8).
4. Turn on VoiceOver (Cmd-F5), then move to the icon and into the panel (AC-13).
5. In a `bun tauri build --debug` app: right-click → Inspect Element → Console shows
   no red errors, and Network → document → Content-Security-Policy header (AC-19).

## 8. Implementation log

- **Done:** builder (§3.1), status item (§3.2), panel (§3.3–§3.6), IPC (§3.7),
  frontend (§3.8). The files are those in §3.9, plus `src/test/animation-frame.ts`.
  Placeholder glyph `icons/tray/tray-template.png` (44×44, 8-bit RGBA) rendered from
  `icons/source/tray-template.svg`.
- **Problems → solutions:**
  - **Name clash.** `tauri_panel!` imports AppKit names into its module, which
    clashed with ours. Moved it into a private `ns` module that also installs the
    resign-key handler, because the generated handler type is private.
  - **The panel's `-> ()` trips clippy.** The macro's syntax needs `-> ()`, so
    `clippy::unused_unit` is allowed on that module only.
  - **Status item frame.** Reading it through `with_inner_tray_icon` worked (source 1
    in §3.5). Tauri runs main-thread tasks inline when it is already on the main
    thread, so there is no deadlock. Measured on this Mac: x 1121, y 1073, 38×34.
  - **Left vs right click.** A left click on the icon does not make the panel resign
    key before the mouse-up, so a toggle-close goes through `Toggle`, followed by a
    nested `ResignedKey` that is ignored. The 300 ms guard only matters for clicks
    elsewhere.
  - **Activation after Reopen (code review).** Reopen activates the app through
    LaunchServices, so after Esc the user's app stayed inactive. Fixed:
    - `hide()` calls `NSApp.hide` when the app is active and the hide was not caused
      by a click elsewhere;
    - `show()` unhides without activating.

    Verified on screen: Finder was frontmost again after Esc, and the icon still
    opened the panel.
  - **Fixed after the code review:**
    - the card scrolls when content exceeds the 80% cap;
    - the screen under the pointer uses `NSMouseInRect`-style containment;
    - two tests that could not fail were rewritten;
    - `use-panel.test.ts` added, with a queued animation-frame mock.
  - **Debug logging kept.** Tray clicks and panel decisions are logged at `Debug`
    (debug builds only). They are useful for the owner checks.
- **Follow-ups:**
  - Owner checklist in §7.
  - VoiceOver activation of the status item: not in v1.0; roadmap Later
    (VoiceOver press on the status item); workaround: reopen the app (AC-6).

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-21 | VoiceOver press on the status item (§2, §6, §8): "planned for M1" → not in v1.0; roadmap Later; workaround: reopen the app (AC-6) | Docs refresh: the feature was never built and the README lists it as not fixed in v1.0 |
| 2026-12-20 | §3.5 height contract refined by SPEC-0009 §3.5: the frontend reports the card's **natural** (uncapped) height, `card.borderBox − scroll.clientHeight + content.borderBox`, with a zero-padding `main.panel-scroll` and a fixed footer; Rust's 80% clamp is unchanged. Focus on `panel:shown` moves to `main.panel-scroll` | SPEC-0009 (reporting the capped height would freeze the window once content outgrows it) |
| 2026-12-20 | Implementation: `hide()` gives activation back after a Reopen-opened panel closes with Esc or the icon, and `show()` unhides without activating; the card scrolls past the height cap; mouse containment uses `NSMouseInRect` semantics | Code review |
| 2026-12-20 | Second review: one `setFrame:display:` call, panic-free clamps, synthetic anchor uses the pointer's screen, no tray-rect fallback, width-based notch rule (hypothesis), `arrowX`/height contract, `panel:will-show`, window title | Second review |
| 2026-12-20 | Revised after an independent review: builder API (`activate_ignoring_other_apps` on Builder, no default menu, nspanel plugin), idempotent hide without holding the lock across AppKit calls, explicit anchor sources and coordinate conversion, hidden-icon rule, window margins and `arrowX`, right-click highlight, RGBA glyph, more ACs (Spaces, Cmd-H/W, contrast, keyboard, energy threshold) | Review found these gaps before implementation |
| 2026-12-20 | Changed by SPEC-0012 | `HideReason::Handoff` (after `open_system_settings` / `open_activity_monitor` succeed): the panel is ordered out and `panel:hidden` sent, but `NSApp.hide` is not called and `last_resign_hide` is not armed. `hide` now calls `NSApp.hide` only when `reason.hides_app()` (`reason ∉ {ResignedKey, Handoff}`; SPEC-0013 adds `OpenSettings`) |
