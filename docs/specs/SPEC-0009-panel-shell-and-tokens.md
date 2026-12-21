# SPEC-0009: Panel shell and design tokens

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending: AC-20 trackpad half, AC-25, AC-26, AC-27) |
| Milestone | M3 |
| Requirements | FR-18 (footer layout), FR-19, FR-20, FR-61 and FR-62 (mechanism; the controls are SPEC-0013's), FR-63, NFR-5 (baseline for every M3 section), NFR-6, NFR-1 (M3 exit memory check), NFR-4 (CSP unchanged) |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md) |
| Depends on | SPEC-0002 (panel, `panel:*` events, height contract), SPEC-0004 (`AppState`, panel-open cadence), SPEC-0005 (`ProcessSnapshot`), SPEC-0006 (`get_locale`, `tray.level.*` keys, `format.rs` and its AC-6 vectors, `BREATHBAR_FORCE_LEVEL`), SPEC-0007 (`HealthReport`, `HealthReport::forced`, `AppState.health`, `TrayPublisher`), SPEC-0008 (`HealthReport.forecast`). Implemented **after** all of them are merged. **M3 merge order:** SPEC-0009 first; then SPEC-0010, 0011 and 0012 in any order (each adds fields to its own sub-DTO and the fixtures, and says which); then SPEC-0013 |
| Branch / PR | `spec/0009-panel-shell` / #22 |
| Created / Done | 2026-12-20 / — |

## 1. Summary

The M0 panel is a placeholder: a name, a line of text and a Quit button. This
spec turns it into the frame every M3 section lives in. It adds the data feed
(one `get_snapshot` command and a `health:update` event that runs only while the
panel is open), one Zustand store that holds the latest snapshot, the layout
shell in the UX spec's section order with a scrolling body and a fixed footer,
the design tokens (light, dark, more contrast, reduced motion, three text sizes)
and a few accessible primitives. SPEC-0010 to SPEC-0013 then add their sections
into fixed slots without touching the plumbing.

## 2. Scope

**In scope**
- Rust: `panel_dto.rs` (the `PanelSnapshot` envelope and a pure builder) with
  one submodule per section DTO, `get_snapshot`, `health:update` emission while
  visible, `tray::shown_report`, a debug-only fixture mode, `panel::is_visible`.
- The contract the section specs build on (§3.13).
- Frontend: `src/lib/ipc.ts`, `src/stores/panel-store.ts`, the feed hook, the
  i18n context, `src/lib/format.ts` (TS port of SPEC-0006's `format.rs`), the
  layout shell, home-view reset, focus management, list arrow-key navigation.
- Tokens in `src/styles/tokens.css`, shell styles in `src/styles/panel.css`, a
  Tailwind 4 theme mapped to the tokens, and primitives in `src/components/ui/`.
- Footer layout and its keys (FR-18). Quit is wired here; the other footer
  actions are wired by the specs that own their commands (§3.8).
- An interim verdict heading (level word only) until SPEC-0010 replaces it.
- Test fixtures shared by Vitest, the debug bundle and a browser preview.

**Out of scope**
- Section content: verdict card and reasons (SPEC-0010), top apps and icons
  (SPEC-0011), storage (SPEC-0012), settings window and its controls (SPEC-0013).
- The commands `open_activity_monitor` and `open_system_settings` (SPEC-0012,
  `system_links.rs`), and `open_settings` (SPEC-0013).
- Persisting language or text size, and the `settings:changed` event (SPEC-0013).
  This spec only exposes the hooks SPEC-0013 calls (§3.6).
- Quit buttons on app rows (SPEC-0014, M4); onboarding (SPEC-0016).

## 3. Design

### 3.1 Rust: snapshot DTO (`src-tauri/src/panel_dto.rs` + `panel_dto/`, pure)

Layout: `panel_dto.rs` holds the envelope and `build`, and declares
`mod health; mod apps; mod storage;` (files `panel_dto/{health,apps,storage}.rs`,
no `mod.rs`). Each submodule holds one sub-DTO and its builder; SPEC-0010 owns
`health.rs`, SPEC-0011 `apps.rs`, SPEC-0012 `storage.rs`. This spec lands the
three files with the minimal content below.

```rust
// panel_dto.rs
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelSnapshot {
    pub seq: u64,                     // §3.2; strictly increasing per publish
    pub at_unix: u64,                 // Sample.wall of the data
    pub health: HealthReportDto,      // never null: no report → no snapshot (§3.2)
    pub apps: AppsDto,                // tagged by `status`
    pub storage: Option<StorageDto>,  // None while Sample.disk is None
}

/// Pure. `report` is the shown report (`tray::shown_report`, §3.2).
/// `processes_unavailable` (SPEC-0011) is passed to `apps::build`.
pub fn build(sample: &Sample, processes: Option<&ProcessSnapshot>,
             processes_unavailable: bool, report: &HealthReport,
             seq: u64) -> PanelSnapshot;

// panel_dto/health.rs — SPEC-0010 adds fields
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LevelDto { Ok, Strained, Critical }
#[serde(rename_all = "camelCase")]
pub struct HealthReportDto { pub verdict: LevelDto, pub since_unix: u64 }

// panel_dto/apps.rs — SPEC-0011 adds fields and the `Unavailable` variant
#[serde(tag = "status", rename_all = "camelCase")]
pub enum AppsDto { Pending, Ready(TopAppsDto) }
#[serde(rename_all = "camelCase")]
pub struct TopAppsDto { pub rows: Vec<AppRowDto>, pub system_bucket_bytes: u64 }
#[serde(rename_all = "camelCase")]
pub struct AppRowDto { pub key: String, pub name: String,
                       pub memory_bytes: u64, pub cpu_pct: f32 }
pub const TOP_PER_ORDER: usize = 20;

// panel_dto/storage.rs — SPEC-0012 adds fields (`level`, `byRealFree`)
#[serde(rename_all = "camelCase")]
pub struct StorageDto { pub capacity: u64, pub available: u64,
                        pub real_free: u64, pub forecast_days: Option<u32> }
```

Every DTO derives `Clone, Debug, PartialEq, Serialize, Deserialize` (shown
once above). JSON of `apps`: `{"status":"pending"}` or `{"status":"ready",
"rows":[…],"systemBucketBytes":…}` (serde internally tagged enum with a newtype
struct variant; `serde_derive` 1.0.230 `TagType::Internal`).

- **Ownership of fields.** This spec fixes the envelope: its five fields are not
  renamed, removed or retyped by later specs. Inside each sub-DTO, the owning
  spec **adds** fields, variants and builder code in its PR, and states them in
  its own spec; none renames or removes a field listed here. Fixtures (§3.4)
  grow with the fields.
- **`apps`** (contract refinement): a tagged object, not a bare list plus a
  top-level `system_bucket_bytes`, so the section can tell "still measuring"
  from "ready" and carries its own totals. `Pending` while
  `AppState.processes` is `None`; else `Ready`.
- **Row selection** (decided for all M3 specs; SPEC-0011 owns the rule and its
  tests): `rows` is the union of `top_by_memory(TOP_PER_ORDER)` and
  `top_by_cpu(TOP_PER_ORDER)` (SPEC-0005), deduplicated by `key`: at most 40
  rows. So the CPU view is right even for an app that uses little memory.
  **Row order** (stated identically in SPEC-0009 §3.1 and SPEC-0011 §3.3): all
  rows, CPU-only rows included, are in memory order (the sort of SPEC-0005's
  `top_by_memory`); `rows` carries no display order, which comes from
  SPEC-0011's `memoryOrder` and `cpuOrder`. This spec lands that rule in
  `apps::build`; SPEC-0011 adds the order arrays and totals.
- `storage` is `Option` (contract refinement): `Sample.disk` is `None` until the
  first disk read, and SPEC-0012 draws a "reading" state for `null`.
  `forecast_days = report.forecast.map(|f| f.days)` (the gated value).
- `health` is not `Option`: `get_snapshot` returns `None` until the first report
  exists, and the shell shows `panel.loading` then (§3.5). SPEC-0010 uses this,
  not an `Option<HealthReportDto>`.
- A section builder may need more inputs than `build`'s parameters (e.g.
  SPEC-0011's `processes_unavailable`). The owning spec adds the parameter to
  `build` and to its two call sites (§3.2); the values are cloned in the same
  brief lock.
- `Deserialize` is derived for the fixture mode (§3.4) and the round-trip test;
  it costs nothing at run time.
- **JSON numbers.** Byte counts stay well below 2⁵³, so `u64` is exact in JS.

### 3.2 Rust: feed (`get_snapshot`, `health:update`)

**Sequence number** (contract refinement). `AppState` gains `pub panel_seq: u64`.
`TrayPublisher::publish` (SPEC-0007 §3.10) increments it **in the same brief
lock** that writes `health`, and keeps the value. `seq` lets the store drop an
older snapshot that arrives after a newer one (a `get_snapshot` reply racing the
first `health:update` after open).

**Shown report** (one forced-level path for tray and panel). `tray::render`
already computes the shown report (SPEC-0007 §3.10: `match tray.forced { Some(l)
=> r.forced(l, processes), None => r.clone() }`). That expression moves into one
pure function, used by `render`, the emitter and `get_snapshot`, so the panel
and the icon always agree and a debug bundle can show every verdict:

```rust
pub fn shown_report(forced: Option<Level>, report: &HealthReport,
                    processes: Option<&ProcessSnapshot>) -> HealthReport;
```

`processes` is the same clone the snapshot is built from, so the forced
report's culprits match the rows. `BREATHBAR_FORCE_LEVEL` is still read once in
`setup` (SPEC-0006 §3.10); the value is also managed as `tray::ForcedLevel(pub
Option<Level>)`, immutable after setup, so the emitter and `get_snapshot` read
it without a lock. No other forced-level mechanism exists in M3 (SPEC-0010 uses
this one).

**Emission.** In `TrayPublisher::publish`:

```text
visible = panel::is_visible(&app) and !fixture_mode   // before taking the AppState lock
lock AppState: write health, panel_seq += 1, seq = panel_seq,
               procs = if visible { processes.clone() }          // brief, as today
unlock; render (unchanged)
if visible and let Some(r) = report:
    shown = tray::shown_report(forced, r, procs.as_ref())
    snap = panel_dto::build(sample, procs.as_ref(), &shown, seq)
    app.emit_to("main", "health:update", snap)    // error → log::error!, never panic
    debug!("panel: health:update seq={seq} apps={n}")
```

- `panel::is_visible(app) -> bool` reads `PanelState.visible` under its own lock,
  before the `AppState` lock is taken (never nested, SPEC-0004 §3.3 lock rule).
  A hide that lands between the check and the emit sends one harmless extra
  event to a hidden window.
- When hidden, nothing is built: no cost with the panel closed (NFR-1, ADR-0003).
- The cadence is the sampler's: SPEC-0004 rule 4 runs every job as soon as the
  panel shows, then the fast grid is 2 s while open (FR-20). This spec adds no
  timer.
- `emit_to("main", …)` (tauri 2.13.1 `Emitter::emit_to`, `S: Serialize + Clone`,
  `src/lib.rs:1011`) keeps the event away from the settings window.

**Command.**

```rust
#[tauri::command]
pub fn get_snapshot(app: AppHandle, state: State<'_, SharedAppState>) -> Option<PanelSnapshot>
```

Locks `AppState`, clones `latest`, `processes`, `health` and `panel_seq`,
unlocks, then builds with `shown_report(ForcedLevel, …)`. Returns `None` until
the first report exists (the first second after launch). `build.rs` lists
`"get_snapshot"` in the `AppManifest`; `capabilities/main.json` (panel window
only) adds `allow-get-snapshot`. No other permission changes; every later M3
command follows the same rule (manifest entry plus a grant for the window that
calls it, nothing wider).

### 3.3 Frontend: IPC mirror and store

**`src/lib/ipc.ts`** mirrors §3.1 (`Level`, `PanelSnapshot`, `HealthReportDto`,
`AppsDto` as `{ status: "pending" } | ({ status: "ready" } & TopAppsDto)`,
`AppRowDto`, `StorageDto | null`) and exports:

```ts
export function getSnapshot(): Promise<PanelSnapshot | null>;   // invoke("get_snapshot")
export function isPanelSnapshot(value: unknown): value is PanelSnapshot;
```

`isPanelSnapshot` is a light guard (`seq` is a number, `health.verdict` is a
known level, `apps.status` is a known status and, when `ready`, `apps.rows` is
an array). SPEC-0011 adds `unavailable` to the known statuses. A payload that fails it is dropped with
`console.error`, never rendered half-valid. Sections never call `invoke` for the
snapshot; they read the store.

**`src/stores/panel-store.ts`** — new dependency `zustand@^5.1.0`
(justification: one store shared by four sections without prop drilling; it is
in the AGENTS.md stack; about 1 KB; no React provider needed). 5.1.0 is older
than `bunfig.toml`'s 7-day minimum (published 2026-11-06); `react` and
`use-sync-external-store` are optional peers.

```ts
type Status = "loading" | "ready" | "error";
type PanelStore = {
  snapshot: PanelSnapshot | null;
  status: Status;
  viewEpoch: number;                        // bumped on every hide: home-view reset (§3.7)
  accept: (s: PanelSnapshot | null) => void;
  fail: () => void;                         // get_snapshot rejected
  resetView: () => void;
};
export const usePanelStore = create<PanelStore>()(…);
```

- `accept(null)` changes nothing (no report yet: stay `loading`).
- `accept(s)` stores `s` only if there is no snapshot or `s.seq > snapshot.seq`;
  then `status = "ready"`. An equal `seq` is the same data and is ignored.
- `fail()` sets `status = "error"` only when there is no snapshot; with a
  snapshot it only logs, so a stale-but-valid panel stays on screen.
- Components read through selectors (`usePanelStore((s) => s.snapshot?.storage
  ?? null)`). A selector that returns a new object uses `useShallow`
  (`zustand/react/shallow`); otherwise Zustand 5 re-renders forever.

**Feed hook `src/hooks/use-panel-feed.ts`.** Registered once in `PanelApp`,
StrictMode-safe like `use-panel.ts` (cancel flag + unlisten):
- `panel:will-show` → `getSnapshot().then(accept, fail)`. It is called on
  *will-show*, not *shown* (refines the overview), so data is on screen while
  the window is ordered front. That reply can be stale: system metrics up to
  5 s old and app rows up to 30 s old (5 s when elevated), the closed-panel
  cadence of SPEC-0004 §3. The `PanelShown` tick (SPEC-0004 rule 4) runs every
  job and its `health:update` replaces it shortly after the panel shows
  (AC-18).
- `health:update` → `isPanelSnapshot` → `accept`.
- `panel:hidden` → `resetView()`.
- On mount it also calls `getSnapshot()` once, for the very first open.

### 3.4 Fixtures, debug fixture mode and browser preview

> **Changed by [SPEC-0013](SPEC-0013-settings-window.md) §3.9:** the preview
> seeds the settings store (`?text=`, `?lang=`, and `?window=settings` for the
> Settings window) and renders `<Root label=…/>`.

- `src/test/fixtures/`: `snapshot-ok.json`, `snapshot-strained.json` (a long app
  name, 25 rows: the memory and CPU top 20 overlapping),
  `snapshot-critical-long.json` (enough content to pass the 80% height cap),
  `snapshot-no-storage.json` (`storage: null`, `apps: {"status":"pending"}`).
  They are valid
  `PanelSnapshot` JSON; SPEC-0010…0012 extend them when they add fields. A
  Rust test deserialises each one (`include_str!`), so the files cannot drift
  from the DTO.
- **Debug fixture mode** (`cfg(debug_assertions)` only):
  `BREATHBAR_PANEL_FIXTURE=/abs/path.json`, read once in `setup`. A valid file
  makes `get_snapshot` return it (with `seq = 1`) and turns emission off; it logs
  `info!("panel: fixture mode {file name}")`. An unreadable or invalid file logs
  `error!` and is ignored. Release builds ignore the variable. Run with
  `open --env BREATHBAR_PANEL_FIXTURE=$PWD/src/test/fixtures/x.json
  src-tauri/target/debug/bundle/macos/Breathbar.app`.
- **Precedence of debug overrides** (for the panel): `BREATHBAR_PANEL_FIXTURE`
  replaces the whole snapshot, and `BREATHBAR_FORCE_LEVEL` and any section
  fixture are then ignored for the panel (a `warn!` names the ignored one). A
  section-level debug fixture (e.g. a named health fixture in SPEC-0010) only
  replaces its own sub-DTO in live mode, after `shown_report`. Otherwise
  `BREATHBAR_FORCE_LEVEL` applies through `shown_report`. Order: panel fixture
  > section fixture > forced level > real data. The tray follows only the
  forced level, as today.
- **Browser preview** (dev server only): when `import.meta.env.DEV` and
  `!isTauri()` (`@tauri-apps/api/core`, 2.13.0), `main.tsx` dynamically imports
  `src/dev/preview.ts`. It seeds the store from `?fixture=<name>`, sets the text
  size from `?text=normal|large|xlarge` and the locale from `?lang=pt-BR|en`,
  then renders `PanelApp`. The import sits behind the `DEV` constant, so the
  production bundle does not contain it (checked by AC-19). It lets the agent
  look at light/dark and text sizes with the Browser pane's colour-scheme
  emulation without touching system settings.

### 3.5 Layout shell (`src/app/panel-app.tsx`, `src/app/panel-shell.tsx`)

Order and mock from UX spec §3: verdict card, "Por que está assim", "Quem mais
usa", "Armazenamento", footer ("Monitor de Atividade · Armazenamento" / "⚙
Ajustes    Sair").

```text
div.panel-root  (tabIndex=-1; Esc/Cmd-Q handlers from use-panel.ts stay)
├─ div.panel-arrow-track > div.panel-arrow        (unchanged, SPEC-0002)
└─ div.panel-card  ref=cardRef   (360 px, radius 12, border, shadow, flex column)
   ├─ main.panel-scroll  ref=scrollRef  tabIndex=-1   (flex 1, min-height 0, overflow-y auto, padding 0)
   │  └─ div.panel-content  ref=contentRef            (stable node, observed; holds the padding)
   │     └─ div.panel-view  key=viewEpoch             (remounted on hide, §3.7)
   │        ├─ <Slot name="verdict">  SPEC-0010; interim: <h1> level word (below)
   │        ├─ <Slot name="why">      SPEC-0010
   │        ├─ <Slot name="apps">     SPEC-0011
   │        └─ <Slot name="storage">  SPEC-0012
   └─ footer.panel-footer         (outside the scroll area: always visible)
```

`key=viewEpoch` sits on the inner `panel-view`, never on `panel-content`: the
`ResizeObserver` (below) is attached once to `panel-content`, and a re-keyed
node would leave it watching a detached element after the first hide.

- **Slots** are fixed positions in `panel-shell.tsx`, each a `data-section`
  wrapper (`verdict`, `why`, `apps`, `storage`). A later spec replaces its slot's
  child; it never reorders slots. **Section folders** (one convention for all
  M3 UI specs): section components live in `src/app/sections/<section>/`
  (`verdict` for SPEC-0010's card and why list, `top-apps` for SPEC-0011,
  `storage` for SPEC-0012); the shell, the footer and other panel-level
  components stay directly in `src/app/`. Sections are separated by a 1 px
  `--bb-separator` rule and 12 px spacing (UX mock's horizontal rules).
- **Status.** `loading` → one `p.secondary` `panel.loading`; `error` →
  `panel.error`; `ready` → the slots. The footer is shown in every status.
- **Interim heading** (until SPEC-0010): `<h1>` with
  `t("tray.level." + verdict)` in `text-verdict` size. It proves live updates on
  screen and keeps the "verdict is an h1" rule (UX §8) from day one. The M0
  `<h1>Breathbar</h1>` and `panel.placeholder` are removed.
- **Height** (contract refinement of SPEC-0002 §3.5). The reported height is
  the card's **natural** height: `card.borderBox − scroll.clientHeight +
  content.borderBox`. This holds because `main.panel-scroll` has **zero
  padding** (its `clientHeight` would include padding that `content.borderBox`
  does not); the card's former 16 px padding moves onto `panel-content` (inside
  its border box) and the footer. Reporting the capped card height (today's
  code) would freeze the window once content outgrows the current window,
  because the card's `max-height` follows the window. One `ResizeObserver`
  watches `card` and `content`; the value is still sent at most once per
  animation frame.
  Rust's clamp to 80% of the screen is unchanged (FR-19); past it the body
  scrolls and the footer stays put.

### 3.6 i18n context and text size

> **Changed by [SPEC-0013](SPEC-0013-settings-window.md) §3.8/§3.9:**
> `main.tsx` uses `loadSettings()` instead of `loadLocale()`; `Root` feeds
> `LocaleProvider` from the settings store and `applyDocumentPrefs` calls
> `applyTextSize`. `panel.css`'s transparent/overflow document rules are scoped
> to `:root[data-window="main"]`.

- `src/lib/i18n-context.tsx`: `LocaleProvider { locale }` and `useT()` /
  `useLocale()`. `main.tsx` keeps SPEC-0006's `await loadLocale()` and renders
  `<LocaleProvider locale={locale}><PanelApp/></LocaleProvider>`. SPEC-0013
  changes the provider's value on `settings:changed` (FR-61); nothing else in the
  tree reads the locale. SPEC-0013 may replace where the initial value comes
  from (e.g. its settings store instead of `loadLocale()`) and restructure
  `main.tsx`, as long as the locale still reaches components **only** through
  `LocaleProvider` / `useT()` / `useLocale()` and the DEV-gated preview import
  (§3.4) stays.
- `src/lib/text-size.ts`: `type TextSize = "normal" | "large" | "xlarge"` and
  `applyTextSize(size)`, which sets `document.documentElement.dataset.textSize`.
  Default `normal`. SPEC-0013 calls it (directly or from its own wrapper) for
  its setting (FR-62); it adds no root `font-size` rules of its own, since they
  live only in `tokens.css` (§3.9). Three sizes, not two (contract refinement):
  FR-62 and UX §4 list Normal / Grande / Muito grande, root `rem` × 1.0 / 1.15 /
  1.3. Every M3 section sizes text and text-related spacing in `rem`; fixed
  geometry (the 360 px card, the arrow) stays in `px`.
- `src/lib/format.ts` (owned here; SPEC-0010, 0011 and 0012 **import** it and
  never create or copy it). An integer port of SPEC-0006 §3.3 `format.rs`, no
  `Intl`:

  ```ts
  export function formatDisk(bytes: number, locale: Locale): string;   // decimal, rounded down
  export function formatMemory(bytes: number, locale: Locale): string; // binary, like Activity Monitor
  export function formatPercent(pct: number): string;                  // rounded, clamped 0–100, NaN → "0%"
  export function spokenSize(text: string, t: Translate): string;     // "6,1 GB" → "6,1 gigabytes"
  ```

  `spokenSize` is the one spoken-unit helper for `aria-valuetext` (UX §8 writes
  units out: "6,1 gigabytes, 38% da memória"). It takes a `formatDisk` or
  `formatMemory` result, splits the number from the unit (`MB`, `GB`, `TB`, the
  only units those produce) and replaces the unit with `units.{mb,gb,tb}`, or
  `units.{mbOne,gbOne,tbOne}` when the number text is exactly `1` ("1
  megabyte"). Any other text is returned unchanged with one `console.error`.
  `t` is `useT()`'s translator type. SPEC-0011 (memory) and SPEC-0012 (disk)
  use it; neither defines its own unit keys.

  `formatPercent` takes no locale, like `format_percent(pct: f32)`: "12%" in
  both. Section-specific helpers (SPEC-0011's CPU word, SPEC-0010's relative
  time) live in each section's own file, not here. This answers SPEC-0006's open
  M3 question: the DTO sends numbers, the WebView formats them.
- **Shared vectors** `src/lib/format-vectors.json` hold SPEC-0006's AC-6 cases;
  `format.rs` tests read the same file (`include_str!("../../../src/lib/format-vectors.json")`),
  so Rust and TS cannot drift:

  ```json
  { "disk":    [[999999999, "999 MB", "999 MB"], [1000000000, "1,0 GB", "1.0 GB"], …],
    "memory":  [[367001600, "350 MB", "350 MB"], …],
    "percent": [[11.5, "12%"], [-3, "0%"], [140, "100%"], [null, "0%"]] }
  ```

  Each disk/memory case is `[bytes, pt-BR, en]` with integer bytes (fractional
  inputs such as `999.4 × 2²⁰` are written already rounded to a byte count);
  each percent case is `[pct, text]`, with `null` standing for NaN (JSON has no
  NaN).

### 3.7 Home view, focus and keyboard (NFR-5)

- **Home view** ("Always reopens on the home view", UX §3). On `panel:hidden`
  the store bumps `viewEpoch`; `panel-view` is keyed by it, so every section's
  local state (expanded rows, Detalhes, the Memory/CPU switch) resets by
  remounting, and `scroll.scrollTop = 0`. Doing it on hide, not on show, means
  the DOM is already home when the window is ordered front.
- **Focus on open.** On `panel:shown` focus moves to `main.panel-scroll`
  (`preventScroll`) instead of the root, so Page Down / arrows scroll it and the
  document-level Esc handler still works.
- **Focus rescue.** After each snapshot render, if `document.activeElement` is
  `body` (the focused row left the list), focus returns to `panel-scroll`.
  Rows are keyed by stable keys (`AppRowDto.key`), so a live update never
  replaces a focused element that still exists.
- **Tab order** is DOM order, top to bottom: verdict action, apps switch and
  rows, storage, footer. No positive `tabIndex` anywhere.
- **Lists** (`src/hooks/use-list-navigation.ts`): within an element marked
  `data-nav-list`, ArrowDown/ArrowUp move focus between `[data-nav-item]`
  elements, Home/End go to the ends, no wrap; it calls `preventDefault` only
  when it moves focus. Tab leaves the list. SPEC-0011's rows use it.
- **Esc** always hides (SPEC-0002); a component that needs Esc first (none in
  M3) must stop propagation itself.
- `aria-live` for verdict changes is SPEC-0010's (at most once a minute). The
  shell adds no live region, so updates every 2 s are never announced.

### 3.8 Footer (FR-18)

```text
[Monitor de Atividade] · [Ajustes de Armazenamento]       ← link-style buttons
(status line: footer.openFailed, empty until an open fails)
[⚙ Ajustes]                         [Sair do Breathbar]
```

- All four are `<button type="button">` (UX §8: actions are buttons; there are
  no `<a href>`, the WebView navigates nowhere).
- This spec renders the layout and **Sair do Breathbar** (`panel.quit`,
  `quit_breathbar`, unchanged). It defines all footer keys so the strings live
  in one place. SPEC-0012 adds the two links' handlers and buttons (it owns
  `open_activity_monitor` and `open_system_settings`); SPEC-0013 adds the gear
  (`open_settings`). Until then the footer shows Quit alone. Both add their
  buttons into the slots of `panel-footer.tsx` with the keys of §3.11
  (`footer.activityMonitor`, `footer.storageSettings`, `footer.settings`,
  `footer.openFailed`); they add no footer keys of their own (e.g. no
  `settings.open`).
- **Status line** under the links row: a `<p role="status" aria-live="polite">`,
  present and empty from the first render, that shows `footer.openFailed`
  ("Não consegui abrir {target}." with `{target}` = the failed link's own label)
  after a failed open and clears with the home-view remount. Its position and
  key are fixed here; SPEC-0012's `FooterLinks` renders it next to the links,
  because it holds the failure state (through the shared
  `src/hooks/use-open-target.ts`, SPEC-0010/0012).
- The gear is the `Settings` icon from `src/components/ui/icons.ts` (§3.10), not
  an inline SVG; the button text `footer.settings` names the action.
- **Update slot** (added by [SPEC-0022](SPEC-0022-updater.md) §3.7): a row
  above the links, `src/app/footer-update.tsx` (`data-footer-slot="update"`),
  rendered only in `ready`/`installing` ("Versão {version} pronta." +
  "Reiniciar para atualizar"), first in Tab order. Its keys are `update.*`,
  owned by SPEC-0022.

### 3.9 Tokens (`src/styles/tokens.css`) and theme

`src/styles.css` becomes `@import "tailwindcss"; @import "./styles/tokens.css";
@import "./styles/panel.css";`. `tokens.css` is shared with the settings window
(SPEC-0013); `panel.css` holds the shell classes now in `styles.css`.

- **Colours: hex only**, so the contrast test (AC-14) can read them. Alpha is
  allowed only for `--bb-border` and `--bb-shadow`, which carry no information.
  Blocks: `:root` (light), `@media (prefers-color-scheme: dark)`,
  `@media (prefers-contrast: more)` and its dark variant.

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| `--bb-card`, `--bb-fg`, `--bb-muted` | `#ffffff`, `#1d1d1f`, `#545458` | `#262628`, `#f5f5f7`, `#c7c7cc` | as M0 (16.8 / 7.5; 13.9 / 9.0) |
| `--bb-separator` | `#e5e5ea` | `#3a3a3c` | section rules |
| `--bb-button`, `--bb-button-hover` | `#e8e8ed`, `#dcdce1` | `#3a3a3c`, `#48484a` | secondary buttons |
| `--bb-accent`, `--bb-on-accent` | `#0a64d6`, `#ffffff` | `#1f6fd6`, `#ffffff` | primary button (5.5 / 4.9) |
| `--bb-link` | `#0a64d6` | `#4c9bff` | link-style buttons on card (5.5 / 5.4) |
| `--bb-focus` | `#0a64d6` | `#4c9bff` | focus ring |
| `--bb-level-ok` | `#1f7a35` | `#5fd37a` | text on card ≥ 4.5; fill on track ≥ 3 |
| `--bb-level-strained` | `#8a5300` | `#ffb340` | dark amber text (UX §8) (6.3 / 8.5) |
| `--bb-level-critical` | `#c4161c` | `#ff6961` | (6.0 / 5.4) |
| `--bb-chip-strained-bg` / `-fg` | `#ffcc66` / `#3a2500` | `#ffb340` / `#3a2500` | filled amber chip, dark text (9.8 / 8.2) |
| `--bb-chip-critical-bg` / `-fg` | `#c4161c` / `#ffffff` | `#ff6961` / `#3a0000` | filled red chip (6.0 / 6.3) |
| `--bb-meter-track`, `--bb-meter-fill` | `#e5e5ea`, `#6e6e73` | `#3a3a3c`, `#aeaeb2` | single-value meters (fill on track 4.0 / 5.1) |
| `--bb-meter-border` | `#8e8e93` | `#8e8e93` | always-on 1 px meter outline, so the scale's extent is visible (3.3 / 4.6 on card) |

  The track alone is only 1.3:1 against the card; the 1 px `--bb-meter-border`
  outline carries the meter's extent at ≥ 3:1 (WCAG 1.4.11), in every mode.

  **More contrast** (`prefers-contrast: more`, light / dark): `--bb-fg`
  `#000000` / `#ffffff`; `--bb-muted` `#3a3a3c` / `#e5e5ea`; dark card
  `#1c1c1e`; `--bb-border` solid `--bb-fg` at 50%; `--bb-link`, `--bb-focus`
  `#0050b3` / `#7ab8ff` and light `--bb-accent` `#0050b3` (7.5 / 8.2 on card);
  `--bb-level-ok` `#145c27` / `#7ee495`, `--bb-level-strained` `#663d00` /
  `#ffc266`, `--bb-level-critical` `#9b1015` / `#ff9c96` (all ≥ 7:1 on card:
  8.1, 9.4, 8.5 / 10.9, 10.7, 8.5); `--bb-meter-border` `#6e6e73` / `#aeaeb2`
  (5.1 / 7.7). Ratios computed with the WCAG 2.x formula. Tokens not listed
  here (the chip pairs included) keep their light / dark values in the
  more-contrast blocks. These are the only more-contrast values; section
  specs (SPEC-0010, SPEC-0012) use them unchanged and add none for
  `--bb-level-*`.

  **Binding for section specs** (SPEC-0010, SPEC-0012, and any later one):
  - Every colour token lives **only** in `src/styles/tokens.css`, in the four
    blocks above. Section CSS files (`verdict.css`, `storage.css`, …, imported
    from `src/styles.css` after `panel.css`) contain no hex and only use
    `var(--bb-*)`. `src/styles.css` holds `@import`s only.
  - Level colours are the existing `--bb-level-*` (and `--bb-chip-strained-*`);
    a section does not define its own level tokens.
  - A section adds its own tokens here (e.g. SPEC-0012's `--bb-storage-*`, which
    its draft placed in `styles.css`) with values for all four modes, and
    registers each text and non-text pair in `tokens.test.ts` (AC-14). Its own
    contrast AC reads `tokens.css`, not `styles.css`.
- **Theme** (`@theme inline` in `tokens.css`, Tailwind 4.3): `--color-*: initial`
  and `--text-*: initial` first, so only token colours and the four text sizes
  exist as utilities (`bg-card`, `text-fg`, `text-muted`, `text-level-strained`,
  …). `text-xs` (11.25 px) can no longer be used by accident.
- **Type scale** (root 15 px × scale): `text-secondary` 0.875rem (13.1 px,
  UX §8 ≥ 13), `text-body` 1rem (15 px), `text-title` 1.0667rem (16 px,
  semibold section headings), `text-verdict` 1.875rem (28.1 px, UX §3 28–32).
  `html { font-size: 15px }`, `html[data-text-size=large] { 17.25px }`,
  `[data-text-size=xlarge] { 19.5px }`, in `tokens.css` only (the settings
  window imports the same file). Numbers use `font-variant-numeric:
  tabular-nums` (`.tabular`).
- **Hit target** `--bb-hit: max(28px, 1.875rem)` (UX §8 ≥ 28 px at every size).
- **Motion**: `--bb-duration: 160ms`, `0ms` under `prefers-reduced-motion:
  reduce`. Every transition uses the token; nothing animates on its own.
- **Theme follows the system** (FR-63) through `prefers-color-scheme`; no
  setting. `color-scheme: light dark` stays.
- **CSP**: unchanged. Widths go through React's `style` prop (CSSOM, allowed by
  `style-src 'self'`, as the arrow already does); no component injects `<style>`
  or sets a `style` attribute string. `img-src 'self' data:` already allows
  SPEC-0011's icons.

### 3.10 Primitives (`src/components/ui/`)

Plain elements; **no Base UI** in this spec (nothing here needs a headless
widget). A later spec that adds it justifies it.

| File | Component | Contract |
| --- | --- | --- |
| `button.tsx` | `Button` `variant: primary \| secondary \| link` | `<button type="button">`, `min-height: var(--bb-hit)`, visible `:focus-visible` ring (2 px `--bb-focus`, offset 2) |
| `section.tsx` | `Section { id, title, actions? }` | `<section aria-labelledby={id}>` with `<h2 id>` in `text-title`; optional header actions on the right |
| `meter.tsx` | `Meter { value, max, label, valueText, tone? }` | `role="meter"`, `aria-valuemin/max/now`, `aria-label`, `aria-valuetext` (UX §8: "6,1 gigabytes, 38% da memória"); fill width through `--bb-fill` set in the `style` prop; 1 px `--bb-meter-border` outline; `tone` → level token |
| `chip.tsx` | `Chip { tone: "neutral" \| "strained" \| "critical" }` | small filled pill with text, never colour alone. `neutral`: `--bb-button` background, `--bb-fg` text (SPEC-0010's "temporário"); `strained`: `--bb-chip-strained-*`; `critical`: `--bb-chip-critical-*` (SPEC-0012's level chip). Under `prefers-contrast: more` every tone gets a 1 px `--bb-fg` border. The tone set is fixed here; section specs add none |
| `icons.ts` | re-exports | the only import point for icons: `Settings`, `ChevronRight`, `ChevronDown` now |

**Icons.** New dependency `lucide-react` (justification: the icon set the
architecture overview already names; tree-shaken per-icon SVG components, ISC
licence, no font and no CSP change). Pin the newest 1.x at least 7 days old when
installing (`bunfig.toml`; 1.94.0 was published 2026-12-17). Icons are
`aria-hidden`; the button text names the action.

### 3.11 Strings (both locales, NFR-6)

| Key | pt-BR | en |
| --- | --- | --- |
| `panel.loading` | Lendo os dados do seu Mac… | Reading your Mac's data… |
| `panel.error` | Não consegui ler os dados agora. Vou tentar de novo em instantes. | I couldn't read the data right now. I'll try again in a moment. |
| `footer.activityMonitor` | Monitor de Atividade | Activity Monitor |
| `footer.storageSettings` | Ajustes de Armazenamento | Storage Settings |
| `footer.settings` | Ajustes | Settings |
| `footer.openFailed` | Não consegui abrir {target}. | Couldn't open {target}. |
| `units.mb` / `units.mbOne` | megabytes / megabyte | megabytes / megabyte |
| `units.gb` / `units.gbOne` | gigabytes / gigabyte | gigabytes / gigabyte |
| `units.tb` / `units.tbOne` | terabytes / terabyte | terabytes / terabyte |
| `panel.quit` (exists) | Sair do Breathbar | Quit Breathbar |

`panel.placeholder` is removed. The interim heading reuses SPEC-0006's
`tray.level.{ok,strained,critical}`. The parity test (`locales.test.ts`) stays
the only parity check.

### 3.12 Files

| File | Approx. lines | Content |
| --- | --- | --- |
| `src-tauri/src/panel_dto.rs` | < 200 | envelope, `build`, tests (JSON shape, fixtures round-trip) |
| `src-tauri/src/panel_dto/{health,apps,storage}.rs` | < 100 each | minimal sub-DTOs and builders (§3.1), each grown by its section spec |
| `src-tauri/src/panel_feed.rs` | < 150 | emission, fixture mode, `get_snapshot` helpers |
| `src-tauri/src/{commands,state,panel,tray/…}.rs`, `build.rs`, `capabilities/main.json`, `lib.rs` | +5 to +30 each | command, `panel_seq`, `is_visible`, `shown_report`, `ForcedLevel`, manifest and permission, setup reads the fixture |
| `src/lib/ipc.ts` / `.test.ts` | < 120 each | types, `getSnapshot`, guard |
| `src/stores/panel-store.ts` / `.test.ts` | < 100 each | store |
| `src/hooks/use-panel-feed.ts` / `.test.ts` | < 100 / < 160 | feed |
| `src/hooks/use-list-navigation.ts` / `.test.ts` | < 80 / < 120 | arrows |
| `src/lib/{i18n-context.tsx,text-size.ts,format.ts}` + tests, `format-vectors.json` | < 120 each | §3.6 |
| `src/app/panel-app.tsx`, `panel-shell.tsx`, `panel-footer.tsx` + tests | < 150 each | §3.5, §3.8 (sections go in `src/app/sections/<section>/`, §3.5) |
| `src/hooks/use-panel.ts` | < 140 | natural-height report, focus target |
| `src/components/ui/*` + tests | < 80 each | §3.10 |
| `src/styles/{tokens,panel}.css`, `src/styles.css` | < 200 / < 120 / 5 | §3.9 |
| `src/styles/tokens.test.ts` | < 150 | contrast and scale checks (AC-14, AC-15) |
| `src/test/fixtures/*.json`, `src/dev/preview.ts` | — / < 80 | §3.4 |

### 3.13 Contract for section specs (binding for SPEC-0010 to SPEC-0013)

This spec merges first; the others build on these points and do not redefine
them. Each section spec lists, in its own text, the fields and fixtures it
adds.

| Topic | Decision | Section |
| --- | --- | --- |
| Envelope | `PanelSnapshot { seq, atUnix, health, apps, storage }`, fixed here; `AppState.panel_seq`, store keeps only a higher `seq` | §3.1, §3.3 |
| Null | `get_snapshot` → `Option<PanelSnapshot>`; `health` non-null inside; `storage: Option<StorageDto>`; `apps` tagged `pending`/`ready` (+ `unavailable` by SPEC-0011) | §3.1, §3.2 |
| Sub-DTOs | `panel_dto/{health,apps,storage}.rs`, owned by SPEC-0010/0011/0012, extended additively | §3.1 |
| Apps rows | union of top 20 by memory and top 20 by CPU, deduplicated (≤ 40), all rows in memory order (display order from `memoryOrder`/`cpuOrder`); rule owned by SPEC-0011 | §3.1 |
| Forced level | one path: `tray::shown_report(forced, report, processes)` for tray, event and `get_snapshot`; `tray::ForcedLevel` | §3.2 |
| Debug fixtures | panel fixture > section fixture > forced level > real | §3.4 |
| Fetch | on `panel:will-show`; `health:update` only while visible | §3.2, §3.3 |
| Height | natural (uncapped) height; changes SPEC-0002 §3.5 | §3.5 |
| Language | only through `LocaleProvider` / `useT()` | §3.6 |
| Text size | `normal`/`large`/`xlarge` via `applyTextSize()`; root rules in `tokens.css` only; text in `rem` | §3.6, §3.9 |
| Numbers | `src/lib/format.ts` + `src/lib/format-vectors.json`, imported, never recreated | §3.6 |
| Colours | tokens only in `src/styles/tokens.css`, pairs in `tokens.test.ts`; no hex elsewhere | §3.9 |
| Icons | only through `src/components/ui/icons.ts` (lucide-react) | §3.10 |
| Footer | layout, all `footer.*` keys (incl. `footer.openFailed`), the status-line slot and Quit here; SPEC-0012 wires Activity Monitor and Storage links (`system_links.rs`) and renders the status line; SPEC-0013 adds the gear | §3.8 |
| Open guard | `src/hooks/use-open-target.ts` (1 s double-click guard, failure state) for `open_system_settings` and `open_activity_monitor`, added by whichever of SPEC-0010/0012 lands first | §3.8 |
| Section folders | `src/app/sections/<section>/` (`verdict`, `top-apps`, `storage`) | §3.5 |
| Spoken units | `spokenSize` in `format.ts`, `units.*` keys here | §3.6, §3.11 |
| Chip | `tone: "neutral" \| "strained" \| "critical"`, tokens here | §3.9, §3.10 |
| Data text | components that render snapshot strings (app and process names) put them in elements marked `data-user-data` | AC-13 |
| Styling layer | shell and primitive rules live in `panel.css`, imported into `@layer components`; a token utility passed in `className` overrides them; no `!important` | §3.9, §3.10 |
| Permissions | every new command in `build.rs`'s `AppManifest` and granted only to the window that calls it; CSP unchanged (`img-src 'self' data:` already allows icons); no remote origin | §3.2, §3.9 |

## 4. Acceptance criteria

Automated checks run in CI. On-screen checks run on a `bun tauri build --debug`
bundle on this Mac, driven by the agent (screen automation and the log at
`~/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log`). Items marked
**Owner** go to the [owner checklist](../owner-checklist.md).

**Rust (`cargo test`)**
- [x] AC-1: `panel_dto::build`: JSON keys are camelCase (`atUnix`,
      `systemBucketBytes`, `realFree`, `forecastDays`, `memoryBytes`, `cpuPct`,
      `sinceUnix`); `verdict` serialises as `"ok"`/`"strained"`/`"critical"`;
      without a process snapshot `apps` is exactly `{"status":"pending"}`;
      with one, `apps.status` is `"ready"` and `rows` is the deduplicated union
      of the memory and CPU top 20, all rows (CPU-only ones included) in memory
      order (a test snapshot of 30 apps
      where the CPU top 20 holds 5 apps outside the memory top 20 gives 25
      rows, those 5 included); `storage` is `null` when `disk` is `None`;
      `forecastDays` follows `report.forecast`.
- [x] AC-2: Every file in `src/test/fixtures/` deserialises into
      `PanelSnapshot` and serialises back to equal JSON.
- [x] AC-3: Feed logic with a fake emitter: hidden → nothing is built or
      emitted; visible → one emit with the `seq` the publisher wrote; fixture
      mode → no emit, and `get_snapshot` returns the fixture even with a forced
      level set; no report → `get_snapshot` returns `None`. `seq` grows by one
      per publish. `shown_report(Some(Critical), ok_report, procs)` gives a
      Critical verdict whose culprits come from `procs`; with `None` it equals
      the report; `get_snapshot` and the emitted snapshot use it.
- [x] AC-4: `format.rs` tests read `src/lib/format-vectors.json` (SPEC-0006
      AC-6 cases) and still pass.

**Frontend (Vitest)**
- [x] AC-5: Store: `accept(null)` keeps `loading`; a lower or equal `seq` is
      ignored; a higher one replaces; `fail()` with no snapshot → `error`, with
      one → stays `ready`; `accept` after `error` → `ready`; `resetView` bumps
      `viewEpoch`.
- [x] AC-6: Feed hook (mocked `invoke`/`listen`): `panel:will-show` calls
      `get_snapshot`; a valid `health:update` reaches the store; an invalid one
      is dropped with `console.error`; `panel:hidden` bumps `viewEpoch`; all
      listeners are removed on unmount (StrictMode double mount included).
- [x] AC-7: Shell renders `loading`, `error` and `ready` in pt-BR and English;
      `ready` shows the `h1` with the level word ("Pesado" / "Under strain" for
      `snapshot-strained.json`); slots appear in the order verdict, why, apps,
      storage; the footer is outside `main` and present in every status; the
      Quit button calls `quit_breathbar`.
- [x] AC-8: Natural height: with mocked sizes (card 400, scroll client 300,
      content 900) the reported height is 1000; one call per frame with the
      latest value. The computed style of `main.panel-scroll` has zero
      vertical padding (the formula's precondition).
- [x] AC-9: Home view: a test section with local "expanded" state and a
      scrolled body are reset after `panel:hidden` (state collapsed,
      `scrollTop` 0). After that hide, a change of `panel-content`'s size still
      produces a `set_panel_height` call with the new natural height (the
      observed node survives the remount).
- [x] AC-10: Focus: `panel:shown` focuses `main.panel-scroll`; when an update
      removes the focused element, focus returns to `main.panel-scroll`, not
      `body`; a focused row whose key is still present keeps focus across an
      update.
- [x] AC-11: List navigation: ArrowDown/ArrowUp/Home/End move focus among
      `data-nav-item`s with no wrap; keys outside a list are not prevented.
- [x] AC-12: Primitives: `Button` renders `type="button"` with the hit-target
      class; `Section` links `aria-labelledby` to its `h2`; `Meter` exposes
      `role="meter"`, min/max/now, label and value text, and sets `--bb-fill`
      in its style; `Chip` renders text for each of the three tones (`neutral`,
      `strained`, `critical`) with the tone's token class.
- [x] AC-13: No hard-coded user text: rendering every status and fixture with a
      translator that returns `⟦key⟧` leaves no text node that is not a key, a
      number or punctuation. Text inside an element marked `data-user-data`
      (snapshot strings such as app names, rendered by later sections) is
      skipped; section specs mark such elements so this test stays valid as the
      fixtures grow.
- [x] AC-14: Contrast (`tokens.test.ts` reads `tokens.css?raw`): every listed
      pair passes in light, dark, more-contrast light and more-contrast dark —
      text pairs ≥ 4.5:1 (fg, muted, link, level colours on card; fg on button,
      which is also the neutral chip pair; on-accent on accent; strained and
      critical chip fg on chip bg), non-text pairs ≥ 3:1 (focus ring
      and level colours and meter fill on track and card; meter border on
      card). In the two more-contrast blocks, level colours and link on card
      are ≥ 7:1. Colour tokens are hex. No `.tsx`/`.css` file under `src/`
      other than `tokens.css` contains a hex colour literal.
- [x] AC-15: Scale: root sizes are 15 / 17.25 / 19.5 px for the three
      `data-text-size` values; `text-secondary` ≥ 13 px at normal;
      `text-verdict` is 28–32 px at normal; `applyTextSize` sets the attribute;
      `--bb-duration` is `0ms` inside the reduced-motion block.
- [x] AC-16: `format.ts` passes every case in `format-vectors.json`, both
      locales; `formatPercent` takes one argument. `spokenSize`: "6,1 GB" →
      "6,1 gigabytes", "350 MB" → "350 megabytes", "1,2 TB" → "1,2 terabytes",
      "1 MB" (`formatDisk(1 000 000)`) → "1 megabyte", en "6.1 GB" → "6.1
      gigabytes"; text without a known unit is returned unchanged and logs once.
- [x] AC-17: The parity test passes with §3.11's keys; `panel.placeholder` is
      gone from both catalogs and from `src/`.

**On screen and build (agent)**
- [x] AC-18: Live: launched with `BREATHBAR_FORCE_LEVEL=strained`, the open
      panel's heading reads "Pesado" (pt-BR) and the log shows `panel:
      health:update` about every 2 s while open (≥ 25 lines in 60 s), and none
      during 60 s closed; the first `panel: health:update` after an open comes
      within about 1 s of the `panel: toggle (visible false, …)` line that
      opened it (log timestamps in ms, SPEC-0004 §3.13). Relaunched with
      `critical`, it reads "Crítico".
- [x] AC-19: `bun run build` output contains no `preview` module and no fixture
      JSON (`grep` in `dist/`), and `capabilities/main.json` lists only the M0
      permissions, `allow-get-snapshot` and later specs' own entries
      (`allow-get-locale` only while SPEC-0006's loader exists; SPEC-0013 may
      remove it). `build.rs` lists `get_snapshot`; the CSP in
      `tauri.conf.json` is unchanged.
- [ ] AC-20: Fixture `snapshot-critical-long.json` (fixture mode): the panel
      stops at 80% of the screen height, the body scrolls with the trackpad and
      with Page Down after open, the footer stays visible, and the top edge does
      not move while scrolling. *(Agent half passed 2026-12-20; the trackpad
      scroll is **Owner**, see §7.)*
- [x] AC-21: Home view: scroll down, press Esc, reopen: the panel opens at the
      top. The first frame shows no jump (screenshot right after the click).
      *(Verified 2026-12-20 through the Reopen path (`open <bundle>`, the same
      `panel::show` the click calls) instead of a status-item click, as AC-20's
      agent half; see §7.)*
- [x] AC-22: Keyboard only: after opening, Tab visits every interactive element
      top to bottom with a visible focus ring, and Esc closes.
- [x] AC-23: Browser preview (`bun run dev`, Browser pane): screenshots of
      `?fixture=snapshot-strained` in light and dark (emulated) at the three
      text sizes; no clipped or overlapping text, the footer fits at `xlarge`.
- [x] AC-24: Memory (NFR-1, M3 exit): open and close the panel 5 times, then
      leave it closed 10 minutes. `footprint` of Breathbar plus the WebKit
      processes that started with it (pids diffed before/after launch) is
      < 150 MB. Repeated at the M3 exit with every section in place.
- [ ] AC-25: The debug bundle's Web Inspector console shows no CSP violation and
      no `TypeError` (`freezePrototype` with Zustand) while opening, updating,
      scrolling and closing. The agent tries this through Inspect Element; if it
      cannot, **Owner**.

**Owner**
- [ ] AC-26: **Owner** — VoiceOver: the heading is read first, sections are
      announced by their headings, footer buttons by name, and live updates
      every 2 s are **not** announced.
- [ ] AC-27: **Owner** — light and dark judgement on the real panel, and with
      Accessibility › Display › Increase contrast and Reduce motion turned on.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 … AC-4 | `cargo test` (`panel_dto`, `panel_feed`, `i18n::format`) | yes |
| AC-5 … AC-17 | Vitest: `panel-store`, `use-panel-feed`, `panel-app`, `use-panel`, `use-list-navigation`, `ui/*`, `tokens`, `format`, `locales` tests | yes |
| AC-18 … AC-25 | agent on a debug bundle / dev server; results, log excerpts and screenshots in §7 | no |
| AC-26, AC-27 | owner checklist | no |

## 6. Risks and open questions

- **Hidden WebView and rendering.** WebKit may not run `requestAnimationFrame`
  or `ResizeObserver` while the window is ordered out, so the home-view reset's
  height report may arrive only after show, moving the bottom edge once. AC-21
  checks it; if it shows, report the height synchronously in the
  `panel:hidden` handler (`getBoundingClientRect`) as well.
- **`role="meter"` in VoiceOver.** WebKit maps ARIA 1.2 `meter`, but how
  VoiceOver reads it is unverified (AC-26). Fallback: `role="img"` with the same
  `aria-label` text, decided per section spec.
- **Apps rows and payload (decided).** Top 20 by memory alone would miss a busy
  app with little memory in the CPU view, so `rows` is the union of the memory
  and CPU top 20 (≤ 40, §3.1). SPEC-0011 owns the rule and adds per-row detail;
  it bounds the payload in its own AC.
- **Sub-DTO growth in parallel PRs.** SPEC-0010, 0011 and 0012 each edit their
  own `panel_dto/*.rs` file, so Rust conflicts are limited to `build`'s
  parameter list; the shared fixtures and `ipc.ts` still conflict, trivially.
  Rule: additive only, one sub-DTO per spec, envelope fixed (§3.13).
- **Meter track contrast (decided, review finding).** Whether WCAG 1.4.11
  requires a meter's empty track to reach 3:1 is debated, since the value is
  also given as text. Decided to add the always-on `--bb-meter-border`
  (≥ 3:1) anyway: it costs one token and makes the scale readable for
  low-vision users.
- **Data text in AC-13.** Exemption by `data-user-data` marker rather than by
  collecting fixture strings, so a section that forgets the marker fails
  loudly instead of passing by accident.
- **Text size at `xlarge` in a 360 pt card.** Spacing in `rem` grows with the
  text, leaving about 318 px for content. Sections must wrap, not clip (AC-23,
  and each section spec's own check).
- **lucide-react's pace.** It publishes daily; the 7-day rule pins an older
  minor, which is fine. If more than ~10 icons are ever needed, review the size.
- **Fixture mode in release.** Gated by `cfg(debug_assertions)`; AC-3's test
  runs in debug, so a review checks the gate.

## 7. Verification

Run on 2026-12-20, branch `spec/0009-panel-shell`, macOS 27 (this Mac, dark
appearance, storage Critical so the real verdict is Critical).

| AC | Result |
| --- | --- |
| AC-1 … AC-4 | `cargo test --locked`: `panel_dto::tests` (JSON shape, verdict words, 30-app union → 25 rows in memory order, forecast days, fixtures round-trip), `panel_feed::tests` (8 cases with a fake sink), `i18n::format::tests` reading `format-vectors.json`. 223 passed, 11 ignored (agent checks). `cargo fmt --check` and `clippy --all-targets -D warnings` clean |
| AC-5 … AC-17 | `bun run test`: 13 files, 219 tests pass (store, feed, shell statuses in both locales, natural height 400/300/900 → 1000 and zero `panel-scroll` padding, home view + observer survives remount, focus rescue, list navigation, primitives, AC-13 `⟦key⟧` walk over every status and fixture, contrast in four modes, scale, format vectors, parity) |
| AC-18 | `open -n --env BREATHBAR_FORCE_LEVEL=strained --env BREATHBAR_LOCALE=pt-BR`; reopened with `open` (Reopen → show). Heading "Pesado" (screenshot). 31 `panel: health:update` lines in ~62 s open, at 2.000 s intervals (seq 2…32); after Esc, 0 in the next 60 s while the sampler logged 12 runs. The Reopen path logs no `panel: toggle` line, so timing was taken from the will-show `ipc: get_snapshot -> seq=1` at 16:43:15.968: first update at 16:43:15.996 (28 ms). Relaunched with `critical`: "Crítico" |
| AC-19 | `bun run build`: `dist/assets` has one JS and one CSS file; no `startPreview`, `mockIPC` or fixture strings. `capabilities/main.json` = M0 permissions + `allow-get-locale` + `allow-get-snapshot`; `build.rs` lists `get_snapshot`; `tauri.conf.json` unchanged |
| AC-20 | **Agent half passes, trackpad half Owner** (O-7 follow-up, 2026-12-20, branch `o7/checks-0009`, own debug bundle with every `BREATHBAR_*` data override in a temp folder, `onboarded: true`, pt-BR, `BREATHBAR_PANEL_FIXTURE=…/snapshot-critical-long.json`; this Mac's visible frame 1710×982 pt, dark). With SPEC-0010/0011/0012/0020's sections in place the fixture now overflows: the panel window (CGWindowList bounds of the debug pid's layer-25 window) is **786 pt = 0.8 × 982** tall, top at y 38, and the screenshot shows the body cut under a fixed footer (Monitor de Atividade · Ajustes de Armazenamento, Ajustes, Sair do Breathbar). **Page Down after open:** a Page Down key event posted to the debug pid only (`CGEvent.postToPid`, keycode 121, focus on `main.panel-scroll` from `panel:shown`) scrolled the body to its end ("O que mais ocupa espaço … Detalhes" visible, verdict gone); window bounds stayed 392×786 at y 38 before, during (sampled 5× while scrolling) and after, footer unchanged. Same result in the Vite preview (Chromium, 400×700, mocked IPC): `scrollTop` 0 → 220 (= scrollHeight 813 − clientHeight 593), card top 8 and footer top 601.75 unchanged. **Not done: trackpad.** Synthetic scroll-wheel events posted to the pid did not scroll (wheel events are routed by the real cursor, which the agent may not move on the owner's desktop), and a posted wheel is not a trackpad gesture anyway. **Owner:** open the panel with a debug bundle in fixture mode (or any real state whose content passes 80 %), two-finger scroll the body up and down; pass if it scrolls, the footer stays and the top edge does not move |
| AC-21 | **Pass** (O-7 follow-up, 2026-12-20, same debug bundle and fixture as AC-20). Three cycles: Page Down to the end of the body (screenshot: verdict scrolled away), Esc posted to the pid (`panel: hide requested (Escape)`), reopen with `open <debug bundle path>` (Reopen → `panel::show`, the same function the status-item click calls; a click on the status item was not posted because the agent may not move the owner's cursor, and `open` by path was first checked on two same-ID test apps to reach only the instance at that path, never `/Applications/Breathbar.app`). Captures of the panel window started in parallel with `open` (the first one taken while the window was already on screen, then about every 60 ms): every frame, the first included, shows the top of the body ("Crítico" heading, verdict, why), never the scrolled position. Window bounds: the first two samples were 390×782 at y 40 and 392×788 at y 37 (AppKit's show animation scaling width and height together, the content inside identical), then 392×786 at y 38 for the rest, the same frame as before the hide, so no bottom-edge move from a late height report (§6 risk not seen) |
| AC-22 | System Events Tab after open: the focus ring is on "Sair do Breathbar" (the only interactive element now); Esc logged `panel: hide requested (Escape)` |
| AC-23 | Dev server + Browser pane, `?fixture=snapshot-strained`: light normal/xlarge, dark normal/large(en)/xlarge; heading and footer fit, nothing clipped or overlapping; computed colours match the tokens |
| AC-24 | Debug bundle, WebKit pids diffed before/after launch (3 new: WebContent, GPU, Networking). Opened (Reopen) and closed (Esc) 5 times, then 10 min closed. `footprint`: Breathbar 23 MB (peak 28), WebContent 18 MB, GPU 11 MB, Networking 5.2 MB — **57 MB total** < 150 MB. Repeat at the M3 exit with every section |
| AC-25 | **Owner**: the agent cannot open Inspect Element without screen control. The panel rendered, accepted live updates and closed without visible breakage |
| AC-26, AC-27 | **Owner** (owner checklist) |

## 8. Implementation log

- **Dependencies:** `zustand ^5.1.0` (one store shared by four sections, in the
  AGENTS.md stack, ~1 KB); `lucide-react 1.91.0` (icon set named by the
  architecture overview, per-icon SVG components, no CSP change), the newest
  1.x published ≥ 7 days before 2026-12-20 (2026-12-12).
- **Deviations (all within the contract of §3.13):**
  - `emit_live` builds from the `AppState` clone the sampler passes to
    `publish` (same tick's sample and processes) instead of cloning
    `processes` again inside the lock; the lock only writes `health` and bumps
    `panel_seq`.
  - `TrayPublisher` moved from `tray/mod.rs` to `tray/publisher.rs` (400-line
    rule); `tray::TrayPublisher` still resolves.
  - `panel_dto` declares `pub mod health; pub mod apps; pub mod storage;` so the
    section types are reachable without unused re-exports.
  - The light more-contrast block is `@media (prefers-contrast: more) and
    (prefers-color-scheme: light)`, so its light values never leak into dark.
  - `getSnapshot` runs `isPanelSnapshot` on the reply and rejects an invalid one
    (→ `fail()`), the same guard as `health:update`.
  - Test hooks: `PanelApp`/`PanelShell` accept optional `sections` (slot
    content), `LocaleProvider` an optional `translate` (AC-13).
  - The footer's status line is rendered now, empty, inside
    `data-footer-slot="links"` (keyed by `viewEpoch`); SPEC-0012 replaces the
    slot with `FooterLinks`. The gear slot is `data-footer-slot="settings"`.
  - `format-vectors.json` adds `[1000000, "1 MB"]` and `[0.4, "0%"]` to
    SPEC-0006's cases; `u64::MAX` stays a Rust-only test (not exact in JS).
  - `vite.config.ts`: `test.css.include` so `?raw` CSS imports are not empty.
- **Code review fixes (2026-12-20):**
  - One `seq`, one set of data: `panel_feed::record` also stores the sample
    and processes the report was computed from (`AppState.panel_source`), and
    `get_snapshot` builds from those instead of `latest`/`processes`, which the
    sampler writes before the report for them exists. Test:
    `snapshot_pairs_the_report_with_its_own_sample`.
  - Height: `usePanel` also observes `main.panel-scroll`, so a footer that
    grows inside a capped card (the scroll area shrinks, card and content do
    not) reports the larger natural height. The test `ResizeObserver` now
    delivers only to observed targets. Test: "reports a taller natural height
    when the footer grows inside a capped card".
  - Cascade: `panel.css` is imported with `layer(components)`, below Tailwind's
    `utilities`, so a utility in a primitive's `className` overrides the
    primitive's own rule (unlayered rules beat every layer). Test:
    `src/styles/layers.test.ts`.
- **Docs updated:** overview (layout, IPC, flow), SPEC-0002/0006/0007 §9, UX
  spec §3 footer mock, roadmap, specs README, owner checklist, CHANGELOG,
  devlog [2026-12-20-spec-0009](../devlog/2026-12-20-spec-0009.md).
- **Docs to update in the implementation PR:** overview (IPC table:
- **Docs to update in the implementation PR:** overview (IPC table:
  `get_snapshot` payload, `health:update` = `PanelSnapshot`, fetch on
  `panel:will-show`; repository layout: `styles/`, `stores/`, `dev/`);
  SPEC-0002 §3.5 height contract (natural, uncapped height) in its §9; SPEC-0006
  §3.3 follow-up closed (TS port, shared vectors) and §3.10 (`ForcedLevel`,
  `shown_report`) in its §9; SPEC-0007 §3.10 (`render` calls `shown_report`);
  UX spec §3 (footer `Sair do
  Breathbar`); roadmap SPEC-0009 checkbox; specs README row; owner checklist
  (AC-25 if needed, AC-26, AC-27); devlog; `CHANGELOG.md` not needed (no
  release).

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M3 planning. Decisions: `seq` in `PanelSnapshot` and `AppState.panel_seq`; `storage: Option`; shown (forced) report for the panel; fetch on `panel:will-show`; natural-height report; three text sizes; TS port of `format.rs` with shared vectors; footer outside the scroll area; home-view reset by remount on hide; Zustand 5 and lucide-react; no Base UI; debug fixture mode and dev browser preview |
| 2026-12-20 | Revised after independent review | `apps` becomes tagged `AppsDto` (`pending`/`ready`, `systemBucketBytes` inside; SPEC-0011 adds `unavailable`); rows = union of memory and CPU top 20 (`TOP_PER_ORDER`, replaces `MAX_APP_ROWS`); `panel_dto/{health,apps,storage}.rs` submodules; `health` non-null, no-report → `None` snapshot; `shown_report(forced, report, processes)` with `tray::ForcedLevel` as the only forced path; debug-override precedence; ResizeObserver target kept stable (`key` on inner `panel-view`); zero padding on `panel-scroll`; staleness of the will-show reply restated; `format.ts` signatures and vector file format fixed, owned here; text-size rules only in `tokens.css`; footer keys and gear icon binding; all colour tokens only in `tokens.css`, more-contrast values (levels ≥ 7:1), always-on `--bb-meter-border`; AC-13 `data-user-data` exemption; AC-19 tolerates `get_locale` removal; §3.13 contract table; merge order 0009 → 0010/0011/0012 → 0013 |
| 2026-12-20 | Implementation (§8): publisher in `tray/publisher.rs`; emit from the publish clone; `pub mod` sub-DTOs; light more-contrast media query scoped to light; guarded `getSnapshot`; `sections`/`translate` test hooks; footer slots; AC-20/AC-21 partial until SPEC-0011 adds rows | Implementation |
| 2026-12-20 | Cross-spec consistency pass (M3) | Row order stated once for 0009 and 0011 (all rows in memory order; display order from `memoryOrder`/`cpuOrder`); `footer.openFailed` and the footer status-line slot moved here from SPEC-0012 (all `footer.*` keys owned here); `Chip` tone set fixed (`neutral`/`strained`/`critical`) with `--bb-chip-critical-*` tokens and the more-contrast chip border, pairs in AC-14; more-contrast `--bb-level-*` values stated as the only ones; `spokenSize` and `units.*` keys added as the single spoken-unit helper (replacing SPEC-0011's `units.*` and SPEC-0012's `storage.unit.*`); section folder convention `src/app/sections/<section>/`; shared `use-open-target.ts` hook named in the contract table |
| 2026-12-20 | Code review fixes | `AppState.panel_source`: `get_snapshot` builds from the report's own sample and processes, so one `seq` names one set of data; `usePanel` also observes `main.panel-scroll` (footer growth in a capped card); `panel.css` in `@layer components` so utilities override primitives (§3.13 row) |
| 2026-12-20 | Changed by SPEC-0011 | `build` gains `processes_unavailable: bool` (from `AppState`, read in the same lock), passed to `apps::build(sample, processes, processes_unavailable)`; the `apps` slot renders `TopAppsSection` |
| 2026-12-20 | Changed by SPEC-0012 (bug fix) | §3.5 natural height: `usePanel` uses the scroll area's fractional ResizeObserver height instead of the rounded `scroll.clientHeight`; the rounding could leave the window up to 0.5 px short, show a legacy scroll bar, narrow the content and resize in a loop (SPEC-0012 §8, regression test in `use-panel.test.ts`). The footer status line gets `flex-basis: 100%` so it sits under the links row |
| 2026-12-20 | Changed by SPEC-0014 | §3.1: `build` gains a last argument `quit: &QuitInputs` (tracker phases and the deny context), passed to `apps::build`; `get_snapshot` and the visible `health:update` path build it outside the `AppState` lock, never while hidden or in fixture mode. §3.10: `Button` gains `variant: "danger"` (`--bb-chip-critical-bg`/`-fg`, 1 px `--bb-fg` border under more contrast), a dimmed `:disabled` look, and takes `ref` (React 19 `ComponentPropsWithRef`). `panel-store.resetView()` also resets `quit-store` | Quit and force quit (SPEC-0014 §3.2, §3.7) |
| 2026-12-20 | Changed by SPEC-0022 | §3.8 gains the update slot above the links (`footer-update.tsx`, `update.*` keys owned by SPEC-0022); `PanelFooter` mounts `useUpdateFeed` | In-app updater (SPEC-0022 §3.7) |
| 2026-12-20 | O-7 follow-up: AC-20 and AC-21 re-run with SPEC-0010/0011/0012/0020's sections on an own debug bundle in fixture mode (`snapshot-critical-long.json`). AC-20: 80 % cap (786 of 982 pt), Page Down after open, fixed footer and fixed top edge pass; the trackpad half is moved to the owner (a synthetic wheel event cannot be routed without moving the owner's cursor). AC-21 passes (opens at the top on the first captured frame, no frame change after the show animation). Status header lists AC-20's trackpad half as an owner check | Requirements sweep O-7 (`docs/process/requirements-sweep-v1.0.md`) |
| 2026-12-21 | AC-21 box notes that it was verified through the Reopen path (`open <bundle>` → `panel::show`) instead of a status-item click | Review finding: the box was ticked without saying the click was substituted |
