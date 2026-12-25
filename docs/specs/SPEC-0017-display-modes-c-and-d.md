# SPEC-0017: Display modes C and D

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending) |
| Milestone | M4 |
| Requirements | FR-3 (modes C and D), FR-2 (glyph in every mode), FR-4 (label unchanged), FR-66 (notch fallback named in the warning); supports NFR-1, NFR-5, NFR-6, NFR-10 |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0007](../architecture/decisions/0007-languages.md) |
| Depends on | SPEC-0006 (`TrayView`, `tray_view`, `fit_title`, `diff`, `apply`, `glyph.rs` palette, `format_disk`, `format_percent`), SPEC-0007 (`HealthReport.dims`, `StorageLevel`, `tray_view(sample, report, …)`), SPEC-0009 (`tray::shown_report`), SPEC-0013 (`Settings`, `SettingsPatch`, `TrayInner`, `set_prefs`, Settings UI, `settings.display.*` keys). Implemented after all of them are merged. **Soft order with SPEC-0015 and SPEC-0016**: merge order is free; the last of 0015/0016/0017 to merge pins the full `to_json(default)` golden (canonical field order shared by the three specs: language, textSize, displayMode, trayMetric, notificationsEnabled, mutedApps, onboarded) and retunes `height_for` for the tallest state, which includes the C metric group, the notifications group, the launch-at-login row and "Sobre" (§3.5, §3.6). If SPEC-0015 is in, `trayMetric` is added to its hand-written `Settings::default()` and to its TS `PatchKey` list (§3.5, §3.6) |
| Branch / PR | `spec/0017-display-modes-c-and-d` / #29 |
| Created / Done | 2026-12-20 / — (implemented 2026-12-20; owner checks AC-9 part, AC-10 part, AC-12) |

## 1. Summary

Two more ways to show the Mac's state in the menu bar (FR-3). **Mode C** puts
one number next to the glyph: memory pressure (`42%`), processor (`12%`) or free
disk (`210 GB`), chosen by the user. **Mode D** is a compact text for power
users, `CPU 12% · Mem 40% · 210 GB`. Both keep the glyph (shape and colour per
level, disk badge). Digits are tabular and short numbers are padded with figure
spaces, so the item does not change width from tick to tick. A number is coloured
amber or red when **its own** dimension is not OK, in colours that adapt to a
light or dark menu bar. The Settings window enables the C and D options that
SPEC-0013 showed greyed, adds the choice of number for C, and warns under D that
a long title can hide behind the notch. The tooltip and the VoiceOver label do
not change.

## 2. Scope

**In scope**
- `DisplayMode` gains `C` and `D`; new `TrayMetric { Memory, Cpu, Disk }`;
  `TrayDisplay { mode, metric }` replaces the bare mode in `tray_view`,
  `TrayInner` and `set_prefs` (§3.1).
- Pure title building for C and D: values, figure-space padding, colour runs
  (§3.2, §3.3).
- `TrayView.title` becomes a `Title { text, runs }` (§3.3).
- AppKit side: a monospaced-digit font set once on the status button; an
  attributed title with appearance-aware colours when a title has runs (§3.4).
- Settings: `trayMetric` field and patch field; C and D enabled; metric group;
  notch note (§3.5, §3.6).
- Strings in both catalogs (§3.7).

**Out of scope**
- Colouring the mode-B word (it stays plain, as in SPEC-0006). Mode B does get
  the monospaced-digit font, because the font is set on the button (§3.4).
- Detecting whether the item is actually hidden by the notch, or showing the
  warning only on notched Macs. The note is always shown under D (§6).
- A number in the VoiceOver label (§6, open question).
- Smoothing CPU values. The number is the tick's value, like Activity Monitor.
- Other metrics (swap, temperature, GPU) and a per-metric choice for D.

## 3. Design

### 3.1 Types (`tray::view`, `tray::metric`)

One module per type:

| Module | Items |
| --- | --- |
| `tray::view` | `DisplayMode`, `TrayView`, `tray_view` (as in SPEC-0006/0013) |
| `tray::metric` | `TrayMetric`, `TrayDisplay`, `Tone`, `TitleRun`, `Title`, `tab_percent`, `tab_disk`, `shown_free`, `metric_title`, `compact_title` |

`tray/mod.rs` may re-export the `tray::metric` types (`pub use metric::{…}`).
`settings/mod.rs` imports `tray::view::DisplayMode` (as in SPEC-0013 §3.1) and
`tray::metric::TrayMetric`.

```rust
// tray::view
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayMode { #[default] A, B, C, D }          // "a" | "b" | "c" | "d"

// tray::metric
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrayMetric { #[default] Memory, Cpu, Disk }    // "memory" | "cpu" | "disk"

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrayDisplay { pub mode: DisplayMode, pub metric: TrayMetric }

// tray::view
pub fn tray_view(sample: &Sample, report: &HealthReport, display: TrayDisplay,
                 locale: Locale, catalog: &Catalog) -> TrayView;
```

- `tray_view` keeps SPEC-0007 §3.10's signature with `mode` replaced by
  `display`. `report` is still the **shown** report (`tray::shown_report`,
  SPEC-0009), so `BREATHBAR_FORCE_LEVEL` colours the memory number too.
- `metric` is kept in every mode, so switching C → A → C brings back the last
  metric. It only matters in C.
- SPEC-0013's `TrayInner { mode, locale, epoch, last }` becomes
  `TrayInner { display, locale, epoch, last }`, and
  `tray::set_prefs(app, display: TrayDisplay, locale)`. Its epoch and
  stale-diff rules are unchanged: a metric change is a prefs change.

### 3.2 Values (`tray/metric.rs`, pure)

| Metric | Source | Text | Colour dimension |
| --- | --- | --- | --- |
| `Memory` | `sample.memory.pressure_pct` (u8, SPEC-0004) | `tab_percent(n)` → `42%` | `report.dims.memory.level` |
| `Cpu` | `sample.cpu.total_pct`, rounded and clamped as `format_percent` | `tab_percent(n)` → `12%` | `report.dims.cpu.level` |
| `Disk` | `shown_free(sample, report)` (SPEC-0006 §3.6 rule, as refined by SPEC-0007's `by_real_free`) | `tab_disk(bytes, locale)` → `210 GB` | `report.dims.storage.level` (Low → amber, Critical → red) |

- **Mem is memory pressure, not RAM used** (UX §1). The colour follows the
  **held dimension level**, not a threshold on the shown value: SPEC-0007
  derives `dims.memory.level` from the kernel pressure level held 60 s / 30 s,
  the `Swapping`/`SwapGrowth` rules and the exit hold, while the number is
  `pressure_pct` (100 − `kern.memorystatus_level`, SPEC-0004). So a coloured
  number can be lower than an uncoloured one: `35%` stays amber or red during the
  exit hold, or turns amber from `Swapping` (red until SPEC-0029), and a high
  number stays plain until the hold is reached. The same holds for CPU (sustain and exit holds). Known
  effect, owner question in §6 (AC-2 covers it).
- **Colour per own dimension, not per verdict.** A CPU number at 12% is not
  painted red because the disk is full: the glyph already shows the verdict, and
  a red 12% would be misleading. `Tone` comes from the dimension level:
  Ok → none, Strained/Low → `Strained`, Critical → `Critical`. Thermal has no
  number, so a thermal verdict shows only in the glyph.
- **`shown_free`** is factored out of the mode-B title code into one function
  used by the B title, the tooltip disk line and the C/D disk value, so they
  always show the same bytes.
- **No disk reading** (`sample.disk == None`, the first seconds after launch):
  the disk value is absent. C with `Disk` shows no title (glyph only); D drops
  the disk segment and its separator.

**Tabular padding.** The button font has tabular digits (§3.4), and short values
are left-padded with U+2007 FIGURE SPACE, which has the width of one digit:

```rust
pub const FIGURE_SPACE: char = '\u{2007}';
pub fn tab_percent(n: u8) -> String;                 // 0..=9 → "\u{2007}7%", 10..=99 → "42%", 100 → "100%"
pub fn tab_disk(bytes: u64, locale: Locale) -> String; // number part of format_disk left-padded to 3 chars
```

- `tab_percent` pads to two digits. `100%` is one digit wider; it only happens
  at saturation and is accepted (§6).
- `tab_disk` pads the number part of `format_disk` (before its space) to 3
  characters: `24 GB` → `\u{2007}24 GB`, `0 MB` → `\u{2007}\u{2007}0 MB`;
  `210 GB`, `8,4 GB` and `1,2 TB` are already 3. A value with a decimal
  separator is a little narrower (the comma is narrower than a digit); disk
  changes at most every 60 s, so this is accepted.
- **Measured** (scratchpad Swift experiment on this Mac, macOS 27, status button
  13 pt, see §6 evidence): with the monospaced-digit font, `\u{2007}8%`,
  `\u{2007}1%`, `42%` and `88%` all lay out at 53 pt, and `210 GB` and
  `\u{2007}24 GB` both at 71 pt. With the default font `1%` is 42 pt and `8%`
  45 pt, which is the jitter this avoids.

### 3.3 Titles and colour runs (`tray/metric.rs`, `tray/view.rs`)

```rust
// tray::metric
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone { Strained, Critical }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TitleRun { pub start: usize, pub len: usize, pub tone: Tone } // UTF-16 units (NSRange)

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Title { pub text: String, pub runs: Vec<TitleRun> }

// tray::view
pub struct TrayView { /* … */ pub title: Option<Title>, /* … */ }   // was Option<String>

// tray::metric
pub fn metric_title(sample: &Sample, report: &HealthReport, metric: TrayMetric,
                    locale: Locale) -> Option<Title>;                 // mode C
pub fn compact_title(sample: &Sample, report: &HealthReport,
                     locale: Locale, catalog: &Catalog) -> Title;     // mode D
```

| Mode | Title | Runs |
| --- | --- | --- |
| A | none | — |
| B | SPEC-0006/0007 rules, unchanged | none |
| C | `metric_title`: the value alone (`42%`, `\u{2007}8%`, `210 GB`), through `fit_title` (≤ 12 chars) | one run over the whole text when the metric's dimension is not OK |
| D | `compact_title`: `tray.compact.cpu` · `tray.compact.memory` · disk, joined with ` · ` (U+00B7 with a space each side) | one run per segment whose dimension is not OK; the separators are never coloured |

- The title text is the same in every level: UX §1's C row ("42%" OK, "78%"
  under strain, "96%" critical) differs only in the number and its colour.
- **D is exempt from the 12-character limit** (UX §1) and is not passed to
  `fit_title`. Example in pt-BR, memory Strained:
  `CPU 12% · Mem 78% · 210 GB` with one `Strained` run over `Mem 78%`.
- **Run offsets are UTF-16 units**, because AppKit's `NSRange` counts them.
  Every character used here (ASCII, `·`, U+2007, `,`) is one unit, but the
  function computes `encode_utf16().count()` per segment rather than assuming
  it, and a test covers it.
- **`diff`.** The title diff compares the whole `Title` (text and runs), so a
  colour-only change (same number, level changed) is applied. A steady C or D
  title with a moving CPU value changes on each 5 s tick when the panel is
  closed: one `setTitle:`, one `setAttributedTitle:` when it has runs, and the
  label re-set (SPEC-0006 §3.7's rule). This is a handful of AppKit calls per
  tick and no image work (NFR-1).
- `starting_view` has no title in every mode (no sample yet).
- **Tooltip and label are untouched**: they are built exactly as before, so
  FR-4 and FR-5 behave the same in all four modes (AC-5).

### 3.4 AppKit side (`tray/title_style.rs`, `tray/mod.rs`)

All on the main thread, inside SPEC-0006's `apply` or `tray::create`, through
`with_inner_tray_icon` (inline there, SPEC-0006 §3.7).

**Font, once.** In `tray::create`, after `build`:
`button.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(NSFont::systemFontSize(), NSFontWeightRegular)))`
(objc2-app-kit 0.3.2 `NSFont.rs:189`, `:219`; `NSFontDescriptor.rs:451`;
`NSControl.rs:344`). The status button's default font is `.AppleSystemUIFont`
13 pt and `systemFontSize` is 13, so only the digit widths change. The
experiment showed a later plain `setTitle:` keeps that font. Failure to read the
button logs `warn!("tray: could not set the title font")`; the titles still
work, without tabular digits.

**Apply order for a title** (replaces SPEC-0006's title step; icon, tooltip and
label steps unchanged):
1. `tray.set_title(Some(&title.text))` (or `None` for no title) as before. This
   keeps tray-icon's stored title and its click-overlay frame in step
   (`set_title` calls `update_dimensions`, tray-icon 0.27.0
   `platform_impl/macos/mod.rs:209-216`, `:534-538`). Setting only the
   attributed title would skip that resize and leave part of the title outside
   the click area.
2. If `title.runs` is not empty: build an `NSMutableAttributedString`
   (`from_nsstring`, objc2-foundation 0.3.2 `attributed_string.rs:44`), add
   `NSFontAttributeName` = the button's font over the whole string and
   `NSForegroundColorAttributeName` = the tone's colour over each run
   (`addAttribute_value_range`, `NSAttributedString.rs:404`; keys in
   objc2-app-kit `NSAttributedString.rs:14`, `:24`), then
   `button.setAttributedTitle(&s)` (`NSButton.rs:269`). Same characters and
   same font, so the width equals the plain title's (measured: 156 pt both), and
   the overlay frame from step 1 stays right.
3. A plain `setTitle:` resets the colour to `controlTextColor` (measured), so a
   title whose runs became empty needs only step 1.

**Debug probes** (`#[cfg(debug_assertions)]` only, compiled out of release
builds). At the end of `apply`, on the main thread inside the same
`with_inner_tray_icon` closure, after the label step, and only when the apply
touched the title or the label:
- `debug!("tray: title width {w}")`, where `w` is the **status button's**
  `frame().size.width` (`NSView.rs:407`) formatted with `{:.1}`. This is the
  button frame, not `NSStatusItem::length()` (`NSStatusItem.rs:58`), which is
  `NSVariableStatusItemLength` (−1) for tray-icon's variable-length item and
  says nothing about the drawn width.
- `debug!("tray: a11y label {label}")`, where `label` is read back with
  `NSAccessibility::accessibilityLabel(&*button)` (`NSAccessibilityProtocols.rs:961`;
  fully qualified, because `NSButton` also implements `NSAccessibilityButton`,
  which declares the same method at `:45`), or `<none>` when it is `None`.

These are the exact lines AC-10 and AC-11 grep for. Like the apply line they
carry only numbers and the verdict text (no user data).

Measured in the same experiment: `setImage:`, `setImagePosition:`,
`setToolTip:`, `setAccessibilityLabel:` and `highlight:` all keep the attributed
colour, and setting the label after the title keeps the label. tray-icon only
rewrites the title in `set_title` and when the item is re-created by
`set_visible(true)`, which Breathbar never calls (noted in a comment).

**Colours.** One dynamic `NSColor` per tone, made once with
`NSColor::colorWithName_dynamicProvider` (`NSColor.rs:230`, block2 already a
dependency). The provider calls
`appearance.bestMatchFromAppearancesWithNames([Aqua, DarkAqua])`
(`NSAppearance.rs:91`) and returns one of four colours created once and kept
for the life of the app (the block returns a pointer to them, so they must never
be freed; `// SAFETY:` comment). Measured: VibrantLight and the light
accessibility appearance match Aqua, VibrantDark and the dark accessibility one
match DarkAqua, and rendering the button under Aqua and DarkAqua drew the light
and dark colour respectively.

| Tone | Light bar | Dark bar |
| --- | --- | --- |
| `Strained` | `#8F4E00` (5.46:1 on `#ECECEC`) | `#FFB340` (7.08:1 on `#333333`) |
| `Critical` | `#B3261E` (5.53:1) | `#FF8F8A` (5.74:1) |

- Text needs **4.5:1** (WCAG 1.4.3), not the 3:1 the glyphs use. No single
  colour reaches 4.5:1 on both a light and a dark bar (on `#ECECEC` it needs
  luminance ≤ 0.148, on `#333333` ≥ 0.324), so the glyph colours (3.3:1) are
  not reused and the colour follows the bar's appearance.
- The values live as constants in `tray/palette.rs` (pure), next to the glyph
  colours moved there from `glyph.rs`, with the existing contrast test extended
  (AC-4). `title_style.rs` only turns them into `NSColor`s.
- Tinted and Liquid Glass bars depend on the wallpaper: owner check (AC-12).

**Dependencies.** None new. objc2-app-kit and objc2-foundation are used with
default features, which include `NSFont`, `NSFontDescriptor`, `NSColor`,
`NSAppearance`, `NSAttributedString` and `objc2-core-foundation` (their
`Cargo.toml` `default` lists, checked).

### 3.5 Settings model and file (changes to SPEC-0013 §3.1–§3.2)

- `Settings` gains `#[serde(default)] pub tray_metric: TrayMetric` (JSON
  `trayMetric`, default `"memory"`); `SettingsPatch` gains
  `pub tray_metric: Option<TrayMetric>`. No version bump: SPEC-0013's file rule
  ("missing fields take their default") covers old files.
- `"displayMode": "c"` and `"d"` become valid in the file and in a patch.
  Unknown values (`"e"`, `"trayMetric": "gpu"`) stay errors.
- `to_json(default)` gains `"trayMetric":"memory"` right after `displayMode`
  (`tray_metric` is declared right after `display_mode`). Canonical field
  order, shared with SPEC-0015 §3.7 and SPEC-0016 §3.7: `language`, `textSize`,
  `displayMode`, `trayMetric`, `notificationsEnabled`, `mutedApps`,
  `onboarded`; a field whose spec has not merged is absent. Whichever of
  0015/0016/0017 merges last pins SPEC-0013 AC-1's golden to the full string
  `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory","notificationsEnabled":true,"mutedApps":[],"onboarded":false}`
  (header, Depends on); SPEC-0015 and SPEC-0016 state the same rule.
- If SPEC-0015 is in, `Settings` has a hand-written `Default` (SPEC-0015
  §3.7): this spec adds `tray_metric: TrayMetric::default()` to it (if SPEC-0015
  merges later, it includes the field). `Settings`'s `Debug` is then
  SPEC-0015's redacting one, which prints `tray_metric` as derived, so §3.8's
  reliance on SPEC-0013 step 9 still holds.
- SPEC-0013's rejection tests that use `"c"` as the invalid value (AC-1
  `from_json` with `"displayMode":"c"`, AC-4 patch `{"displayMode":"c"}`)
  switch their invalid example to `"e"` (AC-7).
- `set` step 5 becomes `tray::set_prefs(app, TrayDisplay { mode:
  settings.display_mode, metric: settings.tray_metric }, locale)`. `setup`
  builds `TrayInner.display` the same way.
- No new command, event, capability or CSP change: `set_settings` and
  `settings:changed` already carry the whole `Settings`.

### 3.6 Settings UI (changes to SPEC-0013 §3.9–§3.10)

```text
Exibição na barra de menus
 ( ) Só o ícone
 ( ) Ícone e uma palavra quando algo pesa
 (•) Ícone e um número
       Número mostrado
        (•) Memória (pressão)  ( ) Processador  ( ) Espaço livre no disco
 ( ) Texto compacto
       Em MacBooks com notch, um texto longo pode ficar escondido atrás
       dele. Se o ícone sumir, abra o Breathbar pelo Finder ou Spotlight.
```

- `src/lib/settings.ts`: `DisplayMode = "a" | "b" | "c" | "d"`,
  `TrayMetric = "memory" | "cpu" | "disk"`, `Settings` gains `trayMetric`,
  `DEFAULT_SETTINGS.trayMetric = "memory"`; if SPEC-0015's (or SPEC-0016's)
  `SettingsPatch = Partial<Pick<Settings, PatchKey>>` is in, `PatchKey` gains
  `"trayMetric"` so `saveSettings({ trayMetric })` compiles (if they merge
  later, they include it); `isSettingsView` checks both:
  `displayMode` in `a`–`d`, `trayMetric` required and one of the three (Rust
  always sends it). SPEC-0013's case `{ settings: { displayMode: "c" } }` → false
  is retargeted to `"e"`, not deleted (AC-8).
- C and D are normal radios; `settings.display.soon` is removed from both
  catalogs and the code.
- **Metric group**: a nested `<fieldset>` with `<legend>`
  `settings.display.metric.legend` and three radios, rendered **only while C is
  the shown mode** (`pending ?? view.settings`). Choosing a metric sends
  `{ trayMetric }` alone through SPEC-0013's serialised save queue. Choosing C
  sends `{ displayMode: "c" }` alone; the stored metric applies.
- **Notch note**: a `<p id>` with `settings.display.dNote` under the D radio,
  always visible, linked with `aria-describedby` on the D input, muted text
  (`--bb-muted`, SPEC-0009 contrast pairs). It names the Finder/Spotlight
  reopen path, which is FR-66's fallback.
- **Height**: SPEC-0013's `height_for(TextSize)` is retuned for the tallest
  state (C selected, metric group shown) in pt-BR, with the rows SPEC-0015/0016
  added by then (notifications group, launch-at-login row). If either merges
  after this spec, that spec retunes it again with the C metric group shown
  (header, Depends on). The scroll container stays the safety net (AC-10).
- Keyboard and focus rules are SPEC-0013's; arrows inside the metric group move
  within it (native radios).

### 3.7 Strings

| Key | pt-BR | en |
| --- | --- | --- |
| `tray.compact.cpu` | CPU {value} | CPU {value} |
| `tray.compact.memory` | Mem {value} | Mem {value} |
| `settings.display.metric.legend` | Número mostrado | Number shown |
| `settings.display.metric.memory` | Memória (pressão) | Memory (pressure) |
| `settings.display.metric.cpu` | Processador | Processor |
| `settings.display.metric.disk` | Espaço livre no disco | Free disk space |
| `settings.display.dNote` | Em MacBooks com notch, um texto longo pode ficar escondido atrás dele. Se o ícone sumir, abra o Breathbar pelo Finder ou Spotlight. | On MacBooks with a notch, long text can hide behind it. If the icon disappears, open Breathbar from Finder or Spotlight. |

Removed: `settings.display.soon`. "CPU" and "Mem" stay technical on purpose:
D is the opt-in power-user mode (UX §1), the one place UX §6's "everyday words"
rule yields to space. The tray keys join `tray::view::KEYS` (SPEC-0006 AC-1);
the parity test covers all of them.

### 3.8 Logging

`info!("settings: …")` already logs the new field (SPEC-0013 §3.12).
`debug!("tray: apply …")` lists `title` and, when runs were applied,
`title-style`. The title text is numbers only (no user data) but stays at
`debug!` like the rest of the apply line. `warn!` for the font failure (§3.4);
`error!` if building the attributed title fails to find the button. Debug
builds only (`#[cfg(debug_assertions)]`, §3.4 Debug probes):
`debug!("tray: title width {w}")` and `debug!("tray: a11y label {label}")`,
emitted in `apply` on the main thread after the label step.

### 3.9 Files

| File | Approx. lines | Content |
| --- | --- | --- |
| `src-tauri/src/tray/metric.rs` | < 200 | `TrayMetric`, `TrayDisplay`, `Tone`, `TitleRun`, `Title`, `tab_percent`, `tab_disk`, `shown_free`, `metric_title`, `compact_title` |
| `src-tauri/src/tray/metric_tests.rs` | < 300 | AC-1–AC-3 |
| `src-tauri/src/tray/palette.rs` | < 120 | glyph and title colours, WCAG contrast function and tests (moved from `glyph.rs`) |
| `src-tauri/src/tray/title_style.rs` | < 120 | font setup, dynamic colours, `set_attributed_title` |
| `tray/view.rs`, `tray/mod.rs`, `tray/glyph.rs` | edits | `Title`, `display`, apply order, `KEYS` |
| `settings/mod.rs`, `settings/tests.rs`, `settings/apply.rs`, `lib.rs` | edits | §3.5 |
| `src/lib/settings.ts` (+ test), `src/settings-window/settings-app.tsx` (+ test) | edits | §3.6 |
| `locales/pt-BR.json`, `locales/en.json` | +7 / −1 keys each | §3.7 |

**Docs to update** (implementation PR): UX §1 (tabular digits from M4 in B, C
and D; per-dimension colour; glyph kept in D; title text colours), UX §4 (metric
group, notch note), SPEC-0006 §3.6 and SPEC-0013 §3.1/§3.10 pointers to this
spec, overview (tray files), owner checklist (§4 owner checks), specs README,
roadmap M4 checkbox, devlog, `CHANGELOG.md`.

## 4. Acceptance criteria

On-screen checks use the debug app (`bun tauri build --debug`) with
`BREATHBAR_SETTINGS` pointing at a scratchpad file. Once SPEC-0015 is in, a
debug bundle stays in notification dry run with an in-memory ledger unless
`BREATHBAR_NOTIFY_LIVE=1` and `BREATHBAR_NOTIFY_STATE` are set (SPEC-0015
§3.6); these checks set neither, so AC-10's `yes > /dev/null` or a forced level
never posts a banner or touches the real `notify-state.json`. "**Owner check**" items go
to the owner checklist and do not block the next spec.

- [x] AC-1: `tab_percent` 0 → `\u{2007}0%`, 9 → `\u{2007}9%`, 10 → `10%`,
      99 → `99%`, 100 → `100%`; `tab_disk` in both locales: `0` →
      `\u{2007}\u{2007}0 MB`, `24_999_999_999` → `\u{2007}24 GB`,
      `210e9` → `210 GB`, `8_499_999_999` → `8,4 GB` / `8.4 GB`, `1.2e12` →
      `1,2 TB` / `1.2 TB`. Every C title is ≤ 12 chars and reaches no cut.
- [x] AC-2: `metric_title` table: each metric × each dimension level gives the
      right text and zero or one full-length run with the right tone; the colour
      follows the metric's own dimension (CPU OK + storage Critical → no run);
      `Disk` with `disk: None` → `None`; real-free case shows `real_free`
      (same bytes as the tooltip disk line); memory Strained with
      `pressure_pct` 35 → text `35%` with one `Strained` run (colour follows
      the held level, not the value, §3.2).
- [x] AC-3: `compact_title` golden strings in pt-BR and en, including disk
      missing (two segments, one separator) and memory + storage not OK (two
      runs, separators uncoloured). Run offsets equal
      `encode_utf16` positions of each segment; D titles are never cut.
- [x] AC-4: `palette.rs` tests: each title colour reaches ≥ 4.5:1 on its bar
      (`#ECECEC` light, `#333333` dark); glyph colours keep their ≥ 3:1 test.
- [x] AC-5: `tray_view` for the same sample and report in A, B, C (each
      metric) and D: tooltip and `a11y_label` are byte-equal across all modes,
      in both locales; glyph and `disk_badge` are equal across modes; B's title
      is unchanged from SPEC-0006/0007 goldens; `starting_view` has no title.
- [x] AC-6: `diff`: same text with new runs → title diff; same `Title` → none;
      `set_prefs` with a new metric resets `last` and bumps `epoch` (SPEC-0013
      AC-5's `accept_diff` rule still drops the old diff).
- [x] AC-7: Settings (Rust): `"displayMode":"c"`, `"d"` and `"trayMetric":"cpu"`
      parse in the file and in a patch; `"e"`, `"gpu"` are errors; a file
      without `trayMetric` loads as `memory`; `to_json(default)` contains
      `"trayMetric":"memory"` right after `"displayMode":"a"`; patch
      `{trayMetric:"disk"}` keeps the mode. SPEC-0013 AC-1 (`from_json`) and
      AC-4 (`SettingsPatch`) use `"displayMode":"e"` as their invalid example
      instead of `"c"`, and AC-1's exact `to_json(default)` string includes
      `trayMetric` (and the SPEC-0015/0016 fields if they merged first, in the
      §3.5 canonical order). If SPEC-0015 is in: `Settings::default()` equals
      `from_json("{\"version\":1}")` (so its hand-written `Default` has
      `tray_metric`), and `PatchKey` includes `"trayMetric"` (typecheck of
      `saveSettings({ trayMetric: "cpu" })` in `settings.test.ts`).
- [x] AC-8: Settings UI (Vitest, both locales): C and D enabled, no "em breve";
      the metric group exists only while C is shown; choosing C sends
      `{ displayMode: "c" }` only, a metric sends `{ trayMetric }` only; the D
      input's `aria-describedby` points at the notch note; parity test passes
      and `settings.display.soon` is gone (`rg`). `isSettingsView` (SPEC-0013's
      cases, retargeted): `displayMode` `"c"` and `"d"` are now valid; `"e"` and
      `trayMetric: "gpu"` → false; a view without `trayMetric` → false.
      `DEFAULT_SETTINGS.trayMetric === "memory"`.
- [ ] AC-9 (log evidence ✓; screen and redraw-on-switch: owner): Screen, `BREATHBAR_FORCE_LEVEL=strained`: C/Memory shows a coloured
      number next to the amber glyph; C/CPU shows an uncoloured number; D shows
      `Mem` coloured and `CPU` and disk plain. Evidence is in the **current**
      system appearance only: a menu bar screenshot with `screencapture`, if
      that triggers no TCC prompt; otherwise the debug `tray: apply …` lines
      (title text and runs). The agent **never changes the system appearance**;
      the other appearance is an owner check (AC-12). Optional automated
      substitute: a debug-only offscreen render of the status button under
      forced `Aqua` and `DarkAqua` `NSAppearance` (as in the §6 scratch
      experiment), counting pixels of each tone's colour. Switching modes in
      Settings redraws within 1 s.
- [ ] AC-10 (width probe and preview height ✓; click on the number: owner): Screen: over 2 minutes in C/CPU with a load that moves CPU between
      one and two digits (e.g. `yes > /dev/null` started and stopped), the
      status button's frame width, taken from the debug probe lines
      `tray: title width {w}` (§3.4, grep the log for that prefix), stays
      within one value except at 100%; clicking on the number toggles the panel (click overlay
      covers the title). With C selected, at every text size in pt-BR, the
      Settings window shows no clipped text; the window fits the work area
      (`fitted_height`) and, where `height_for` exceeds it, the content
      scrolls and every group is reachable.
- [x] AC-11: VoiceOver label unchanged: with C and D, the debug probe line
      `tray: a11y label {label}` (§3.4, grep for that prefix) after apply
      equals the AC-5 string.
- [ ] AC-12: **Owner check**: colours readable on light, dark, tinted and
      Liquid Glass bars (at least the appearance the agent did not capture in
      AC-9); D on a notched MacBook (if available) with the item
      hidden → reopening from Finder shows the panel; VoiceOver reads the same
      label in all modes; the wording of the notch note.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1–AC-3 | `tray::metric_tests` | yes |
| AC-4 | `tray::palette` tests | yes |
| AC-5, AC-6 | `tray::view_tests`, `tray` prefs tests | yes |
| AC-7 | `settings::tests` | yes |
| AC-8 | Vitest `settings-app.test.tsx`, `settings.test.ts`, `locales.test.ts` | yes |
| AC-9–AC-11 | manual on the debug app: a screenshot of the current appearance only (no TCC prompt, no system setting changed) or the debug log lines; §3.4 probe lines; all recorded in §7 | no (optional offscreen render for AC-9) |
| AC-12 | owner checklist | no |

## 6. Risks and open questions

- **Evidence.** Scratchpad experiments (Swift, `NSStatusBar` item created for
  under a second, no system setting touched, binaries deleted):
  `/private/tmp/claude-501/s/666083098640/scratchpad/trayfont/{t,d,e,v}.swift`.
  They measured the widths in §3.2, that `setFont:` survives `setTitle:`, that
  an attributed title renders its foreground colour (821 red pixels in an
  offscreen render) and keeps the plain title's width, that `setTitle:` resets
  the colour, that `contentTintColor` does **not** tint the title text (0 red
  pixels, so it is not an option), and the appearance matching in §3.4. The
  real menu bar's vibrancy was not captured on screen: AC-9 and AC-12 cover it.
- **`100%`** widens the item by one digit (8 pt). Padding everything to three
  digits would put a permanent blank before the number; rejected.
- **Notch.** The warning is static. Detecting a hidden item (screen
  `safeAreaInsets` vs item frame) is possible later if the owner wants it.
- **Label without the number** (open question for the owner): FR-4 defines the
  label as verdict + reason. A VoiceOver user in mode C does not hear the
  number; the panel has it. Adding it would change FR-4's wording, so it is not
  done here.
- **tray-icon updates.** The attributed title depends on tray-icon not
  rewriting the title on its own. A tray-icon bump must re-check
  `set_title`/`set_visible` (comment in `title_style.rs`).
- **Per-dimension colour** is a reading of UX §1's "colored". If the owner
  prefers the verdict colour for the whole title, it is one function
  (`tone_for`) and its tests.
- **Colour follows the held level, not the number** (known effect, for the
  owner to judge with the point above). The memory and CPU tones come from
  SPEC-0007's held levels (sustain windows, `Swapping`/`SwapGrowth`, the 3 min
  `EXIT_HOLD`), so `35%` can be amber or red and `80%` plain. This keeps the
  number's colour in step with the glyph, which is the point of colouring it;
  colouring by a threshold on the value would make the two disagree instead.
  AC-2 pins the behaviour.
- **Screen evidence** (AC-9). The agent cannot see the other appearance without
  changing a system setting, which it never does; screen capture may also be
  unavailable (TCC). The debug log lines are the fallback evidence, and the
  other appearance is an owner check, as in SPEC-0006 AC-17.
- **Merge order with SPEC-0015/0016** is free, but each of the three edits the
  same `to_json(default)` golden and `height_for`, and with SPEC-0015 the
  hand-written `Default` and the TS `PatchKey` list. The last to merge fixes the
  golden and `height_for` (header); all three specs state the same canonical
  field order and rule.

## 7. Verification

Run on 2026-12-20 from the worktree root on this Mac (macOS 27), rebased on
main with SPEC-0018 merged and SPEC-0015/0016 not merged (so no `PatchKey` list or
hand-written `Settings::default()` existed to extend; the golden has the
fields of SPEC-0013 plus `trayMetric`).

Checks: `bun install --frozen-lockfile`, `bun run typecheck`, `bun run test`
(531 tests), `bun run build`; in `src-tauri`: `cargo fmt --check`,
`cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`
(358 passed, 13 ignored); `bun tauri build --debug` bundled `Breathbar.app`.

| AC | Result |
| --- | --- |
| AC-1 | `tray::metric::tests::{tab_percent_pads_to_two_digits, tab_disk_pads_the_number_to_three_characters, every_c_title_fits_without_a_cut}` pass |
| AC-2 | `metric_title_table`, `colour_follows_the_metric_own_dimension`, `colour_follows_the_held_level_not_the_value` (35% Strained → one `Strained` run; 80% at OK → none), `disk_without_a_reading_is_no_title`, `real_free_case_shows_real_free` (`3,0 GB`, same bytes as the tooltip's "3,0 GB realmente livres") pass |
| AC-3 | `compact_goldens` (pt-BR and en, figure-space padding), `compact_without_disk_has_two_segments`, `compact_runs_cover_each_segment_and_skip_separators` (offsets checked against `encode_utf16`), `compact_is_never_cut` pass |
| AC-4 | `tray::palette::tests` pass: title colours ≥ 4.5:1 on their bar (Strained light 5.46, dark 7.08), glyph colours keep ≥ 3:1 |
| AC-5 | `tray::view::tests::modes::tooltip_label_and_glyph_are_the_same_in_every_mode` (OK, memory Strained, disk Low, disk Critical real-free; both locales; A, B, C×3, D) and `c_and_d_show_numbers_at_every_level` pass; SPEC-0006/0007 B goldens and `starting_view_is_plain` unchanged and passing |
| AC-6 | `diff_sees_a_colour_only_change` and `tray::state::tests::a_new_metric_resets_last_and_drops_the_old_diff` pass |
| AC-7 | `settings::tests::{modes_c_and_d_and_the_metric_parse_in_file_and_patch, a_metric_patch_keeps_the_mode}` pass; SPEC-0013's rejection examples now use `"e"` (plus `"trayMetric":"gpu"`); `DEFAULT_JSON` is `{"version":1,"language":"system","textSize":"normal","displayMode":"a","trayMetric":"memory"}`. SPEC-0015 not in: its conditional checks do not apply yet |
| AC-8 | `settings-app.test.tsx` "modes C and D" block (both locales: metric group only while C is shown, C sends `{displayMode:"c"}`, a metric sends `{trayMetric}`, stored metric comes back, D's `aria-describedby` → notch note), the updated AC-7 table (C and D enabled, no "em breve"), `settings.test.ts` (`"e"`, `"gpu"`, missing `trayMetric` → fallback; C/D × every metric valid; `DEFAULT_SETTINGS.trayMetric`; `saveSettings({ trayMetric: "cpu" })`; 21 `settings.*` keys, no `settings.display.soon` in catalogs or sources), `locales.test.ts` parity pass |
| AC-9 | Debug bundle (`open -n --env BREATHBAR_SETTINGS=<scratch file> --env BREATHBAR_FORCE_LEVEL=strained`), log lines from the bundle's stdout: **C/Memory** `title=Title { text: "34%", runs: [start 0, len 3, Strained] }` with `icon=(Strained, true)`, field list `…,title-style`; **C/CPU** (en) `text: "45%", runs: []`; **D** (pt-BR) `text: "CPU 31% · Mem 34% · \u{2007}22 GB"` with runs `start 10 len 7 Strained` (`Mem 34%`) and `start 20 len 6 Strained` (the disk segment: this Mac's storage is Low at 22 GB, so its own dimension is coloured, as specified); CPU segment plain. A menu bar screenshot was not possible: this instance's status item window (layer 25) was not on screen (`CGWindowListCopyWindowInfo` by pid lists it only with `optionAll`), so the colours on screen and "redraws within 1 s after switching in Settings" (needs clicks) are owner checks (AC-12) |
| AC-10 | C/CPU, no forced level, 2 min with six `yes > /dev/null` started and stopped three times: titles from `\u{2007}5%`, `\u{2007}7%`, `\u{2007}8%` to `74%` (22 distinct values); all 24 `tray: title width` probe lines read **73.0** (one value). C/Disk `\u{2007}20 GB` reads 91.0, D 233.0. Settings height measured in the dev preview at 440 pt with C selected, the metric group, the notch note and a two-line error line in pt-BR: 630 / 725 / 845 pt (en ≤ pt-BR) → `height_for` 640 / 735 / 855. Click on the number and the real window's scrollbar: owner |
| Smoke after the rebase | D, `BREATHBAR_FORCE_LEVEL=critical`, en, scanner pointed at an empty scratch home with a 1 h delay: `Mem 35%` and the disk segment `Critical`/`Strained`-coloured as their dimensions, width 233.0; reopening the bundle showed the panel anchored under the 233 pt item (`panel: icon frame … w: 233.0`) |
| AC-11 | Every `tray: a11y label` probe line equals the AC-5 string: "Breathbar: Pesado — pouca memória" (pt-BR) / "Breathbar: Under strain — low memory" (en) in C/Memory, C/CPU, C/Disk and D |
| AC-12 | Owner checklist (SPEC-0017 section) |

## 8. Implementation log

- `tray/metric.rs` (types, padding, `shown_free`, `metric_title`,
  `compact_title`), `tray/metric_tests.rs`, `tray/palette.rs` (glyph colours
  and contrast test moved from `glyph.rs`, title colours added),
  `tray/title_style.rs` (font, dynamic colours, attributed title),
  `tray/view_modes_tests.rs` (AC-5/AC-6, a child of `view_tests`).
- `TrayView.title` is `Option<Title>`; C and D titles are built at every level,
  OK included (UX §1's OK column), so `tray_view` computes them before the OK
  early return. `shown_free(sample, report)` now feeds the B title, the
  tooltip disk line and the C/D disk value.
- `i18n::format::percent_value` factored out of `format_percent`, so the C/D
  CPU number is rounded and clamped exactly like the tooltip's.
- `apply`: plain `set_title` first, then the attributed title when runs exist;
  `,title-style` appended to the `tray: apply` field list; debug probes after
  the label step. The font is set in `tray::create` after the label.
- Colours: `NSColor::colorWithName_dynamicProvider(None, …)`; the four sRGB
  colours are leaked with `Retained::into_raw` (the provider returns them at
  +0); the two dynamic colours live in main-thread `thread_local!`s, because
  `NSColor` is not `Sync`.
- `i18n::tests::tray_strings_avoid_technical_words` skips `tray.compact.*`:
  "CPU" is technical on purpose in mode D (§3.7). A test change, not a
  behaviour change.
- Settings UI: options take an `after` node and `describedBy`; the metric
  group is a nested `Group` (`settings-subgroup`), the notch note a `<p>` with
  `--bb-muted` (an existing contrast pair on `--bb-card`). The disabled-option
  support and `settings.display.soon` are gone.
- Dev preview: `?mode=c` (any `a`–`d`) seeds the stored display mode, used to
  measure the tallest Settings layout.
- No new dependency, command, event, capability or CSP change.

Deviations: none in behaviour. Small additions beyond §3.9's file list:
`i18n/format.rs` (`percent_value`), `i18n/tests.rs` (exemption above),
`src/dev/preview.ts` (`mode`), four TS test fixtures gained `trayMetric`, and
`tray/view_modes_tests.rs` keeps `view_tests.rs` under 400 lines.

Code review fixes (2026-12-20):

- `title_style::attributed` sets `NSForegroundColorAttributeName =
  controlTextColor` over the whole title before the tone runs. Without it the
  uncoloured parts of a mixed D title (OK segments, ` · ` separators) drew in
  NSAttributedString's default black, about 1.6:1 on a dark menu bar.
  Regression tests `tray/title_style_tests.rs`: every UTF-16 unit of a mixed D
  title has a colour (base outside the run, tone inside), and the uncoloured
  characters resolve to >= 4.5:1 under both DarkAqua and Aqua (offscreen,
  `performAsCurrentDrawingAppearance`). Both fail without the fix.
- `settings_window::fitted_height` clamps `height_for` to the monitor's work
  area minus a 28 pt title bar (floor 360 pt), at build (primary monitor,
  where `center()` places it) and in `set_size` (current monitor), so on a
  1440x900 screen with the Dock (about 800 pt) Muito grande opens at 772 pt
  and the content's scroll container takes over instead of the window's
  bottom going off-screen. Unit tests in `settings_window::tests`. New owner
  check, run with AC-12: Muito grande on a 1440x900 display with the Dock shown,
  Idioma and the error line reachable by scrolling.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M4 display modes C and D |
| 2026-12-20 | Revised after independent review | AC-9 split: current appearance only (screenshot without TCC prompt, else log lines), agent never changes the appearance, other appearance in AC-12, optional offscreen render; debug probes `tray: title width {w}` (button frame) and `tray: a11y label {label}` defined in §3.4/§3.8 and grepped by AC-10/AC-11; §3.2 claim that number and glyph always agree replaced by "colour follows the held level", new AC-2 case and §6 entry; AC-7/AC-8 and §3.5/§3.6 retarget SPEC-0013's `"c"` rejection cases to `"e"`, `isSettingsView` requires `trayMetric`, `DEFAULT_SETTINGS` check; soft merge order with SPEC-0015/0016 for the `to_json` golden and `height_for` (header, §3.5, §3.6, §6); one module per type in §3.1 (`tray::view` / `tray::metric`) |
| 2026-12-20 | Cross-spec consistency pass (M4) | Canonical field order shared with SPEC-0015/0016 stated in the header and §3.5 with the full golden string (`trayMetric` right after `displayMode`, `onboarded` last); `tray_metric` added to SPEC-0015's hand-written `Settings::default()` and `"trayMetric"` to its TS `PatchKey` when SPEC-0015 is in, with AC-7 checks; redacting `Debug` from SPEC-0015 noted for §3.8's step-9 log; `height_for` tallest state names the "Sobre" group too; §4 preamble notes debug bundles stay in notification dry run (AC-10's `yes` posts no banner); §6 note that SPEC-0015/0016 "do not yet say this" removed (they now do) | Verified cross-spec review findings (SPEC-0015/0016) |
| 2026-12-20 | Implemented; §7/§8 filled | SPEC-0017 implementation |
| 2026-12-20 | Code review fixes | Attributed title gets `controlTextColor` as its base colour (mixed D titles were black on a dark bar); Settings height clamped to the monitor work area (`fitted_height`); regression tests and an AC-12 owner check (§8) | Verified code review findings |
| 2026-12-21 | AC-9 and AC-10 unticked (their on-screen owner parts are open; agent parts stay recorded in §7); AC-10's "no scrollbar" replaced by "fits the work area, content scrolls, every group reachable" | Docs refresh: as SPEC-0016 AC-12 and SPEC-0019 AC-13/AC-20, an AC with an open owner part stays open; `height_for` (1500 / 1860 / 2170) is taller than most work areas, so the window clamps and scrolls |
| 2026-12-25 | §3.2: swap-outs at normal pressure colour the memory number amber, no longer red | Changed by [SPEC-0029](SPEC-0029-memory-level.md) |
