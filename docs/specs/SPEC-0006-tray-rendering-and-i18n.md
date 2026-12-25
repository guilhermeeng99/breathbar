# SPEC-0006: Tray rendering and shared i18n

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending) |
| Milestone | M1 |
| Requirements | FR-2, FR-3 (modes A and B), FR-4, FR-5, NFR-6; supports NFR-1, NFR-2, NFR-3, NFR-5 |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0006](../architecture/decisions/0006-storage-thresholds.md), [ADR-0007](../architecture/decisions/0007-languages.md) |
| Depends on | SPEC-0004 (`Sample`, `AppState`, the `Publisher` trait, the scheduler's `set_elevated`) and SPEC-0005 (`ProcessSnapshot`). The i18n part (§3.1–§3.3, §3.9) does not depend on either and may land first. |
| Branch / PR | `spec/0006-tray-rendering-and-i18n` / #17 |
| Created / Done | 2026-12-20 / — (agent checks done 2026-12-20) |

## 1. Summary

The menu bar item starts showing how the Mac is doing. After every sampler tick,
Rust turns the latest `Sample` and `ProcessSnapshot` into a `TrayView`: which glyph
to show, an optional title, a tooltip of up to 4 lines and a VoiceOver label. A
pure function computes the view. The status item is touched only when the view
changed. OK uses the existing monochrome template glyph. *Under strain* and
*Critical* use coloured glyphs with **different shapes**, plus a disk badge when
the disk is low.

M1 has no health engine (SPEC-0007, M2). This spec defines a clearly
**provisional** level function based only on memory pressure, thermal state and
the two disk numbers, with no time windows and no hysteresis. It does not use swap
(the windowed swap rule needs the M2 engine). The engine replaces it in M2.
`render` also tells the sampler whether to refresh processes faster: only when the
level is not OK for memory or thermal reasons, never for disk alone (§3.7).

The second half is the shared i18n bootstrap (NFR-6, ADR-0007). Rust loads the
same `locales/*.json` the panel uses, picks the language with the same rule from
`NSLocale.preferredLanguages`, formats numbers and bytes per locale, and tells the
panel which language to use through a new `get_locale` command. The tooltip and
the panel can then never disagree on the **language**. Number formatting lives in
Rust only for now; how the panel shows the same numbers in M3 is a follow-up
(§3.3).

The panel shows nothing new in M1.

## 2. Scope

**In scope**
- `TrayView` and the pure `tray_view` function: level, glyph, title, tooltip,
  accessibility label, disk badge.
- `Level { Ok, Strained, Critical }`, and a provisional `provisional_level` that is
  documented as temporary.
- Glyph set: the OK template glyph that already exists, coloured Strained and
  Critical glyphs with distinct shapes, and disk-badge variants. Each is drawn as an
  SVG and rendered to a 44×44 RGBA PNG.
- Display modes A (icon only, the default) and B (icon plus a word when not OK). The
  mode is a constant in M1, with an environment override for testing.
- `BREATHBAR_FORCE_LEVEL`, a level override for testing that works in every build
  and drives the same `RenderOutcome` as a real level (§3.10).
- The `Publisher` that SPEC-0004's sampler calls (`TrayPublisher`), the
  `RenderOutcome` it returns, and the `setup` order (§3.7).
- Tooltip lines from UX spec §2 with real numbers. The top app by memory comes from
  the `ProcessSnapshot`. The storage line has no forecast yet.
- Accessibility label (FR-4), reusing `tray.rs`'s `setAccessibilityLabel` path.
- Dedupe: each status item property is applied only when it changed, on the main
  thread, and never blocks the sampler.
- Rust i18n module: catalogs through `include_str!`, the same `pickLocale` rule,
  `{name}` placeholders, and a missing key returns the key and logs an error.
- Per-locale number and byte formatting in Rust, with tests.
- `get_locale` command, capability and `build.rs` manifest entry. The panel uses
  Rust's choice and is StrictMode-safe.
- `health::thresholds` gets the storage constants the provisional level uses
  (AGENTS.md: thresholds live only there). No swap constants: M1 does not use swap.

**Out of scope**
- Health engine, hysteresis, "for N seconds" windows, reasons ranking beyond the
  simple rule in §3.5 (SPEC-0007, M2). This includes the swap rule (">200 MB
  swapped out over the last 120 s") and the CPU rule, which both need windows.
- Tabular (monospaced) digits in the title. They come with mode C (SPEC-0017),
  where the number changes often (§3.6).
- Disk forecast in the tooltip (SPEC-0008, M2).
- Modes C and D (SPEC-0017, M4), and the settings that choose a mode or a language
  (SPEC-0013, M3). The FR-61 language override also comes with SPEC-0013.
- Any new panel content, `get_snapshot` and `health:update` (M3).
- App icons for the top-apps list. That cache belongs to SPEC-0005 and SPEC-0011.
- The rich hover card (FR-6). Q6, whether the native tooltip is enough, is decided
  at the M1 exit from this spec's result (§6).
- Letting VoiceOver *press* the status item. It needs its own research:
  tray-icon's overlay view takes the mouse events. Not in v1.0; roadmap Later
  (VoiceOver press on the status item); workaround: reopen the app (SPEC-0002
  AC-6). This spec only sets the label.
- Live language switching while the app runs. The locale is picked once, at
  launch (§3.2).

## 3. Design

### 3.1 Rust i18n module (NFR-6)

`src-tauri/src/i18n/mod.rs`:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Locale {
    #[serde(rename = "pt-BR")] PtBr,
    #[serde(rename = "en")] En,
}

pub fn pick_locale(languages: &[impl AsRef<str>]) -> Locale;     // §3.2
pub struct Catalog { pt_br: HashMap<String, String>, en: HashMap<String, String> }
impl Catalog {
    pub fn embedded() -> &'static Catalog;                         // LazyLock, parsed once
    pub fn from_json(pt_br: &str, en: &str) -> Result<Catalog, CatalogError>;  // tests inject catalogs
    pub fn t(&self, locale: Locale, key: &str, vars: &[(&str, &str)]) -> String;
}
pub fn interpolate(text: &str, vars: &[(&str, &str)]) -> String;
```

- **Source files.** `include_str!("../../../locales/pt-BR.json")` and `en.json`.
  `include_str!` makes Cargo rebuild when a locale file changes. They are the same
  files React imports, so there is **one catalog** for Rust and React.
- **Parsing.** `serde_json` (already a dependency) into a `Value`, flattened to
  dotted keys (`tray.level.ok`), the same as `flatten` in
  `src/lib/locale-parity.ts`. A non-string leaf or invalid JSON returns
  `CatalogError`. `embedded()` calls `expect` on it: the files are compiled in, so
  a broken file is a build defect, and a unit test (AC-1) catches it before any
  app runs.
- **Lookup.** A key that is missing, or that points at a group, returns the key
  itself and logs `log::error!("i18n: missing key {key} in {locale}")`. This
  matches `createTranslator` in TS. The tray renders every 2–5 s, so each
  `(locale, key)` pair is logged **once** per run (a `Mutex<HashSet>`), not on every
  tick.
- **Placeholders.** `{name}` with `name` matching `[A-Za-z0-9_]+`, like the TS
  regex `\{(\w+)\}`. An unknown placeholder is left as it is. This is a small
  hand-written scanner with no `regex` dependency. The tests reuse the TS vectors
  from `src/lib/i18n.test.ts`.
- **Parity.** `src/lib/locales.test.ts` (SPEC-0003) stays **the single parity
  checker**. Rust adds no second key-parity test. It only checks that every key the
  tray uses exists in both catalogs (AC-1). That is a different property: a key
  can be in both files and still be misspelled in Rust.

### 3.2 Locale choice

```rust
pub fn pick_locale(languages: &[impl AsRef<str>]) -> Locale {
    let first = languages.first().map(|l| l.as_ref().to_ascii_lowercase()).unwrap_or_default();
    if first == "pt" || first.starts_with("pt-") { Locale::PtBr } else { Locale::En }
}
```

- **Same rule as `pickLocale`** in `src/lib/i18n.ts`, including its table of test
  cases: `pt-BR`, `pt-PT`, `pt` and `PT-br` give pt-BR, while `en-US` before
  `pt-BR`, `fr`, `ptx` and an empty list give English.
- **Input.** `NSLocale::preferredLanguages()` (objc2-foundation 0.3.2, features
  `NSLocale`, `NSArray` and `NSString`, verified in
  `src/generated/NSLocale.rs:361-364`). An experiment on this Mac (§6, evidence)
  printed `["en-US"]`. Run with `-AppleLanguages '(pt-BR, en-US)'`, it printed
  `["pt-BR", "en-US"]`, and with `'(pt-PT)'` it printed `["pt-PT"]`. The
  per-process argument works, so the ACs use it instead of changing the system
  language. The WebView's `navigator.languages` **also** follows that argument
  (scratchpad WKWebView experiment, §6), so it cannot by itself prove that the
  panel uses Rust's choice. The debug override below exists for that.
- **Debug-only override.** In debug builds (`cfg(debug_assertions)`),
  `BREATHBAR_LOCALE=pt-BR|en` (read once in `setup`) replaces the system list as
  the input to `pick_locale`, and logs `info!("i18n: locale forced by
  BREATHBAR_LOCALE")`. Any other value logs `warn!` and is ignored. Release builds
  ignore the variable. It lets AC-4 make Rust and the WebView disagree. FR-61's
  user-facing override still comes with SPEC-0013.
- **When.** Once, in `setup`, before anything is managed (§3.7, setup order). The
  result goes into managed state `I18n { locale }` and into `TrayState` (§3.7).
  Changing the system language needs a relaunch, as in most Mac apps.
- **Log.** `info!("i18n: locale {locale:?}")`. The raw language list is logged at
  `debug!` only. The `get_locale` command logs `debug!("ipc: get_locale ->
  {locale:?}")`.

### 3.3 Number and byte formatting

`src-tauri/src/i18n/format.rs`. It is all pure **integer** maths, so results are
exact and boundaries are testable. The decimal separator is `,` for pt-BR and `.`
for English. No value can reach 4 digits, so there is never a thousands separator.
The number and the unit are separated by a normal space.

| Function | Use | Rule |
| --- | --- | --- |
| `format_disk(bytes, locale)` | free/available disk | **Decimal** units, like Finder (1 GB = 10⁹ B). **Rounded down**: never overstate free space, and a value shown as "25 GB" is really ≥ 25 GB, so the number never contradicts the level. ≥ 1 TB → `1,2 TB` (1 decimal); 10 GB–< 1 TB → `38 GB`; 1–< 10 GB → `6,4 GB`; < 1 GB → `850 MB`. |
| `format_memory(bytes, locale)` | per-app memory | **Binary** units labelled GB/MB, like Activity Monitor (1 GB = 2³⁰ B). Rounded to the nearest value. ≥ 1000 MiB → `6,1 GB` (1 decimal); otherwise `350 MB`. A value that rounds up to 1000 MB switches to GB. |
| `format_percent(pct: f32)` | CPU | Rounded, clamped to 0–100, `12%` in both locales. NaN → `0%`. |

**Why memory is binary.** UX spec §3.3 and §6 say "decimal GB" for memory.
Activity Monitor, however, shows memory in binary units: this Mac's
`hw.memsize` is 17 179 869 184 (16 GiB) and macOS calls it "16 GB". Decimal GB
would make every app's memory look 7.4% larger than in Activity Monitor. That uses
up most of the ± 10% NFR-3 tolerance, and the owner would see two different numbers
for the same app. **Decision (recorded in §9):** memory in binary units like
Activity Monitor (2³⁰ B shown as "GB"), disk in decimal units like Finder. This
spec's PR changes UX spec §2, §3.3 and §6 to say so, and adds an owner-checklist
item "confirm memory shown in Activity Monitor units". If the owner later prefers
decimal everywhere, it is one constant in `format_memory` (§6).

**Panel numbers (follow-up for M3).** Formatting exists only in Rust in M1. UX
spec §6 currently tells the panel to use `Intl.NumberFormat` with base-10 bytes,
which would show 6,5 GB in the panel where the tooltip shows 6,1 GB. Before the
panel shows any byte value (SPEC-0010/0011, M3), one of these must be chosen: the
M3 DTO carries Rust-formatted strings, or a TS port of `format.rs` shares AC-6's
vectors. Listed under "Docs to update" so the UX spec does not keep the
contradiction.

### 3.4 Shared contract used here (from SPEC-0004 and SPEC-0005)

The fields below are read and nothing else. They are the shared M1 contract.

```rust
// SPEC-0004
sample.memory.pressure: PressureLevel        // Normal | Warn | Critical
sample.cpu.total_pct: f32                     // 0..100 of the whole Mac
sample.thermal: ThermalState                  // Nominal | Fair | Serious | Critical
sample.disk: Option<DiskSample>               // available, real_free (bytes)
app_state.latest: Option<Sample>, app_state.processes: Option<ProcessSnapshot>
trait Publisher { fn publish(&mut self, state: &AppState) -> bool; }   // §3.7
// SPEC-0005
snapshot.apps: Vec<AppUsage>                  // sorted by memory_bytes, descending
app.name: String, app.memory_bytes: u64
```

- **Swap is not read.** `MemorySample` has `swapouts_per_sec` (bytes per second,
  `0.0` on the first tick and after wake) and `swapouts_total` (bytes since boot),
  both settled in SPEC-0004. The health model's swap rule is a 120 s window
  ("> 200 MB swapped out over the last 120 s"), and applying it to one 5 s or 2 s
  interval would turn every swap burst into a false Critical. The window belongs to
  the M2 engine (SPEC-0007, using `swapouts_total`), so the M1 provisional level
  ignores swap entirely.
- **What `render` receives.** An **unlocked clone** of `AppState`: SPEC-0004's
  worker clones the state, releases the lock, then publishes the clone. No
  `AppState` lock is ever held during `render`.
- **Freshness.** Within one tick, SPEC-0004 runs `Fast` (memory, CPU) before
  `Processes`, so a tick that refreshed both publishes them together. The process
  snapshot is often older than the `Sample` (30 s cadence vs 5 s), which is fine
  for naming the top app. At `Start` the first published state has a `Sample` but
  no `ProcessSnapshot` yet (SPEC-0005 primes first and schedules its first job at
  least 250 ms later), so the tooltip uses the no-app wording until it arrives.

### 3.5 Levels and the provisional rule

`src-tauri/src/health/mod.rs` starts the `health` module with what outlives M1:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Level { Ok, Strained, Critical }      // ordered: Ok < Strained < Critical
pub mod thresholds;
```

`src-tauri/src/health/thresholds.rs` holds the constants used here. Their values
must match the [health model](../product/health-model.md), and SPEC-0007 adds the
rest.

```rust
pub const STORAGE_LOW_AVAILABLE: u64 = 25_000_000_000;       // Low: available < 25 GB
pub const STORAGE_CRITICAL_AVAILABLE: u64 = 10_000_000_000;  // Critical: available < 10 GB
pub const STORAGE_CRITICAL_REAL_FREE: u64 = 5_000_000_000;   // … or real_free < 5 GB
```

No swap or CPU constants yet: the provisional level uses neither (§3.4), and
SPEC-0007 adds them with the windows that need them.

`src-tauri/src/tray/provisional.rs`. **Temporary: SPEC-0007 deletes this file and
the tray reads `HealthReport` instead.**

```rust
/// PROVISIONAL (M1 only). Replaced by the health engine in SPEC-0007.
/// One sample, no time windows, no hysteresis: the icon may flap near a boundary.
/// No swap and no CPU: both rules need windows (M2).
pub enum ReasonKind { MemoryPressure, DiskFull, DiskLow, Hot }

/// Storage on its own: None when `disk` is None or storage is OK.
pub fn provisional_storage(disk: Option<&DiskSample>) -> Option<(Level, ReasonKind)>;
/// Overall level and the winning reason. Calls `provisional_storage`.
pub fn provisional_level(s: &Sample) -> (Level, Option<ReasonKind>);
/// With `forced` = None: true when memory or thermal (the dimensions that need
/// fresh process data) is not OK. With Some(level): level != Ok.
pub fn elevate_processes(s: &Sample, forced: Option<Level>) -> bool;
/// Applies BREATHBAR_FORCE_LEVEL (§3.10) to the real result.
pub fn with_forced(real: (Level, Option<ReasonKind>), forced: Option<Level>) -> (Level, Option<ReasonKind>);
```

| Dimension | Strained | Critical |
| --- | --- | --- |
| Memory | `pressure == Warn` → `MemoryPressure` | `pressure == Critical` → `MemoryPressure` |
| Storage (only when `disk` is `Some`) | `available < 25 GB` → `DiskLow` | `available < 10 GB` or `real_free < 5 GB` → `DiskFull` |
| Thermal | `Serious` → `Hot` | `Critical` → `Hot` |

- **Overall level = the worst.** Ties go by dimension priority from the health
  model's ranking: memory, then storage, then thermal. The returned reason is the
  winner's.
- **Ignored on purpose:** swap (§3.4: its rule is a 120 s window), CPU (its rule
  needs a 2-minute window), thermal `Fair` and Low Power Mode (informational
  only), uptime, and `pressure_pct`. Swap pressure still shows up indirectly,
  because macOS raises `pressure` when it starts swapping hard.
- **Disk badge.** `disk_badge = provisional_storage(disk).is_some()` (the storage
  dimension on its own, whatever the winning reason). `tray_view` calls
  `provisional_storage` for this, so the storage thresholds are evaluated in one
  place only. Without a forced level, storage Low always raises the level to at
  least Strained, so an OK glyph with a badge only appears with
  `BREATHBAR_FORCE_LEVEL=ok` on a disk-low Mac (§3.10). The asset exists, so the
  glyph lookup is total (§3.8).
- **Process elevation (`elevate_processes`).** True when the memory dimension or
  the thermal dimension is not OK, **whatever reason wins** (memory Strained under
  a winning disk Critical still elevates). Storage alone never elevates: the disk
  reasons do not use process data, and on a disk-low Mac (this one, §7) a
  storage-driven 5 s process refresh would run permanently and use about half of
  NFR-1's 1% budget (SPEC-0005 §3.8 measures ≈ 0.46% of a core at 5 s). CPU is part
  of this rule from SPEC-0007 on; the M1 provisional level has no CPU dimension.
  This narrows the overview's "every 5 s while verdict ≠ OK" (Docs to update).
- **Forced level (`with_forced`).** `None` returns `real` unchanged. `Some(Ok)`
  returns `(Ok, None)`. `Some(Strained)` and `Some(Critical)` return that level
  with reason `MemoryPressure`, so the title, tooltip and label follow the memory
  wording with the real top app. `elevate_processes` under a forced level is
  `forced != Ok`, the same as a real memory-caused level (§3.7).

### 3.6 TrayView and the pure function

> Modes C and D, `TrayView.title` as a `Title { text, runs }`, `shown_free`
> and the monospaced-digit font: [SPEC-0017](SPEC-0017-display-modes-c-and-d.md) §3.1–§3.4.

`src-tauri/src/tray/view.rs`:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayMode { A, B }                 // C and D: SPEC-0017

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph { Ok, Strained, Critical }    // asset family; Ok is the template glyph

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayView {
    pub level: Level,
    pub glyph: Glyph,
    pub title: Option<String>,     // None = no title (mode A, or OK in mode B)
    pub tooltip: String,           // ≤ 4 lines joined with '\n'
    pub a11y_label: String,
    pub disk_badge: bool,
}

pub fn tray_view(sample: &Sample, processes: Option<&ProcessSnapshot>,
                 forced: Option<Level>,       // §3.10; None in normal runs
                 mode: DisplayMode, locale: Locale, catalog: &Catalog) -> TrayView;
pub fn starting_view(locale: Locale, catalog: &Catalog) -> TrayView;   // before the first sample
pub fn diff(prev: Option<&TrayView>, next: &TrayView) -> Option<TrayDiff>;
```

`starting_view` uses the OK glyph, no title, and the tooltip and label "Breathbar"
(`app.name`). It is what `tray::create` shows, so the first real view is a normal
diff.

**Title (mode B only, FR-3).**

| Level | Reason | Title (pt-BR / en) |
| --- | --- | --- |
| Ok | — | none |
| Strained / Critical | `DiskLow` / `DiskFull` | `Disco {free}` / `Disk {free}`, with `free = format_disk(shown_free)` (below), e.g. "Disco 14 GB" |
| Strained | any other | `Pesado` / `Under strain` |
| Critical | any other | `Crítico` / `Critical` |

**Shown free space (`shown_free`).** Normally `available` (Finder's number). When
storage is Critical because `real_free < 5 GB` **and** `real_free < available`
(purgeable space or snapshots make Finder's number larger), the title and the
tooltip disk line show `real_free` instead, with wording that says so (tooltip
table below). Otherwise a red "Disco cheio" could sit next to "Disco: 400 GB
livres". The title keeps the `Disco {free}` form with the real-free value
("Disco 3,0 GB"), because "realmente livres" does not fit in 12 characters; the
tooltip explains it.

- At most **12 characters** (UX spec §1). `fit_title` counts `char`s and cuts to
  11 plus `…` when longer. A disk title only appears when storage wins, so
  `shown_free` is < 25 GB: the reachable worst cases are "Under strain" (12),
  "Disco 24 GB" (11), "Disco 9,9 GB" (12) and "Disco 4,9 GB" (12). A test checks
  these reach no cut, and also feeds `fit_title` "Disco 999 GB" and
  "Disco 9,9 TB" (12, no cut) and a 13-character string (cut), so the limit holds
  even if the threshold changes.
- **No tabular digits in M1** (a recorded deviation from UX spec §1, "tabular
  numbers; stable width"). tray-icon's `set_title` sets a plain string, so tabular
  digits need an attributed title through `ns_status_item()` that `set_title`
  would then overwrite. In mode B the only number is the disk title, which changes
  at the disk-free cadence (60 s) and only while storage wins, so the jitter is
  rare. Tabular digits come with mode C (SPEC-0017), where the number changes on
  every tick. UX spec §1 gets that note (Docs to update).

**Tooltip (FR-5, UX spec §2).** The lines are joined with `\n`.

| Line | Not OK | OK |
| --- | --- | --- |
| 1 | `Breathbar — {verdict}` | `Breathbar — Tudo certo` |
| 2 | reason line (below) | `Memória ok · Processador {cpu}` (`format_percent`) |
| 3 | `Disco: {free} livres` / `Disk: {free} free`; with the real-free case above, `Disco: {free} realmente livres` / `Disk: only {free} actually free`. Omitted when `disk` is `None` | same (the real-free case cannot be OK) |
| 4 | `Clique para ver detalhes` | — (as in the UX example: 3 lines) |

`free = format_disk(shown_free)`. Example for `available = 400 GB`,
`real_free = 3 GB`: title "Disco 3,0 GB", tooltip "Breathbar — Crítico\nDisco
cheio\nDisco: 3,0 GB realmente livres\nClique para ver detalhes".

Reason line:

| Reason | pt-BR | en |
| --- | --- | --- |
| `MemoryPressure`, top app known | `Pouca memória: {app} usa {size}` | `Low memory: {app} uses {size}` |
| same, no snapshot or no apps | `Pouca memória` | `Low memory` |
| `Swapping` Strained, with and without a top app (added by SPEC-0029) | `Usando o disco como memória: {app} usa {size}` / `Usando o disco como memória` | `Using the disk as memory: {app} uses {size}` / `Using the disk as memory` |
| `DiskLow` | `Disco quase cheio` | `Disk almost full` |
| `DiskFull` | `Disco cheio` | `Disk full` |
| `Hot` | `O Mac está quente e reduziu a velocidade` | `Your Mac is hot and slowed down` |

- **Top app** = `processes.apps[0]` (already sorted by memory). `size =
  format_memory(memory_bytes)`. The name is cut to 32 characters plus `…`.
  Breathbar itself can be the top app (UX §3.3: honesty over vanity). The top
  row can also be a terminal/IDE child with its own row (SPEC-0005 §3.5, e.g.
  "node"); the tooltip shows its `name` as it is.
- The UX example says "o Chrome usa". The article is dropped, because the gender of
  an arbitrary app name is unknown ("o Chrome", "a Música"). UX spec §2 is updated
  in the same PR.
- No forecast suffix on the storage line until SPEC-0008 (now added there: [SPEC-0008 §3.7](SPEC-0008-disk-forecast.md#37-tooltip-and-reason-text)).

**Accessibility label (FR-4, UX spec §1).**
`Breathbar: {verdict}` when OK, and `Breathbar: {verdict} — {reason}` otherwise.
`reason` is a short lower-case form (`pouca memória` / `low memory`,
`disco quase cheio`, `disco cheio`, `Mac quente` / `Mac is hot`), so the label
reads "Breathbar: Under strain — low memory", as in the UX spec.

**Catalog keys added** (both files, CI parity applies):

```text
tray.level.{ok,strained,critical}
tray.title.disk                    "Disco {free}" / "Disk {free}"
tray.tooltip.{heading,okLine,disk,diskRealFree,click}   heading: "Breathbar — {verdict}"
                                   diskRealFree: "Disco: {free} realmente livres" / "Disk: only {free} actually free"
tray.reason.{memory,memoryTopApp,diskLow,diskFull,hot}
tray.short.{memory,diskLow,diskFull,hot}
tray.a11y.{ok,issue}               "Breathbar: {verdict}" / "Breathbar: {verdict} — {reason}"
```

`tray/view.rs` lists them in `const KEYS: &[&str]` for the AC-1 test.

### 3.7 Rendering, dedupe and threads

> **Changed by [SPEC-0013](SPEC-0013-settings-window.md) §3.4:** `mode` and
> `locale` moved into `TrayInner { mode, locale, epoch, last }` (one mutex, in
> `tray/state.rs`); `render` builds the view and the diff under that lock, each
> posted diff carries its `epoch`, and `apply` drops a diff from an older epoch
> (`debug!("tray: stale diff dropped")`). `tray::set_prefs` starts a new epoch
> and redraws at once.

`src-tauri/src/tray/mod.rs` keeps everything from SPEC-0002 (create, clicks,
highlight fix, `icon_frame`) and adds:

```rust
pub struct TrayState {                         // managed, has its own Mutex
    mode: DisplayMode,                         // §3.10
    locale: Locale,
    forced: Option<Level>,                     // BREATHBAR_FORCE_LEVEL, §3.10
    last: Mutex<Option<TrayView>>,             // last view handed to the main thread
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderOutcome {
    pub level: Level,                          // the level rendered (forced or real)
    pub elevate_processes: bool,               // §3.5: memory/thermal not OK, never storage alone
}

/// Called by the sampler after every tick (SPEC-0004 publisher) with an UNLOCKED
/// clone of AppState. Never blocks.
pub fn render(app: &AppHandle, state: &AppState) -> RenderOutcome {
    let Some(tray) = app.try_state::<TrayState>() else {
        error!("tray: render before TrayState is managed");     // setup-order bug
        return RenderOutcome { level: Level::Ok, elevate_processes: false };
    };
    let (next, elevate) = match &state.latest {
        Some(s) => (tray_view(s, state.processes.as_ref(), tray.forced, tray.mode,
                              tray.locale, Catalog::embedded()),
                    elevate_processes(s, tray.forced)),
        None => (starting_view(tray.locale, Catalog::embedded()), false),
    };
    let outcome = RenderOutcome { level: next.level, elevate_processes: elevate };
    let diff = { lock tray.last → d = diff(last, &next); if d.is_some() { last = next }; unlock; d };
    if let Some(d) = diff {
        if level changed { info!("tray: level {old:?} → {new:?} ({reason:?})") }   // no user data
        app.run_on_main_thread(move || apply(&app, d))   // Err → error!, reset `last` to None
    }
    outcome
}

/// SPEC-0004's Publisher. Replaces LogPublisher. Logs no sample line: the
/// `sampler: sample …` debug line comes from the sampler worker (SPEC-0004 §3.7).
pub struct TrayPublisher { app: AppHandle }
impl Publisher for TrayPublisher {
    fn publish(&mut self, state: &AppState) -> bool {
        let outcome = render(&self.app, state);
        // on change only: info!("tray: process elevation on|off")
        outcome.elevate_processes
    }
}
```

- **Publisher contract.** `Publisher::publish` returns
  `render(...).elevate_processes`, which feeds SPEC-0004's
  `sched.set_elevated()` (closed-panel process refresh 30 s → 5 s). It is **not**
  `level != Ok`: on a disk-low Mac that would keep the 5 s process refresh on
  forever (§3.5). `RenderOutcome::level` is returned for logs and tests;
  SPEC-0007 keeps the same struct and fills it from `HealthReport`.
- **Sample log line.** `TrayPublisher` does not log samples. SPEC-0004's worker
  logs `sampler: sample …` at `debug` after building each `Sample`, whatever the
  publisher, so swapping `LogPublisher` for `TrayPublisher` keeps that line.
- **Setup order** (`lib.rs` `setup()`, binding for SPEC-0004 and SPEC-0005 too):
  1. pick the locale (§3.2) and read `BREATHBAR_TRAY_MODE` and
     `BREATHBAR_FORCE_LEVEL` (§3.10);
  2. `manage(I18n { locale })`;
  3. `manage(SharedAppState::default())` (SPEC-0004);
  4. `manage(TrayState { .. })`;
  5. `panel::init`;
  6. `tray::create`, which shows `starting_view`;
  7. `sampler::spawn(app.handle(), TrayPublisher { app: app.handle().clone() })?`,
     **last**, so everything the sampler and `render` touch already exists.
     SPEC-0004's `spawn(app: &AppHandle, publisher: impl Publisher + Send +
     'static) -> std::io::Result<()>` manages the `SamplerHandle` itself; `setup`
     propagates its error with `?`.

  `render` still uses `try_state` and returns early with an `error!` instead of
  panicking, in case the order is broken later.

- **Dedupe per property.** `TrayDiff` has one `Option` per property: icon (glyph +
  badge), title, tooltip and label. `apply` touches only those, in this order:
  icon, title, tooltip, label. The label goes last because AppKit may derive a
  button's label from its title, so it is set again whenever the title or the
  label changed. With a steady state and the panel closed, nothing but the OK
  tooltip's CPU % changes. That is one `setToolTip:` every 5 s and no image
  re-encode.
- **Main thread, without blocking.** Every `TrayIcon` setter in tauri 2.13.1 goes
  through `run_on_main_thread_blocking` (`src/tray/mod.rs:563-575`). Called from the
  sampler, that would make the sampler wait for AppKit on every change, and a
  busy or stalled main thread (a modal, a slow panel resize) would delay the next
  tick. The sampler must never wait for AppKit. So `render` only **posts** `apply` with the non-blocking
  `AppHandle::run_on_main_thread`. Inside `apply` the setters run inline:
  tauri-runtime-wry's `send_user_message` runs the task directly when it is
  already on the main thread (`src/lib.rs:243-252`, tauri-runtime-wry 2.14.0). The
  sampler never waits for AppKit (NFR-2).
- **Setters used** (tauri 2.13.1 `TrayIcon`):
  - `set_icon_templated(Some(img))` for `Glyph::Ok` (tray-icon 0.27
    `set_icon_inner(icon, true)` sets `isTemplate = YES`);
  - `set_icon(Some(img))` for the coloured glyphs (`isTemplate = NO`, drawn as is).
    The deprecated `set_icon_with_as_template` is not used;
  - `set_title(Option<&str>)`, where `None` sets an empty title so the item shrinks
    back;
  - `set_tooltip(Some(&str))`. AppKit's `toolTip` renders `\n` as line breaks;
  - the label goes through the existing `set_accessibility_label`, changed to take
    a `String`. `with_inner_tray_icon` also runs inline on the main thread.
- **Failure.** Any setter error is logged with `error!`, and `last` is reset to
  `None`, so the next tick applies the whole view again. Nothing is retried in a
  loop.
- **Locks.** `render` holds no `AppState` lock (it receives the clone, §3.4). The
  only lock it takes is `TrayState.last`, briefly, and never while calling AppKit
  or posting to the main thread. `apply` takes `TrayState.last` only on failure.
  No other lock is taken while `TrayState.last` is held, so there is no lock
  order to keep.
- **Logging.** `debug!("tray: apply {fields}")` for each apply, listing only the
  changed fields. The tooltip text contains app names, so it is logged at `debug!`
  only (SPEC-0001 §3.6). The ACs count these lines.
- **Sleep.** The sampler pauses (SPEC-0004), so the tray keeps its last view. The
  first tick after wake updates it.

### 3.8 Glyph set (FR-2)

Sources live in `src-tauri/icons/source/tray/`, one SVG per asset with a 44×44
viewBox. Each is rendered with
`bun tauri icon <svg> --png 44 -o <tmpdir>` and the resulting `44x44.png` is
renamed into `src-tauri/icons/tray/`. This was checked on this Mac with a coloured
SVG: the output is "44 x 44, 8-bit/color RGBA", which `include_image!` accepts
(SPEC-0002 §3.2: no optimiser may reduce the colour type).

| Asset | Template? | Shape (readable without colour, NFR-5) | Colour |
| --- | --- | --- | --- |
| `tray-template.png` (exists) | yes | ring with a breath wave | system tint |
| `tray-template-disk.png` | yes | same, plus disk badge | system tint |
| `tray-strained.png` | no | ring, **lower half filled** (UX: "half-filled mark") | amber `#C26A00` |
| `tray-strained-disk.png` | no | same, plus disk badge | amber |
| `tray-critical.png` | no | **filled disc with an exclamation mark cut out** (transparent) | red `#E5484D` |
| `tray-critical-disk.png` | no | same, plus disk badge | red |

- **Disk badge.** A small drive shape (a rounded rectangle about 16×12 px with a
  dot) in the bottom-right corner, in the glyph's colour. A 2 px transparent gap
  cuts into the glyph around it, so it stays separate from the glyph on any bar.
- **Colours.** These are non-template images, so they cannot follow the menu bar
  appearance. Each colour was picked for at least **3:1** non-text contrast (WCAG
  1.4.11) against both a light bar (`#ECECEC`) and a dark bar (`#333333`). Values
  computed with the WCAG formula: amber 3.32 / 3.22, red 3.31 / 3.23. The brighter
  system orange `#FF9F0A` is only 1.74:1 on a light bar. A unit test recomputes
  these values from constants in `glyph.rs` and checks that the SVGs use only those
  colours (AC-9). Tinted and Liquid Glass bars depend on the wallpaper and are an
  owner check.
- **Shapes, not colour only.** A unit test decodes the three level glyphs
  (`Image::rgba()`) and checks that their alpha masks differ pairwise in at least
  40 pixels with alpha > 128 (AC-9). So the difference is in the shape, not only
  the colour.
- **Lookup.** `glyph::image(glyph, disk_badge) -> (Image<'static>, bool /* template */)`
  is a total `match` over the six `include_image!` constants. It is called inside
  `apply`, so only the small `Glyph` and `bool` cross threads.
- **Final (2026-12-22).** These glyphs were placeholders while question Q2 was
  open; [SPEC-0027](SPEC-0027-app-icon.md) keeps them and builds the app icon on
  them.

### 3.9 `get_locale` and the panel

> **Replaced by [SPEC-0013](SPEC-0013-settings-window.md) §3.4/§3.9:**
> `get_locale` and `src/lib/locale.ts` are gone; the effective locale (language
> setting or the launch locale) comes in `get_settings`'s `SettingsView`, and
> `I18n` holds it in a `RwLock` (`current()` / `set_current`).

```rust
#[tauri::command]
pub fn get_locale(i18n: tauri::State<'_, I18n>) -> Locale   // serialises as "pt-BR" | "en"
```

- `build.rs`: add `"get_locale"` to the app manifest. `capabilities/main.json`: add
  `allow-get-locale` (tauri-utils 2.11.1, the version in `Cargo.lock`, derives
  `allow-{slugified_command}` in `src/acl/build.rs:314`).
- **Frontend.** New `src/lib/locale.ts`:

  ```ts
  export async function loadLocale(fallback: readonly string[] = navigator.languages): Promise<Locale>
  ```

  It calls `invoke("get_locale")` and checks that the result is `"pt-BR"` or
  `"en"`. On a rejection or any other value it logs `console.error` and returns
  `pickLocale(fallback)`. That is a documented degradation (dev in a browser, broken
  IPC), never a silent one.
- **StrictMode-safe by construction.** `main.tsx` awaits `loadLocale()` **before**
  `createRoot(...).render(<StrictMode><PanelApp locale={locale} /></StrictMode>)`.
  No effect fetches the locale, so StrictMode's double effects cannot call it
  twice, and the text never flashes in the wrong language. The panel window starts
  hidden, so the one IPC round trip is invisible.
- `PanelApp`'s `languages` prop becomes `locale: Locale`. Tests pass the locale
  directly. `pickLocale` stays: it is the fallback and the reference for the Rust
  rule.
- **Panel content in M1:** unchanged (heading, placeholder line, Quit). Only the
  source of the language changes.
- The [overview](../architecture/overview.md#ipc) command table gets `get_locale`.

### 3.10 Display mode before settings exist

> **Replaced by [SPEC-0013](SPEC-0013-settings-window.md) §3.1/§3.4:** the
> display mode is a setting (`DisplayMode` is `Default` = A and serialises as
> `"a"` / `"b"`); `tray::DEFAULT_MODE`, `parse_mode` and `BREATHBAR_TRAY_MODE`
> are removed. `BREATHBAR_FORCE_LEVEL` and `BREATHBAR_GLYPH_PREVIEW` stay.

- `tray::DEFAULT_MODE: DisplayMode = DisplayMode::A` (FR-3: A is the default).
- **Testing override.** `BREATHBAR_TRAY_MODE=B` (case-insensitive), read once in
  `setup`. Any other value logs `warn!` and uses A. It works in release builds too,
  so the owner can try mode B on a normal build with
  `open --env BREATHBAR_TRAY_MODE=B Breathbar.app` (`open --env` exists on this
  Mac's `open`). SPEC-0013 replaces the variable with the setting.
- **Forced level (all builds).** `BREATHBAR_FORCE_LEVEL=ok|strained|critical`
  (case-insensitive), read once in `setup` and stored in `TrayState.forced`. A
  valid value logs `info!("tray: level forced to {level:?} by
  BREATHBAR_FORCE_LEVEL")`; any other value logs `warn!` and is ignored. It works
  in release builds, so the owner and the agent can check each level without
  stressing the Mac, and SPEC-0005 can force the 5 s process cadence. It goes
  through `with_forced` (§3.5), so it feeds the same `RenderOutcome`:
  - level = the forced level; reason = `MemoryPressure` for `strained` and
    `critical` (title "Pesado" / "Crítico", memory tooltip line with the real top
    app), none for `ok`;
  - `elevate_processes = forced != Ok`, as for a real memory-caused level;
  - `disk_badge` still comes from the real storage (`provisional_storage`), and
    the tooltip disk line shows the real numbers. On a disk-low Mac, `=ok`
    therefore shows `tray-template-disk.png`.
- **Glyph preview (debug builds only, `cfg(debug_assertions)`).**
  `BREATHBAR_GLYPH_PREVIEW=ok|ok-disk|strained|strained-disk|critical|critical-disk`
  replaces only the **image** passed to `apply` (glyph and badge). Level, title,
  tooltip, label and `RenderOutcome` are untouched. It exists so all six assets can
  be checked on light, dark and tinted bars whatever the disk state (AC-13, AC-17).
  It replaces the earlier `BREATHBAR_TRAY_PREVIEW`, which mixed level and glyph.

### 3.11 Files

| File | Approx. lines | Content |
| --- | --- | --- |
| `src-tauri/src/i18n/mod.rs` | < 220 | `Locale`, `pick_locale`, `Catalog`, `interpolate`, `system_languages()` (macOS, objc2) |
| `src-tauri/src/i18n/format.rs` | < 300 | `format_disk`, `format_memory`, `format_percent` and their table tests |
| `src-tauri/src/i18n/tests.rs` | < 200 | catalog, lookup, placeholder and `pick_locale` tests |
| `src-tauri/src/health/mod.rs` | < 30 | `Level`, `pub mod thresholds` |
| `src-tauri/src/health/thresholds.rs` | < 40 | the three storage constants from §3.5 |
| `src-tauri/src/tray/mod.rs` | < 300 | SPEC-0002 code + `TrayState`, `RenderOutcome`, `render`, `TrayPublisher`, `apply`, env overrides (§3.10) |
| `src-tauri/src/tray/view.rs` | < 300 | `TrayView`, `DisplayMode`, `Glyph`, `tray_view`, `starting_view`, `fit_title`, `diff`, `KEYS` |
| `src-tauri/src/tray/view_tests.rs` | < 380 | golden strings in both locales, modes, diff |
| `src-tauri/src/tray/provisional.rs` | < 240 | `ReasonKind`, `provisional_storage`, `provisional_level`, `elevate_processes`, `with_forced` and their table tests (**deleted in SPEC-0007**) |
| `src-tauri/src/tray/glyph.rs` | < 160 | six `include_image!` assets, lookup, palette/contrast and alpha-mask tests |
| `src-tauri/src/commands.rs`, `lib.rs`, `build.rs`, `capabilities/main.json` | +10 to +20 each | `get_locale`; `mod i18n; mod health;`; the `setup` order in §3.7 (manage `I18n` and `TrayState`, `sampler::spawn` with `TrayPublisher` last) |
| `src-tauri/Cargo.toml` | +1 line | objc2-foundation features `NSLocale`, `NSArray` (no new crate) |
| `src-tauri/icons/source/tray/*.svg`, `src-tauri/icons/tray/*.png` | — | 5 new SVG + PNG pairs; the existing template SVG moves into `source/tray/` |
| `locales/pt-BR.json`, `locales/en.json` | +25 keys each | §3.6 |
| `src/lib/locale.ts` / `.test.ts` | < 40 / < 80 | `loadLocale` |
| `src/main.tsx`, `src/app/panel-app.tsx` (+ test) | small edits | locale prop |
| Docs | — | see "Docs to update" below |

`tray.rs` becomes `tray/mod.rs`, so the `crate::tray::render` path in the shared
contract stays valid.

**Docs to update** (in this spec's implementation PR; this spec's author edits no
other doc now):
- **UX spec §2**: drop the article ("Chrome usa 6,1 GB"); add the real-free disk
  wording (§3.6).
- **UX spec §3.3 and §6**: memory in binary units like Activity Monitor (2³⁰ B
  shown as "GB"), disk in decimal units like Finder; note that the panel's
  numbers must match the tooltip's (M3 follow-up, §3.3).
- **Vision principle 4 (Human units)**: disk in decimal GB like Finder, memory in
  Activity Monitor units (binary, shown as GB), so it agrees with the UX spec (D6).
- **UX spec §1**: "tabular numbers" applies from mode C (SPEC-0017); mode B in M1
  uses plain digits (§3.6).
- **Overview "Sampling schedule"**: the process row becomes "every 30 s, or every
  5 s while `elevate_processes`" (memory, CPU or thermal not OK, never storage
  alone; same edit as SPEC-0004's docs list). **Overview
  IPC table**: add `get_locale`.
- **Owner checklist**: "confirm memory shown in Activity Monitor units" (D6);
  placeholder glyphs (Q2); light and tinted menu bars, VoiceOver, tooltip (AC-14,
  AC-17, AC-18); Activity Monitor and Finder comparisons (AC-15, AC-16).
- **Specs README** and **devlog**.

## 4. Acceptance criteria

Unless noted, the agent runs the checks on this Mac (macOS 27, Apple Silicon) with
the **debug** app from `bun tauri build --debug`
(`src-tauri/target/debug/bundle/macos/Breathbar.app`), because release builds log
at Info only and several checks count `debug!` lines. AC-20 is the exception: it
is a release-bundle measurement (SPEC-0004 AC-7). Results go in §7. "**Owner check**" marks what only
the owner can judge. Those go to the [owner checklist](../owner-checklist.md) and
do not block the next spec.

**i18n**
- [x] AC-1: `cargo test` parses both embedded catalogs without error. Every key in
      `tray::view::KEYS` resolves in pt-BR and in English with no missing-key
      fallback. A malformed catalog given to `Catalog::from_json` (invalid JSON, or
      a number leaf) returns `CatalogError`.
- [x] AC-2: `pick_locale` passes the same cases as `src/lib/i18n.test.ts`
      (`pt-BR`, `pt-PT`, `pt`, `PT-br`+`en` → pt-BR; `en-US`+`pt-BR`, `fr`, `ptx`,
      `[]` → en).
- [x] AC-3: A missing key returns the key, and `error!` is logged **once** for
      repeated lookups (test with a capturing logger or a counter seam). A key
      that points at a group counts as missing. `interpolate` passes the TS
      vectors: repeated placeholders, an unknown placeholder kept, and no vars.
- [x] AC-4: Debug app binary.
      - With `-AppleLanguages '(pt-BR, en-US)'` the log shows `i18n: locale PtBr`
        and the panel's button reads "Sair do Breathbar"; with `'(en-US)'` it shows
        `En` and "Quit Breathbar" (screenshot of the open panel).
      - **Disagreement case** (proves the panel uses Rust's choice, because
        `navigator.languages` also follows `-AppleLanguages`):
        `BREATHBAR_LOCALE=pt-BR "$APP" -AppleLanguages '(en-US)'`. The log shows
        `i18n: locale forced by BREATHBAR_LOCALE`, `i18n: locale PtBr` and
        `ipc: get_locale -> PtBr`, and the panel reads "Sair do Breathbar" even
        though the WebView's languages say `en-US`.
- [x] AC-5: Frontend tests: `loadLocale` returns `"pt-BR"` and `"en"` from
      `get_locale`. For a rejected invoke or an unexpected value (`"fr"`, `null`),
      it logs `console.error` and falls back to `pickLocale`. `PanelApp` renders
      both languages from the `locale` prop. `get_locale` is not called from any
      React effect (`grep` in `src/`).
- [x] AC-6: Formatting table tests, both locales:
      - disk: `0` → `0 MB`; `999_999_999` → `999 MB`; `1e9` → `1,0 GB` /
        `1.0 GB`; `9_999_999_999` → `9,9 GB`; `10e9` → `10 GB`;
        `24_999_999_999` → `24 GB`; `999_999_999_999` → `999 GB`;
        `1e12` → `1,0 TB`; `1_299_999_999_999` → `1,2 TB`;
      - memory: `350 × 2²⁰` → `350 MB`; `999.4 × 2²⁰` → `999 MB`;
        `999.6 × 2²⁰` → `1,0 GB`; `6.1 × 2³⁰` → `6,1 GB` / `6.1 GB`;
      - percent: `11.5` → `12%`, `-3` → `0%`, `140` → `100%`, NaN → `0%`.
- [x] AC-7: The parity test in `src/lib/locales.test.ts` passes with the new
      `tray.*` keys and is still the only key-parity check. No Rust test compares
      the two files' key sets (review).

**Level, view and dedupe**
- [x] AC-8: `provisional_level`, `provisional_storage`, `elevate_processes` and
      `with_forced` table tests. Boundary inputs are written from the
      `thresholds::*` constants (± 1), never as literals:
      - pressure `Warn` → Strained, `Critical` → Critical;
      - swap is ignored: `swapouts_per_sec = 1e9` with everything else normal →
        Ok;
      - available exactly `STORAGE_LOW_AVAILABLE` → Ok, 1 byte less → Strained
        (`DiskLow`); exactly `STORAGE_CRITICAL_AVAILABLE` → Strained, 1 byte less
        → Critical (`DiskFull`); `real_free` exactly
        `STORAGE_CRITICAL_REAL_FREE` → not Critical, 1 byte less → Critical;
      - `disk: None` → storage ignored and `provisional_storage` is `None`;
      - thermal `Fair` → Ok, `Serious` → Strained (`Hot`), `Critical` → Critical;
      - ties: memory Critical with disk Critical → `MemoryPressure`; disk Low with
        thermal Serious → `DiskLow`;
      - `disk_badge` is set for Low and Critical storage even when memory wins;
      - **publisher outcome** for each reason: memory Strained or Critical → true;
        thermal Serious or Critical → true; disk Low or Critical alone → **false**;
        disk Critical winning with memory Warn → true; all OK → false;
      - `with_forced`: `None` → unchanged; `Some(Ok)` on a memory-Critical sample
        → `(Ok, None)` and elevation false; `Some(Strained)` and `Some(Critical)`
        on an all-OK sample → that level, `MemoryPressure`, elevation true; the
        disk badge still follows the real storage.
- [x] AC-9: Glyph tests: the six PNGs are 44×44 RGBA (`file` reports "8-bit/color
      RGBA"). The three level glyphs' alpha masks differ pairwise in ≥ 40 pixels.
      The SVGs use only the palette colours. Amber and red each have ≥ 3:1 contrast
      against `#ECECEC` and `#333333`.
- [x] AC-10: Golden-string tests for `tray_view` in both locales. Inputs as in UX
      spec §2 (Chrome at 6.1 GiB, 38 GB free, pressure Warn) give exactly:
      - `Breathbar — Pesado\nPouca memória: Google Chrome usa 6,1 GB\nDisco: 38 GB livres\nClique para ver detalhes`;
      - the OK case gives `Breathbar — Tudo certo\nMemória ok · Processador 12%\nDisco: 210 GB livres`;
      - label: `Breathbar: Pesado — pouca memória` and `Breathbar: Under strain — low memory`;
      - mode A has no title; mode B gives `Pesado`, `Crítico` and `Disco 14 GB`
        (disk reason), and no title when OK;
      - **real-free case** (`available = 400 GB`, `real_free = 3 GB`): Critical,
        `DiskFull`, title `Disco 3,0 GB` / `Disk 3.0 GB`, tooltip
        `Breathbar — Crítico\nDisco cheio\nDisco: 3,0 GB realmente livres\nClique para ver detalhes`
        (en: `Disk: only 3.0 GB actually free`); with `available = 4 GB`,
        `real_free = 4.5 GB` the normal `livres` wording and `available` are used;
      - every tooltip has ≤ 4 lines; the worst-case titles of §3.6 ("Under
        strain", "Disco 24 GB", "Disco 9,9 GB", "Disco 4,9 GB") have ≤ 12
        characters and no `…`; `fit_title` keeps "Disco 999 GB" and
        "Disco 9,9 TB" and cuts a 13-character string; a 40-character app name is
        cut to 32 plus `…`;
      - `processes: None` gives `Pouca memória` with no app;
      - `disk: None` drops the disk line;
      - `forced = Some(Critical)` on an all-OK sample gives `Crítico` (mode B) and
        the memory reason line.
- [x] AC-11: `diff` tests: identical views → `None`; only the tooltip changed →
      only the tooltip is set; a title change also re-sends the label; `None` as
      previous → every field.
- [x] AC-12: Dedupe on the real app (debug build, which logs `debug!`). With the
      panel closed and the state steady for 5 minutes, the debug log shows **no**
      `apply` with `icon`, `title` or `label` after the first one, and at most one
      `tooltip` apply per sampler tick (count with `grep` on the log file in
      `~/Library/Logs/io.github.guilhermeeng99.breathbar/`). A level change
      (AC-13) shows exactly one `icon` apply.
- [ ] AC-13: State changes on the real app (debug build). First record the disk
      state with the §7 `osascript` and `df` commands; the badge is expected iff
      storage is not OK under §3.5.
      - this Mac currently has ~14 GB available, so the app starts in **Strained**
        with the disk badge (`DiskLow`), and the screenshot of the menu bar shows
        the amber glyph with the badge;
      - with `BREATHBAR_TRAY_MODE=B` the title reads `Disk 14 GB` (en);
      - with `BREATHBAR_FORCE_LEVEL=critical` the log shows `tray: level forced to
        Critical`, the red exclamation glyph shows (with the badge iff storage is
        not OK) and, in mode B, the title is `Critical`;
      - with `BREATHBAR_FORCE_LEVEL=ok` the template glyph shows (the
        template-disk glyph on a disk-low Mac);
      - with `BREATHBAR_GLYPH_PREVIEW=<each of the six values>` the matching asset
        shows, whatever the disk state.
      If the disk is above 25 GB when this is run, `BREATHBAR_FORCE_LEVEL=strained`
      covers the Strained case instead.
- [ ] AC-14: Tooltip on the real app: hovering the icon shows the lines from the
      latest `tray: apply` debug line, in pt-BR and in English (launched as in
      AC-4). The agent checks by screenshot when the pointer can be driven, and
      otherwise this is an **Owner check**.

**Accuracy (NFR-3, the tray's share)**
- [ ] AC-15: The disk number in the tooltip equals `format_disk` of the important
      usage value read at the same time with
      `osascript -l JavaScript -e 'ObjC.import("Foundation"); …NSURLVolumeAvailableCapacityForImportantUsageKey…'`
      (exact command in §7), within 1 GB for writes in between.
      **Owner check:** the same number against Finder (select Macintosh HD → Get
      Info → Available), with the 2-decimal Finder value rounded down.
- [ ] AC-16: **Owner check:** with an app using a lot of memory and the level not
      OK (or `BREATHBAR_FORCE_LEVEL=strained`), the tooltip's
      "{app} usa {size}" matches Activity Monitor's Memory column for that app
      (sum of its processes) within ± 10%. Both are binary units (§3.3).

**Appearance and accessibility**
- [ ] AC-17: All six assets (the six `BREATHBAR_GLYPH_PREVIEW` values, debug
      build) on a **dark** menu bar: agent
      screenshot. On a **light** menu bar and on a **tinted / Liquid Glass**
      (transparent) bar: **Owner check**. Each glyph must be recognisable, and the
      three levels must be told apart by shape alone (squint test, or a greyscale
      screenshot).
- [ ] AC-18: VoiceOver on the status item reads the label from AC-10 for the
      current level, in the launch language. **Owner check.** If the agent's
      terminal already has Accessibility permission, the agent may read the
      `AXDescription` of the menu bar item through System Events instead. It must
      not trigger a TCC prompt to get it.

**Energy, threads, hygiene**
- [x] AC-19: `render` never calls a blocking `TrayIcon` setter or
      `with_inner_tray_icon` off the main thread. Review: every AppKit call sits
      inside the closure given to `run_on_main_thread`.
- [x] AC-20: The M1 exit measurement, shared with SPEC-0004 and recorded once:
      run `scripts/measure-idle.sh` (SPEC-0004 AC-7) **unchanged**, with the
      sampler and the tray running. Its procedure and pass marks are SPEC-0004
      AC-7's (release bundle launched with `open -n`, responsibility self-check,
      Breathbar plus its WebKit pids, CPU sum < 1%, footprint < 150 MB); nothing
      is repeated or changed here. On this disk-low Mac the
      run covers the storage-only Strained state, so process elevation is off (30 s
      cadence) per §3.5; §7 records the disk state and the
      `tray: process elevation` log lines next to the raw numbers.
- [x] AC-21: Thresholds appear only in `health::thresholds`:
      `grep -rnE '(^|[^0-9_])(25|10|5)_000_000_000($|[^0-9_])' src-tauri/src`
      matches only that file. Golden inputs elsewhere are written in another form
      (e.g. `210 * GB`, or from the constants ± 1, AC-8).
- [x] AC-22: CI is green (`cargo fmt --check`, `clippy -D warnings`,
      `cargo test`, `bun run typecheck`, `bun run test`, `bun run build`, app
      build). Every touched source file is < 400 lines (`wc -l`). `cargo tree -d`
      still shows one copy of `objc2`, `objc2-foundation`, `objc2-app-kit` and
      `tray-icon`.
- [x] AC-23: Process elevation on the real app (debug build, panel closed, 3
      minutes each, `grep` on the log file):
      - no override, this disk-low Mac: the log shows `tray: process elevation
        off` (or no `on` line);
      - `BREATHBAR_FORCE_LEVEL=strained`: `tray: process elevation on`.

      The resulting process cadence (5 s vs 30 s) is checked once, by SPEC-0004
      AC-6's `BREATHBAR_FORCE_LEVEL` sub-check, with its tolerances and the
      millisecond log timestamps of SPEC-0004 §3.13. If SPEC-0004 landed first,
      that sub-check is run as part of this spec's verification and recorded
      under both.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1, AC-2, AC-3 | `cargo test` in `i18n/tests.rs` | yes |
| AC-5 | `src/lib/locale.test.ts`, `panel-app.test.tsx` | yes |
| AC-6 | `cargo test` in `i18n/format.rs` | yes |
| AC-7 | `locales.test.ts` in CI + review | yes / review |
| AC-8 | `cargo test` in `tray/provisional.rs` | yes |
| AC-9 | `cargo test` in `tray/glyph.rs` + `file icons/tray/*.png` | yes |
| AC-10, AC-11 | `cargo test` in `tray/view_tests.rs` | yes |
| AC-4, AC-12, AC-13, AC-15, AC-20, AC-23 | agent manual run (debug build; AC-20 is `scripts/measure-idle.sh` on the release bundle): launch flags, env overrides, log `grep`, screenshots, `osascript` | no (scripted commands in §7) |
| AC-14, AC-17, AC-18 | agent screenshot where possible, otherwise **Owner check** | no |
| AC-16 | **Owner check** against Activity Monitor | no |
| AC-19, AC-21, AC-22 | review, `grep`, CI, `wc -l`, `cargo tree -d` | partly |

## 6. Risks and open questions

- **Evidence for the APIs cited** (checked 2026-12-20 against the crate sources in
  `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f`, i.e. the versions in
  `Cargo.lock`):
  - **tauri 2.13.1 `TrayIcon`:** `set_icon`, `set_icon_templated`, `set_title`,
    `set_tooltip` and `with_inner_tray_icon` all go through
    `run_on_main_thread_blocking` (`src/tray/mod.rs:563-575, 622-723, 847-853`).
    `set_icon_as_template` and `set_icon_with_as_template` are deprecated since
    2.13.0.
  - **Inline on the main thread:** tauri-runtime-wry 2.14.0's
    `send_user_message` (`src/lib.rs:243-252`) runs the task inline when it is
    called on the main thread.
  - **tray-icon 0.27.0 macOS:** `set_icon_inner(icon, is_template)` calls
    `setTemplate` on a new `NSImage` each time. The image is capped at 22 pt
    (`MAX_ICON_HEIGHT`). `set_title(None)` sets an empty string. `set_tooltip`
    calls `setToolTip:` on the button.
  - **objc2-foundation 0.3.2:** `NSLocale::preferredLanguages()` needs features
    `NSArray` and `NSString`, besides `NSLocale`. An experiment in the scratchpad
    built and ran with exactly `NSLocale`, `NSArray` and `NSString` (no
    `NSEnumerator` needed for `.iter()`).
  - **Image and manifest:** `tauri::image::Image::rgba()` exists
    (`src/image/mod.rs:365`), and tauri-utils 2.11.1 (the version in
    `Cargo.lock`) names app permissions `allow-{slugified_command}`
    (`src/acl/build.rs:314`).
  - **Managed state:** `Manager::try_state` exists next to the panicking `state`
    (tauri 2.13.1 `src/lib.rs:758, 773`); `render` uses `try_state` (§3.7).
  - **WebView languages:** a WKWebView in a Cocoa process (scratchpad experiment)
    printed `navigator: ["en-US"]` with no argument and `["pt-BR"]` with
    `-AppleLanguages '(pt-BR, en-US)'`. So the per-process argument changes both
    Rust's and the WebView's list, which is why AC-4 uses `BREATHBAR_LOCALE`.
  - **Icon CLI:** `tauri icon --png 44 -o dir` writes `44x44.png` as 8-bit RGBA from
    a coloured SVG (run on this Mac).
  - **This Mac:** `hw.memsize` is 17 179 869 184, `hw.pagesize` is 16 384, and the
    preferred languages are `["en-US"]`.
- **No swap signal in M1** (§3.4). Settled: SPEC-0004 gives bytes per second and a
  cumulative `swapouts_total`, but the provisional level reads neither. Heavy
  swapping without a pressure change shows as OK until SPEC-0007's 120 s window.
  Accepted: a one-interval swap rule would flash false Criticals on every burst,
  which is worse.
- **Provisional flapping.** With no windows and no hysteresis, the icon can switch
  every 5 s near a threshold (memory pressure, disk near 25 GB). This is accepted
  for M1 because it is visible and honest. The `info!` level-transition log shows
  how often it happens, and that is input for SPEC-0007's tuning.
- **Process elevation narrower than the overview** (§3.5). Storage alone does not
  elevate the process cadence, unlike the overview's "every 5 s while verdict ≠
  OK". Reason: NFR-1 on a disk-low Mac. The overview and SPEC-0005 §3.8 need the
  matching edit (Docs to update).
- **Memory units diverge from the current UX text** (§3.3). Decided (D6, §9): binary
  memory, decimal disk; the PR updates the UX spec and the owner checklist asks the
  owner to confirm. If the owner prefers decimal units everywhere, the change is
  one constant in `format_memory`, plus a note that Activity Monitor numbers will
  look about 7% larger in Breathbar.
- **Real-free disk wording** (§3.6). When purgeable space makes Finder's number
  large but real free space is < 5 GB, the tooltip shows the real number, which the
  user will not find in Finder. "realmente livres" / "actually free" signals the
  difference; SPEC-0008 or the panel (M3) may explain purgeable space.
- **Colour on tinted and Liquid Glass bars.** One image per level cannot adapt to
  the bar. If AC-17 fails on a transparent bar, the fallback is to give the
  coloured glyphs a 1 px neutral outline. A per-appearance `NSImage` would need
  custom objc2 code outside tray-icon. The result goes in §8.
- **Accessibility label persistence.** It is not verified whether `setTitle:` or
  `setImage:` reset an explicit `accessibilityLabel` on `NSStatusBarButton`.
  `apply` re-sends the label after any title change, which is enough if they do.
  AC-18 checks it on the real item.
- **Tooltip under the tray-icon overlay.** tray-icon adds a `TrayTarget` subview
  over the button and sets the tooltip on the button. If AC-14 shows no tooltip,
  also set it on the overlay view through `ns_status_item()` (one objc2 call) and
  record that in §8.
- **Q6 (native tooltip enough?).** Decided at the M1 exit from AC-14's
  screenshots. The native tooltip appears after a delay and cannot be styled. If
  the owner finds that insufficient, FR-6 moves up.
- **Q2 (glyph design).** The assets are placeholders that follow the rules. The
  owner may redraw them later without any code change: same file names, same
  palette test.
- **Top app vs "macOS (sistema)".** When root processes use most of the memory, the
  tooltip names the biggest *readable* app, which can be small. SPEC-0007 adds the
  system bucket to the reasons, and M1 accepts this.
- **Locale fixed at launch.** A user who switches the system language sees the old
  one until relaunch. SPEC-0013 adds the setting and a `settings:changed` path.

## 7. Verification

Run on 2026-12-20 on this Mac (macOS 27, Apple Silicon, dark appearance,
transparent menu bar), debug bundle from `bun tauri build --debug` launched with
`open -n` (variables with `open -n --env`, languages with
`--args -AppleLanguages`). Log times are UTC.

| AC | Result | Evidence |
| --- | --- | --- |
| AC-1 | Pass | `i18n::tests::embedded_catalogs_parse`, `every_tray_key_resolves_in_both_locales` (21 keys × 2 locales, 0 missing), `malformed_catalogs_are_errors` (invalid JSON, number leaf, non-object) |
| AC-2 | Pass | `pick_locale_matches_the_ts_cases`, the 8 cases of `i18n.test.ts` |
| AC-3 | Pass | `missing_key_returns_the_key_and_logs_once` (counter seam `missing_logged()`: 2 lookups → 1; group key missing; per-locale pairs), `interpolate_ts_vectors`, `interpolate_edge_cases` |
| AC-4 | Pass | `(pt-BR, en-US)`: `i18n: preferred languages ["pt-BR", "en-US"]`, `i18n: locale PtBr`, `ipc: get_locale -> PtBr`; panel (opened by reopening the bundle, FR-66) reads "Sair do Breathbar". `(en-US)`: `i18n: locale En`, `ipc: get_locale -> En`, panel reads "Quit Breathbar". Disagreement case (`--env BREATHBAR_LOCALE=pt-BR`, `-AppleLanguages "(en-US)"`): `preferred languages ["en-US"]`, `i18n: locale forced by BREATHBAR_LOCALE`, `i18n: locale PtBr`, `ipc: get_locale -> PtBr`, panel reads "Sair do Breathbar". Screenshots kept in the agent scratchpad |
| AC-5 | Pass | `src/lib/locale.test.ts` (pt-BR/en from `get_locale`; rejection, `"fr"`, `null`, `42` → `console.error` + `pickLocale`); `panel-app.test.tsx` renders both languages from `locale`; a test scans every non-test source under `src/` (Vite `import.meta.glob`) and finds `"get_locale"` only in `src/lib/locale.ts`, which no component imports (`main.tsx` awaits it before `createRoot`) |
| AC-6 | Pass | `i18n::format::tests::{disk_table, memory_table, percent_table}` with every listed vector in both locales |
| AC-7 | Pass | `locales.test.ts` passes with the 21 new `tray.*` keys; no Rust test compares the two key sets (review: `every_tray_key_resolves_in_both_locales` only resolves `KEYS`) |
| AC-8 | Pass | `tray::provisional::tests` (10 tests): boundaries from `thresholds::*` ± 1, swap ignored (`swapouts_per_sec = 1e9`), `disk: None`, thermal, ties, badge under a memory win, publisher outcome per reason, `with_forced` |
| AC-9 | Pass | `file src-tauri/icons/tray/*.png`: all six "PNG image data, 44 x 44, 8-bit/color RGBA". `tray::glyph::tests`: masks differ pairwise ≥ 40 px, SVGs use only black/white (template, gap mask), `#C26A00`, `#E5484D`; contrast amber 3.32/3.22, red 3.31/3.23 (≥ 3) |
| AC-10 | Pass | `tray::view::tests` (13 tests): the UX §2 goldens in both locales, labels, modes A/B, real-free case both locales and the `available = 4 GB, real_free = 4.5 GB` case, ≤ 4 lines, title limits, 40-character name → 32 + `…`, `processes: None`, `disk: None`, forced Critical |
| AC-11 | Pass | `diff_rules`, `ok_tooltip_follows_cpu_only` |
| AC-12 | Pass | No override, panel closed, 13:03:48–13:09:00 (5 min 12 s, 63 `sampler: ran` lines): exactly **1** `tray: apply` (`icon,tooltip,label`, the first). Steady OK state (`BREATHBAR_FORCE_LEVEL=ok`, 2 min, 24 ticks): 18 applies, the first `icon,tooltip,label`, then 17 `tooltip` only (CPU %), never more than one per tick. Each level change (forced Critical, forced Strained) showed exactly one `icon` apply |
| AC-13 | Partly pass; screenshots pending | Disk recorded first: 13 899 120 640 B available (important usage), `df` 12 854 744 KiB real free → storage Low. Default run: `tray: level Ok → Strained (DiskLow)` with `icon=(Strained, true)`; the menu bar screenshot shows the amber half-filled ring with the badge. `BREATHBAR_TRAY_MODE=B`: `title=Some("Disk 13 GB")` (en). `BREATHBAR_FORCE_LEVEL=critical` + mode B: `tray: level forced to Critical by BREATHBAR_FORCE_LEVEL`, `icon=(Critical, true)`, `title="Critical"`. `=ok`: `icon=(Ok, true)` (template-disk glyph). `BREATHBAR_GLYPH_PREVIEW` for the six values: each logged `tray: glyph preview (<glyph>, <badge>)` and replaced the image. Screenshots for critical, ok and the six previews could not be taken: from 13:09 on the menu bar was not drawn (black capture: most likely a full-screen front app, later the Mac asleep); status items are drawn by the window server, not in a Breathbar window, so they cannot be captured alone → owner checklist |
| AC-14 | Owner check | The pointer cannot be driven. Latest lines: en "Breathbar — Under strain\nDisk almost full\nDisk: 13 GB free\nClick for details", pt-BR "Breathbar — Pesado\nDisco quase cheio\nDisco: 13 GB livres\nClique para ver detalhes" |
| AC-15 | Pass (agent part) | Available 13 899 120 640 B at launch → `format_disk` = "13 GB", the tooltip's "Disk: 13 GB free"; later runs showed "12 GB" with 12.x GB available (the release build used disk space). Finder comparison: owner check |
| AC-16 | Owner check | With `BREATHBAR_FORCE_LEVEL=critical` the tooltip named "Claude uses 1.4 GB" / "1.5 GB" (it flips between the two as the footprint crosses 1.45 GiB) |
| AC-17 | Partly (dark bar, amber only); rest owner check | Amber+badge glyph on this Mac's dark, transparent bar: readable. Other five assets and the light/tinted bars: owner checklist (see AC-13 for why) |
| AC-18 | Owner check | Labels from the log: "Breathbar: Under strain — disk almost full", "Breathbar: Pesado — disco quase cheio", "Breathbar: Critical — low memory". System Events was not used (no Accessibility permission, no TCC prompt) |
| AC-19 | Pass (review) | `render` calls only `try_state`, the pure functions, the `last` lock and `run_on_main_thread`; every `TrayIcon` setter and `with_inner_tray_icon` is in `apply` (posted closure) or in `create`/`on_event`/`icon_frame`/`clear_highlight`, which already run on the main thread |
| AC-20 | Pass | `scripts/measure-idle.sh` unchanged on the release bundle (13:25–13:35 UTC), `responsibility(83401) == 83401`. Mean CPU of samples 2–121: breathbar **0.117%**, WebKit GPU/WebContent/Networking 0.000% each → sum **0.117%** (< 1%); footprint 21.7 + 10.3 + 15.7 + 5.2 = **52.9 MB** (< 150 MB). Drift: n=121, mean 78 ms, max 150 ms. Disk state at launch: 12 420 505 600 B available, 11 455 748 KiB real free → storage-only Strained (`tray: level Ok → Strained (DiskLow)`), `tray: process elevation off` (30 s process cadence) |
| AC-21 | Pass | The `grep` matches only `src-tauri/src/health/thresholds.rs` (3 lines) |
| AC-22 | Pass | `bun install --frozen-lockfile`, `typecheck`, `test` (46 tests), `build`; `cargo fmt --check`, `clippy --all-targets --locked -D warnings`, `cargo test --locked` (156 passed, 8 ignored); `bun tauri build --debug`. Largest touched files: `view_tests.rs` 368, `tray/mod.rs` 356, `provisional.rs` 319 lines (all < 400). `cargo tree -d`: one version each of `objc2` 0.6.5, `objc2-foundation` 0.3.2 (listed twice only for build/normal features), `objc2-app-kit`, `tray-icon` 0.27.0 |
| AC-23 | Pass | No override (3 min, panel closed until an outside click at 13:19:53): `tray: process elevation off`, no `on` line, `Processes` at 13:18:26.160, 13:18:56.196, 13:19:26.213 (30 s). `BREATHBAR_FORCE_LEVEL=strained` (13:15:13–13:18:20): `tray: process elevation on`, `Processes` in 38 consecutive `ran` lines, 37 intervals 4.837–5.224 s. Also with `=critical` (13:11:42–13:14:47): 37 intervals 4.933–5.075 s. This is SPEC-0004 AC-6's `BREATHBAR_FORCE_LEVEL` sub-check, recorded there too |

Commands to use (agent):

```bash
# Finder's "available" (important usage) for the boot volume, in bytes
osascript -l JavaScript -e 'ObjC.import("Foundation"); var u=$.NSURL.fileURLWithPath("/"); var e=Ref(); ObjC.unwrap(u.resourceValuesForKeysError($(["NSURLVolumeAvailableCapacityForImportantUsageKey"]), e).objectForKey("NSURLVolumeAvailableCapacityForImportantUsageKey"))'
df -k /System/Volumes/Data              # real free (f_bavail)
bun tauri build --debug                 # debug app for AC-4, AC-12..AC-14, AC-17, AC-23
APP=src-tauri/target/debug/bundle/macos/Breathbar.app/Contents/MacOS/breathbar
"$APP" -AppleLanguages '(pt-BR, en-US)'  # AC-4, AC-14 (pt-BR)
BREATHBAR_LOCALE=pt-BR "$APP" -AppleLanguages '(en-US)'   # AC-4 disagreement case
BREATHBAR_TRAY_MODE=B BREATHBAR_FORCE_LEVEL=critical "$APP"   # AC-13
BREATHBAR_GLYPH_PREVIEW=ok-disk "$APP"  # AC-13, AC-17 (repeat for the six values)
BREATHBAR_FORCE_LEVEL=strained "$APP"   # AC-23 (5 s process cadence)
grep -c "tray: apply" ~/Library/Logs/io.github.guilhermeeng99.breathbar/*.log   # AC-12
grep "tray: process elevation" ~/Library/Logs/io.github.guilhermeeng99.breathbar/*.log   # AC-23
bun tauri build && scripts/measure-idle.sh   # AC-20: SPEC-0004 AC-7, unchanged (the script opens the bundle with open -n)
```

On 2026-12-20, while this spec was written, this Mac reported 14 175 838 208 bytes
available and 12 302 652 KiB real free, so it was already Low (Strained) under
§3.5.

## 8. Implementation log

Filled during and after implementation.

- **Done:** `i18n/{mod,format,tests}.rs`, `health/{mod,thresholds}.rs`,
  `tray/{mod,view,view_tests,provisional,glyph}.rs` (`tray.rs` moved to
  `tray/mod.rs`), five new SVG + PNG pairs in `icons/source/tray/` and
  `icons/tray/` (the template SVG moved into `source/tray/`), `get_locale`
  (command, `build.rs`, capability), `src/lib/locale.ts` + test, `main.tsx`
  awaits the locale, `PanelApp` takes `locale`. `TrayPublisher` replaces
  `LogPublisher`, which is deleted. Cargo: feature `NSLocale` on
  objc2-foundation (no new crate). 21 `tray.*` keys in both catalogs.
- **Problems → solutions:** see the [devlog](../devlog/2026-12-20-spec-0006-tray.md):
  no `@types/node` for the source-scan test (Vite `import.meta.glob` instead),
  test-only constants behind `#[cfg(test)]`, the new `as_chunks` lint, the
  glyph preview needing `create` to use it too, and the hidden menu bar that
  stopped the screenshots.
- **Colour fallback (§6):** not needed on the dark transparent bar the agent
  could see; the tinted and light bars are owner checks.
- **Tooltip overlay (§6):** not verified (needs the pointer); AC-14 is an owner
  check, and the overlay call is the fallback if it shows no tooltip.
- **Not run:** SPEC-0005 AC-13 at the 5 s cadence (release bundle with
  `BREATHBAR_FORCE_LEVEL=strained`, 30 min). It was started at 13:38 UTC, but the
  Mac went to idle sleep at 13:40:37 (`sampler: paused (will sleep)`), so no
  `top` window completed. A second wait for a visible menu bar (to take the
  remaining glyph screenshots) failed the same way (`screencapture`: "could not
  create image from rect"). Both stay open: AC-13 for the next agent run on an
  awake Mac, the screenshots in the owner checklist. The 5 s cadence itself is
  verified by AC-23.
- **Code review fixes (2026-12-20):** (1) `docs/product/vision.md` principle 4
  said all GB are decimal, contradicting D6 (memory binary, disk decimal); it now
  says disk in decimal GB, memory in Activity Monitor units, and vision.md is in
  "Docs to update". Regression test `i18n::tests::vision_units_match_d6` reads
  vision.md and fails on the old wording. (2) The English OK tooltip line used
  "CPU", which UX spec §6 reserves for "Detalhes"; it is now "Memory OK ·
  Processor {cpu}" (golden string in `tray::view_tests`), and
  `i18n::tests::tray_strings_avoid_technical_words` checks every `tray.*` string
  in both catalogs for swap, RAM, CPU and purgeable.
- **Follow-ups:** SPEC-0007 deletes `tray/provisional.rs` and fills
  `RenderOutcome` from `HealthReport`; the panel's number formatting (§3.3) before
  M3 shows bytes; Q2 and Q6 with the owner.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M1 planning |
| 2026-12-20 | Follow-ups closed by SPEC-0009: §3.3 "panel numbers" → the DTO sends numbers and `src/lib/format.ts` (an integer TS port) formats them; AC-6's cases live in `src/lib/format-vectors.json`, read by both `format.rs` tests and Vitest. §3.10: the forced report is `tray::shown_report(forced, report, processes)`, used by `render`, `health:update` and `get_snapshot`; `BREATHBAR_FORCE_LEVEL` is also managed as `tray::ForcedLevel` | SPEC-0009 §3.2, §3.6 |
| 2026-12-20 | Revised after independent review | `render` returns `RenderOutcome { level, elevate_processes }` and `TrayPublisher` implements SPEC-0004's `Publisher`; elevation only for memory/thermal (CPU from M2), never storage alone (NFR-1 on a disk-low Mac). `render` gets an unlocked `AppState` clone; lock-order text removed; explicit `setup` order with the sampler last. Swap dropped from the provisional level (its rule needs the M2 window); `Swapping` and the swap constants removed. `provisional_storage` added for the disk badge. Real-free disk wording for Critical storage. Memory in binary units, disk decimal (decision; owner to confirm). Tabular digits deferred to mode C (deviation from UX §1). `BREATHBAR_FORCE_LEVEL` (all builds) replaces `BREATHBAR_TRAY_PREVIEW`; debug-only `BREATHBAR_GLYPH_PREVIEW` covers all six assets. AC-4 uses a debug-only `BREATHBAR_LOCALE` because the WebView follows `-AppleLanguages`. Log ACs use the debug build; AC-20 defers to SPEC-0004 AC-7 (`top -l 121`, sample 1 dropped). AC-21 regex bounded. New AC-23 (elevation). tauri-utils citation fixed to 2.11.1 | Independent review findings #0–#11 and the M1 cross-spec decisions |
| 2026-12-20 | Cross-spec consistency pass | AC-20 runs `scripts/measure-idle.sh` (SPEC-0004 AC-7) unchanged instead of its own `top`/`pgrep` command (§7 too); AC-23 keeps only the elevation log lines and points the cadence check to SPEC-0004 AC-6 (one property, one AC; duplicated tolerances removed; relies on SPEC-0004 §3.13's millisecond timestamps); `TrayPublisher` logs no sample line (the sampler worker does); setup calls `sampler::spawn(...)?`, which manages `SamplerHandle`; stale SPEC-0005 §3.8 docs item removed; overview wording "while `elevate_processes`" |
| 2026-12-20 | Implementation deviations: (1) `tray/mod.rs` is 356 lines and `provisional.rs` 319 (estimates < 300 / < 240), both under the 400-line rule; (2) `TrayPublisher` has a second field (`elevated: Option<bool>`) for the change-only elevation log, and the first publish logs the initial state; (3) `TrayState` also stores the parsed glyph preview, and `tray::create` uses it for the first icon so a preview shows even when the real glyph never changes; (4) `TrayDiff` is public in `view.rs` and the `tray: apply` debug line lists the changed fields and their values; (5) `BREATHBAR_TRAY_MODE=A` is accepted silently, other values warn; (6) the palette constants and `KEYS` are `#[cfg(test)]` (only tests read them); (7) `real_free_case` lives in `provisional.rs` next to the storage thresholds; (8) the AC-5 "no React effect" check is an automated source scan with `import.meta.glob` | Found while implementing |
| 2026-12-20 | Code review fixes | Vision principle 4 aligned with D6 (memory binary, disk decimal) and added to Docs to update; English OK tooltip line uses "Processor" instead of "CPU" (UX §6 everyday words), with a test that keeps technical words out of every `tray.*` string | Code review findings #0 and #1 |
| 2026-12-20 | Changed by SPEC-0007 / SPEC-0008 | `tray/provisional.rs` deleted; `render(app, state, report: Option<&HealthReport>)` and `tray_view(sample, report, mode, locale, catalog)` read the engine's report (forced levels through `HealthReport::forced`); `real_free` wording follows `by_real_free` (storage Critical with available ≥ 10 GB); new CPU, cause and forecast keys; `TrayPublisher::new(app, history, history_path)` |
| 2026-12-21 | §2: VoiceOver press on the status item no longer "moves to SPEC-0009" (SPEC-0009 has no such item); not in v1.0, roadmap Later, workaround: reopen the app (SPEC-0002 AC-6) | Docs refresh |
| 2026-12-25 | Changed by [SPEC-0029](SPEC-0029-memory-level.md) §3.3: a Strained `Swapping` reason has its own tooltip line and short label (`tray.reason.swapping`, `tray.reason.swappingTopApp`, `tray.short.swapping`) | Swap-outs alone do not show that memory is short, so "Pouca memória" was wrong there |
