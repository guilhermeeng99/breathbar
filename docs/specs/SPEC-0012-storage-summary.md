# SPEC-0012: Storage summary

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending: AC-15 footer links from the icon, AC-16 keyboard on the bundle, AC-19); the bar, headline, chip, forecast line, Detalhes and manage button superseded by [SPEC-0025](SPEC-0025-visual-refresh.md), so AC-12 and AC-20 are dropped (2026-12-21) |
| Milestone | M3 |
| Requirements | FR-16; FR-18 (the two "open" targets, System Settings › Storage and Activity Monitor, and the footer links that call them); supports FR-12 (SPEC-0010's storage suggestion), FR-20 (live refresh), FR-62 (layout at the three text sizes), FR-63, NFR-3 (panel "available" matches Finder), NFR-4, NFR-5, NFR-6, NFR-10 |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md), [ADR-0006](../architecture/decisions/0006-storage-thresholds.md) |
| Depends on | SPEC-0004 (`DiskSample`), SPEC-0006 (catalog, `format_disk` rules, `tray.reason.diskLow/diskFull`, `BREATHBAR_TRAY_MODE` until SPEC-0013), SPEC-0007 (`HealthReport.dims.storage`, `DiskFull.by_real_free`), SPEC-0008 (`HealthReport.forecast`, `BREATHBAR_DISK_HISTORY`, `history_path`), SPEC-0009 (panel shell, `panel-store`, `PanelSnapshot` with `seq` and `storage: Option<StorageDto>`, `get_snapshot`/`health:update`, `tray::shown_report()`, `src/styles/tokens.css` and its contrast test, `Section`/`Button`/`Chip` primitives, `LocaleProvider`/`useT()`, `src/lib/format.ts`, footer layout and keys, home-view reset). **Merge order:** SPEC-0009 first; then SPEC-0010, 0011 and 0012 in any order (each adds only fields to its own sub-DTO and the fixtures; this spec's additions are listed in §3.2); then SPEC-0013 |
| Branch / PR | `spec/0012-storage-summary` / #25 |
| Created / Done | 2026-12-20 / — (implemented 2026-12-20; open: AC-15 (footer links from the icon), AC-16 (keyboard on the bundle), AC-19, all owner) |

## 1. Summary

The panel's **Armazenamento** section: one stacked bar (used / space macOS frees
on its own / free), Finder's free number with the disk size, and the disk-full
forecast when SPEC-0008 produced one. The UX spec §3 mock, with the M3
contract's manage button added in the section header (the M5 category line is
left out). The mock shows the header wrapped, as it is at Large and Muito
grande; at Normal the button sits on the heading line when it fits:

```text
│  Armazenamento                       │
│  [Gerenciar armazenamento]           │
│  ▓▓▓▓▓▓▓▓▓▓▓▓▓▓░░▒  38 GB livres     │
│  de 494 GB · enche em ~12 dias       │
```

When storage is Critical only because the *real* free space is low (Finder still
counts purgeable space), the headline switches to the real number and one note
explains why, matching the tray ("Disco: 3,0 GB realmente livres"). When storage
is Low or Critical a small chip names it in words ("Disco quase cheio" / "Disco
cheio"). A collapsed **Detalhes** disclosure holds the legend with the three
values. A **Gerenciar armazenamento** button opens System Settings › Storage
through a new Rust command, `open_system_settings { pane }`, that accepts only a
fixed list of panes; a sibling `open_activity_monitor` serves the footer (FR-18),
whose two links this spec wires into SPEC-0009's footer layout. The WebView never
opens a URL itself, and no dependency, plugin or CSP change is added.

## 2. Scope

**In scope**
- The fields this spec adds to SPEC-0009's minimal `StorageDto` (`level`,
  `by_real_free`) and its builder in `panel_dto/storage.rs` (§3.2).
- Pure TS helpers `src/lib/storage.ts`: segments, the headline choice and the
  spoken (long-unit) meter text (§3.3).
- `StorageSection` and `StorageBar` components, the level chip, the Detalhes
  disclosure, the manage button, the error and "unavailable" states (§3.4–§3.6).
- `FooterLinks`: the footer's **Monitor de Atividade** and **Ajustes de
  Armazenamento** buttons, placed in SPEC-0009's footer layout with its keys
  (§3.7).
- `src-tauri/src/system_links.rs`: `open_system_settings { pane }` and
  `open_activity_monitor`, their ACL entries and tests; `HideReason::Handoff`
  (§3.8).
- Storage colour tokens in `src/styles/tokens.css` and their contrast pairs;
  section rules in `src/styles/storage.css` (§3.5).
- The `storage.*` catalog keys in both locales (§3.9). `footer.openFailed`,
  the footer status-line slot and the spoken-unit keys (`units.*`) are
  SPEC-0009's; this spec only uses them.
- A debug-only disk override, `BREATHBAR_FAKE_DISK`, so the Low, Critical and
  real-free states can be driven on screen (§3.10).

**Out of scope**
- Category rows, "Mostrar no Finder", "Lugares que não consigo ver" (FR-17, FR-33,
  FR-42: SPEC-0018–0020, M5). The section leaves room below line 2 for them.
- The panel shell, section order, scroll container, focus order, home-view reset,
  the footer layout, its keys and Quit (SPEC-0009); the gear (SPEC-0013).
- The reason sentence `reason.storage.forecast*` (SPEC-0010) and the verdict
  card's storage suggestion button (SPEC-0010; it calls
  `open_system_settings { pane: "storage" }`).
- The Full Disk Access pane (`fullDiskAccess`): added by SPEC-0019 as a second
  `SettingsPane` variant.
- Any change to storage thresholds, levels or the forecast (SPEC-0007/0008).

## 3. Design

### 3.1 Files

| File | Content | Size |
| --- | --- | --- |
| `src-tauri/src/panel_dto/storage.rs` (declared `mod storage;` from SPEC-0009's `panel_dto.rs`) | the added `StorageDto` fields, `StorageLevelDto`, `StorageDto::build` + tests | ~120 |
| `src-tauri/src/health/rules.rs` (SPEC-0007's storage bands) | `pub fn by_real_free(level, available) -> bool`, the one predicate shared by the engine and the DTO, re-exported as `health::by_real_free` | +10 |
| `src-tauri/src/system_links.rs` | `SettingsPane`, `settings_url`, `open_system_settings`, `open_activity_monitor`, main-thread helper, tests | ~160 |
| `src-tauri/src/sampler/disk.rs` | + `parse_fake_disk`, `history_path_for` and tests (§3.10) | +60 |
| `src-tauri/src/commands.rs`, `lib.rs`, `build.rs`, `capabilities/main.json`, `panel.rs` | register, ACL, `HideReason::Handoff`, the debug-only override block | small |
| `src/lib/ipc.ts` | + `StorageLevel`, the added `StorageDto` fields, `SettingsPane`, `openSystemSettings`, `openActivityMonitor` wrappers | +30 |
| `src/lib/storage.ts` (+ `.test.ts`) | `storageSegments`, `storageHeadline`, `meterText` | ~120 |
| `src/app/sections/storage/storage-section.tsx` (+ `.test.tsx`) | section | ~180 |
| `src/app/sections/storage/storage-bar.tsx` | the meter | ~70 |
| `src/app/footer-links.tsx` (+ `.test.tsx`) | the two footer buttons and SPEC-0009's footer status line (slot and `footer.openFailed` key are SPEC-0009's) | ~80 |
| `src/hooks/use-open-target.ts` (+ `.test.ts`) | shared 1 s guard and failure state for the open commands (§3.4, §3.7), only if this PR lands before SPEC-0010 | ~50 |
| `src/styles/tokens.css` | + storage tokens (light, dark, more contrast) | +15 |
| `src/styles/tokens.test.ts` | + the pairs of §3.5 in AC-14's table | +20 |
| `src/styles/storage.css` (imported by `src/styles.css`) | bar, stripes, header and row wrapping rules (`var()` only, no hex) | ~70 |
| `src/test/fixtures/*.json` | `storage` objects gain `level` and `byRealFree`; + `snapshot-storage-realfree.json` | small |
| `locales/pt-BR.json`, `locales/en.json` | `storage.*` | +25 each |

Section components follow the one M3 convention, `src/app/sections/<section>/`
(SPEC-0009 §3.5; SPEC-0010 uses `sections/verdict/`, SPEC-0011
`sections/top-apps/`); `footer-links.tsx` is a panel-level component and stays
in `src/app/`. No new Rust crate, no new npm package, no new Cargo feature
(`NSWorkspace`, `NSURL`, `NSString` are already enabled).

### 3.2 `StorageDto` (Rust → UI)

SPEC-0009 lands the minimal `StorageDto { capacity, available, real_free,
forecast_days }` and `PanelSnapshot.storage: Option<StorageDto>` (`None` while
`Sample.disk` is `None`). This spec **adds** two fields and the builder; nothing
is renamed or removed:

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageDto {
    pub capacity: u64,              // NSURLVolumeTotalCapacityKey on "/"           (SPEC-0009)
    pub available: u64,             // Finder's number (important usage)            (SPEC-0009)
    pub real_free: u64,             // statfs("/System/Volumes/Data")               (SPEC-0009)
    pub forecast_days: Option<u32>, // report.forecast (already gated: None while Critical) (SPEC-0009)
    pub level: StorageLevelDto,     // report.dims.storage.level                    (added here)
    pub by_real_free: bool,         // health::by_real_free(level, available)       (added here)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StorageLevelDto { Ok, Low, Critical }

impl StorageDto {
    /// None until the sampler has a DiskSample (SPEC-0004: both reads succeeded once).
    /// `report` is the shown report SPEC-0009's `build` receives (tray::shown_report).
    pub fn build(disk: Option<&DiskSample>, report: &HealthReport) -> Option<StorageDto>;
}
```

- SPEC-0009's `panel_dto::build` calls `storage::build(sample.disk.as_ref(),
  report)`; its inline `forecast_days` line moves here.
- `report` is always present: `get_snapshot` returns `None` and no event is sent
  before the first report (SPEC-0009 §3.2).
- **Forced level.** `report` is `tray::shown_report()`'s result. Under
  `BREATHBAR_FORCE_LEVEL`, `HealthReport::forced` keeps `dims.storage` and
  `forecast` real (SPEC-0007 §3.10), so the section always shows the real disk
  state, as the tray's disk badge does.
- `by_real_free` uses the engine's own predicate (SPEC-0007 §3.5: storage Critical
  and `available ≥ STORAGE_CRITICAL_AVAILABLE`), moved into one `pub fn` so the
  tray, the reasons and the panel can never disagree. It is computed from `dims`,
  not from `reasons`.
- Bytes are JSON numbers. Disk sizes stay far below 2⁵³ B (9 PB), so a JS `number`
  is exact.
- Freshness comes from SPEC-0004's open cadence: `available` is read on panel
  open (then every 300 s), `real_free` every 10 s. `health:update` (every 2 s while
  visible) carries the current values; the store keeps only a higher `seq`
  (SPEC-0009), and the section re-renders from it.
- **Fixtures.** SPEC-0009's fixtures gain `level` and `byRealFree` in each
  `storage` object; this spec adds `snapshot-storage-realfree.json` (storage
  `level` `critical`, `byRealFree: true`, available 400 GB, real free 3 GB).
  Its `health` block is: verdict `critical`; once SPEC-0010 is merged (before
  or after this PR), `reasons` is exactly one `diskFull` reason (severity
  `critical`, dimension `storage`, `byRealFree: true`, `value` 3 000 000 000,
  `temporary: false`, `appKey: null`, no culprits). The file must satisfy
  SPEC-0010 AC-4's rules whenever SPEC-0010 is merged. SPEC-0009's Rust
  round-trip test covers it.

### 3.3 Pure helpers (`src/lib/storage.ts`)

```ts
export type Segments = { used: number; purgeable: number; free: number }; // bytes, sum = capacity
export function storageSegments(s: StorageDto): Segments;
export type Headline = { kind: "available" | "realFree"; bytes: number };
export function storageHeadline(s: StorageDto): Headline;
export function meterText(s: StorageDto, locale: Locale, t: T): string;
```

`storageSegments` clamps first, so odd inputs never draw a broken bar:
`cap = capacity`, `avail = min(available, cap)`, `real = min(realFree, avail)`;
`used = cap − avail`, `purgeable = avail − real`, `free = real`. "Purgeable" here
is an estimate (Finder's number minus what is free right now: purgeable files,
local snapshots, caches macOS may drop); the UI never calls it exact.
`capacity == 0` → all zeros and the bar is not drawn (§3.4).

`storageHeadline`: when `byRealFree` **and** `realFree < available`, it returns
`{ kind: "realFree", bytes: realFree }`; otherwise `{ kind: "available", bytes:
available }`. This is SPEC-0006's "shown free" rule, so the panel headline
equals the tray title and the tooltip's disk line. The `realFree < available`
guard covers SPEC-0007's hysteresis: storage can stay Critical with available
≥ 10 GB (below the 15 GB exit) while real free is not lower than available; then
there is nothing macOS still has to clear, and "realmente livres" plus the note
would be false. The section then shows the plain "{free} livres" headline and no
note (§3.4); the bar's purgeable segment is 0 in the same case.

Byte text uses `formatDisk(bytes, locale)` from SPEC-0009's `src/lib/format.ts`
(decimal units, **rounded down**, tested with the shared
`src/lib/format-vectors.json`). This spec adds no formatter to that file.

**Spoken text** (UX §8 writes units out: "6,1 gigabytes, 38% da memória").
Spoken sizes are `spokenSize(formatDisk(bytes, locale), t)`, SPEC-0009's one
spoken-unit helper with its `units.*` keys ("38 gigabytes", "1 megabyte"); this
spec defines no unit keys. Same round-down rule as the visible text, no `Intl`
(SPEC-0010 found ICU output differs between Node and WebKit). `meterText` fills
`storage.meterText` with those spoken values and `percent = formatPercent(used /
capacity × 100)`, and when `level` is not Ok appends ". " and the level words
(`tray.reason.diskLow` / `tray.reason.diskFull`).

### 3.4 Section layout and states (`storage-section.tsx`)

Reads `usePanelStore((s) => s.snapshot?.storage ?? null)` and `useT()` /
`useLocale()` from SPEC-0009's `LocaleProvider`. Built on SPEC-0009's `Section`
(heading `storage.title`, header actions = the manage `Button` variant `link`).
Markup (semantic, NFR-5):

```text
<section aria-labelledby="storage-title">
  <header flex-wrap> <h2 id="storage-title">Armazenamento</h2>  <button>Gerenciar armazenamento</button> </header>
  <div row flex-wrap> <StorageBar/>  <p class="headline">38 GB livres [<Chip>Disco quase cheio</Chip>]</p> </div>
  <p class="secondary">de 494 GB · enche em ~12 dias</p>
  [<p class="note">…real-free note…</p>]
  <button aria-expanded aria-controls="storage-details">Detalhes</button>
  [<dl id="storage-details"> legend rows </dl>]
  <p role="status" aria-live="polite">{"" | storage.openFailed}</p>   ← always in the DOM
</section>
```

| State | Headline | Line 2 | Note | Chip | Bar |
| --- | --- | --- | --- | --- | --- |
| `storage == null`, < 15 s visible | — | `storage.reading` ("Lendo o disco…") | — | — | not drawn |
| `storage == null`, ≥ 15 s visible | — | `storage.unavailable` | — | — | not drawn |
| normal | `storage.free` "{free} livres" (available) | `storage.of` "de {capacity}" | — | — | drawn |
| + `forecastDays` | same | `storage.of` + " · " + `storage.forecast` ("enche em ~{days} dias"; `forecastOne` when 1) | — | — | drawn |
| level Low | as normal | as normal | — | `tray.reason.diskLow` (tone strained) | drawn, used in Low colour |
| level Critical | as normal | as normal | — | `tray.reason.diskFull` (tone critical) | drawn, used in Critical colour |
| `byRealFree` and `realFree < available` | `storage.freeReal` "{free} realmente livres" (realFree) | `storage.of` | `storage.realFreeNote` | `tray.reason.diskFull` | drawn |
| `byRealFree` and `realFree ≥ available` | `storage.free` (available) | `storage.of` | — | `tray.reason.diskFull` | drawn |
| `capacity == 0` | as normal | as normal | — | as level | not drawn (logs `console.error` once) |

- **Unavailable.** SPEC-0004 keeps `DiskSample` `None` until both disk reads
  succeed; if one keeps failing, "Lendo o disco…" would be a silent fallback
  (AGENTS.md). While `storage` is `null`, the section listens to `panel:shown`
  and starts a 15 s timer from it (not from mount: the sampler reads `available`
  on open, and the section remounts on every hide). When it fires with `storage`
  still `null`, the line switches to `storage.unavailable` and logs
  `console.error("storage: no disk sample after 15 s")` once per mount. A later
  snapshot with storage replaces it with the normal state.
- Line 2's forecast part never appears with `byRealFree` (the forecast is gated
  off while storage is Critical, SPEC-0008 §3.5); the component still checks both,
  as the tray view does.
- **Sizes and wrapping.** Headline in `text-body` (15 px × text size), semibold,
  `.tabular`; line 2, note and legend in `text-secondary` and `--bb-muted`. All
  text sizes and text spacing are in `rem`. The bar takes the remaining width
  of row 1 (`flex: 1`, min 96 px); the headline does not wrap internally. At
  Large (×1.15) and Muito grande (×1.3), SPEC-0009's root sizes, when the row no
  longer fits the headline wraps below the bar (`flex-wrap`), never clips. The
  header also uses `flex-wrap`: when heading and button do not fit on one line,
  the button wraps under the heading, left-aligned.
- **Level in words (NFR-5, never colour alone).** The verdict card and reasons
  can leave the disk unnamed (at most 3 reasons, FR-13; a Strained `DiskLow` can
  be cut by Critical memory, CPU or thermal reasons). So when `level` is Low or
  Critical, the section shows SPEC-0009's `Chip` next to the headline with the
  tray's words (`tray.reason.diskLow` "Disco quase cheio" / `tray.reason.diskFull`
  "Disco cheio"), tone `strained` / `critical`, and the meter's value text ends
  with the same words (§3.3). Ok shows no chip.
- **Detalhes** is a `Button` (min height `--bb-hit`, ≥ 28 px) with
  `aria-expanded`/`aria-controls`; collapsed by default and collapsed again on
  every reopen through SPEC-0009's home-view reset (the content is remounted on
  `panel:hidden`, keyed by `viewEpoch`; the state is plain local state). Inside,
  a `<dl>` with three rows, each with a swatch matching its bar segment (the
  purgeable swatch striped): `storage.legend.used` + used,
  `storage.legend.purgeable` + purgeable, `storage.legend.free` + free. Rows with
  0 bytes are still listed. The word "purgeable" appears only here (UX spec §6:
  technical words only inside Detalhes).
- **Manage button** (`storage.manage`): `Button` variant `link` in the header,
  hit target `--bb-hit` (≥ 28 px). Click → `openSystemSettings("storage")`
  through the shared hook `src/hooks/use-open-target.ts` (named identically in
  SPEC-0010 §3.6: `useOpenTarget(open)` → `{ trigger, failed }`, 1 s guard,
  `console.error` on rejection; owned by **whichever of SPEC-0010 and SPEC-0012
  lands first**, the other reuses it). On success Rust hides the panel (§3.8).
  On rejection (`failed`), the text `storage.openFailed` is set in the status
  line. The status element is
  rendered empty from the first render (a live region inserted together with its
  text is often not announced by VoiceOver in WebKit), and the text clears with
  the remount on reopen. Clicking again retries. Double-clicks within 1 s send
  one command.
- **No `<a href>`** anywhere: the WebView navigates nowhere (CSP and
  `form-action` unchanged).

### 3.5 Bar (`storage-bar.tsx`) and tokens

- SPEC-0009's `Meter` primitive draws one value; this bar has three segments, so
  it is its own component with the same contract: `<div role="meter"
  aria-label={t("storage.meterLabel")} aria-valuemin=0 aria-valuemax=100
  aria-valuenow={round(used / capacity × 100)} aria-valuetext={meterText(…)}
  data-level="ok|low|critical">` with three child `<span aria-hidden>` segments
  in the order **used, purgeable, free** (UX spec §3.4). Widths are set through
  React's `style` prop (CSSOM, allowed by `style-src 'self'`, SPEC-0009 §3.9). A
  segment with > 0 bytes is at least 2 px wide (`.min-seg`), so a small
  purgeable part stays visible.
- Height 8 px, radius 4 px, a 1 px border in `--bb-storage-border`; the bar's
  background is `--bb-storage-free`, and the 2 px gaps between segments show that
  background, so used and purgeable are always separated by a free-coloured line
  at every level (used and the stripes both pass 3:1 against it).
- **Purgeable** is the level's used colour drawn as 45° stripes over the free
  colour (`repeating-linear-gradient(45deg, <stripe> 0 3px, <gap> 3px 6px)` in
  `storage.css`): shape, not only colour.

Tokens added to `src/styles/tokens.css` (hex, SPEC-0009 §3.9). Low and Critical
reuse SPEC-0009's level tokens:

| Token / role | Light | Dark | Pairs checked (≥ 3:1, WCAG 1.4.11) |
| --- | --- | --- | --- |
| `--bb-storage-used` (Ok used, Ok stripe) | `#6e6e73` | `#aeaeb2` | vs free 4.04 / 5.13; vs card 5.07 / 6.83 |
| Low used, Low stripe = `--bb-level-strained` | `#8a5300` | `#ffb340` | vs free 5.04 / 6.36; vs card 6.33 / 8.47 |
| Critical used, Critical stripe = `--bb-level-critical` | `#c4161c` | `#ff6961` | vs free 4.81 / 4.02; vs card 6.04 / 5.36 |
| `--bb-storage-free` (track, stripe gaps, segment gaps) | `#e5e5ea` | `#3a3a3c` | — (bounded by the border) |
| `--bb-storage-border` | `#8e8e93` | `#8e8e93` | vs card 3.26 / 4.63 |

- The level chip is SPEC-0009's `Chip` with tone `strained` / `critical`; its
  tokens (`--bb-chip-strained-*`, `--bb-chip-critical-*`) and pairs are
  SPEC-0009's.
- **More contrast.** Only the `--bb-storage-*` tokens keep their values in the
  more-contrast blocks. Low and Critical use SPEC-0009's more-contrast
  `--bb-level-strained` / `--bb-level-critical` (`#663d00` / `#9b1015` light,
  `#ffc266` / `#ff9c96` dark) on SPEC-0009's more-contrast card (`#ffffff`
  light, `#1c1c1e` dark). Pairs (WCAG 2.x, computed 2026-12-20), light / dark:
  Ok used vs free 4.04 / 5.13, vs card 5.07 / 7.69; Low used vs free 7.49 /
  7.11, vs card 9.41 / 10.66; Critical used vs free 6.75 / 5.65, vs card 8.47
  / 8.47; border vs card 3.26 / 5.22. All ≥ 3:1, and the level colours keep
  SPEC-0009's ≥ 7:1 on card. The blocks also add a 1 px `--bb-fg` separator
  between segments and a `--bb-fg` border, as SPEC-0009 does for meters.
- Every pair above joins AC-14's table in `src/styles/tokens.test.ts`, in light,
  dark and both more-contrast blocks. `storage.css` uses only `var()`.
- Width changes animate (`transition: width var(--bb-duration)`), which is 0 under
  `prefers-reduced-motion: reduce` (SPEC-0009 token).

### 3.6 Live updates

The section reads only `snapshot.storage`; `health:update` replaces the snapshot
every 2 s while visible (SPEC-0009). `available` changes at most on open and
every 300 s; `realFree` every 10 s. The section adds no IPC call; its only
listener is `panel:shown`, held while `storage` is `null` (§3.4), with the 15 s
timer.

### 3.7 Footer links (`footer-links.tsx`)

SPEC-0009 owns the footer layout and keys (`footer.activityMonitor`,
`footer.storageSettings`) and leaves the first row empty until this spec. This
spec fills it with `FooterLinks`: two `Button` variant `link` (`<button
type="button">`, ≥ 28 px) separated by the " · " markup.
- **Monitor de Atividade** → `openActivityMonitor()`; **Ajustes de
  Armazenamento** → `openSystemSettings("storage")`, each through its own
  `useOpenTarget` instance (`src/hooks/use-open-target.ts`, shared with
  SPEC-0010 and the manage button, §3.4). Double-clicks within 1 s send one
  command.
- On rejection: `console.error` (from the hook), and SPEC-0009's footer status
  line (always present, `role="status"`, `aria-live="polite"`, under the links
  row) gets SPEC-0009's `footer.openFailed` ("Não consegui abrir {target}.")
  with `{target}` = the failed button's own label. `FooterLinks` renders that
  line in SPEC-0009's slot because it holds the failure state; it adds no
  footer key. It clears with SPEC-0009's remount on reopen.
- Both links and the section's manage button call the same command; no second
  definition (contract refinement 4).

### 3.8 Opening System Settings and Activity Monitor (`system_links.rs`)

**Decision: a Rust command with a closed list of targets, using `NSWorkspace`,
not `tauri-plugin-opener`.**

- *Least privilege.* The plugin's `open_url` takes any URL from the WebView,
  limited by a scope in the capability. The command takes an enum; the URL is
  built in Rust. A compromised page can open, at most, the Storage page.
- *No dependency.* `tauri-plugin-opener` 2.5.4 is not in `Cargo.lock`; on macOS it
  opens URLs through the `open` crate (`src/open.rs:12`, `open::that_detached`,
  which spawns `/usr/bin/open`). `NSWorkspace.openURL` is one call on crates
  already linked (`objc2-app-kit` 0.3.2 `src/generated/NSWorkspace.rs:58`
  `fn openURL(&self, url: &NSURL) -> bool`; `objc2-foundation` 0.3.2
  `NSURL::URLWithString` `src/generated/NSURL.rs:1181`, `fileURLWithPath` :1136).
- *No CSP change.* Nothing is loaded or navigated in the WebView.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsPane { Storage }          // SPEC-0019 adds FullDiskAccess

pub fn settings_url(pane: SettingsPane) -> &'static str {
    match pane { SettingsPane::Storage => "x-apple.systempreferences:com.apple.settings.Storage" }
}

#[derive(Debug, PartialEq, Eq, Serialize)]   // plain enum, no new crate; serialised as a string
#[serde(rename_all = "camelCase")]
pub enum OpenError { NotOpened, MainThreadUnavailable }

#[tauri::command]
pub fn open_system_settings(app: AppHandle, pane: SettingsPane) -> Result<(), OpenError>;
#[tauri::command]
pub fn open_activity_monitor(app: AppHandle) -> Result<(), OpenError>;
```

- **URL evidence.** On this Mac (macOS 27.0.1), `System Settings.app`'s
  `Info.plist` registers the `x-apple.systempreferences` scheme, and
  `/System/Library/ExtensionKit/Extensions/Storage.appex` has bundle identifier
  `com.apple.settings.Storage`. The scheme with extension identifiers is the
  System Settings form since macOS 13, below NFR-8's macOS 14 floor. Not yet
  checked on macOS 14/15 (risk, §6).
- **Activity Monitor**: `NSWorkspace.URLForApplicationWithBundleIdentifier(
  "com.apple.ActivityMonitor")` (`NSWorkspace.rs:216`), then `openURL` on that
  app URL (launches or brings it forward). `None` → `NotOpened`.
- **Main thread** (AGENTS.md). Both commands run their AppKit part through a
  helper like `panel::on_main`, but synchronous: inline when
  `MainThreadMarker::new()` is `Some`; otherwise `app.run_on_main_thread` plus a
  `std::sync::mpsc` channel with `recv_timeout(2 s)` (timeout or send failure →
  `MainThreadUnavailable`). The caller is never the main thread on that path, so
  it cannot deadlock.
- **After success** the command calls `panel::hide(&app, HideReason::Handoff)`.
  `Handoff` is a new variant: the panel is ordered out and `panel:hidden` is sent,
  but **`NSApp.hide(None)` is not called** (the opened app takes activation
  itself) and `last_resign_hide` is not set (so the next icon click is not
  swallowed). Today `hide` calls `NSApp.hide` for every reason except
  `ResignedKey` when Breathbar is active (`panel.rs:257`), which happens when the
  panel was opened through Reopen (FR-66: Finder, Spotlight); hiding the app then
  hands activation to the previous app and races LaunchServices bringing System
  Settings or Activity Monitor forward. The condition becomes `reason ∉
  {ResignedKey, Handoff}` (SPEC-0013 adds `OpenSettings` to the same set). On
  failure the panel stays open with the error line (§3.4, §3.7).
- **Logs.** `info!("system_links: opened {target}")`,
  `error!("system_links: could not open {target} ({err:?})")`, `debug!` with
  `inline|queued`. No paths or user data.
- **ACL.** `build.rs` app manifest gains `"open_system_settings"` and
  `"open_activity_monitor"`; `capabilities/main.json` (panel window only) gains
  `allow-open-system-settings` and `allow-open-activity-monitor`. The settings
  window's capability (SPEC-0013, `capabilities/settings.json`) does not get them.
- **TS** (`src/lib/ipc.ts`): `type SettingsPane = "storage"`;
  `openSystemSettings(pane)` → `invoke("open_system_settings", { pane })`;
  `openActivityMonitor()` → `invoke("open_activity_monitor")`.

### 3.9 Catalog keys (both locales)

| Key | pt-BR | en |
| --- | --- | --- |
| `storage.title` | Armazenamento | Storage |
| `storage.free` | {free} livres | {free} free |
| `storage.freeReal` | {free} realmente livres | {free} actually free |
| `storage.of` | de {capacity} | of {capacity} |
| `storage.forecast` | enche em ~{days} dias | full in ~{days} days |
| `storage.forecastOne` | enche em ~1 dia | full in ~1 day |
| `storage.realFreeNote` | O Finder conta {available} livres, mas parte disso o macOS ainda precisa liberar. | Finder counts {available} free, but macOS still has to clear part of it. |
| `storage.reading` | Lendo o disco… | Reading the disk… |
| `storage.unavailable` | Não consegui ler o disco. | Couldn't read the disk. |
| `storage.manage` | Gerenciar armazenamento | Manage storage |
| `storage.openFailed` | Não consegui abrir os Ajustes do Sistema. | Couldn't open System Settings. |
| `storage.details` | Detalhes | Details |
| `storage.legend.used` | Usado | Used |
| `storage.legend.purgeable` | O macOS libera sozinho se precisar (purgeable) | macOS frees this on its own if needed (purgeable) |
| `storage.legend.free` | Livre agora | Free right now |
| `storage.meterLabel` | Uso do disco | Disk usage |
| `storage.meterText` | {used} usados ({percent}), {purgeable} que o macOS libera sozinho, {free} livres agora, de {capacity} | {used} used ({percent}), {purgeable} that macOS frees on its own, {free} free right now, of {capacity} |

The footer's link labels, `footer.openFailed` and the spoken units (`units.*`)
are SPEC-0009's keys; the level chip reuses SPEC-0006's
`tray.reason.diskLow` / `tray.reason.diskFull`. `{days}` is 2–14 in
`storage.forecast` (1 uses `forecastOne`; SPEC-0006 catalogs have no plural
rules). The separator " · " is markup, not text. The en `storage.freeReal` is a
standalone headline, so it drops the tooltip fragment's leading "only"
(`tray.tooltip.diskRealFree` stays unchanged).

### 3.10 Debug-only disk override (`BREATHBAR_FAKE_DISK`)

To see Low, Critical and the real-free state on screen without filling the disk:
`BREATHBAR_FAKE_DISK=<capacity>:<available>:<real_free>` in decimal GB (e.g.
`494:12:3`), read once in `setup`, **only inside one `#[cfg(debug_assertions)]`
block in `lib.rs`**.

```rust
pub fn parse_fake_disk(s: &str) -> Option<DiskSample>;          // pure
pub fn history_path_for(fake_disk_active: bool,
                        disk_history_env: Option<PathBuf>,
                        default: Option<PathBuf>) -> Option<PathBuf>; // pure
```

- `parse_fake_disk` rejects missing parts, non-numbers, `available > capacity`,
  `real_free > capacity`.
- When set and valid, the disk jobs still run (cadences unchanged) but the built
  `DiskSample` is the fake one (passed to `sampler::spawn`), so the engine, tray
  and panel all see it; `warn!("sampler: BREATHBAR_FAKE_DISK active ({c}:{a}:{r}
  GB)")` at start. Invalid → `error!` and the override is **not active** (real
  disk, persistence as usual).
- **Forecast history safety.** `history_path_for`: an explicit
  `BREATHBAR_DISK_HISTORY` wins; else, override active → `None`; else the
  default. With `None`, `setup` neither loads nor saves the real
  `disk-history.json` (SPEC-0008 §3.6's no-persistence mode, here with an empty
  history), so fake points never reach it. The call sits in the same
  `cfg(debug_assertions)` block; release builds keep SPEC-0008's resolution
  unchanged and compile the override out (AC-13).

## 4. Acceptance criteria

Agent-checkable unless marked **owner**.

- [x] AC-1: `StorageDto::build` (Rust tests): `disk None` → `None`; a disk and a
      report with storage Ok and forecast 12 → all fields copied, `forecastDays
      Some(12)`, `level Ok`, `byRealFree false`; storage Critical with available
      400 GB / real free 3 GB → `byRealFree true`, `forecastDays None`; storage
      Critical with available 9 GB → `byRealFree false`; a report forced to
      Critical (`HealthReport::forced`) over an Ok disk → `level Ok`.
      `serde_json::to_value` gives exactly the keys `capacity, available,
      realFree, forecastDays, level, byRealFree` with `level` as
      `"ok"|"low"|"critical"` and `forecastDays` `null` when absent. Every
      fixture in `src/test/fixtures/` still deserialises (SPEC-0009's test).
- [x] AC-2: `health::by_real_free` is used by the engine's `DiskFull`
      reason and by `StorageDto::build` (one definition; grep finds no second
      `STORAGE_CRITICAL_AVAILABLE` comparison outside `health/`), and SPEC-0007's
      `by_real_free` tests still pass.
- [x] AC-3: `storageSegments` (Vitest, table): (494, 38, 22 GB) → used 456,
      purgeable 16, free 22; realFree > available → purgeable 0, free =
      available; available > capacity → used 0; capacity 0 → zeros; the three
      always sum to the clamped capacity. `storageHeadline`: `byRealFree` with
      realFree 3 GB / available 400 GB → `realFree` 3 GB; `byRealFree` with
      available 12 GB / realFree 12 GB (and 13 GB) → `available` 12 GB; not
      `byRealFree` → `available`.
- [x] AC-4: Section text (Vitest, pt-BR and en) for capacity 494 332 366 848,
      available 38 400 000 000, forecast 12: heading "Armazenamento"/"Storage",
      headline "38 GB livres"/"38 GB free", line 2 "de 494 GB · enche em ~12 dias"
      / "of 494 GB · full in ~12 days"; forecast 1 → "enche em ~1 dia" / "full in
      ~1 day"; no forecast → line 2 is "de 494 GB" only; `byRealFree` with real
      free 3 000 000 000 and available 400 GB → "3,0 GB realmente livres" /
      "3.0 GB actually free", the note naming "400 GB", the chip "Disco cheio" /
      "Disk full", and no forecast text even if `forecastDays` is set by hand;
      `byRealFree` with available and real free 12 GB → "12 GB livres", no note;
      level Low → chip "Disco quase cheio" / "Disk almost full"; level Ok → no
      chip; `storage null` → "Lendo o disco…" and no meter, and with fake timers
      15 s after `panel:shown` → "Não consegui ler o disco." / "Couldn't read the
      disk." and one `console.error`.
- [x] AC-5: Meter (Vitest): one element with `role="meter"`, the label
      `storage.meterLabel`, `aria-valuenow` = rounded used percent; segments are
      `aria-hidden`, in the order used, purgeable, free; `data-level` follows
      `level`; a 1-byte purgeable segment gets `.min-seg`. Exact value text for
      capacity 494 332 366 848, available 38 400 000 000, real free
      22 000 000 000, level Ok: "455 gigabytes usados (92%), 16 gigabytes que o
      macOS libera sozinho, 22 gigabytes livres agora, de 494 gigabytes" / "455
      gigabytes used (92%), 16 gigabytes that macOS frees on its own, 22
      gigabytes free right now, of 494 gigabytes"; the same with level Low ends
      with ". Disco quase cheio" / ". Disk almost full". (Spoken units, e.g.
      "1 megabyte", are covered by SPEC-0009 AC-16's `spokenSize` cases.)
- [x] AC-6: Detalhes (Vitest): collapsed by default (`aria-expanded="false"`, no
      `<dl>`); Enter and Space toggle it; the legend lists the three labels with
      the same values as AC-3; after SPEC-0009's home-view reset (simulated
      `panel:hidden`, `viewEpoch` bumped, content remounted) it is collapsed again.
- [x] AC-7: Manage button (Vitest, mocked `invoke`): the `role="status"` element
      exists and is empty before any click; click → exactly one
      `invoke("open_system_settings", { pane: "storage" })`, also for a double
      click within 1 s; a rejection logs `console.error` and puts
      `storage.openFailed` in that element, which is empty again after the reset.
      Footer links (`footer-links.test.tsx`): each button calls its command once,
      also for a double click within 1 s (both through `useOpenTarget`); a
      rejection fills SPEC-0009's footer status line with `footer.openFailed`
      naming the button. Neither component contains an `a[href]`. If this PR
      lands before SPEC-0010, `use-open-target.test.ts` covers the hook as
      SPEC-0010 AC-19 lists.
- [x] AC-8: `system_links` (Rust tests): `"storage"` deserialises to
      `SettingsPane::Storage`; `"Storage"`, `"x-apple.systempreferences:…"`,
      `"../x"` and `""` are rejected; `settings_url(Storage)` is exactly
      `x-apple.systempreferences:com.apple.settings.Storage`; `OpenError`
      serialises as `"notOpened"` / `"mainThreadUnavailable"`.
      `panel::tests`: `begin_hide(Handoff)` does not set `last_resign_hide`; the
      "hide the app" predicate is false for `Handoff` and `ResignedKey`.
- [x] AC-9: ACL: `build.rs`'s manifest and `capabilities/main.json` list both new
      commands (`system_links::tests::acl_lists_commands` reads both files with
      `include_str!` and checks the names; `tauri-build` already fails on a
      permission without a command); `capabilities/settings.json` (if present)
      does not; no `opener:` permission and no new plugin in
      `Cargo.toml`/`package.json`; the CSP in `tauri.conf.json` is unchanged.
- [x] AC-10: Catalog: every key in §3.9 exists in both locales with the texts in
      §3.9 (the parity test, plus a Vitest table for the exact strings).
- [x] AC-11: Tokens (SPEC-0009's `tokens.test.ts`, AC-14 table): the storage
      tokens exist in the light, dark and more-contrast blocks as hex; every pair
      in §3.5 is ≥ 3:1 in all four blocks, computed with each block's own
      `--bb-level-*` and `--bb-card` values (SPEC-0009's more-contrast values in
      the more-contrast blocks), including the Ok/Low/Critical stripe colour
      against `--bb-storage-free` and against `--bb-card`; `storage.css` contains no hex colour and its bar transition
      uses `var(--bb-duration)`; it has a `prefers-contrast: more` rule for the
      segment separators.
- AC-12 (**dropped** 2026-12-21, SPEC-0025: the headline is gone; the light
      appearance of the card is SPEC-0025 AC-6. The rest passed, §7): Debug bundle on screen (agent, computer use): with the panel open,
      the headline equals `formatDisk` of the `available=` value in the latest
      `sampler: sample` debug log line. NFR-3: the panel value ≤ Finder's
      "disponíveis/available" value for the volume mounted at `/` < panel value +
      one display step (1 GB at or above 10 GB, 0.1 GB below), since the panel
      rounds down and Finder rounds to the nearest hundredth; if Finder's status
      bar is hidden, compare instead with SPEC-0006 §7's `osascript` read of the
      important-usage key in bytes. Screenshots in light and dark appearance saved
      in §7.
- [x] AC-13: `BREATHBAR_FAKE_DISK` (agent): unit tests for `parse_fake_disk`
      (valid, missing part, non-number, available > capacity) and
      `history_path_for` (active, no env → `None`; active with env → env; not
      active, including an invalid value → default). On a debug bundle with
      `BREATHBAR_TRAY_MODE=B` (or mode B set in SPEC-0013's settings if it has
      landed), `494:20:15` shows "20 GB livres", the Low colour and chip "Disco
      quase cheio", tray title "Disco 20 GB"; `494:8:6` the Critical colour and
      chip "Disco cheio", title "Disco 8,0 GB"; `494:400:3` "3,0 GB realmente
      livres", the note, title "Disco 3,0 GB". Persistence: with the real
      `disk-history.json` moved aside first, a run with the override and no
      `BREATHBAR_DISK_HISTORY` creates no `disk-history.json` (the file is
      restored after). Release
      builds: the only calls of `parse_fake_disk` and `history_path_for` sit in
      the `#[cfg(debug_assertions)]` block of `lib.rs` (grep, §7).
- [x] AC-14: Forecast on screen (agent): with SPEC-0008 AC-14's fixture
      (`BREATHBAR_DISK_HISTORY`) the panel's line 2 shows "· enche em ~N dias"
      with the same N as the tooltip.
- [ ] AC-15: Open targets (agent, debug bundle): opened from the icon, clicking
      **Gerenciar armazenamento** opens System Settings on the Storage page and
      hides the panel; the log has `system_links: opened storage`. Opened through
      Reopen (`open` on the running bundle, which activates Breathbar), the same
      click leaves System Settings frontmost (`lsappinfo front` names it); the
      footer's **Monitor de Atividade** and **Ajustes de Armazenamento**, from
      both opening paths, leave Activity Monitor / System Settings frontmost.
      (2026-12-20: the parts still open need real clicks on the bundle and are
      now **owner** steps, §7. 2026-12-21, SPEC-0025: **Gerenciar
      armazenamento** is gone, so the first step uses the footer's **Ajustes de
      Armazenamento**.)
- [ ] AC-16: Keyboard (agent, debug bundle): Tab reaches Gerenciar
      armazenamento, Detalhes and the two footer links in reading order with a
      visible focus ring; Enter activates each; Esc still closes the panel.
      (2026-12-20: passes in the dev preview; the bundle run needs real key
      presses in the panel and is now an **owner** step, §7. 2026-12-21,
      SPEC-0025: only the footer links are left; the manage button and
      Detalhes are gone.)
- [x] AC-17: Size (agent, debug bundle or SPEC-0009's browser preview with
      `?text=large` and `?text=xlarge`, or root font 17.25 px / 19.5 px in the
      Web Inspector): at Large and Muito grande no clipped or overlapping text in
      the section or the footer links; the header's manage button wraps under the
      heading when it does not fit; "1,2 TB livres"-length headlines with a chip
      wrap below the bar.
- [x] AC-18: Files: none of §3.1's files passes 400 lines; `bun run typecheck`,
      `bun run test`, `cargo clippy -D warnings` and `cargo test` pass.
- [ ] AC-19 (**owner**): VoiceOver reads the section heading with its spoken
      figure and the footer links, and announces the failure line when an open
      fails (forced, e.g. by a debug build with a broken URL or by revoking
      automation). (Dropped 2026-12-21, SPEC-0025: the headline, the chip, the
      "Uso do disco" meter, Detalhes and the manage button.)
- AC-20 (**owner**; **dropped** 2026-12-21, SPEC-0025: the bar, the chip and
      the manage button are gone, so there is nothing left to judge): light/dark judgement of the bar: the stripes read as
      "space macOS frees", the Low/Critical colours and the chip look right next
      to the verdict card; whether the section's manage button next to the
      footer's storage link is wanted (§6).

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | `panel_dto::storage::tests` | yes |
| AC-2 | `health` tests (SPEC-0007 suite) + grep in §7 | yes / grep |
| AC-3 | `src/lib/storage.test.ts` | yes |
| AC-4–AC-7 | `src/app/sections/storage/storage-section.test.tsx`, `src/app/footer-links.test.tsx` (store seeded, `invoke`/`listen` mocked, fake timers) | yes |
| AC-8 | `system_links::tests`, `panel::tests` | yes |
| AC-9 | `system_links::tests::acl_lists_commands`; diff review; `git diff src-tauri/tauri.conf.json` empty | partly |
| AC-10 | `src/lib/locales.test.ts` parity + `storage-section.test.tsx` strings | yes |
| AC-11 | `src/styles/tokens.test.ts` (SPEC-0009's AC-14 table, WCAG formula) | yes |
| AC-12–AC-17 | agent on a `bun tauri build --debug` bundle, computer-use screenshots, `lsappinfo`; AC-17 also in the browser preview | no |
| AC-18 | `wc -l`, CI | yes |
| AC-19, AC-20 | owner checklist | no |

## 6. Risks and open questions

- **Contract refinements** (aligned with SPEC-0009's binding refinements):
  1. `PanelSnapshot.storage` is `Option<StorageDto>` (SPEC-0009 owns it; `null`
     before the first disk sample).
  2. `StorageDto` adds `level: "ok"|"low"|"critical"` and `byRealFree: bool`
     (additive, this spec's PR), so the panel never re-derives SPEC-0007's band
     rules. The builder takes SPEC-0009's shown report.
  3. `health::by_real_free(level, available)` becomes the one `pub fn`
     for the real-free decision (SPEC-0007 §3.5 uses it).
  4. `system_links.rs` owns **both** FR-18 open targets:
     `open_system_settings { pane: "storage" }` and `open_activity_monitor`.
     SPEC-0009's footer (wired here) and SPEC-0010's storage suggestion call them;
     they do not add their own.
  5. `HideReason::Handoff` (new) after a successful open: orders the panel out
     without `NSApp.hide` and without arming the click guard. SPEC-0013's new
     condition must keep `Handoff` in the skip set:
     `reason ∉ {ResignedKey, OpenSettings, Handoff}`.
  6. Byte text comes from SPEC-0009's `src/lib/format.ts`; spoken units are
     SPEC-0009's `spokenSize` and `units.*` keys.
- **Duplicate storage link.** The UX spec's footer already has "Ajustes de
  Armazenamento" (FR-18), and the M3 contract asks for "Gerenciar armazenamento"
  in this section. Both call the same command. Kept as asked; it is an owner
  design check (AC-20). Dropping it later removes one button and two keys.
- **Headline vs tray when real free ≥ available** (review #9, decided): the
  section shows the plain available headline with no note. SPEC-0006's tray
  shows the raw `real_free` in that case; the number is the same when they are
  equal, and real free above Finder's number is not expected on APFS. If seen,
  SPEC-0006's `shown_free` should use the same guard.
- **URL on older macOS.** `com.apple.settings.Storage` was verified on macOS 27
  only. If it fails on 14/15, `openURL` returns `false` (→ `NotOpened`, error
  line) or System Settings opens on its main page. Fallback if seen: open
  `x-apple.systempreferences:` without a pane. Recorded for the owner's older-Mac
  check if one is available.
- **Purgeable is an estimate.** `available − real_free` also counts APFS reserve
  differences and local snapshots. The legend never says "exact"; the label
  describes behaviour ("o macOS libera sozinho se precisar"), as the UX spec does.
- **Finder rounding.** Finder shows two decimals rounded to nearest ("38,42 GB");
  the panel rounds down to the display step (SPEC-0006 rule, so the number never
  contradicts a level). AC-12 compares with a one-step tolerance.
- **`available` can be up to 5 min old** while the panel stays open (SPEC-0004
  open cadence). Accepted: it is refreshed on every open.
- **Unavailable timeout.** 15 s after `panel:shown` is a judgement: the disk jobs
  run as soon as the panel shows (SPEC-0004 rule 4) and take well under 1 s.
- **`role="meter"` in VoiceOver** (SPEC-0009 §6): if WebKit does not expose it,
  SPEC-0009's fallback (`role="img"` with the same label and value text) applies
  here too.
- **NSWorkspace off the main thread.** objc2 does not mark `NSWorkspace` as
  `MainThreadOnly`, but AGENTS.md requires the main thread for AppKit; the helper
  in §3.8 does that and logs which path ran.
- **Ordering.** SPEC-0009 merged first (store, snapshot with `seq`, tokens,
  primitives, footer, reset). SPEC-0010 may land first and add
  `open_system_settings` exactly as §3.8 defines it; this PR then reuses it and
  adds `open_activity_monitor`, `Handoff` (if absent) and the footer links.

**Docs to update** (in the implementation PR): overview IPC table
(`open_system_settings { pane }` with `pane: "storage"`, add
`open_activity_monitor`); overview stack table Plugins row (remove `-opener`,
replaced by `system_links.rs`); overview layout (`system_links.rs`,
`src/app/sections/storage/`); UX spec §3.4 (the real-free headline and note, the
level chip, Detalhes legend, the manage button and header wrapping) and §3.5
(footer targets are these commands); SPEC-0002 changes table (`HideReason::Handoff`,
no `NSApp.hide`); SPEC-0004 (`BREATHBAR_FAKE_DISK` debug override); SPEC-0007
§3.5 and §9 (`by_real_free` is the shared `pub fn`); SPEC-0008 §3.6 (third reason
for `history_path = None`: the debug disk override); owner checklist (AC-19,
AC-20, macOS 14/15 URL check); roadmap M3 SPEC-0012 checkbox.

## 7. Verification

Run 2026-12-20 on macOS 27.0.1 (this worktree, debug bundle started with
`open -n --stdout … --env …`; three agents' bundles ran at once, so logs were
read from each run's own stdout file, not the shared log folder).

```bash
(cd src-tauri && cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked)
bun install --frozen-lockfile && bun run typecheck && bun run test && bun run build
grep -rn "STORAGE_CRITICAL_AVAILABLE" src-tauri/src | grep -v "src/health/"   # AC-2
grep -rn "parse_fake_disk\|history_path_for" src-tauri/src                    # AC-13
bun tauri build --debug
B=src-tauri/target/debug/bundle/macos/Breathbar.app
open -n --stdout run.log --env BREATHBAR_TRAY_MODE=B --env BREATHBAR_LOCALE=pt-BR --env BREATHBAR_FAKE_DISK=494:400:3 "$B"; open "$B"
```

| AC | Result |
| --- | --- |
| AC-1 | Pass. `panel_dto::storage::tests` (none, Ok + forecast 12, Critical 400/3 → `byRealFree`, Critical 9/9 → not, Low, forced Critical over Ok disk → `level Ok`, exact JSON keys and words); `fixtures_round_trip` covers the five fixtures, including `snapshot-storage-realfree.json` |
| AC-2 | Pass. `panel_dto/storage.rs` calls `health::by_real_free` (re-export of `rules::by_real_free`, also used by `engine_parts.rs` and `tray/view.rs`); the grep finds only `tray/view_tests.rs` building a test disk from the constant (no comparison); SPEC-0007's `by_real_free` tests pass |
| AC-3 | Pass. `src/lib/storage.test.ts` (four segment cases with the sum check; headline 400/3, 12/12, 12/13, not `byRealFree`) |
| AC-4 | Pass. `storage-section.test.tsx`, pt-BR and en: heading, "38 GB livres" / "38 GB free", "de 494 GB · enche em ~12 dias" / "of 494 GB · full in ~12 days", forecast 1, no forecast, real-free headline + note "400 GB" + chip + no forecast with `forecastDays` set, 12/12 plain headline without note, Low chip, Ok no chip, reading → unavailable 15 s after `panel:shown` with one `console.error` (fake timers), capacity 0 → no bar and one `console.error` |
| AC-5 | Pass. Meter role/label/`aria-valuenow` 92, segment order and `aria-hidden`, `data-level`, `.min-seg` for 1 byte; exact value text in `storage.test.ts` (pt-BR/en, Ok and Low) and in the section test (en) |
| AC-6 | Pass with a note: collapsed by default (no `<dl>`), toggles, legend values 456 / 16 / 22 GB, collapsed again after `panel:hidden`. Vitest toggles with click on the native `<button>` (no `user-event` package, none added); Enter and Space were checked in the dev-server preview (`aria-expanded` true after Return, false after Space, focus ring `solid`) |
| AC-7 | Pass. Manage: status empty before, one `open_system_settings { pane: "storage" }` for a double click, rejection → `console.error` + "Couldn't open System Settings.", empty after reset. `footer-links.test.tsx`: each link one command per burst, rejection names the link ("Não consegui abrir Monitor de Atividade."), cleared on reset; no `a[href]`. `use-open-target.test.ts` covers SPEC-0010 AC-19's three cases |
| AC-8 | Pass. `system_links::tests` (pane names, URL, error words); `panel::tests::handoff_does_not_arm_the_guard_or_hide_the_app` |
| AC-9 | Pass. `system_links::tests::acl_lists_commands`; no `capabilities/settings.json` yet; no `opener` in `Cargo.toml`/`package.json`/`main.json`; `git diff src-tauri/tauri.conf.json` empty. `tauri-build` generated `permissions/autogenerated/open_{system_settings,activity_monitor}.toml` (committed like the others) |
| AC-10 | Pass. Parity test + the exact-string table in `storage-section.test.tsx` |
| AC-11 | Pass. `tokens.test.ts`: storage tokens as hex in all four blocks (declared in both more-contrast blocks), every §3.5 pair ≥ 3:1 per block with that block's level and card values; `storage.css` has no hex, its transition uses `var(--bb-duration)`, and a `prefers-contrast: more` separator rule |
| AC-12 | Partly (light on device pending). Real disk, pt-BR: headline "16 GB livres", latest `sampler: sample … available=16.5GB` (`formatDisk` → 16 GB). NFR-3: Finder's important-usage value read through Foundation (`osascript -l JavaScript`, the same key) = 16 539 553 792 B → Finder "16,54 GB"; 16 ≤ 16.54 < 17. Dark-mode screenshots of the bundle taken; light mode checked only in the dev-server preview (the agent does not change the Appearance setting; owner checklist) |
| AC-13 | Pass with a note. Unit tests for `parse_fake_disk` and `history_path_for`. Mode B: `494:20:15` → "20 GB free" (en run), amber bar, chip "Disk almost full", title "Disk 20 GB"; `494:8:6` (pt-BR) → "8,0 GB livres", red bar, "Disco cheio", title "Disco 8,0 GB"; `494:400:3` (pt-BR) → "3,0 GB realmente livres", the note, title "Disco 3,0 GB". Persistence: the real `disk-history.json` was **not** moved aside (other agents' bundles were using the same data folder); instead its SHA-1 was identical before and after the override runs and the run logged `forecast: points=0` (empty history, nothing loaded). Grep: the only calls sit in the `cfg(debug_assertions)` block of `lib.rs` |
| AC-14 | Pass. 9-point fixture via `BREATHBAR_DISK_HISTORY` (17 GB + 2 GB/day down): panel "de 494 GB · enche em ~3 dias", tooltip "Disco: 16 GB livres — enche em ~3 dias", log `forecast=Some(Forecast { days: 3, … })` |
| AC-15 | Partly. Reopen path (`open` on the running bundle): manage button → `system_links: opened storage`, `panel: hide requested (Handoff)`, `lsappinfo front` = System Settings; footer "Monitor de Atividade" → `opened activityMonitor`, front = Activity Monitor. Not run: the icon-click path and the footer "Ajustes de Armazenamento" click (clicks were synthesised with a scratch CGEvent tool while the owner's screen was in use; kept to two). The Storage page itself was not seen (System Settings opened on another Space). **O-7 follow-up (2026-12-20):** not closed. The remaining steps need a real click on the status item and in the panel of a debug bundle; the agent has no full-screen control (it would need a permission prompt) and synthetic CGEvents could reach the owner's frontmost app, so they move to the **owner**: (1) open the panel from the icon, click Gerenciar armazenamento → System Settings on the **Storage** page, panel hidden, log `system_links: opened storage`; (2) from the icon, footer Monitor de Atividade and Ajustes de Armazenamento → that app frontmost; (3) through Reopen, footer Ajustes de Armazenamento → System Settings frontmost. Re-checked in the dev preview (mocked IPC, `snapshot-scan-ready`, pt-BR): Enter on each button sends exactly `open_system_settings {pane: "storage"}` (manage and footer storage link) and `open_activity_monitor {}` |
| AC-16 | Partly. Dev-server preview: Tab order Gerenciar armazenamento → Detalhes → Monitor de Atividade → Ajustes de Armazenamento → Sair; visible focus ring; Return/Space toggle Detalhes. Not repeated on the bundle (synthetic key events could reach the owner's frontmost app); Esc is SPEC-0009's handler, unchanged. **O-7 follow-up (2026-12-20):** dev preview passes again on today's `main` (mocked IPC, `snapshot-scan-ready`, pt-BR, real Tab/Return/Escape key presses in the preview tab): order Google Chrome → **Gerenciar armazenamento** → Mostrar no Finder ×3 → Mostrar todas (8) → Lugares que não consigo ver (2) → Verificar de novo → **Detalhes** → **Monitor de Atividade** → **Ajustes de Armazenamento** → Ajustes → Sair do Breathbar (SPEC-0020's scan controls now sit between the manage button and Detalhes, still in reading order); each stop `:focus-visible` with a 2 px solid outline `rgb(76, 155, 255)`; Return on Gerenciar → `open_system_settings {pane: "storage"}`, on Detalhes → `aria-expanded` true and the `<dl>` shown, on the footer links → `open_activity_monitor {}` and `open_system_settings {pane: "storage"}`; Escape → `hide_panel`. Still open: the same on the bundle (WKWebView focus ring, Esc hiding the real panel), which needs real key presses in the panel; **owner** |
| AC-17 | Pass (dev-server preview, pt-BR, real-free fixture): at Large and Muito grande the manage button wraps under the heading, the headline wraps below the bar, no element overflows the card (script check over `.storage *` and the footer); at Normal the button stays on the heading line |
| AC-18 | Pass. Largest new file `storage-section.test.tsx` 251 lines; `panel.rs` 367, `worker.rs` 359 (both < 400); all checks green |
| AC-19, AC-20 | Owner (checklist) |

Open boxes after the O-7 follow-up: AC-12 (light appearance on the device), AC-15, AC-16, AC-19, AC-20, all owner steps.

Test totals: Vitest 306 (18 files), `cargo test` 239 passed + 11 ignored live tests.

## 8. Implementation log

- **Done:** everything in §3.1. `useOpenTarget` added here (this PR may land
  before SPEC-0010), exactly per SPEC-0010 §3.6.
- **Deviations:**
  - `health::by_real_free` keeps SPEC-0007's shipped signature
    `by_real_free(level, &DiskSample)` (it also checks `real_free < 7 GB`, the
    SPEC-0007 review fix) instead of `(level, available)`; re-exported, not
    redefined, so there is still one definition.
  - `snapshot-storage-realfree.json`'s `health` block is verdict `critical` only:
    SPEC-0010's `reasons` field does not exist on this base, and an unknown key
    would break the round-trip test. **When SPEC-0010 merges**, add its single
    `diskFull` reason (§3.2) to this fixture.
  - The bar animates `flex-basis` (segments are flex items with 2 px gaps), not
    `width`; still `var(--bb-duration)`.
  - The legend's level colour comes from `.storage[data-level]` on the section
    wrapper, so the swatches match the bar.
  - SPEC-0009 code touched: `use-panel.ts` (bug fix below), `panel-shell.tsx`
    (storage slot → `<StorageSection/>`), `panel-footer.tsx` (links slot →
    `<FooterLinks/>`), `panel.css` (status line `flex-basis: 100%`),
    `render-panel.tsx` (new fixture).
- **Problems → solutions:** (details in the devlog)
  - Endless panel resize in the real-free state: SPEC-0009's natural height
    used the rounded `scroll.clientHeight`; up to 0.5 px short → legacy scroll
    bar → narrower content → re-wrap → loop. Fixed in `use-panel.ts` with the
    fractional ResizeObserver height; regression test added.
  - Legend swatches empty: the fill variable lived on the bar only; moved to the
    section wrapper.
- **Code review fixes (2026-12-20):**
  - The 15 s Unavailable timer missed the first open: the section mounts only
    once status is `ready`, which on the first open happens after
    `panel:shown`, so a section listening for the event itself never started
    the timer and stayed on "Lendo o disco…". `panel-store` now keeps
    `shownAt` (set by `usePanelFeed` on `panel:shown`, cleared on
    `panel:hidden`); `useUnavailable` reads it and fires 15 s after the open,
    whenever the section mounted. Regression test: `panel:shown` while
    `loading`, snapshot with `storage: null` 2 s later, Unavailable at 15 s.
    SPEC-0009 code touched: `panel-store.ts`, `use-panel-feed.ts` (and the
    listener count in `panel-shell.test.tsx`).
- **Later fix (2026-12-20, with SPEC-0013):** `snapshot-health-diskfull.json`
  and `snapshot-critical-long.json` (SPEC-0010's) had `storage.byRealFree: true`
  with 4 GB available, which `health::by_real_free` never yields (it needs
  available ≥ 10 GB and real free < 7 GB). Both now say `byRealFree: false`
  (reason value = available). `panel_dto::health::tests::fixtures_follow_the_rules`
  checks the rule for `storage.byRealFree` and every disk reason (regression).
- **Follow-ups:** add the `diskFull` reason to `snapshot-storage-realfree.json`
  (done: the fixture has it since SPEC-0010 merged)
  when SPEC-0010 lands; AC-15's icon-click path and the footer storage link,
  and AC-16 on the bundle, on the next on-screen pass; SPEC-0013 must add
  `OpenSettings` to `HideReason::hides_app()`'s skip set.
- **Rebase onto SPEC-0010 and SPEC-0011 (2026-12-20):** both landed (or
  stacked) first. One implementation of each shared piece: `system_links.rs`
  is this spec's version (it holds both `open_system_settings` and
  `open_activity_monitor`; SPEC-0010's file had only the first);
  `use-open-target.ts` and its test are SPEC-0010's (same contract, plus a
  synchronous throw counted as a rejection); `HideReason::Handoff` /
  `hides_app()` are SPEC-0010's, and this spec's duplicate panel test was
  dropped (the kept one is labelled AC-8); `ipc.ts` keeps one `SettingsPane` /
  `openSystemSettings` and adds `openActivityMonitor`; the locales' second
  top-level `storage` object (SPEC-0010's `storage.openFailed`, same text) was
  folded into this spec's `storage` block. Fixtures: the `diskFull` follow-up
  above is done (`snapshot-storage-realfree.json` gains §3.2's reason), and the
  SPEC-0010/0011 fixtures gain `level`/`byRealFree`. In
  `snapshot-health-diskfull.json` and `snapshot-critical-long.json`,
  `storage.byRealFree` copies the `diskFull` reason's `byRealFree` (`true`) so
  the panel tells one story, although with `available` 4 GB the engine's
  `by_real_free` would say `false`; making those two fixtures fully
  engine-consistent (available ≥ 10 GB, or the reason's `byRealFree: false`
  with value 4 GB) is a follow-up for SPEC-0010's fixtures.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M3 planning. Decisions: `NSWorkspace` command with a closed pane enum instead of `tauri-plugin-opener` (least privilege, no dependency, no CSP change); `open_activity_monitor` lives here too; `StorageDto` gains `level` and `byRealFree`, `storage` nullable; headline follows SPEC-0006's "shown free" rule; segments used / purgeable estimate / free; technical words only in Detalhes; debug-only `BREATHBAR_FAKE_DISK` with forecast persistence off |
| 2026-12-20 | Revised after independent review | `HideReason::Handoff` skips `NSApp.hide` and the click guard; AC-15 adds the Reopen path (#0). Meter value text with spoken units, percent and level words; level chip from the tray's words, NFR-5 (#1, #2). Stripe and gap colours per level with contrast pairs; tokens moved to `tokens.css` and SPEC-0009's contrast test (#3, B1). `history_path_for` pure and debug-only, invalid override = inactive, mtime check replaced (#4). Mode B set in §7/AC-13 with expected titles (#5). Header `flex-wrap`, mock fixed to 40 columns, AC-17 at Large and Muito grande (#6, #7). en `storage.freeReal` without "only" (#8). Headline uses real free only when below available; no false note (#9). Always-present status line, Detalhes ≥ 28 px, announcement in AC-19 (#10). NFR-3 check with a one-step tolerance at `/` (#11). Docs list extended (#12). `storage.unavailable` after 15 s (#13). Binding M3 decisions: merge order in the header; builds on SPEC-0009's minimal `StorageDto`, shown report, `seq` store, `format.ts`, `LocaleProvider`/`useT`, primitives and remount reset; footer links wired here (`FooterLinks`; its failure key is now SPEC-0009's, see the cross-spec pass); paths `src/app/sections/storage/` and `src/styles/storage.css`; three text sizes; least-privilege ACL unchanged | Independent review findings #0–#13 (all confirmed) and binding decisions B1–B5 |
| 2026-12-20 | Cross-spec consistency pass (M3) | `footer.openFailed` and the footer status-line slot moved to SPEC-0009 (this spec renders the line, adds no `footer.*` key); manage button and footer links use the shared `src/hooks/use-open-target.ts`, owned by whichever of 0010/0012 lands first (file table, §3.4, §3.7, AC-7); `storage.unit.*` and `spokenDisk` replaced by SPEC-0009's `spokenSize`/`units.*`; critical chip tokens moved to SPEC-0009 (tone set fixed there); more-contrast pairs recomputed with SPEC-0009's more-contrast level values and card; `snapshot-storage-realfree.json`'s `health` block specified to satisfy SPEC-0010 AC-4; folder convention stated |
| 2026-12-20 | Implemented | Deviations in §8: `by_real_free` keeps SPEC-0007's `(level, &DiskSample)` signature; real-free fixture without SPEC-0010's reason until it merges; `flex-basis` transition; SPEC-0009 natural-height rounding fix found here |
| 2026-12-20 | Code review fixes | Unavailable timer counts from `panel-store.shownAt` (set on `panel:shown`) instead of a listener in the section, so the first open, where the section mounts after the event, still shows Unavailable at 15 s; regression test added (§8) | Code review finding #0 (confirmed) |
| 2026-12-20 | Changed by SPEC-0016 | `system_links.rs` gains `open_project_page` (constant `PROJECT_URL` = `CARGO_PKG_REPOSITORY`, granted to the Settings window only), `on_main_sync` is shared with `login_item`; `acl_lists_commands` now checks `open_project_page` and that the panel-only targets stay out of `settings.json` |
| 2026-12-20 | Changed by SPEC-0020 | `StorageDto.scan` (additive) and `storage::build` gains the scan input; the section mounts the category list, SPEC-0019's `AccessRow` and the scan line before Detalhes; the section status line also carries reveal failures (`storage.scan.revealFailed`, last failure wins); `on_main_sync` and `HideReason::Handoff` reused by `reveal_in_finder` | Storage section v2 (SPEC-0020 §3.2, §3.3, §3.4) |
| 2026-12-20 | O-7 follow-up: AC-15 and AC-16 re-checked in the dev preview (pass there); the bundle parts (icon-click path, footer storage link, keyboard and Esc in the real panel) need real clicks and key presses and move to the owner; AC-15/AC-16 keep their boxes open with a note; Status line now lists every open AC (AC-12, AC-15, AC-16, AC-19, AC-20) | [Requirements sweep](../process/requirements-sweep-v1.0.md) items 3 and 4 |
| 2026-12-21 | Status line lists the open owner ACs, as the "Created / Done" line does | Bookkeeping ([requirements sweep](../process/requirements-sweep-v1.0.md)) |
| 2026-12-24 | AC-12 and AC-20 dropped, not passed; AC-15, AC-16 and AC-19 reduced to the heading, the spoken figure and the footer links. AC-3 to AC-7, AC-10, AC-11, AC-13, AC-14 and AC-17 stay ticked as history: they passed on 2026-12-20, partly on UI that SPEC-0025 removed. The forecast and the free space are in the tooltip | SPEC-0025 §3.2 (owner decision, 2026-12-21). Post-release audit: checks must match the UI that ships |
