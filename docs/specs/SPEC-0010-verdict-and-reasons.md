# SPEC-0010: Verdict card and reasons

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending: AC-17, AC-18); the visible card, the reasons list and the suggestion button superseded by [SPEC-0025](SPEC-0025-visual-refresh.md) (2026-12-21) |
| Milestone | M3 |
| Requirements | FR-12, FR-13, FR-20 (the card and list follow each `health:update`), NFR-5, NFR-6; supports FR-16 (the forecast reason sentence), FR-61 (locale-aware text), FR-62 (wraps at every text size) |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md) |
| Depends on | SPEC-0007 (`HealthReport`, `Reason`, `Culprit`, `Cause`), SPEC-0008 (`DiskForecast` reason, `reason.storage.forecast*` key names), SPEC-0006 (catalog, `tray.level.*`, `cause.*`, `app.system`, `BREATHBAR_LOCALE`), SPEC-0009 (`PanelSnapshot`, `seq`, `get_snapshot`, `health:update`, `tray::shown_report`, `panel-store`, `LocaleProvider`/`useT`, `format.ts`, tokens, `Section`/`Button`/`Chip`, fixtures and `BREATHBAR_PANEL_FIXTURE`, home-view remount). **Merge order:** SPEC-0009 first; then SPEC-0010, 0011 and 0012 in any order (each only adds DTO fields and fixture data, §3.1 lists this spec's additions); then SPEC-0013. SPEC-0012 defines `open_system_settings` (§3.6). Followed by SPEC-0014 (the "Sair do {app}" suggestion) |
| Branch / PR | `spec/0010-verdict-and-reasons` / #23 |
| Created / Done | 2026-12-20 / — (implemented 2026-12-20; AC-17, AC-18 with the owner) |

## 1. Summary

The top of the panel tells the user, in one glance, how the Mac is doing and why.
A **verdict card** shows the level word in its colour and shape ("Pesado"), one
plain sentence about the main cause ("Falta memória: o Mac está usando o disco
como memória extra."), how long it has been like this ("há 4 min"), and, when
the main cause is the disk, one button that opens System Settings › Storage.
Below it, **"Por que está assim"** lists up to three ranked reasons from the
health engine, each with a shape bullet, one sentence that names a cause and,
when there is one, a culprit, plus a "temporário" chip for known passing system
work. When all is well the list is replaced by "Nada pesando agora".

Rust turns the shown `HealthReport` into a small serialisable DTO (the `health`
field of SPEC-0009's `PanelSnapshot`). React writes every sentence from the
shared catalog and formats bytes with SPEC-0009's `format.ts`, so the panel and
the tooltip never show two numbers for the same thing. Verdict changes are
announced to VoiceOver at most once per minute.

## 2. Scope

**In scope**
- The fields this spec adds to SPEC-0009's `HealthReportDto`, its sub-types and
  `from_report` (§3.2).
- On-screen fixtures for every reason kind, as `PanelSnapshot` JSON files used
  through SPEC-0009's fixture mode (§3.3).
- `src/lib/duration.ts` and `src/lib/reasons.ts`: durations, the card sentence
  and the reason sentences, pure and table-tested (§3.5).
- `VerdictCard` and `WhySection` components, the level and bullet shapes, the
  storage suggestion button, the live-region announcer (§3.6–§3.8).
- Use of SPEC-0009's level tokens, including its more-contrast values,
  unchanged (§3.9); this spec adds no token.
- The `reason.*`, `verdict.*`, `why.*` and `time.*` catalog keys, both locales
  (§3.10), including SPEC-0008's `reason.storage.forecast` and
  `reason.storage.forecastOne`.

**Out of scope**
- `get_snapshot`, `health:update`, `PanelSnapshot`, `seq`, the Zustand store,
  the loading and error states, section order, scroll container, focus on open,
  `format.ts`, the base tokens and primitives (SPEC-0009). This spec plugs into
  them.
- `open_system_settings`, its helper and its failure text (SPEC-0012).
- The "Sair do {app}" suggestion for memory and CPU reasons (UX §3.1): quitting
  is FR-30, M4. SPEC-0014 adds it to the suggestion slot defined here.
- An expandable "Detalhes" with technical numbers (swap, pressure %, compressed
  memory; UX §6, health model §1). Not required by FR-12/FR-13; later.
- The 30-min verdict sparkline (P2), notifications (SPEC-0015).
- Any change to the engine, thresholds or ranking (SPEC-0007/0008).

## 3. Design

### 3.1 Files

| File | Lines (max) | Content |
| --- | --- | --- |
| `src-tauri/src/panel_dto.rs` | +3 | `build`'s one call becomes `HealthReportDto::from_report(report)` (§3.2); nothing else in this file changes |
| `src-tauri/src/panel_dto/health.rs` | 220 | adds the `reasons` field to SPEC-0009's existing `HealthReportDto`, the DTO sub-types, `impl HealthReportDto { fn from_report }` |
| `src-tauri/src/panel_dto/health_tests.rs` | 300 | mapping, golden-JSON and fixture-rule tests |
| `src/lib/ipc.ts` | +60 | TS mirror of the added fields (§3.2) |
| `src/test/fixtures/health-dto.json` | — | golden `HealthReportDto`, shared by Rust and Vitest |
| `src/test/fixtures/snapshot-health-*.json` | — | 6 on-screen fixtures (§3.3); SPEC-0009's 4 snapshot files gain the new fields |
| `src/lib/duration.ts` / `.test.ts` | 60 / 80 | `formatDuration`, `elapsed` |
| `src/lib/reasons.ts` / `.test.ts` | 260 / 380 | `displayName`, `verdictSentence`, `reasonText`, `suggestionFor`, `VERDICT_KEYS` |
| `src/app/sections/verdict/verdict-card.tsx` / `.test.tsx` | 150 / 260 | card |
| `src/app/sections/verdict/why-section.tsx` / `.test.tsx` | 120 / 200 | reasons list |
| `src/app/sections/verdict/level-shape.tsx` | 80 | inline SVG shapes (§3.7) |
| `src/app/sections/verdict/use-verdict-announcer.ts` / `.test.ts` | 110 / 220 | live region (§3.8) |
| `src/hooks/use-open-target.ts` / `.test.ts` | 50 / 80 | shared 1 s guard and failure state for the open commands (§3.6), only if this PR lands before SPEC-0012 |
| `locales/pt-BR.json`, `locales/en.json` | +48 keys each | §3.10 |

Section components live in `src/app/sections/<section>/`, the one M3
convention (SPEC-0009 §3.5): this spec uses `src/app/sections/verdict/`,
SPEC-0011 `src/app/sections/top-apps/`, SPEC-0012 `src/app/sections/storage/`.
SPEC-0009 already declares `mod health;` in `panel_dto.rs` and lands
`panel_dto/health.rs` with the minimal `HealthReportDto`; this spec edits only
that file and `build`'s one call. No new dependency, crate or npm package, and
no new command.

**Additions to shared files** (B2: additive only, nothing renamed or removed):
`HealthReportDto.reasons` and its types in `panel_dto/health.rs` and `ipc.ts`; the
`reasons` array in every `src/test/fixtures/snapshot-*.json`; the
`snapshot-health-*.json` files; the verdict and why slots' children in
`panel-shell.tsx` (replacing SPEC-0009's interim `h1`); catalog keys. No
change to `tokens.css`. A later M3 PR that adds a required field to a sub-DTO
of `PanelSnapshot` also adds it to the `snapshot-health-*.json` files.

### 3.2 DTO (`panel_dto/health.rs`, `src/lib/ipc.ts`)

SPEC-0009 lands `HealthReportDto { verdict: LevelDto, since_unix: u64 }` and
`LevelDto` (`"ok" | "strained" | "critical"`). This spec adds one field and the
types under it. Every new type derives `Serialize, Deserialize, Clone, Debug,
PartialEq` (enums also `Copy, Eq`) with `#[serde(rename_all = "camelCase")]`;
`Deserialize` is needed by SPEC-0009's fixture mode and round-trip test. Enums
are unit variants serialised as camelCase strings. `Option` serialises as
`null`. All byte and time fields are `u64`, exact in a JS `number` (below 2⁵³).

```rust
// panel_dto/health.rs (SPEC-0009's struct, one field added)
pub struct HealthReportDto {
    pub verdict: LevelDto,
    pub since_unix: u64,            // HealthReport.since
    pub reasons: Vec<ReasonDto>,    // added here: engine order, ≤ 3, empty when verdict Ok
}

// panel_dto/health.rs (types added here)
pub enum SeverityDto { Info, Strained, Critical }
pub enum DimensionDto { Memory, Storage, Thermal, Cpu, Uptime }
pub enum ReasonKindDto { MemoryPressure, SwapGrowth, Swapping, DiskFull, DiskLow,
    DiskForecast, Hot, Warm, LowPower, CpuBusy, CpuRunaway, LongUptime }
pub enum CauseIdDto { Spotlight, Photos, ICloud, TimeMachine, MacosUpdate }
// ICloud is renamed explicitly: #[serde(rename = "icloud")]
pub enum CertaintyDto { Measured, Probable }

pub struct ReasonDto {
    pub kind: ReasonKindDto, pub severity: SeverityDto, pub dimension: DimensionDto,
    pub since_unix: u64,            // Reason.since_wall
    pub temporary: bool,
    pub value: Option<u64>,         // Reason.value (swap bytes, shown free bytes, days)
    pub by_real_free: bool,
    pub app_key: Option<String>,    // CpuRunaway's key; null for every other kind
    pub culprits: Vec<CulpritDto>,  // engine order
}
pub struct CulpritDto {
    pub key: Option<String>,        // AppUsage.key; null ⇔ the "macOS (sistema)" bucket
    pub name: String,               // "" for the bucket (translated by the UI)
    pub memory_bytes: u64, pub cpu_pct: f32,
    pub cause: Option<CauseDto>,    // { id: CauseIdDto, certainty: CertaintyDto }
}

impl HealthReportDto { pub fn from_report(r: &HealthReport) -> Self; }   // pure, total
```

- **Where it is called.** SPEC-0009's `panel_dto::build(sample, processes,
  report, seq)` already receives the **shown** report from
  `tray::shown_report` (forced when `BREATHBAR_FORCE_LEVEL` is set), used by the
  tray, `health:update` and `get_snapshot`. This spec replaces its inline
  `HealthReportDto { verdict, since_unix }` with `HealthReportDto::from_report(
  report)`. Tray and panel therefore show the same report during forced checks,
  with no extra state; `AppState.health` keeps the real report (SPEC-0015 reads
  it).
- **No report yet.** `get_snapshot` returns `null` until the first report exists
  and the store stays `loading` (SPEC-0009 §3.3), which shows `panel.loading`.
  `health` itself is never null, so no section guards it.
- **No `dims`.** No M3 section needs the per-dimension levels (SPEC-0012 has its
  own `StorageDto.level`), so the DTO does not carry them. This also keeps a
  second `StorageLevelDto` out of `panel_dto` (one definition, SPEC-0012's).
- **Golden JSON.** `src/test/fixtures/health-dto.json` holds the serialisation of
  one hand-built report that covers every field: a Critical `Swapping` reason
  with an app culprit and the System culprit with a probable Spotlight cause, a
  `CpuRunaway` (with `appKey`), and a `DiskFull` with `byRealFree`. Every
  `cpuPct` in it is an exact binary fraction (35.5, 12.25, 0.0), so the f32 to
  JSON to f64 round trip is exact. The Rust test compares
  `serde_json::from_str::<Value>(&serde_json::to_string(&dto)?)` with the parsed
  file (`include_str!("../../../src/test/fixtures/health-dto.json")`). It goes
  through the string, which is what IPC sends: `serde_json::to_value` widens an
  `f32` to `f64` (35.3 becomes 35.29999923706055) and would fail an equal
  comparison, while the string writer prints the shortest form (serde_json
  1.0.157 `write_f32`, `src/ser.rs:1691`). Vitest renders the same file through
  §3.5 and the components. A rename on either side breaks a test.
- **TS mirror.** `src/lib/ipc.ts` adds the same shapes as string-literal unions
  and `type`s (`ReasonDto`, `CulpritDto`, `ReasonKind`, `Severity`,
  `Dimension`, …) and the `reasons` field of `HealthReportDto`. `reasons.ts`
  switches over `ReasonKind` with a `never` check, so a new Rust kind fails
  `tsc` once the union is updated; an unknown kind at run time (not reachable:
  both ship in one bundle) logs `console.error` and the reason is skipped.
  SPEC-0009's `isPanelSnapshot` guard also checks that `health.reasons` is an
  array.

### 3.3 On-screen fixtures (`src/test/fixtures/snapshot-health-*.json`)

On-screen checks need every reason kind, but stressing the Mac into each state
is slow and some states (thermal Critical, 16 days of uptime) cannot be made on
demand. Each state is a full `PanelSnapshot` file, loaded in a debug bundle with
SPEC-0009's `BREATHBAR_PANEL_FIXTURE` (debug builds only; `get_snapshot` returns
it and emission is off) or in the dev browser preview with `?fixture=<name>`.
No new environment variable and no Rust fixture code: the tray is unaffected
(use `BREATHBAR_FORCE_LEVEL` for it).

Every file uses `atUnix` 1 800 000 000 and the times below as offsets from it,
so "há 4 min" reads the same on every run.

| File (`snapshot-health-…`) | Verdict | Reasons (in order) |
| --- | --- | --- |
| SPEC-0009's `snapshot-ok.json` | Ok, since −2 h | none |
| `memory` | Critical, since −240 s | `Swapping` Critical (swap 8 GiB; Google Chrome 6.1 GiB, Docker 4.0 GiB); `CpuRunaway` Strained Docker, since −420 s; `LongUptime` Info, 16 days |
| `cpu` | Strained, since −180 s | `CpuBusy` Strained, since −180 s, culprit System (temporary, probable Spotlight); `Warm` Info; `LowPower` Info |
| `disk` | Strained, since −3 h | `DiskLow` Strained (14 GB available); `DiskForecast` Info, 8 days |
| `diskfull` | Critical, since −600 s | `DiskFull` Critical, `byRealFree`, 3.0 GB |
| `hot` | Critical, since −60 s | `Hot` Critical |
| `long` | Strained, since −30 s | `MemoryPressure` Strained, swap 0, `temporary`; culprits: `mdworker_shared` (measured Spotlight, 2.1 GiB) first, then an 80-character app name (1.5 GiB) |

Every fixture follows the engine's rules (SPEC-0007 §3.7–§3.8): at most 3
reasons; none when the verdict is Ok; the first one is Strained or Critical
otherwise; ordered by severity, then dimension (then a live cause before a held
one, which the DTO does not say, so the test does not check the rest);
`temporary` exactly when the first culprit has a cause; `appKey` only on
`cpuRunaway`. AC-4 checks these rules on every `snapshot-*.json`, SPEC-0009's
files included.

### 3.4 Formatting (`src/lib/format.ts`, SPEC-0009)

Bytes are formatted with SPEC-0009's `formatDisk` and `formatMemory` (integer
port of `format.rs`, shared `src/lib/format-vectors.json`). This spec adds no
formatter and does not touch the vector file. Disk values (`DiskLow`,
`DiskFull`) use `formatDisk`; culprit sizes use `formatMemory`.

### 3.5 Sentences (`src/lib/duration.ts`, `src/lib/reasons.ts`)

All functions are pure and take the translator `t` and the `locale` from
SPEC-0009's `useT()` / `useLocale()` (`src/lib/i18n-context.tsx`); components
only render their results.

**Durations.** `elapsed(fromUnix, nowUnix) = max(0, nowUnix − fromUnix)` seconds,
with `nowUnix` = the snapshot's `atUnix` (never `Date.now()`, so tests are
deterministic and both clocks are Rust's). `formatDuration(s, t)`:

| Seconds | Key | pt-BR / en |
| --- | --- | --- |
| < 60 | `time.lessThanMinute` | "menos de 1 min" / "less than 1 min" |
| < 3 600 | `time.minutes` (n = ⌊s/60⌋) | "{n} min" / "{n} min" |
| < 86 400 | `time.hours` (n = ⌊s/3600⌋) | "{n} h" / "{n} h" |
| < 172 800 | `time.dayOne` | "1 dia" / "1 day" |
| else | `time.days` (n = ⌊s/86400⌋) | "{n} dias" / "{n} days" |

UX §6 asks for `Intl.RelativeTimeFormat`. On this Mac's Node it gives
"há 4 min." (with a period) and "4 min. ago", and its output follows the ICU
build, which differs between Vitest (Node) and the app (WebKit). Catalog keys
give the UX text exactly ("há 4 min") in both. Recorded as D2.

**Display name** of a culprit, `displayName(c, t)`: a measured cause → its
`cause.*` label; a probable cause → `reason.probable` "{label} (provavelmente)"
/ "{label} (probably)" with that label (D8); the System bucket (`key === null`)
→ `app.system`; otherwise `name`, cut to 32 code points plus "…" (the tray's
rule). Its size, `culpritSize(c, locale, t)`: `formatMemory(memoryBytes)`,
wrapped in `reason.approx` ("cerca de {size}" / "about {size}") for the System
bucket, which is an estimate (health model).

**Card sentence**, `verdictSentence(report, t, locale)`, from `reasons[0]`
(timeless: the card shows the duration separately):

| Top reason | Key | pt-BR | en |
| --- | --- | --- | --- |
| none (verdict Ok) | `verdict.sentence.ok` | Memória, processador e disco estão folgados. | Memory, processor and disk have room to spare. |
| `MemoryPressure` with `value` 0 or null | `verdict.sentence.memory` | Falta memória: os apps abertos precisam de mais do que o Mac tem livre. | Not enough memory: open apps need more than your Mac has free. |
| `Swapping` Strained (added by SPEC-0029) | `verdict.sentence.swapping` | O Mac está usando o disco como memória extra. | Your Mac is using the disk as extra memory. |
| `SwapGrowth`, `Swapping` Critical, or `MemoryPressure` with `value` > 0 | `verdict.sentence.swap` | Falta memória: o Mac está usando o disco como memória extra. | Not enough memory: your Mac is using the disk as extra memory. |
| `CpuBusy` | `verdict.sentence.cpuBusy` | O processador está muito ocupado, e tudo fica mais lento. | The processor is very busy, so everything slows down. |
| `CpuRunaway` | `verdict.sentence.runaway` | {app} está usando o processador em segundo plano. | {app} is using the processor in the background. |
| `Hot` Strained | `verdict.sentence.hot` | O Mac está quente e reduziu a velocidade para esfriar. | Your Mac is hot and slowed itself down to cool off. |
| `Hot` Critical | `verdict.sentence.hotCritical` | O Mac está muito quente e reduziu bastante a velocidade para esfriar. | Your Mac is very hot and slowed itself down a lot to cool off. |
| `DiskLow` | `verdict.sentence.diskLow` | O disco está quase cheio: restam {free} livres. | The disk is almost full: {free} left. |
| `DiskFull` | `verdict.sentence.diskFull` | O disco está cheio: restam só {free}. O Mac pode travar e não consegue se atualizar. | The disk is full: only {free} left. Your Mac may freeze and cannot update. |
| `DiskFull`, `byRealFree` | `verdict.sentence.diskFullRealFree` | O disco está cheio: só {free} estão realmente livres. | The disk is full: only {free} is actually free. |
| an Info kind (unreachable: SPEC-0007 §3.8) | — | that reason's list text (below) | |

`{free}` is `formatDisk(value)`; `{app}` is `displayName(culprits[0])`. The
`verdict.sentence.swap` text is UX §3's mock line, word for word. The
`DiskFull` second sentence is UX §7's notification body.

**Reason sentences**, `reasonText(reason, t, locale, nowUnix)` (no final period,
as in the UX mock):

| Kind | Key | pt-BR | en |
| --- | --- | --- | --- |
| memory kinds, 0 culprits | `reason.memory.low` | Pouca memória | Low memory |
| memory kinds, 1 culprit | `reason.memory.lowOne` | Pouca memória: {app} usa {size} | Low memory: {app} uses {size} |
| memory kinds, 2 culprits | `reason.memory.lowTwo` | Pouca memória: {app} ({size}) e {app2} ({size2}) usam mais | Low memory: {app} ({size}) and {app2} ({size2}) use the most |
| `CpuBusy`, 0 culprits | `reason.cpu.busy` | Processador muito ocupado há {duration} | Processor very busy for {duration} |
| `CpuBusy`, 1 culprit | `reason.cpu.busyTop` | Processador muito ocupado há {duration}: {app} usa mais | Processor very busy for {duration}; {app} uses the most |
| `CpuRunaway` | `reason.cpu.runaway` | {app} usa o processador em segundo plano há {duration} | {app} has been using the processor in the background for {duration} |
| `Hot` Strained / Critical | `reason.thermal.hot` / `.hotCritical` | O Mac está quente e reduziu a velocidade / O Mac está muito quente e reduziu bastante a velocidade | Your Mac is hot and slowed down / Your Mac is very hot and slowed down a lot |
| `Warm` | `reason.thermal.warm` | O Mac está esquentando | Your Mac is warming up |
| `LowPower` | `reason.thermal.lowPower` | Modo de Pouca Energia ativo: o Mac fica mais lento de propósito | Low Power Mode is on: your Mac runs slower on purpose |
| `DiskLow` | `reason.storage.low` | Disco quase cheio: {free} livres | Disk almost full: {free} free |
| `DiskFull` / `byRealFree` | `reason.storage.full` / `.fullRealFree` | Disco cheio: {free} livres / Disco cheio: só {free} realmente livres | Disk full: {free} free / Disk full: only {free} actually free |
| `DiskForecast`, days ≠ 1 / = 1 | `reason.storage.forecast` / `.forecastOne` | No ritmo atual, o disco enche em ~{days} dias / … em ~1 dia | At this pace, the disk will be full in ~{days} days / … in ~1 day |
| `LongUptime` | `reason.uptime.long` | O Mac está ligado há {days} dias. Reiniciar costuma ajudar | Your Mac has been on for {days} days. Restarting usually helps |

- `{duration}` = `formatDuration(elapsed(reason.sinceUnix, nowUnix))`, so the
  UX mock's "Docker usa o processador em 2º plano há 7 min" reads "Docker usa o
  processador em segundo plano há 7 min" (no abbreviation, D7).
- `{days}` is `value` as a plain integer. `LongUptime` is always > 14 days, so it
  has no singular form; the forecast's singular follows SPEC-0008 §3.7.
- The `reason.storage.forecast*` texts are SPEC-0008's, adopted here unchanged.
- A probable cause reads, for example, "Pouca memória: Indexação do Spotlight
  (provavelmente) usa cerca de 3,4 GB", with the "temporário" chip after it.
- A missing `value` where one is needed (not produced by the engine) falls back
  to the culprit-free or number-free key of that row (`reason.memory.low`,
  `reason.storage.*` → `tray.reason.diskLow`/`diskFull` text) and logs
  `console.error` once per kind.

**Suggestion**, `suggestionFor(report)`: `"storage"` when `reasons[0]` is
`DiskLow` or `DiskFull`, otherwise `null` (memory/CPU: SPEC-0014; thermal: the
sentence already explains, UX §3.1; Ok: none).

### 3.6 Verdict card (`verdict-card.tsx`)

Rendered in SPEC-0009's `verdict` slot only when the store is `ready`. Reads
`health` and `atUnix` from `panel-store` through selectors. Markup (UX §8: the
verdict is the `h1`, actions are buttons):

```html
<section class="verdict-card" data-level="strained" aria-labelledby="verdict-word">
  <div class="verdict-head">
    <LevelShape level="strained" />                       <!-- aria-hidden -->
    <h1 id="verdict-word">Pesado</h1>
  </div>
  <p class="verdict-sentence">Falta memória: o Mac está usando o disco como memória extra.
     <span class="verdict-since">há 4 min</span></p>
  <Button variant="primary">Ver o que ocupa o disco</Button>   <!-- storage only -->
  <p role="status">…</p>                                       <!-- only after a failed open -->
  <p role="status" aria-live="polite" aria-atomic="true" class="sr-only"></p>  <!-- §3.8 -->
</section>
```

- **Word**: `tray.level.{ok,strained,critical}` ("Tudo certo", "Pesado",
  "Crítico"), the same keys the tray uses, so the two never drift. It replaces
  SPEC-0009's interim `h1`.
- **Since**: `verdict.since` "há {duration}" / "for {duration}" with
  `elapsed(health.sinceUnix, atUnix)`, rendered as
  `<time dateTime="PT{s}S">` (ISO 8601 duration).
- **Suggestion button** (storage): SPEC-0009's `<Button variant="primary">`
  (`src/components/ui/button.tsx`: `--bb-accent`/`--bb-on-accent`, hit target
  `--bb-hit`, 2 px `--bb-focus` ring on `:focus-visible`), text
  `verdict.action.storage` "Ver o que ocupa o disco" / "See what is using the
  disk". Click → SPEC-0012's `openSystemSettings("storage")` helper in
  `ipc.ts` (`invoke("open_system_settings", { pane: "storage" })`), with the
  same behaviour as SPEC-0012's manage button (§3.4 there): clicks within 1 s
  of a sent command are ignored; on success Rust hides the panel
  (`HideReason::Handoff`); on rejection `console.error` and a `role="status"`
  line with SPEC-0012's `storage.openFailed` text ("Não consegui abrir os
  Ajustes do Sistema." / "Couldn't open System Settings.") appears under the
  button until the panel reopens (the home-view remount clears it). Clicking
  again retries.
- **If SPEC-0012 is not merged yet** when this spec is implemented, this PR
  adds, exactly as SPEC-0012 defines them, the `open_system_settings` command
  in `system_links.rs`, `HideReason::Handoff`, the `"open_system_settings"`
  entry in `build.rs`'s app manifest, `allow-open-system-settings` in
  `capabilities/main.json` (panel window only), the `SettingsPane` type and
  `openSystemSettings` helper in `ipc.ts`, and the `storage.openFailed` key.
  SPEC-0012's PR then reuses them.
- **Shared open hook** `src/hooks/use-open-target.ts`, named identically in
  SPEC-0012 §3.4/§3.7: `useOpenTarget(open: () => Promise<unknown>)` returns
  `{ trigger(): void; failed: boolean }`. `trigger` ignores calls within 1 s of
  a sent command; a rejection logs `console.error` and sets `failed`, which a
  later success clears and the home-view remount resets. It covers both open
  commands (`open_system_settings` and `open_activity_monitor`) because it
  takes the call as an argument: this card's button and SPEC-0012's manage
  button pass `() => openSystemSettings("storage")`, SPEC-0012's footer links
  pass that or `openActivityMonitor`. Its owner is **whichever of SPEC-0010 and
  SPEC-0012 lands first**: that PR adds the hook and `use-open-target.test.ts`;
  the other reuses it and adds nothing to it.
- The suggestion slot is a `switch` over `suggestionFor`'s result; SPEC-0014
  adds its `"quit"` arm.

### 3.7 Why section (`why-section.tsx`) and shapes (`level-shape.tsx`)

```html
<Section id="why-title" title="Por que está assim">
  <ul class="why-list">
    <li data-severity="critical"><LevelShape severity="critical" size="bullet"/>
        <span class="sr-only">Crítico:</span>
        <span>Pouca memória: Google Chrome (6,1 GB) e Docker (4,0 GB) usam mais</span></li>
    <li data-severity="strained">…<Chip tone="neutral">temporário</Chip></li>
  </ul>
</Section>
```

- SPEC-0009's `Section` primitive (`<section aria-labelledby>` with an `h2`).
  Title `why.title` "Por que está assim" / "Why it's like this". Up to 3 `li` in
  the DTO's order (the engine already ranks and truncates; the UI never
  re-sorts). Verdict Ok (empty list) → no `ul`, a `<p>` `why.nothing` "Nada
  pesando agora" / "Nothing heavy right now" (FR-13). Rendered in the `why`
  slot only when the store is `ready`.
- **Severity for screen readers.** Each `li` starts with a visually hidden
  prefix, `why.severity.{critical,strained,info}`: "Crítico:" / "Critical:",
  "Pesado:" / "Strained:", "Informação:" / "Info:". The shape shows severity to
  the eye; the prefix says it to VoiceOver (NFR-5, WCAG 1.3.1).
- **Chip** `why.temporary` "temporário" / "temporary" when `reason.temporary`:
  SPEC-0009's `Chip` with its `neutral` tone (`--bb-button` background,
  `--bb-fg` text: 13.8:1 light, 10.4:1 dark; the tone, its pair in AC-14 and
  its more-contrast border are SPEC-0009's), `text-secondary`.
- **Shapes (NFR-5, never colour alone).** One inline SVG component, `fill` /
  `stroke` = `currentColor`, `aria-hidden="true"`, `data-shape` for tests:

  | Level / severity | Shape | Colour token |
  | --- | --- | --- |
  | Ok (card only) | circle outline with a check | `--bb-level-ok` |
  | Strained | half-filled circle (UX mock "◐") | `--bb-level-strained` |
  | Critical | filled circle with an exclamation mark | `--bb-level-critical` |
  | Info (bullet only) | small circle outline | `--bb-muted` |

  The card shape is `1em` of the `h1`; bullets are `0.75em` of the text. The
  shapes mirror the tray glyph marks (plain / half-filled / exclamation,
  SPEC-0006 §3.8).
- The reason list items are not interactive, so SPEC-0009's list navigation
  (`data-nav-list`) does not apply here (it applies to SPEC-0011's rows).

### 3.8 Live announcements (`use-verdict-announcer.ts`)

UX §8: "Verdict changes go to an `aria-live="polite"` region, at most once per
minute." SPEC-0009 adds no live region of its own.

- The card always renders `<p role="status" aria-live="polite"
  aria-atomic="true" class="sr-only">` (present from the first render, empty;
  a live region must exist before its text changes). The visible `h1` and
  sentence are **not** live, so the 2 s re-renders are silent.
- **What counts as a change**: the verdict **level** of a newly accepted
  snapshot (a higher `seq`) differs from the last level seen while the panel is
  visible. Reasons changing under the same level are not announced.
- **Baseline**: at mount and on `panel:will-show` the hook records the store's
  current `seq` and clears its state; the first snapshot with a higher `seq`
  (SPEC-0009 fetches one on `panel:will-show`) is the baseline and is never
  announced (the user hears the `h1` anyway). The panel's content remounts on
  every hide (SPEC-0009 §3.7, `viewEpoch`), so unmount cancels any pending
  timer and the region starts empty on the next open.
- **Throttle (trailing)**: on a change, if no announcement happened in the last
  60 000 ms (`Date.now()`), the region text becomes
  `verdict.announce` "Agora: {level}. {sentence}" / "Now: {level}. {sentence}"
  at once. Otherwise one timer fires at `last + 60 s` and announces the
  **current** verdict, but only if its level still differs from the last
  announced one (a change that reverted inside the window says nothing).
- It subscribes to `panel:will-show` with `listen` (already granted,
  `core:event:allow-listen`), StrictMode-safe like `use-panel.ts` (cancel flag
  plus unlisten).

### 3.9 Styles and tokens

- Styling uses SPEC-0009's Tailwind theme utilities and tokens only (no new CSS
  file): the verdict word `text-verdict` (1.875 rem, 28.1 px at normal size),
  sentence and reasons `text-body`, since label and chip `text-secondary`
  (13.1 px), section title through `Section` (`text-title`). All sizes follow
  the root size, so SPEC-0009's `applyTextSize` (`normal`/`large`/`xlarge`,
  ×1.0/1.15/1.3) scales the whole section.
- Level colours are SPEC-0009's `--bb-level-{ok,strained,critical}` (all ≥ 4.5:1
  on `--bb-card` in light and dark), so they may colour normal text (UX §8:
  "amber text uses a dark amber"). The Strained and Critical words use their
  level colour; the Ok word uses `--bb-fg` (calm), with the green check shape.
- **More contrast.** This spec uses SPEC-0009's more-contrast
  `--bb-level-*` values unchanged (SPEC-0009 §3.9, all ≥ 7:1 on card, checked
  by its AC-14) and adds no token or value to `tokens.css`. The chip's 1 px
  `--bb-fg` border under more contrast is part of SPEC-0009's `Chip`.
- **No transitions or animations** in this section, so `prefers-reduced-motion`
  needs no override. Text wraps (`overflow-wrap: anywhere` for names); nothing
  truncates with CSS except through `displayName`. At `xlarge` about 318 px are
  left for text, and everything wraps.
- No inline `style` attribute is emitted, which keeps `style-src 'self'` intact
  (SPEC-0001 CSP). No `img`, no remote origin.

### 3.10 Catalog keys

Added to both `locales/pt-BR.json` and `locales/en.json` (texts in §3.5–§3.8):

```text
verdict.{since, announce}
verdict.sentence.{ok, memory, swap, cpuBusy, runaway, hot, hotCritical,
                  diskLow, diskFull, diskFullRealFree}
verdict.action.storage
why.{title, nothing, temporary}
why.severity.{critical, strained, info}
reason.{approx, probable}
reason.memory.{low, lowOne, lowTwo}
reason.cpu.{busy, busyTop, runaway}
reason.thermal.{hot, hotCritical, warm, lowPower}
reason.storage.{low, full, fullRealFree, forecast, forecastOne}
reason.uptime.long
time.{lessThanMinute, minutes, hours, dayOne, days}
```

Reused, not duplicated: `tray.level.*`, `cause.*`, `app.system`,
`storage.openFailed` (SPEC-0012; added here only if this PR lands first, §3.6).
`reasons.ts` exports `VERDICT_KEYS`, every key this spec reads; a test checks
each resolves in both catalogs (the tray's `KEYS` pattern). The parity test in
`src/lib/locales.test.ts` stays the single parity checker.

**Docs to update** (in this spec's implementation PR):
- UX spec §3.1: pt-BR label of the storage suggestion; "Quit {app}" arrives
  with SPEC-0014. §3.2: transient work is a culprit label with the chip, not a
  reason of its own (SPEC-0007 D9); bullets are severity shapes with a spoken
  prefix. §3 mock: the swap figure moves out of the list ("8 GB em swap" uses a
  technical word, §6). §6: durations come from catalog keys, not
  `Intl.RelativeTimeFormat` (D2).
- Owner checklist: AC-17, AC-18. Specs README row; devlog; CHANGELOG (M3).

## 4. Acceptance criteria

**DTO (Rust)**
- [x] AC-1: `HealthReportDto::from_report` maps `verdict`, `since`, every
      `ReasonKind` (12), every `Severity`, `Dimension`, `CauseId`, `Certainty`,
      both culprit keys (`App` → string, `System` → `null`), `value`,
      `by_real_free`, and sets `app_key` only for `CpuRunaway`; order of reasons
      and culprits is kept.
- [x] AC-2: The golden test: `to_string` of the reference DTO, re-parsed as a
      `Value`, equals `src/test/fixtures/health-dto.json` (camelCase fields,
      camelCase enum strings, `"icloud"`, `null` for `None`); every `cpuPct` in
      the file is an exact binary fraction; the file also deserialises back
      into an equal DTO.
- [x] AC-3: `panel_dto::build` sets `health` to `from_report` of the report it
      is given; with SPEC-0009's `shown_report` under a forced Strained level,
      `health` is verdict `strained` with one `memoryPressure` reason whose
      culprits are the real top memory apps.
- [x] AC-4: Fixture rules: a test reads every `src/test/fixtures/snapshot-*.json`
      (`read_dir` under `env!("CARGO_MANIFEST_DIR")/../src/test/fixtures`) and
      checks §3.3's rules (≤ 3 reasons; empty ⇔ Ok; first Strained or Critical
      otherwise; SPEC-0007 §3.8 order on severity and dimension;
      `temporary` ⇔ first culprit has a cause; `appKey` only on `cpuRunaway`),
      and that each `snapshot-health-*.json` has the verdict and reason kinds
      of §3.3's table and `atUnix` 1 800 000 000.

**Pure TS**
- [x] AC-5: `reasons.ts` and `verdict-card.tsx` import byte formatting only
      from `src/lib/format.ts` (`rg` finds no other `GB`/`1024`/`1000` maths in
      `src/app/sections/verdict/` or `reasons.ts`).
- [x] AC-6: `formatDuration` at 0, 59, 60, 3 599, 3 600, 86 399, 86 400,
      172 799, 172 800 s and a negative elapsed (→ "menos de 1 min"), both
      locales, exact strings.
- [x] AC-7: `verdictSentence` and `reasonText` table tests, both locales, exact
      strings, for every row of §3.5, including: 0/1/2 culprits; the System
      culprit ("macOS (sistema)", "cerca de 3,4 GB"); a measured cause
      ("Indexação do Spotlight") and a probable one, as the full sentence
      "Pouca memória: Indexação do Spotlight (provavelmente) usa cerca de
      3,4 GB" / "Low memory: Spotlight indexing (probably) uses about 3.4 GB"
      (the en label as SPEC-0007's `cause.spotlight` gives it); an 80-character
      name cut to 32 + "…"; `byRealFree`; forecast 1 and 8 days; runaway
      "há 7 min" from `sinceUnix = atUnix − 420`; the missing-`value` fallback
      logs once.
- [x] AC-8: `suggestionFor`: `diskLow`/`diskFull` top → `"storage"`; memory,
      CPU, thermal top, Ok and a storage reason in second place → `null`.
- [x] AC-9: `VERDICT_KEYS` all resolve in both catalogs; `locales.test.ts`
      passes.

**Components (Vitest + Testing Library, golden JSON and fixtures)**
- [x] AC-10: Card: for each level the `h1` holds the `tray.level.*` word,
      `data-level` and the shape's `data-shape` differ per level, the sentence and
      "há 4 min" / "for 4 min" render from `sinceUnix`/`atUnix`; with the store
      `loading` the card and the Why section are not rendered (SPEC-0009 shows
      `panel.loading`).
- [x] AC-11: A store update (a snapshot with a higher `seq`, as SPEC-0009's
      `health:update` handler accepts it) re-renders the card and list with no
      remount (FR-20).
- [x] AC-12: Suggestion: shown only for a storage top reason, as SPEC-0009's
      primary `Button`; clicking calls the mocked `openSystemSettings("storage")`
      once through `useOpenTarget` (`src/hooks/use-open-target.ts`), also for a
      double click within 1 s; a rejection logs
      `console.error`, shows the `role="status"` `storage.openFailed` line, and
      throws nothing. Keyboard: `user.tab()` from the scroll region reaches the
      button first (DOM order), it matches `:focus-visible`, and Enter and
      Space each call the helper once (1 s apart).
- [x] AC-13: Why: renders ≤ 3 `li` in DTO order with severity shapes; each
      `li`'s accessible text starts with the `why.severity.*` prefix for its
      `data-severity` ("Crítico:", "Pesado:", "Informação:"); the chip only on
      `temporary`; Ok → "Nada pesando agora" and no `ul`; Info bullets use the
      outline shape.
- [x] AC-14: Announcer (fake timers): the live region exists and is empty at
      first render; the first snapshot with a higher `seq` after mount or
      `panel:will-show` is silent; a change at t = 0 announces "Agora: Crítico.
      …"; a second change at t = 30 s is announced at t = 60 s with the
      then-current level; a change reverted within the window announces
      nothing; same level with other reasons announces nothing; an equal `seq`
      re-render announces nothing; unmount cancels the timer; StrictMode double
      mount leaves one `panel:will-show` listener.
- [x] AC-15: Styles: SPEC-0009's AC-14 contrast test passes unchanged (this
      spec adds no token; `git diff src/styles/tokens.css` is empty in this
      PR); `rg` finds no `transition`/`animate-` class, no `px` font size and no
      hex colour in `src/app/sections/verdict/`; the rendered markup has no
      `style=` attribute.

**On screen (agent, debug bundle `bun tauri build --debug`)**
- [x] AC-16: With `open --env BREATHBAR_PANEL_FIXTURE=$PWD/src/test/fixtures/
      <file> --env BREATHBAR_LOCALE=pt-BR Breathbar.app`, then `open` again
      (FR-66 opens the panel), a `screencapture` of `snapshot-ok.json` and each
      `snapshot-health-*.json` (pt-BR), of `memory` and `disk` (en), and of
      `long` at `xlarge` text (dev browser preview `?fixture=…&text=xlarge`)
      shows: the texts of AC-7/AC-10, nothing clipped or overflowing the 360 pt
      card, the long name wrapped/cut, the chip, the shapes. For `disk`,
      clicking the button brings System Settings to the front on the Storage
      pane (`osascript` frontmost-process check plus a screenshot), and the
      panel hides (`HideReason::Handoff`). With `BREATHBAR_FORCE_LEVEL=strained`
      and no fixture, the panel says "Pesado" like the tray, and after ≥ 70 s
      open without reopening, "há menos de 1 min" has become "há 1 min" (live
      refresh, FR-20). Web Inspector console: no CSP or i18n errors.

**Owner checks** (go to the owner checklist; the spec stays *In progress* until done)
- [ ] AC-17: **Owner check, VoiceOver:** on the `memory` and `ok` fixtures the
      `h1` verdict and the sentence with "há 4 min" are read in order, before
      the first card. (Dropped 2026-12-21, SPEC-0025: the "Por que está assim"
      heading, the reasons with their prefixes and "temporário", and the storage
      button; none of them exists any more.)
- [ ] AC-18: **Owner check, announcements:** in a normal debug run
      with the panel open, start `yes > /dev/null` once per core
      (`sysctl -n hw.ncpu`) for 3 min (CpuBusy, health model §2), then stop
      them: VoiceOver speaks "Agora: Pesado. …" and later "Agora: Tudo certo.
      …", never more than once per minute. (Dropped 2026-12-21, SPEC-0025: the
      look of the visible words, shapes and chip.)

**Hygiene**
- [x] AC-19: Every new file under its §3.1 limit (`wc -l`); no new npm package or
      crate (`package.json`, `Cargo.toml` diff); capabilities and `build.rs`
      change only by the `open_system_settings` entries if this PR adds them
      (§3.6); CSP unchanged. If this PR lands before SPEC-0012,
      `use-open-target.test.ts` covers: two triggers within 1 s → one call;
      rejection → `failed` and one `console.error`; a success after a failure
      clears `failed`.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1–AC-4 | `cargo test panel_dto::health` (`health_tests.rs`) | yes |
| AC-5 | `rg` in review | partly |
| AC-6–AC-9 | `duration.test.ts`, `reasons.test.ts` | yes |
| AC-10–AC-13 | `verdict-card.test.tsx`, `why-section.test.tsx` (store seeded with the golden JSON and the `snapshot-*.json` fixtures; `openSystemSettings` mocked; `user-event` for the keyboard) | yes |
| AC-14 | `use-verdict-announcer.test.ts` (`vi.useFakeTimers`, mocked `listen`) | yes |
| AC-15 | SPEC-0009's `tokens.test.ts` + `rg` | yes |
| AC-16 | agent: debug bundle, `BREATHBAR_PANEL_FIXTURE`, dev browser preview, `screencapture`, `osascript`, Web Inspector; results in §7 | no |
| AC-17, AC-18 | **Owner check** | no |
| AC-19 | `wc -l`, diff review | partly |

## 6. Risks and open questions

- **Merge order and shared files.** SPEC-0009 lands first; SPEC-0010, 0011 and
  0012 then add fields and fixture data in any order (B2). Conflicts in
  `panel_dto.rs`, `ipc.ts`, the fixtures and the catalogs are expected but
  additive; each PR lists its additions (§3.1).
- **`open_system_settings` ownership.** Defined by SPEC-0012; whichever of the
  two PRs lands first implements the command, its ACL entries, the helper,
  `src/hooks/use-open-target.ts` and `storage.openFailed` as §3.6 lists. If SPEC-0012 changes the
  name or argument, §3.6 and AC-12 follow.
- **Decided after review (was uncertain): probable-cause wording.** SPEC-0007's
  `cause.probable` ("Provavelmente: {label}") inside a reason sentence gives
  "Pouca memória: Provavelmente: Indexação do Spotlight usa…", two colons and a
  capital mid-sentence (UX §6: plain sentences). The panel uses its own
  `reason.probable` "{label} (provavelmente)" (D8). The tray keeps its approved
  form; the panel already differs from it by showing "temporário" as a chip.
  SPEC-0007 may adopt the inline form later; that is its own change.
- **Deviations from the UX mock** (D1, D3, D7): transient work appears as a
  culprit with "temporário", not as its own third reason; "(8 GB em swap)" is
  dropped from the list (technical word, UX §6) and the card says "o disco como
  memória extra"; "2º plano" is written out.
- **"há N min" when Ok** counts from the last verdict change, which right after
  launch is the launch itself. Accepted: it is still "all good for N min" as far
  as Breathbar knows.
- **Live region in a non-activating panel.** VoiceOver may not speak polite
  updates from a window that is not key. SPEC-0009 focuses the scroll region on
  `panel:shown`, so the panel should be key; AC-18 confirms.

## 7. Verification

Commands, all green from the worktree root (2026-12-20): `bun install
--frozen-lockfile`, `bun run typecheck`, `bun run test` (20 files, 345 tests),
`bun run build`; in `src-tauri`: `cargo fmt --check`, `cargo clippy
--all-targets --locked -- -D warnings`, `cargo test --locked` (233 passed, 11
ignored live tests); `bun tauri build --debug`.

| AC | Result |
| --- | --- |
| AC-1–AC-4 | `panel_dto::health::tests::{maps_every_variant, golden_json, build_uses_the_shown_report, fixtures_follow_the_rules}` pass (AC-4 reads 10 `snapshot-*.json` files and round-trips each) |
| AC-5 | `rg "GB\|1024\|1000"` in `src/app/sections/verdict/` and `src/lib/reasons.ts`: nothing outside tests; bytes only through `formatDisk`/`formatMemory` |
| AC-6–AC-9 | `duration.test.ts`, `reasons.test.ts` (every §3.5 row in both locales, the golden DTO, missing-value fallback logged once, unknown kind skipped) |
| AC-10–AC-13 | `verdict-card.test.tsx`, `why-section.test.tsx` over the golden DTO and all 10 snapshot fixtures. AC-12 keyboard: see D10 |
| AC-14 | `use-verdict-announcer.test.ts` (fake timers, captured `listen`) |
| AC-15 | `tokens.test.ts` unchanged and green; `git diff src/styles/tokens.css` empty; `rg "transition\|animate-\|[0-9]px\|#[0-9a-f]{3,6}" src/app/sections/verdict/` empty; a test checks no `[style]` in the verdict and why slots for every fixture |
| AC-16 | Debug bundle, `BREATHBAR_PANEL_FIXTURE`, window bounds by pid + `screencapture -R`: `snapshot-ok` and the six `snapshot-health-*` (pt-BR), `memory` and `disk` (en) show the AC-7/AC-10 texts, shapes and chip, nothing clipped; the long name reads "Adobe Creative Cloud Helper Serv…". `disk`: a click on "Ver o que ocupa o disco" brought System Settings to the front on Storage (`osascript` frontmost process "System Settings", screenshot) and the panel window was gone (`Handoff`). `BREATHBAR_FORCE_LEVEL=strained`, no fixture: "Pesado" with the real top memory apps; after 70–80 s open, "há menos de 1 min" read "há 1 min". Dev preview `?fixture=snapshot-health-long&text=xlarge`: all text wraps inside the card; console has no errors. The bundle's Web Inspector console was not opened (no screen control of the context menu); CSP is unchanged, so the owner's SPEC-0009 AC-25 check covers it |
| AC-17, AC-18 | Owner checklist (§ SPEC-0010) |
| AC-19 | Line counts within §3.1 (`health.rs` 216, `health_tests.rs` 297, `reasons.ts` 227, `reasons.test.ts` 337, `verdict-card.tsx` 88, `why-section.tsx` 54, `level-shape.tsx` 76, `use-verdict-announcer.ts` 107 / test 161, `use-open-target.ts` 45 / test 56, `duration.ts` 22 / test 34); `system_links.rs` 135 (SPEC-0012's ~160); no `package.json`/`Cargo.toml` change; `build.rs` and `capabilities/main.json` change only by `open_system_settings`; CSP unchanged; `use-open-target.test.ts` covers the three listed cases |

## 8. Implementation log

Filled during/after implementation.

- **Done:** DTO and `from_report` (§3.2); golden and six on-screen fixtures,
  `reasons` in SPEC-0009's four files (§3.3); `duration.ts`, `reasons.ts`;
  `VerdictCard`, `WhySection`, `LevelShape`, `useVerdictAnnouncer` in
  `src/app/sections/verdict/`, wired into `panel-shell.tsx` (interim `h1`
  removed); 42 `verdict.*`/`why.*`/`reason.*`/`time.*` keys per locale. This PR
  landed before SPEC-0012, so it also adds, as SPEC-0012 §3.8 defines them,
  `system_links.rs` with `open_system_settings` only (SPEC-0012 adds
  `open_activity_monitor`), `HideReason::Handoff` (`hides_app()` is false for
  `ResignedKey` and `Handoff`), the ACL entries, `SettingsPane` /
  `openSystemSettings` in `ipc.ts`, `storage.openFailed`, and
  `src/hooks/use-open-target.ts` with its test. `src/test/render-panel.tsx`'s
  `fixtures` map gained the six health files (so SPEC-0009's AC-13 text check
  covers them).
- **Problems → solutions:** see the devlog
  ([2026-12-20-spec-0010](../devlog/2026-12-20-spec-0010.md)): JSON `0` vs
  `0.0` in fixtures, file-size limits (`same_variants!` macro), no
  `user-event` (D10), screenshots of the right instance among three.
- **Follow-ups:** owner AC-17/AC-18; SPEC-0012 reuses the open command, hook
  and key (merge conflict in `system_links.rs`, `panel.rs`, `build.rs`,
  `capabilities/main.json`, `ipc.ts` expected and additive); SPEC-0014 adds the
  `"quit"` arm in `verdict-card.tsx`'s suggestion `switch`. UX nit seen on
  screen: the System culprit with its estimate reads "macOS (sistema) (cerca de
  1,2 GB)" (double parentheses, per §3.5's `lowTwo` + `reason.approx`); left as
  specified.
- **Code review fixes (2026-12-20):** two AC-14 tests could not fail.
  (1) "a change reverted inside the window says nothing" ended on the level
  already shown, so a wrongful re-announcement set identical text; it now
  pushes a change at 61 s and expects it announced at once (a wrongful
  announcement at 60 s would have deferred it). (2) The equal-`seq` check only
  exercised `panel-store`'s `accept()`; a new test sets the store's snapshot
  directly (a different level at a seen `seq`) and re-emits it via
  `resetView()`, expecting no text change and no timer. Each test was checked
  to fail with its guard in `use-verdict-announcer.ts` removed. No source
  change.

## 9. Changes to this spec

Decisions are numbered D1–D9 and referenced above.

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M3 planning |
| 2026-12-20 | D1: transient causes render as the culprit's friendly label plus a "temporário" chip, never as a reason of their own | SPEC-0007 D9 (the engine emits them that way); UX §3.2's mock third row is a culprit label |
| 2026-12-20 | D2: durations from catalog keys (`time.*`, `verdict.since`), not `Intl.RelativeTimeFormat` | Node's ICU prints "há 4 min." and "4 min. ago" (checked 2026-12-20), and ICU differs between Vitest and WebKit; catalog keys give UX's "há 4 min" exactly |
| 2026-12-20 | D3: no swap figure or the word "swap" in the panel in M3; memory sentences say "o disco como memória extra" | UX §6: technical words only inside "Detalhes", which is out of scope |
| 2026-12-20 | D4: raw numbers in the DTO, formatted by the WebView (revised: with SPEC-0009's `format.ts`) | SPEC-0006 §3.3's M3 choice; panel and tooltip must agree (NFR-3) |
| 2026-12-20 | D5: the panel shows the shown (forced) report; on-screen states come from JSON fixtures (revised: through SPEC-0009's `shown_report` and `BREATHBAR_PANEL_FIXTURE`) | Tray and panel must agree during checks; some states cannot be produced on demand |
| 2026-12-20 | D6: severity shown by bullet shape (filled "!" / half-filled / outline), mirroring the level shapes, and spoken by a hidden prefix | NFR-5 (never colour alone; VoiceOver labels everywhere); UX mock bullets |
| 2026-12-20 | D7: "2º plano" is written out as "segundo plano" | Plain words (UX §6); matches SPEC-0007's `tray.reason.runaway` wording |
| 2026-12-20 | D8: a probable cause reads "{label} (provavelmente)" in panel sentences (`reason.probable`) | SPEC-0007's "Provavelmente: {label}" gives two colons inside one reason sentence |
| 2026-12-20 | D9: no `dims` in `HealthReportDto` | No M3 section reads them; avoids a second `StorageLevelDto` |
| 2026-12-20 | Revised after independent review | Binding M3 decisions and review findings: SPEC-0009 owns `format.ts` and its vectors (this spec only uses them; `format.ts` rows, AC-5 and the SPEC-0006 doc line removed); `health` is never null (`get_snapshot` returns `null` until the first report; starting state and `verdict.starting` dropped); the builder takes SPEC-0009's shown report (no `ForcedLevel`, no `build` of its own); `BREATHBAR_HEALTH_FIXTURE` and `fixtures.rs` replaced by `snapshot-health-*.json` files under `src/test/fixtures/` with SPEC-0009's fixture mode, `long` puts the Spotlight culprit first, AC-4 checks SPEC-0007's rules on every fixture, `cycle` replaced by a CPU-load owner check; golden test compares through `to_string` with exact binary `cpuPct`; `Deserialize` on all types; spoken severity prefix (`why.severity.*`); storage button uses SPEC-0012's helper, 1 s guard, failure line and `Handoff`, and SPEC-0009's primary `Button`, plus a keyboard AC; `Section` and `Chip` primitives; components in a section folder (now `src/app/sections/verdict/`); SPEC-0009's level tokens (more-contrast values now SPEC-0009's only, see the cross-spec pass); no own CSS file; three text sizes; merge order in the header; announcer baseline on `panel:will-show` and `seq` |
| 2026-12-20 | Cross-spec consistency pass (M3) | More-contrast level values removed (SPEC-0009's are used unchanged; no `tokens.css` edit); neutral chip tone and its border are SPEC-0009's, conditional addition dropped; edits only `panel_dto/health.rs` (adds `reasons`) and `build`'s one call, snippet header fixed; components moved to `src/app/sections/verdict/` (one convention, SPEC-0009 §3.5); shared hook renamed `src/hooks/use-open-target.ts`, generic over both open commands, owned by whichever of 0010/0012 lands first and named in both specs |
| 2026-12-20 | D10: AC-12's keyboard part without `user-event` | Not a dependency and §3.1 allows no new package; the test checks DOM order (button first focusable in the scroll region), `:focus-visible` on focus, and one call per activation 1 s apart; native Enter/Space activation of `<button>` is the browser's (owner AC-17 covers Tab) |
| 2026-12-20 | Implemented; status In progress (owner checks pending) | AC-1–AC-16 and AC-19 verified (§7); AC-17/AC-18 are the owner's |
| 2026-12-20 | Code review fixes | AC-14 tests for the revert rule and the hook's own `seq` guard made able to fail (§8); test line count 161 |
| 2026-12-20 | Fixture fix (with SPEC-0013) | `snapshot-health-diskfull.json` and `snapshot-critical-long.json` had a `diskFull` reason with `byRealFree: true` and 3 GB while `storage.available` was 4 GB, which the engine never produces (`by_real_free` needs available ≥ 10 GB). Both now use the available wording: `byRealFree: false`, `value` = available (4 GB), `storage.byRealFree: false`; the why-section expectation is "Disco cheio: 4,0 GB livres". `fixtures_follow_the_rules` now also checks the disk rules (regression), and the real-free case stays covered by `snapshot-storage-realfree.json` |
| 2026-12-20 | Changed by SPEC-0014 | §3.5/§3.6: `suggestionFor(report, apps?)` returns a tagged object, `{ kind: "storage" }` or `{ kind: "quit", key, name }` (memory/CPU top reason, culprit `appKey ?? culprits[0].key` without a `cause`, a ready row with `canQuit`), else null; the card renders the `"quit"` arm as SPEC-0014's `QuitSuggestion` (secondary variant, provisional) | Quit and force quit (SPEC-0014 §3.1 item 8) |
| 2026-12-20 | Changed by SPEC-0020 | §3.6: with ≥ 1 row in `storage.scan.result`, the storage suggestion (same text) calls `panel-store.focusStorage()` (scrolls to and focuses "O que mais ocupa espaço") instead of `open_system_settings`; without rows it opens System Settings as before | Storage section v2 (SPEC-0020 §3.6) |
| 2026-12-24 | AC-17 and AC-18 keep only what still exists: the spoken verdict and its announcements. The parts on the reasons list, the suggestion button and the visible words, shapes and chip are dropped, not passed. AC-8, AC-10, AC-12, AC-13, AC-15 and AC-16 stay ticked as history: they passed on 2026-12-20, partly on UI that SPEC-0025 removed the next day | SPEC-0025 §3.2 (owner decision, 2026-12-21). Post-release audit: checks must match the UI that ships |
| 2026-12-25 | Changed by [SPEC-0029](SPEC-0029-memory-level.md): the memory and CPU sentences of §3.5 are visible again, one per card, in the Memory and Processor cards while their level is not OK (`reasonSentence`, taken out of `verdictSentence`); new sentence for a Strained `Swapping`; §3.3 and AC-4 follow the new order of the reasons | Owner decisions D1 and D2 |
