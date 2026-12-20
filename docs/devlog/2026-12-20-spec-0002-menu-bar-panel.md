# 2026-12-20 — SPEC-0002: menu bar item and panel

**Context:** M0, third implementation spec, built under CI. Branch
`spec/0002-menu-bar-and-panel`.

## Steps

1. Read the tauri-nspanel 2.1.1, tray-icon 0.27 and tauri 2.13 source for the
   exact APIs: panel trait, delegate macro, `with_inner_tray_icon`, and how
   main-thread tasks run.
2. Wrote the pure geometry first (`panel_geometry.rs`, 13 tests), then the panel,
   the tray, the commands and the builder.
3. Rendered the placeholder menu bar glyph from an SVG (44×44, 8-bit RGBA).
4. Wrote the frontend: transparent window, card, arrow, keyboard, height reports.
5. Tested on the real Mac by driving the screen, cross-checked with the `Debug`
   log. Measured energy for 5 minutes.
6. Independent code review (native, spec conformance, frontend and tests): 9
   findings, all confirmed, all minor, all fixed. The most important one was
   activation after Reopen.

## Problems and solutions

| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| `MainThreadMarker`, `NSPoint`… "defined multiple times" | `tauri_panel!` imports AppKit names into the calling module | Put the macro in a private `ns` module |
| `BreathbarPanelEvents` is private | The macro's delegate type is not `pub` | Install the resign handler from a helper inside `ns` |
| Clippy `unused_unit` on the macro | Its syntax needs `-> ()` | `#[allow(clippy::unused_unit)]` on that module only |
| The automation could not click the menu bar while Claude was in front | The tool refuses menu bar clicks for another app's menus | Bring Finder to the front first; the status item area then works |
| The panel closed before a test | The approval dialog took key focus, so the panel resigned key (`ResignedKey` in the log) | Repeat the test after the approval |
| After Reopen + Esc, the user's app stayed inactive | LaunchServices activates the app on Reopen; ordering out the last window does not give activation back | `NSApp.hide` on Esc/toggle hides when the app is active; `unhideWithoutActivation` before showing |
| A test passed for the wrong reason | It used `screens.first()` as the "pointer screen"; another assertion had an always-true `||` | Rewrote both to assert the real behaviour |
| A synchronous `requestAnimationFrame` stub left the hook stuck | The stub returned its id *after* running the callback, so the "pending" flag never cleared | A queued rAF mock with `flush()` |

## Results

- **Behaviour on the real Mac:**
  - left and right click each toggle exactly once;
  - a click outside and Esc both close the panel;
  - the panel never steals focus;
  - there is no Dock icon;
  - it opens over a full-screen app;
  - keyboard navigation works.
- **Energy, panel closed, 5 minutes:** 0.00% average CPU, 20 MB process memory.
- **Contrast:** at least 7.5:1 for text in both schemes.
- **Not verified yet (owner checklist in SPEC-0002 §7):**
  - light and tinted menu bar;
  - Finder double-click and Spotlight;
  - a second desktop;
  - VoiceOver;
  - a hidden icon;
  - the CSP header in Web Inspector.
- **Not possible here:** an external display.

## Next

- The owner runs the 5-minute checklist; then SPEC-0002 → Done and M0 closes.
