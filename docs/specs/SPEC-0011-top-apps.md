# SPEC-0011: Top apps

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending: AC-11 hover (2 s tooltip, owner checklist), AC-15 owner part, AC-20, AC-21; no agent check pending); the Memory/CPU switch and the "Quem mais usa" heading superseded by [SPEC-0025](SPEC-0025-visual-refresh.md): two cards (2026-12-21) |
| Milestone | M3 |
| Requirements | FR-14, FR-15, FR-20 (this section's live refresh), NFR-3 (the panel's numbers), NFR-5, NFR-6, NFR-1 (no cost while closed) |
| Related ADRs | [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0004](../architecture/decisions/0004-memory-pressure-and-footprint.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md) |
| Depends on | SPEC-0005 (`ProcessSnapshot`, `AppUsage`, `top_by_memory`/`top_by_cpu`; this spec adds per-process rows, §3.2), SPEC-0006 (catalog, `format.rs` rules), SPEC-0007 (`HealthReport.reasons`, `Dimension`, the CPU system-bucket formula, `app.system` key), SPEC-0009 (panel shell and `apps` slot, `PanelSnapshot` envelope with `seq`, `panel-store`, `get_snapshot` / `health:update`, `src/lib/format.ts` and `format-vectors.json`, `LocaleProvider`/`useT()`, `applyTextSize()`, tokens, `Meter`, `icons.ts`, `use-list-navigation.ts`, home-view reset), SPEC-0010 (`HealthReportDto.reasons[].dimension`; `health` is never null inside a snapshot, SPEC-0009 §3.1). **Merge order:** SPEC-0009 first; then SPEC-0010, 0011 and 0012 in any order (each adds fields to its own sub-DTO in `panel_dto/` and to the shared fixtures additively; this spec's additions to `panel_dto/apps.rs` are listed in §3.3); then SPEC-0013. Followed by SPEC-0014 (M4: **Sair** on rows, deny-list) |
| Branch / PR | `spec/0011-top-apps` / #24 |
| Created / Done | 2026-12-20 / — |

## 1. Summary

The panel's "Quem mais usa" section answers *who* is using the Mac. It shows the
five apps that use the most memory or the most processor, with each app's icon,
name, a heat bar and one plain value ("6,1 GB", "Alto · 45%"). Everything else is
folded into "Outros apps" and "macOS (sistema)". A segmented switch flips between
**Memória** and **Processador**; it starts on whichever the verdict is about. An
app with helper processes expands to list them (FR-15), so "Chrome uses 6 GB" can
be checked process by process against Activity Monitor.

Rust already groups processes into apps (SPEC-0005). This spec fills the `apps`
part of SPEC-0009's `PanelSnapshot` (which rows are sent, and the fields each row
gains), adds the per-process detail the expansion needs, and adds the app-icon
cache that SPEC-0005 deferred: icons are read from the app bundle on the main
thread, only when the panel asks for them, encoded as small PNG `data:` URLs and
cached by app key. While the panel is closed there is no icon rendering and no
DTO building; the only standing cost is the per-process rows the sampler now
keeps (§3.2, a few tens of KB, measured in §7).

## 2. Scope

**In scope**
- Rust: the app-row selection rule for `PanelSnapshot.apps` (union of the top
  20 by memory and the top 20 by CPU) and its tests, the `Unavailable` variant
  of SPEC-0009's tagged `AppsDto`, the fields this spec adds to `TopAppsDto`
  and `AppRowDto`, and `ProcessRowDto`, in `src-tauri/src/panel_dto/apps.rs`
  (§3.3). No envelope field is added.
- SPEC-0005 contract addition: per-process rows in `AppUsage` (§3.2), and
  `AppState.processes_unavailable`.
- Icon cache and the `get_app_icons` command (`src-tauri/src/icons/`), with its
  `build.rs` manifest entry, capability grant and CSP check.
- React: the section (`src/app/sections/top-apps/`), its pure logic
  (`src/lib/top-apps.ts`, including `cpuLevel`), the icon store, TS mirrors in
  `src/lib/ipc.ts`. Byte and percent text comes from SPEC-0009's
  `src/lib/format.ts`; this spec adds nothing to that file.
- Catalog keys `apps.*` in both locales (spoken units come from SPEC-0009's
  `spokenSize` and `units.*` keys).
- Keyboard, VoiceOver semantics, reduced motion and contrast for this section.

**Out of scope**
- **Sair / Forçar saída** on rows, the deny-list and the "Não avisar sobre este
  app" item in the expanded view (FR-30…FR-32, FR-51: SPEC-0014/0015, M4). No
  space is reserved for them now.
- The panel shell, section order, scroll container, `get_snapshot` command,
  `health:update` emission, the store, `format.ts`, the `Meter` primitive and the
  tokens (SPEC-0009). The verdict card and reasons (SPEC-0010). Storage and the
  footer links (SPEC-0012).
- Changing the grouping rules of SPEC-0005 (two copies of one bundle id stay one
  row; the expansion shows both, §6).
- A per-app CPU history or sparkline.

**Dependencies.** One new direct crate: `base64 = "0.23"` (justification: PNG
bytes → `data:` URL without a hand-written encoder; 0.23.1 is already in
`Cargo.lock` transitively; `engine::general_purpose::STANDARD` and
`Engine::encode` checked in `base64-0.23.1/src/engine/`). `objc2-app-kit` and
`objc2-foundation` keep their default features, whose 0.3.2 default lists
already include `NSImage`, `NSImageRep`, `NSBitmapImageRep`, `NSGraphics`,
`NSGraphicsContext`, `NSColorSpace`, `objc2-core-foundation` and `NSData`; the PR
still adds them to the explicit feature lists in `Cargo.toml` so the use is
visible. No new npm package (icons come through SPEC-0009's `icons.ts`).

## 3. Design

### 3.1 What the user sees (UX spec §3.3)

The mock from the [UX spec](../product/ux-spec.md#3-panel-fr-10fr-20):

```text
│  Quem mais usa   [Memória|Processad.]│
│  🟦 Google Chrome  ███████  6,1 GB  ›│
│  🐳 Docker         ████     4,0 GB  ›│
│  💬 Slack          ██       1,2 GB  ›│
│  …  Outros apps             2,3 GB   │
│  ⚙  macOS (sistema)         3,4 GB   │
```

Rules, each traced to the UX spec, with this spec's decisions marked **(D)**:

1. **Switch** "Memória | Processador". Default: the top reason's dimension, i.e.
   `Processador` when `health.reasons[0]?.dimension` is `cpu`; `Memória`
   otherwise (no reasons when OK, or memory, storage, thermal or uptime first;
   `health` itself is never null, SPEC-0009 §3.1). **(D)** The default is re-evaluated on every snapshot
   *until the user picks*; a pick holds until the panel hides. It never flips
   while the section is frozen (rule 8). The panel's home-view reset (SPEC-0009
   §3.7: remount keyed by `viewEpoch` on `panel:hidden`) returns it to
   "automatic".
2. **Five app rows** in the current order (`apps.memoryOrder` / `apps.cpuOrder`,
   first five), then "Outros apps", then "macOS (sistema)". Each app row: icon,
   name, heat bar, value, chevron when expandable.
3. **Name** truncates with an ellipsis; the full name is in `title` and is the
   accessible name of the row (visual truncation only). Breathbar is listed like
   any other app ("honesty over vanity").
4. **Heat bar** width = value ÷ the largest value among the five rows of the
   current dimension (UX: "relative to the top app"); a value > 0 draws at least
   2 px. When the largest value is 0 (every top-CPU app at 0% on an idle Mac),
   every bar has width 0 (no division by zero, no `NaN`). Neutral `--bb-meter-*`
   tokens from SPEC-0009, never a state colour: the bar carries no verdict, so
   colour is not the only signal of anything (NFR-5).
5. **Values.**
   - Memory: `formatMemory(bytes, locale)` from SPEC-0009's `format.ts`, binary
     units like Activity Monitor (SPEC-0006 D6): "6,1 GB", "350 MB".
   - CPU, app rows: `"{level} · {pct}"`, level from the % of the whole Mac:
     **Baixo** < 10, **Médio** < 40, **Alto** ≥ 40 (UX §3.3), on the rounded
     percentage, so the word and the number never disagree. The mock's
     "Alto · 35%" contradicts that rule; the UX spec example is corrected to
     "Médio · 35%" (Docs to update).
   - CPU, aggregate rows ("Outros apps", "macOS (sistema)"): the percentage only,
     no level word ("5%", "cerca de 5%").
6. **"Outros apps"**: the sum over all apps not in the five rows of the current
   dimension (`total − Σ five`), with no bar or chevron; a "…" glyph. Hidden when
   `appCount ≤ 5`. Its accessible description says how many ("23 outros apps",
   "1 outro app").
7. **"macOS (sistema)"** (`app.system`, SPEC-0007): `apps.systemBucketBytes` in
   memory, `apps.systemBucketCpuPct` in CPU, both prefixed "cerca de" / "about" (health model
   §5: a lower bound for memory, approximate for CPU). Gear glyph, no bar, no
   chevron, always last. Accessible description: `apps.systemNote`. **(D)** In
   memory mode the row is **always shown**: the bucket is a lower bound that can
   read 0 exactly when memory is tight (health model, "Transient causes"), which
   is when the user opens the panel to find out why. When it formats to 0 the
   value reads `apps.system.unmeasured` ("não medido agora" / "not measured right
   now") instead of "cerca de 0 MB". In CPU mode the row is hidden only while
   `systemBucketCpuPct` is `null`.
8. **(D) Frozen order.** (The reason line of SPEC-0029 has a wider freeze: the
   whole panel.) While the pointer is over the section or focus is inside
   it (switch **and** list), row *order* and the automatic switch stay as they
   were; values, bars and process lists keep updating from the new snapshot.
   Rows carry 20 apps per dimension (§3.3), so a frozen row that falls out of the
   top 5 still has fresh data. If a frozen key is missing from the new snapshot
   entirely (it fell out of both top-20 lists, or the app quit), the section
   keeps its last `AppRowDto` in place, with its last values and its expanded
   process list, until the freeze ends. When both pointer and focus leave, order
   catches up and rows absent from the snapshot drop out; if the focused row
   drops out then, focus moves to the next row button (or the switch when none is
   left), before SPEC-0009's focus rescue would send it to `panel-scroll`.
   Without this, rows jump under the cursor every 2 s and React's re-ordering
   can drop focus.
9. **Expand (FR-15)** (D): an app row is expandable when `processCount ≥ 2`.
   Expanded, it lists up to **10** of its processes, sorted by the current
   dimension (same tie-breaks as SPEC-0005: other dimension desc, then pid asc),
   each with name and value (no icon, no bar), then "e mais {count} processos"
   ("e mais 1 processo") when `processCount > 10`. Several rows may be open at
   once. Expansion state is per app key and resets with the home view (rule 1).
   An expanded app that leaves the five rows (order not frozen) disappears with
   its list.
10. **States.** `pending` (snapshot present, no process snapshot yet): one line
    "Medindo os apps…". `unavailable` (the process sampler failed, SPEC-0005
    §3.3 errors): one line "Não foi possível listar os apps agora." The switch
    stays visible in both. Before the first snapshot at all, SPEC-0009's shell
    shows `panel.loading` and this section is not mounted.
11. **Icons.** A bundle app shows its own icon (20 × 20 pt, 40 × 40 px PNG). A row
    without a bundle (`exe:`, `own:`, `name:` keys, e.g. "node", "yes") shows a
    generic app-window glyph. Until an icon arrives, the row shows an empty 20 pt
    slot (no layout shift). Icons are decorative (`alt=""`).

### 3.2 Rust data: per-process rows (SPEC-0005 contract addition)

`AppUsage` keeps only `pids`, but FR-15 needs each process's name and values.
`group.rs` already has them per `RawProc`, so it keeps them:

```rust
// processes/mod.rs (SPEC-0005 §3.1), added field and type
pub struct AppUsage { /* …SPEC-0005 fields… */ pub processes: Vec<ProcUsage> }

#[derive(Clone, Debug, PartialEq)]
pub struct ProcUsage {
    pub pid: i32,
    pub name: String,      // file name of proc_pidpath, else sysinfo name()
    pub memory_bytes: u64, // phys_footprint
    pub cpu_pct: f32,      // cpu_raw / logical_cpus, 0..=100 of the whole Mac
}
```

- Sorted by `memory_bytes` desc, `cpu_pct` desc, `pid` asc. `pids` stays (SPEC-0014
  uses it); a unit test checks `pids` equals the sorted pids of `processes`, and
  that Σ `processes.memory_bytes` = `memory_bytes`.
- Cost: one `String` per readable process (~420 on the test Mac), a few tens of
  KB, built on every process refresh and cloned with `AppState` on each
  publishing wake, **also while the panel is closed**. SPEC-0005 §3.1 already
  sized that clone; `Arc<ProcessSnapshot>` stays its fallback. §7 records the
  closed-panel CPU and footprint before and after this change.
- The PR adds a row to SPEC-0005 §9 ("`ProcUsage` added by SPEC-0011").

`AppState` gains `processes_unavailable: bool`, set by the worker when
`ProcessSampler::new()` returns `Err` (SPEC-0005 §3.3), so the panel can tell
"still measuring" from "will not come".

### 3.3 The apps part of `PanelSnapshot` (`src-tauri/src/panel_dto/apps.rs`)

SPEC-0009 owns the envelope (`PanelSnapshot { seq, atUnix, health, apps,
storage }`, five fields, never renamed, removed or retyped) and lands
`panel_dto/apps.rs` with the tagged `AppsDto { Pending, Ready(TopAppsDto) }`,
`TopAppsDto { rows, system_bucket_bytes }`, `AppRowDto { key, name,
memory_bytes, cpu_pct }`, `TOP_PER_ORDER = 20` and the row-selection rule in
`apps::build`. SPEC-0009 already declares `mod apps;`. This spec only **adds**
to that file: one variant, fields of `TopAppsDto` and `AppRowDto`, and the
builder code. No envelope field is added.

**Additions (all additive; nothing in SPEC-0009's list is renamed or removed):**

```rust
// AppsDto (SPEC-0009 §3.1) gains one unit variant:
#[serde(tag = "status", rename_all = "camelCase")]
pub enum AppsDto { Pending, Unavailable, Ready(TopAppsDto) }   // Unavailable added here

// TopAppsDto (SPEC-0009 §3.1) gains:
pub memory_order: Vec<String>,          // keys, top_by_memory(TOP_PER_ORDER)
pub cpu_order: Vec<String>,             // keys, top_by_cpu(TOP_PER_ORDER)
pub app_count: u32,                     // all app rows in the process snapshot
pub total_memory_bytes: u64,            // Σ apps.memory_bytes
pub total_cpu_pct: f32,                 // readable_cpu_pct()
pub system_bucket_cpu_pct: Option<f32>, // SPEC-0007 §3.7 formula; None when the sample has no CPU reading
pub ram_bytes: u64,                     // MemorySample.total, for "38% da memória"

// AppRowDto (SPEC-0009 §3.1) gains:
pub has_icon: bool,                  // AppUsage.bundle_path.is_some()
pub process_count: u32,              // all processes of the app
pub processes: Vec<ProcessRowDto>,   // ≤ 20 (below), in ProcUsage order

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessRowDto { pub pid: i32, pub name: String, pub memory_bytes: u64, pub cpu_pct: f32 }

/// Pure. Builds `PanelSnapshot.apps`; SPEC-0009's `build` delegates to it.
pub fn build(sample: &Sample, processes: Option<&ProcessSnapshot>,
             processes_unavailable: bool) -> AppsDto;
```

JSON of `apps`: `{"status":"pending"}`, `{"status":"unavailable"}` or
`{"status":"ready","rows":[…],"systemBucketBytes":…,"memoryOrder":[…],
"cpuOrder":[…],"appCount":…,"totalMemoryBytes":…,"totalCpuPct":…,
"systemBucketCpuPct":…,"ramBytes":…}`.

- **Row selection (SPEC-0009's rule, owned and tested here).** `rows` is the
  union of `top_by_memory(TOP_PER_ORDER)` and `top_by_cpu(TOP_PER_ORDER)`,
  deduplicated by key (≤ 40). **Row order** (stated identically in SPEC-0009
  §3.1 and SPEC-0011 §3.3): all rows, CPU-only rows included, are in memory
  order (the sort of SPEC-0005's `top_by_memory`); `rows` carries no display
  order, which comes from `memoryOrder` and `cpuOrder`. A CPU-heavy app with
  little memory is therefore always present in the CPU view, and the 15 rows
  past each top 5 give the freeze (rule 8) fresh data for rows that slip.
- **Status:** `Ready` when `processes` is `Some`; else `Unavailable` when
  `processes_unavailable`; else `Pending`. Only `Ready` carries rows, orders,
  totals and `systemBucketBytes` (SPEC-0009's field inside `TopAppsDto`).
- **Processes per row:** the union of the app's top 10 by memory and top 10 by
  CPU (≤ 20), then kept in `ProcUsage` order. That is exactly what the expanded
  list can show in either dimension (≤ 10, §3.1 rule 9). `process_count` is the
  full count.
- **CPU system bucket:** the formula of SPEC-0007 §3.7,
  `max(0, cpu.total_pct − snapshot.readable_cpu_pct())`, through one shared
  function in `health/causes.rs` (extracted by this PR if SPEC-0007's code
  inlines it), not a copy. It returns `Option<f32>`: `None` when the sample has
  no CPU reading.
- **Inputs.** `processes_unavailable` is read from `AppState` in the same lock in
  which SPEC-0009 clones `latest`, `processes` and `health`; SPEC-0009's `build`
  gains that one argument and passes it to `apps::build` (SPEC-0009 §3.1 allows
  this; see §6).
- **Paths.** `bundle_path` and `bundle_id` are not separate fields, and the
  WebView never *supplies* a path: `get_app_icons` resolves keys against Rust's
  own snapshot (§3.4). Note that keys themselves can contain paths
  (`bundle:<path>`, `exe:<path>`, `own:exe:<path>`, SPEC-0005 §3.1), so paths do
  reach the WebView as opaque identifiers; nothing there reads or uses them as
  paths.
- **Payload:** ≤ 40 rows × ≤ 20 processes × ~90 B ≈ 72 KB worst case, ~10 KB
  typical (most apps have 1–3 processes), every 2 s while open. AC-4 bounds it.
- **Fixtures.** SPEC-0009's `src/test/fixtures/*.json` gain the new fields in
  each `ready` `apps` object; this PR adds `snapshot-apps-cpu.json` (a
  120-process app, a CPU-only row, `systemBucketBytes` 0). Its `health` block
  is: verdict `strained`; once SPEC-0010 is merged (before or after this PR),
  `reasons` is exactly one `cpuBusy` reason (severity `strained`, dimension
  `cpu`, `temporary: false`, `value: null`, `byRealFree: false`, `appKey:
  null`, one app culprit without a cause, the fixture's top CPU app). The file
  must satisfy SPEC-0010 AC-4's rules whenever SPEC-0010 is merged. SPEC-0009's
  AC-2 deserialises them all.

TS mirror in `src/lib/ipc.ts` (hand-written, as the overview says): `AppsDto`
gains `| { status: "unavailable" }`; `TopAppsDto` gains `memoryOrder`,
`cpuOrder`, `appCount`, `totalMemoryBytes`, `totalCpuPct`,
`systemBucketCpuPct: number | null` and `ramBytes`; `AppRowDto` gains
`hasIcon`, `processCount`, `processes: ProcessRowDto[]`. SPEC-0009's
`isPanelSnapshot` guard adds `"unavailable"` to the known `apps.status` values.

### 3.4 Icons (`src-tauri/src/icons/`)

Decision (SPEC-0005 §3.7 asked for it): **lazy, per key, rendered on the main
thread, cached in Rust and in the WebView.**

```rust
#[tauri::command]
pub async fn get_app_icons(app: AppHandle, state: State<'_, SharedAppState>,
                           cache: State<'_, IconCache>, keys: Vec<String>)
    -> Result<HashMap<String, Option<String>>, String>;
```

1. More than **16** keys → `Err("too many keys")` (the panel needs ≤ 10).
2. For each key: a cache hit returns its value. Otherwise find the `AppUsage` with
   that key in the latest snapshot (brief `AppState` lock, paths copied out).
   A known row without `bundle_path` → `None` (final). An **unknown key is left
   out of the result** (retryable: it may become known later). **The path never
   comes from JS**, so the command cannot be used to read arbitrary files.
3. **Threading (verified).** An `async fn` command runs as an ordinary Tokio task
   (tauri 2.13.1 `ipc/mod.rs:387–391` → `async_runtime::spawn`; tauri-macros
   2.8.1 `command/wrapper.rs`), not on a blocking pool, so it must not block.
   Each miss is its own `app.run_on_main_thread(…)` job (tauri 2.13.1
   `app.rs:586`), so the main run loop handles events between icons. Each job
   **writes its result into `IconCache` itself** and then sends it on a
   `std::sync::mpsc` channel. The command waits for the channel inside
   `tauri::async_runtime::spawn_blocking(…)` (`async_runtime.rs:311`), awaited,
   with `recv_timeout` against one overall deadline of **2 s**. Keys not done by
   then are left out of the result; their jobs still finish and cache, so the
   next request hits. No new crate (no `tokio` dependency of our own).
4. Render (`icons/render.rs`, inside `objc2::rc::autoreleasepool`):
   `NSWorkspace::sharedWorkspace().iconForFile(path)` → a new 40 × 40
   `NSBitmapImageRep` (`initWithBitmapDataPlanes…bitmapFormat…`, 8 bps, 4 spp,
   alpha, `NSDeviceRGBColorSpace`), `setSize(20 × 20 pt)` →
   `NSGraphicsContext::graphicsContextWithBitmapImageRep`, `saveGraphicsState_class`,
   `setCurrentContext`, `setImageInterpolation(High)`,
   `drawInRect_fromRect_operation_fraction` → `restoreGraphicsState_class` →
   `representationUsingType_properties(NSBitmapImageFileType::PNG, empty dict)`.
   The bytes become `data:image/png;base64,…` with `base64`'s `STANDARD` engine.
   Any `None` along the way → `None`, cached (a broken bundle is not retried).
   All signatures were checked in objc2-app-kit 0.3.2 (`NSWorkspace.rs:124`,
   `NSBitmapImageRep.rs:287`, `:559`, `NSGraphicsContext.rs:96–203`,
   `NSImage.rs:319`, which needs `NSGraphics` + `objc2-core-foundation`, both
   default features).
5. `IconCache(Arc<Mutex<HashMap<String, Option<Arc<str>>>>>)`, `Clone`, managed
   state; main-thread jobs hold a clone. Cap **128** entries; inserting the 129th
   clears the map first (simple, rare, documented). ≤ 128 × ~3.6 KB ≈ 460 KB.
6. One `debug!` per call: `icons: requested=<n> rendered=<n> took=<ms>ms`. No keys
   or names (SPEC-0001 logging rule).

Result semantics: `Some(url)` = icon; `None` = final, no icon (glyph); key
absent = ask again later.

**Measured** (scratchpad Objective-C experiment, same calls, 74 running apps,
40 px PNG): first render in a process 40 ms (IconServices start-up), cold average
7.6 ms, max 66 ms; warm average 0.24 ms, max 0.95 ms; PNG ~2.7 KB. One job per
icon keeps any single main-thread block near that max. The same code also ran on
a background thread without error, but AppKit drawing is kept on the main thread
as AGENTS.md requires.

**Frontend** (`src/stores/app-icons-store.ts`, Zustand, as SPEC-0009's store):
`icons: Record<key, string | null>` plus an in-flight set. On each snapshot, the
section asks for the keys of the first five of `memoryOrder` and of `cpuOrder`
whose row `hasIcon` and that are neither recorded nor in flight, in **one** call
(both dimensions, so switching is instant). It records **only the keys
returned**; keys missing from the reply leave the in-flight set and are asked for
again on a later snapshot. A failed invoke logs and clears the in-flight marks.
The store lives as long as the WebView (which is hidden, not destroyed), so it is
not reset by the home view.

**CSP / ACL (least privilege).** `img-src 'self' data:` is already in
`tauri.conf.json`; no change and no remote origin. `build.rs`'s `AppManifest`
`commands(&[…])` gains `"get_app_icons"`; `capabilities/main.json` grants
`allow-get-app-icons` (window `main` only; SPEC-0013's settings capability does
not get it).

### 3.5 Frontend structure

| File | Lines | Content |
| --- | --- | --- |
| `src/lib/top-apps.ts` | < 220 | pure: `defaultDimension(snapshot)`, `cpuLevel(pct)`, `visibleRows(apps, dim, frozen)`, `others(apps, dim)` (`apps` = the `ready` `TopAppsDto`), `barFractions`, `processList(row, dim)`, `valueText`, `meterText`, plural pick for `othersCount` / `processes.more` |
| `src/stores/app-icons-store.ts` | < 80 | icon map, `requestIcons(keys)` |
| `src/app/sections/top-apps/top-apps-section.tsx` | < 200 | `Section` heading, switch, list, states, freeze, list navigation |
| `src/app/sections/top-apps/app-row.tsx` | < 160 | app row, disclosure, `Meter` |
| `src/app/sections/top-apps/process-list.tsx` | < 80 | expanded list |
| `src/app/sections/top-apps/dimension-switch.tsx` | < 80 | the segmented control |
| `*.test.ts(x)` beside each | — | §5 |

- Folder follows the one M3 convention, `src/app/sections/<section>/`
  (SPEC-0009 §3.5; SPEC-0010 uses `sections/verdict/`, SPEC-0012
  `sections/storage/`); `src/components/` stays for shared primitives.
- Reused from SPEC-0009: `Section`, `Meter`, `use-list-navigation.ts`
  (Up/Down/Home/End over `[data-nav-item]` in a `[data-nav-list]`, no wrap), and
  `icons.ts` (`ChevronRight`, `ChevronDown`, `Settings` for the system row). The
  "…" and generic app-window glyphs are added to `icons.ts` as two more lucide
  re-exports (names chosen against the pinned lucide version); no `glyphs.tsx`.
- The section reads `apps` (its `status` and, when `ready`, the `TopAppsDto`
  fields) and `health.reasons[0]?.dimension` from `panel-store` through selectors
  (`useShallow` where a selector returns a new object), and `useT()` /
  `useLocale()` from SPEC-0009's `LocaleProvider`.
- **Formatting:** `formatMemory(bytes, locale)`, `formatPercent(pct)` (one
  argument, no locale) and `spokenSize(text, t)` are imported from SPEC-0009's
  `src/lib/format.ts`, whose vectors live in `src/lib/format-vectors.json`
  (SPEC-0009 AC-4/AC-16). Every value and meter text in `top-apps.ts` uses
  them. `cpuLevel` lives in `top-apps.ts`.

### 3.6 Markup and accessibility (UX spec §8, NFR-5)

```html
<section aria-labelledby="apps-h">          <!-- SPEC-0009 Section -->
  <h2 id="apps-h">Quem mais usa</h2>
  <fieldset class="segmented"><legend class="sr-only">Mostrar por</legend>
    <label><input type="radio" name="dim" value="memory">Memória</label>
    <label><input type="radio" name="dim" value="cpu">Processador</label>
  </fieldset>
  <ul aria-labelledby="apps-h" data-nav-list>
    <li>
      <button data-nav-item aria-expanded="false" aria-controls="p-…"
              aria-describedby="v-…">
        <img alt=""> <span title="Google Chrome">Google Chrome</span> <chevron aria-hidden>
      </button>
      <span role="meter" aria-label="Google Chrome" aria-valuemin="0"
            aria-valuemax="…" aria-valuenow="…"
            aria-valuetext="6,1 gigabytes, 38% da memória"></span>   <!-- SPEC-0009 Meter -->
      <span id="v-…">6,1 GB</span>
      <ul id="p-…" aria-label="Processos de Google Chrome" hidden>…</ul>
    </li>
    <li>… Outros apps …</li> <li>… macOS (sistema) …</li>
  </ul>
</section>
```

- `h2` (the verdict is the `h1`, SPEC-0010). Lists are lists.
- **Switch:** native radios (arrow keys move between them natively; no Base UI
  needed). The checked one is visibly filled, not only coloured.
- **Rows:** the disclosure `<button>` holds only icon, name and chevron, so its
  accessible name is the app name (a button's children are presentational in
  ARIA; a meter inside it would vanish into the name). The meter and the value
  are siblings inside the `<li>`; the button's `aria-describedby` points at the
  value. Non-expandable app rows render the same layout with a `<span>` in
  place of the button; they and the aggregate rows are **not** keyboard stops
  (nothing to activate). VoiceOver reaches their meters and notes in reading
  order.
- **Keys:** SPEC-0009's `use-list-navigation` over the row buttons (Tab enters
  the list once, Up/Down, Home/End, no wrap); this section adds Right expands,
  Left collapses, Enter/Space toggle (native button). Tab order top to bottom.
- **Meter:** SPEC-0009's `Meter` with `value` = the row's value and `max` = the
  largest of the five rows (or `max = 1` when that is 0), so the drawn width is
  relative to the top row (rule 4); `aria-label` = app name; `valueText` per §3.7
  is the absolute share of the whole Mac (memory ÷ `ramBytes`, CPU %), which is
  what a listener needs. The fill gets `min-width: 2px` when value > 0
  (`data-nonzero`), in this section's CSS.
- No `aria-live` in this section: values change every 2 s and would be noise. Only
  SPEC-0010's verdict region announces.
- Hit targets `--bb-hit` (≥ 28 px at every size). Name and value in `text-body`,
  process rows and "e mais…" in `text-secondary` (SPEC-0009 type scale); values
  use `.tabular` and never truncate (only the name does). All sizes and
  text-related spacing in `rem`, so `applyTextSize()` (normal / large / xlarge,
  × 1.0 / 1.15 / 1.3) scales them.
- Motion: bar-width and expand transitions use `--bb-duration`, which is 0 under
  `prefers-reduced-motion: reduce`. `prefers-contrast: more`: bars get SPEC-0009's
  1 px meter outline and the switch's selected segment a 2 px `--bb-fg` border.
  Colours come only from tokens in `src/styles/tokens.css`; this spec adds no new
  token (selected segment `--bb-card` on a `--bb-button` track, text `--bb-fg`,
  pairs already in SPEC-0009's contrast table). If implementation needs one, it
  goes in `tokens.css` and its pair is registered in that table.

### 3.7 Strings (`locales/pt-BR.json`, `locales/en.json`)

| Key | pt-BR | en |
| --- | --- | --- |
| `apps.title` | Quem mais usa | Using the most |
| `apps.switch.label` | Mostrar por | Show by |
| `apps.switch.memory` | Memória | Memory |
| `apps.switch.cpu` | Processador | Processor |
| `apps.cpu.low` / `.medium` / `.high` | Baixo / Médio / Alto | Low / Medium / High |
| `apps.value.cpu` | {level} · {pct} | {level} · {pct} |
| `apps.value.about` | cerca de {value} | about {value} |
| `apps.others` | Outros apps | Other apps |
| `apps.othersCount.one` | 1 outro app | 1 other app |
| `apps.othersCount.other` | {count} outros apps | {count} other apps |
| `apps.system.unmeasured` | não medido agora | not measured right now |
| `apps.systemNote` | Processos do macOS que o Breathbar não pode medir um a um. O valor é aproximado. | macOS processes Breathbar can't measure one by one. The value is approximate. |
| `apps.meter.memory` | {size}, {pct} da memória | {size}, {pct} of memory |
| `apps.meter.cpu` | {pct} do processador | {pct} of the processor |
| `apps.processes.label` | Processos de {app} | {app} processes |
| `apps.processes.more.one` | e mais 1 processo | and 1 more process |
| `apps.processes.more.other` | e mais {count} processos | and {count} more processes |
| `apps.pending` | Medindo os apps… | Measuring apps… |
| `apps.unavailable` | Não foi possível listar os apps agora. | Couldn't list the apps right now. |

`app.system` ("macOS (sistema)" / "macOS (system)") already comes from SPEC-0007.
The catalog does only `{name}` substitution (SPEC-0006), so plurals are separate
`.one` / `.other` keys, chosen in `top-apps.ts` (count = 1 → `.one`).
The spoken size in `apps.meter.memory` (`{size}` = "6,1 gigabytes") is
`spokenSize(formatMemory(bytes, locale), t)` with SPEC-0009's `units.*` keys;
this spec defines no unit keys. The catalog parity check (SPEC-0006) covers all of them. App and process
names are never translated (SPEC-0005 §3.6).

## 4. Acceptance criteria

"Debug bundle" = `bun tauri build --debug`, opened from
`src-tauri/target/debug/bundle/macos/`, driven by the agent on screen (click the
icon, keys, screenshots). Results and screenshots go in §7. **Owner check** items
go to the [owner checklist](../owner-checklist.md).

- [x] AC-1: `processes` tests: every `AppUsage.processes` is sorted as §3.2, its
      pids equal `pids`, its memory sums to `memory_bytes`, and a process name is
      the executable's file name (helper names like
      "Google Chrome Helper (Renderer)").
- [x] AC-2: `panel_dto::apps` tests (pure, synthetic inputs): no process
      snapshot → `{"status":"pending"}`, or `{"status":"unavailable"}` with
      `processes_unavailable`; with one → `ready`; `memoryOrder`/`cpuOrder`
      equal `top_by_memory(20)` / `top_by_cpu(20)` keys; `rows` is their union
      without duplicates (≤ 40), all rows (CPU-only ones included) in memory
      order, and includes a CPU-heavy app that is 30th by memory; totals;
      `systemBucketCpuPct` = SPEC-0007's shared function, never negative;
      `hasIcon` follows `bundle_path`.
- [x] AC-3: A row with 120 processes sends ≤ 20 of them, including the top 10 by
      CPU even when they are not in the top 10 by memory; `processCount` = 120.
- [x] AC-4: Serialisation: JSON field names are camelCase; `apps.status` is
      `"pending" | "unavailable" | "ready"` and the envelope still has exactly
      SPEC-0009's five fields (no `appsMeta`); every SPEC-0009 fixture plus
      `snapshot-apps-cpu.json` deserialises and type-checks against `ipc.ts`; with
      400 apps of 60 processes each, the serialised `apps` object is < 96 KB.
- [x] AC-5: `icons` tests (render injected as a closure, main-thread dispatch
      faked): > 16 keys → `Err`; unknown key → absent from the result and not
      cached; known key without a bundle → `None`; render failure → `None`
      cached; a render slower than the deadline → key absent, and a second call
      after it finishes is a cache hit; the 129th insert clears the cache; the
      data URL prefix is `data:image/png;base64,`.
- [x] AC-6: Live test (`#[ignore]`, run by the agent): rendering
      `/System/Applications/Calculator.app` gives a PNG that decodes to 40 × 40
      with some non-transparent pixels.
- [x] AC-7: `top-apps.test.ts`, `cpuLevel` boundaries: 9,4 → Baixo, 9,5 → Médio
      (rounds to 10), 39 → Médio, 40 → Alto. (Byte and percent formatting are
      covered by SPEC-0009's AC-4/AC-16 on `src/lib/format-vectors.json`.)
- [x] AC-8: `top-apps.test.ts`: default dimension (CPU-first reasons → `cpu`;
      memory, storage, thermal or uptime first, and no reasons (verdict ok) →
      `memory`);
      "Outros apps" = total − five, hidden when `appCount ≤ 5`, `.one` at
      `appCount` 6; memory system row always present, `apps.system.unmeasured`
      when it formats to 0; CPU system row hidden only when null; aggregate CPU
      rows show the percentage without a level word; bar fractions relative to
      the top row, minimum 2 px, all 0 (no `NaN`) when the top value is 0;
      process list ≤ 10 sorted by the dimension, with the right "e mais" count
      and `.one` at 11 processes; value and meter texts in both locales.
- [x] AC-9: Component tests (Testing Library, Tauri mocked): the switch changes the
      list order; a user pick survives new snapshots, and the home-view remount
      resets it; with focus on the switch, a snapshot whose top reason changes
      does not flip it; Up/Down/Home/End/Right/Left/Enter behave as §3.6; each
      app row has one `meter` (`getAllByRole('meter')`) and each row button's
      accessible name equals the app name; with focus inside the list a new
      snapshot changes values but not order, and order updates after blur; a
      frozen row that leaves the top 5 (and one missing from the snapshot)
      stays in place with focus; after the freeze, a focused row that is gone
      hands focus to the next row; pending and unavailable lines render; icons
      are requested once per key across snapshots, both orders in one call, and
      a key missing from a reply is requested again on the next snapshot.
- [x] AC-10: `build.rs` and `capabilities/main.json` gain `get_app_icons` /
      `allow-get-app-icons` and nothing else from this spec; no other capability
      file grants it; the CSP in `tauri.conf.json` is unchanged; `get_app_icons`
      takes only `keys` from JS (no path parameter, checked by reading the
      signature and with `rg "iconForFile" src-tauri/src` finding only
      `icons/render.rs`).
- [ ] AC-11: Debug bundle, pt-BR: the section shows the switch, five app rows with
      real icons for bundle apps, "Outros apps" and "macOS (sistema)" with
      "cerca de"; values update within ~2 s (screenshots 4 s apart differ for a
      busy app). Hovering a truncated name for 2 s shows its tooltip
      (screenshot); if none shows, the §6 fallback is implemented before Done.
      (Only the hover is open, §7. The switch it names was removed on
      2026-12-21, SPEC-0025.)
- [x] AC-12: Debug bundle: with `yes > /dev/null` × 5 running from a terminal, in
      **Processador** a row "yes" is first with "Alto · ~50%" and a generic glyph
      (10 logical CPUs); after `killall yes` it leaves the list within ~4 s.
- [x] AC-13: Debug bundle: with `yes` × 10 for 3 min (CpuBusy, health model §2),
      opening the panel shows **Processador** selected; with the Mac idle and the
      panel reopened, **Memória**.
- [x] AC-14: Debug bundle: expanding the largest browser or Electron app lists its
      helper processes with names, ≤ 10 rows plus "e mais N processos" when it has
      more; the sum of the listed values does not exceed the row's value.
- [ ] AC-15: Accuracy (NFR-3, M3 exit): for the top 3 memory rows, each expanded
      process's value is within ± 10% of `top -l 1 -pid <pid> -stats pid,mem`
      taken in the same 2 s window (agent; passes, §7). **Owner check:** the
      same against Activity Monitor's Memory column for two apps.
- [x] AC-16: Debug bundle keyboard only: Tab reaches the switch then the list;
      arrows move within each; Enter expands; Esc still closes the panel; the
      focus ring is visible in every step (screenshots).
- [x] AC-17: Debug bundle launched with `--args -AppleLanguages '(en)'`: every
      string of the section is English ("Using the most", "Other apps",
      "macOS (system)", "about").
- [x] AC-18: Debug bundle with text size `xlarge` (× 1.3, `applyTextSize`, set
      through SPEC-0013 or SPEC-0009's dev `?text=` preview): no value or the
      switch is cut; long names end with "…" (screenshot). Contrast of name,
      value and secondary text ≥ 4.5:1 in light and dark, measured on screenshots
      (values in §7).
- [x] AC-19: NFR-1: with the panel closed for 5 min, the debug log has no
      `icons:` line, and `apps::build` has no caller outside SPEC-0009's
      `get_snapshot` and visible-only `health:update` path (`rg`). First open:
      at least one `icons:` line with `rendered ≥ 1`. Reopening with an
      unchanged top list: no new `icons:` line, or only lines with
      `rendered=0`. In every line, `requested` ≤ the number of keys new to the
      WebView. §7 records closed-panel CPU and footprint before and after §3.2.
- [ ] AC-20: **Owner check** (VoiceOver): the headings of the two cards
      ("Memória", "Processador") with their spoken figure, a row's button read as
      its app name with "collapsed", its meter ("6,1 gigabytes, 38% da memória"),
      the expanded state, and the "macOS (sistema)" note are read. (Dropped
      2026-12-21, SPEC-0025: the switch "Mostrar por, Memória, selected".)
- [ ] AC-21: **Owner check** (judgement): bars and icons look
      right in light and dark, with "Aumentar contraste" on, and with "Reduzir
      movimento" on (no animation). (Dropped 2026-12-21, SPEC-0025: the selected
      segment.)

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | `cargo test` in `processes/tests.rs` (fake `BundleLookup`) | yes |
| AC-2, AC-3, AC-4 | `cargo test` in `panel_dto/apps.rs`; SPEC-0009's fixture round-trip test and `tsc` over `src/test/fixtures/*.json` | yes |
| AC-5 | `cargo test` in `icons/mod.rs` (render injected as a closure) | yes |
| AC-6 | `cargo test -- --ignored icons::live` on this Mac | agent |
| AC-7, AC-8 | Vitest `top-apps.test.ts` | yes |
| AC-9 | Vitest component tests with mocked `invoke`/`listen` | yes |
| AC-10 | file reads and `rg` checks in §7 | agent |
| AC-11 … AC-19 | debug bundle on screen, screenshots, `top`, log grep | agent |
| AC-20, AC-21 | owner checklist | owner |

## 6. Risks and open questions

- **Contract refinements** for the M3 specs, all inside SPEC-0009's tagged
  `apps` (the five-field envelope is unchanged): `AppsDto` gains the
  `Unavailable` variant; `TopAppsDto` gains both orders, `appCount`, totals,
  `systemBucketCpuPct` and `ramBytes`; `AppRowDto` gains `hasIcon`,
  `processCount`, `processes`; `rows` is the union of the top 20 by memory and
  by CPU (≤ 40), all in memory order. Per-process detail travels inline (no
  `get_app_processes` command), because expanded rows must refresh live with the
  rest and a second command would race the 2 s updates. SPEC-0009's `build`
  gains a `processes_unavailable: bool` argument for `apps::build`.
- **Top reason's dimension.** This spec reads `health.reasons[0]?.dimension`
  (`"memory" | "storage" | "thermal" | "cpu" | "uptime"`, SPEC-0010 `DimensionDto`).
- **Native `title` tooltips** may not appear in a WKWebView hosted in a floating
  `NSPanel`, even though the panel does become key (SPEC-0002,
  `can_become_key_window: true`, `show_and_make_key()`). AC-11 hovers and
  screenshots; if no tooltip shows, the full name becomes the first line of the
  expanded list (and non-expandable rows get one too).
- **Stale values while frozen.** A frozen row missing from the snapshot shows its
  last values until the pointer or focus leaves (rule 8). Accepted: the window is
  short and the alternative is rows vanishing under the cursor.
- **Runaway vs level words.** One core at 100% on a 10-core Mac is "Médio · 10%",
  while SPEC-0007 may call that app a runaway. Both are true (the % is of the
  whole Mac); SPEC-0010's reason sentence names the core. Revisit only if the
  owner finds it confusing.
- **Two copies of one bundle id** (SPEC-0005 §3.1) stay one row with one icon
  (the first path seen); the expansion shows every process, so nothing is hidden.
- **Main-thread icon cost** on a cold IconServices cache (66 ms max once). One job
  per icon bounds a single stall; if AC-11 shows a hitch at first open, request
  only the five rows of the current dimension first.
- **Process names** are file names, as Activity Monitor shows them; an XPC
  service's names (`com.apple.WebKit.WebContent`) stay technical. Acceptable
  inside an expanded detail list (UX §6: technical words only in details).
- **Order freezing** could hide a new top app while the pointer rests on the
  section; it catches up as soon as the pointer leaves. Accepted over jumping rows.
- **Decided after review (was uncertain): none.** All review findings were
  confirmed and applied (§9).

**Docs to update in the implementation PR**
- `docs/product/ux-spec.md` §3.3: "Alto · 35%" → "Médio · 35%"; memory units per
  SPEC-0006 D6 if not done yet; "about" wording and "não medido agora" for the
  system row.
- `docs/architecture/overview.md`: IPC table gets `get_app_icons { keys }`; layout
  gets `icons/`, `panel_dto/apps.rs` and `src/app/sections/top-apps/`.
- `docs/architecture/metrics-collection.md`: per-process rows kept for FR-15.
- SPEC-0005 §9: `ProcUsage`, `processes_unavailable`.
- SPEC-0009 §3.1: `build` gains `processes_unavailable` (passed to
  `apps::build`); the §3.1 row-order sentence stays identical to §3.3's.
- Roadmap M3 checkbox, devlog, `CHANGELOG.md`, owner checklist (AC-15 owner part,
  AC-20, AC-21), `docs/specs/README.md`.

## 7. Verification

Run on 2026-12-20, macOS 27, 10 logical CPUs, from the worktree root, with two
other agents' Breathbar debug builds running at the same time (they share the
bundle id, the status bar and the key window, which limited the on-screen ACs).

Checks: `bun install --frozen-lockfile`, `bun run typecheck`, `bun run test`
(17 files, 270 tests), `bun run build`; in `src-tauri`: `cargo fmt --check`,
`cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`
(237 passed, 12 ignored); `bun tauri build --debug` — all pass.

| AC | Result |
| --- | --- |
| AC-1 | Pass: `processes::tests::process_rows_are_sorted_named_and_sum_to_the_row` (sort, `pids`, Σ memory, "Google Chrome Helper (Renderer)", sysinfo name without a path) |
| AC-2 | Pass: `panel_dto::apps::tests::{pending_and_unavailable, orders_rows_and_totals, cpu_system_bucket_is_never_negative_and_none_without_a_reading}`; the CPU-heavy app is 30th by memory |
| AC-3 | Pass: `a_row_sends_the_top_ten_by_memory_and_by_cpu` (120 processes → 20 sent, the 10 CPU users are the 10 smallest by memory) |
| AC-4 | Pass: `camel_case_and_payload_bound` (400 apps × 60 processes: < 96 KB); envelope unchanged (`json_shape`); `fixtures_round_trip` over the five fixtures; `isPanelSnapshot` accepts all fixtures and `unavailable`, `tsc` compiles `render-panel.tsx`'s typed fixtures |
| AC-5 | Pass: `icons::tests` (> 16 keys, unknown absent and uncached, no bundle → `None`, render failure cached, late render absent then a hit, 129th insert clears, failed dispatch, `data:image/png;base64,`) |
| AC-6 | Pass: `cargo test -- --ignored icons::live` — Calculator decodes to 40 × 40 with opaque pixels |
| AC-7 | Pass: `top-apps.test.ts` `cpuLevel` (9,4 Baixo, 9,5 Médio, 39 Médio, 40 Alto) |
| AC-8 | Pass: `top-apps.test.ts` (30 tests) |
| AC-9 | Pass: `top-apps-section.test.tsx` (12 tests) and `app-icons-store.test.ts` |
| AC-10 | Pass: `build.rs` gains `get_app_icons`, `capabilities/main.json` gains `allow-get-app-icons` (the only capability file); `git diff origin/main -- src-tauri/tauri.conf.json` is empty; the command's JS argument is `keys` only; `rg "iconForFile" src-tauri/src` → `icons/render.rs:37` only |
| AC-11 | Partial: pt-BR panel shows the switch, five rows with real icons (Claude, Claude Code, Google Chrome, Keybase, ZapFast), "Outros apps", "macOS (sistema)" with "cerca de 1,1 GB"; two screenshots 4 s apart differ (1,5 → 1,6 GB). The 2 s hover over a truncated name was **not** run (no pointer driving without disturbing the other agents' panels), so the §6 tooltip fallback is still open |
| AC-12 | Pass on screen for the first part: `yes` × 5 → in **Processador** the first row is "yes", "Alto · 50%", generic glyph. The "leaves within ~4 s" part could not be shown: the keyboard used to switch keeps focus in the section, which (correctly, rule 8) freezes the order; the catch-up is covered by AC-9's tests |
| AC-13 | Pass (2026-12-21, on screen). Own debug bundle of `main` (`f4b22fd`) at the worktree's `src-tauri/target/debug/bundle/macos/Breathbar.app`, launched with `open -n` and `BREATHBAR_FAKE_DISK=494:200:200` plus every data override in a temp folder (`BREATHBAR_SETTINGS` with `onboarded: true`, `BREATHBAR_SCAN_HOME`, `BREATHBAR_SCAN_CACHE`, `BREATHBAR_DISK_HISTORY`, `BREATHBAR_NOTIFY_STATE`, `BREATHBAR_LOGIN_ITEM=off`); no other Breathbar was running. The panel was opened only with `open <bundle path>` (`RunEvent::Reopen` → `panel::reopen`, log `panel: icon frame …` then `get_snapshot`), read with `screencapture -l <window id>` of this bundle's panel window. `yes` × 10 from 09:24:32 (pids 10964–10973, ≈ 92 % each) → `health: verdict Ok → Strained (top=CpuBusy)` at 09:26:39 (2 min 7 s); panel opened at 09:26:49 (`get_snapshot -> seq=78`), step `reasons=[CpuBusy]`: opened 2 min 17 s after `yes` started and 10 s after CpuBusy began: the AC's "3 min" is read as the time to reach CpuBusy, which the health model reached at 2 min 7 s; screenshot at 09:26:52 shows "Pesado", "Processador muito ocupado há 2 min: yes usa mais" and **Processador** selected, first row "yes · Alto · 92%". Panel hidden, the ten `yes` killed by pid at 09:27:00 → `verdict Strained → Ok (top=none)` at 09:30:07 (`EXIT_HOLD`); reopened at 09:30:15 (`get_snapshot -> seq=122`, step `reasons=[]`): screenshot at 09:30:18 shows "Tudo certo" and **Memória** selected (Google Chrome 1,4 GB first). Earlier runs (2026-12-20) had the Rust and frontend halves only: `verdict Ok → Strained (top=CpuBusy)` under `yes` × 10 and the fixture previews (`snapshot-health-cpu` → **Processador**, `snapshot-ok`/`snapshot-health-disk` → **Memória**); the on-screen open was blocked then by other running copies with the same bundle id |
| AC-14 | Pass (expansion): Tab → row, Enter expanded "Breathbar" (12 processes): 10 rows plus "e mais 2 processos", names like `com.apple.WebKit.WebContent`. The listed values are a subset of the row's processes, whose sum equals the row (AC-1) |
| AC-15 | Agent part passes (2026-12-21, same debug bundle and temp data as AC-13, idle, **Memória**). Top 3 memory rows: Google Chrome 1,5 GB, Claude 1,1 GB, Slack 655 MB. Each row expanded with the keyboard (`CGEvent.postToPid` to the bundle's pid: Tab, Tab, Enter; Left/Down/Enter for the next), the panel window captured with `screencapture -l`, and `top -l 1 -stats pid,mem` run right after in the same second (process names joined by pid from `ps -axo pid,comm`; same-name helpers matched in descending order); then a second pass with the literal `top -l 1 -pid <pid> … -stats pid,mem` for the listed pids. The panel shows MiB (`format.ts`), `top`'s `M` is MiB. **Chrome** (09:23:43): panel 499 / 231 / 199 / 150 / 149 / 113 / 33 / 28 / 16 / 13 MB vs `top` 499M (pid 1459) / 231M (1292) / 199M (1365) / 150M (1302) / 149M (1345) / 113M (1416, VTDecoderXPCService) / 33M (1340) / 28M (1303) / 16M (10735) / 13M (1351, SafariPlatformSupport.Helper) — all equal; pass 2 (09:24:18, `-pid`): 498/232/217/202/149/113/33/30/–/13 vs 503/232/217/202/149/113/33/28/–/13 (max −1,0 % and +7 % on the 28–30 MB renderer). **Claude** (09:23:57): 431 / 315 / 143 / 52 / 30 / 27 / 24 / 20 / 18 / 11 MB vs 431M (895) / 315M (815) / 143M (836) / 52M (1921) / 30M (1399, openAndSavePanelService) / 27M (1836) / 24M (3764) / 20M (837) / 18M (1932) / 11M (1278) — all equal; pass 2 (09:24:20, `-pid`): 421/315/143/52/30/27/24/20/18/11 vs 422/315/143/52/30/27/24/20/18/10 (max +10 % on the 11 MB helper: `top` truncates to whole M, the panel rounds). **Slack** (09:24:02, and `-pid` at 09:24:11): 321 / 195 / 105 / 11 / 11 / 7 / 3 / 3 MB vs 321M (1158) / 195M (1154) / 105M (1151) / 11M (1161) / 11M (1155) / 6897K = 6,7M (1160, +4 %) / 3185K = 3,1M (1163, com.apple.audio.SandboxHelper, −3,5 %) / 2880K = 2,8M (1157, SetStoreUpdateService, +6,7 %) — these two XPC names have many instances (2,3–3,5M); 1157 and 1163 are the ones whose pids sit inside Slack's 1151–1161 launch range, so their match is by name, value and pid proximity, not by a pid read from the panel. Every expanded process is within ± 10 % (26 of 28 matched by pid; the 2 Slack XPC helpers inferred by name, value and pid range, an accepted deviation from `top -l 1 -pid <pid>`, §9). Owner part (Activity Monitor, two apps) stays in the owner checklist |
| AC-16 | Pass: Tab reached the switch (ring visible), Right selected **Processador**, Tab reached the list (ring on the row), Down skipped a non-expandable row, Enter expanded, Esc logged `panel: hide requested (Escape)`. The ring on the switch was not repainted after the arrow key with `:has(input:focus-visible)`; changed to `:focus-within` (not re-checked on screen) |
| AC-17 | Pass: English launch shows "Using the most", "Memory/Processor", "Other apps", "macOS (system)", "about 1.0 GB" |
| AC-18 | Pass (2026-12-20 O-7 follow-up, SPEC-0009's dev preview with mocked IPC, 392 px wide like the panel, `?fixture=snapshot-critical-long&text=xlarge`, root font 19,5 px = 15 × 1,3). In pt-BR and en, **Memória** and **Processador**, light and dark, with a row expanded: no `.apps-value` ("3,9 GB", "Alto · 60%", "cerca de 12%", "about 5.1 GB") and no switch label has `scrollWidth > clientWidth`; names that do not fit end with "…" (`text-overflow: ellipsis`, full name in `title`), e.g. "Google …", "Adobe C…" (screenshots in the run). Contrast (computed CSS colours over the panel surface, WCAG formula; accepted in place of pixel sampling on the screenshots, §9 amendment): light — name, value, title, switch 16,83:1 on #FFFFFF; unselected segment 13,78:1 on #E8E8ED; secondary (process names and values) 7,54:1; dark — name, value 13,87:1 on #262628; secondary 8,97:1; selected segment 10,42:1 on #3A3A3C. Note for AC-21 (owner judgement): at xlarge the name column is narrow, so in **Processador** even short names and the aggregate labels shrink to 3–5 letters ("Podc…", "Outro…", "mac…"); within this AC's wording, but worth a look |
| AC-19 | Pass (2026-12-20 O-7 follow-up completes the earlier partial run). Own debug bundle, temp data (every `BREATHBAR_*` data override, `onboarded: true`), panel never opened by the agent. Closed 5 min: 23:54:55–00:00:02 (61 `top` samples, 195 log lines) and 00:28:50–00:33:57 — no `icons:`, `panel:` or `get_snapshot` line in either window. `rg "apps::build\("` → only `panel_dto.rs:57`, whose `build` is called only from `panel_feed.rs` `emit_live` (returns early unless `visible`) and `snapshot_for` (`get_snapshot`). An unplanned click on this bundle's menu-bar icon at 23:50:39 (not by the agent) re-confirmed first open: `icons: requested=6 rendered=6 took=38ms`, then `requested=1` lines only, each for one key that was new. Closed-panel cost before and after §3.2 (debug builds of `f9b84b6^` and current `main`, run side by side 00:27:50–00:33:57, real disk, `top -l 61 -s 5` after 1 min of settling): before 0,168 % mean CPU (max 1,5), 23 MB footprint (`footprint`), 1,03 s CPU time in 6 min 10 s; after 0,178 % (max 1,5), 24 MB, 1,13 s. Process refresh while closed every 30 s in both, `took` median 41 ms before, 43 ms after. Both well under NFR-1 (< 1 %, < 150 MB). Earlier partial run:  `apps::build` is called only from `panel_dto::build` (from `emit_live`, visible-only, and `snapshot_for`/`get_snapshot`); first open logged `icons: requested=7 rendered=7 took=53ms`; reopening with an unchanged list logged no `icons:` line; later lines are `requested=1` for keys new to the WebView. The 5-minute closed log and the closed-panel CPU/footprint numbers before/after §3.2 were not measured |
| AC-20, AC-21 | Owner checks (owner checklist) |

## 8. Implementation log

- Rust: `ProcUsage` and `AppUsage.processes` filled by `group.rs` (CPU per
  process divided by the logical CPUs like the row, sorted by `proc_order`);
  `AppState.processes_unavailable` set in `sampler::worker::run` when
  `processes::start()` returns `None`.
- `panel_dto/apps.rs`: `Unavailable`, the `TopAppsDto`/`AppRowDto` additions,
  `ProcessRowDto`, `build(sample, processes, processes_unavailable)` and
  `top_processes` (top 10 by memory ∪ top 10 by CPU, in `ProcUsage` order);
  tests in `apps_tests.rs`. `panel_dto::build` gains `processes_unavailable`,
  passed by `panel_feed` from `AppState` (also copied in `get_snapshot`'s lock).
- CPU system bucket: SPEC-0007's `health::causes::cpu_bucket` reused as is;
  `None` when `cpu.total_pct` is not finite (`CpuSample` is not optional, so in
  practice it is always `Some`).
- `src-tauri/src/icons/`: `mod.rs` (`IconCache`, pure `resolve` with injected
  lookup, dispatch and render, the `get_app_icons` command), `render.rs`
  (AppKit, main thread only), `live.rs` (AC-6), `tests.rs` (AC-5).
- New crate `base64 = "0.23"` (already in `Cargo.lock`); explicit
  `objc2-app-kit`/`objc2-foundation` features as §2 lists.
- Frontend: `src/lib/top-apps.ts`, `src/stores/app-icons-store.ts`,
  `src/app/sections/top-apps/*`, `src/styles/top-apps.css` (imported into
  `@layer components`), two lucide re-exports (`AppWindow`, `Ellipsis`), the
  `apps` slot in `panel-shell.tsx`, `ipc.ts` mirror and guard, `apps.*` keys in
  both locales, fixtures (the three `ready` ones gain the new fields;
  `snapshot-apps-cpu.json` added; `src/test/top-apps-data.ts` for tests).
- Deviations: (1) `snapshot-apps-cpu.json`'s `health` has no `reasons` yet —
  SPEC-0010 is not in this base and the round-trip test compares JSON exactly;
  whichever of 0010/0011 merges second adds the one `cpuBusy` reason of §3.3.
  (2) `defaultDimension` reads `reasons` defensively (no type from SPEC-0010).
  (3) The process list is always rendered with `hidden` when collapsed, so
  `aria-controls` always points at an element. (4) Aggregate rows put their
  value over the bar column too, so "cerca de 1,1 GB" does not narrow every
  name. (5) The list has one tab stop (roving `tabIndex`), the reading of
  "Tab enters the list once".
- Code review fixes: (1) `.apps-switch-option` (the label, the switch's only
  clickable box) takes `min-height: var(--bb-hit)`; it was `--bb-hit − 0.25rem`
  (≈ 24 px), the track padding not being clickable (`src/styles/top-apps.test.ts`).
  (2) The rule 8 focus handoff runs only when the focused row's own button was
  removed while focused (a React 19 ref cleanup on the button reports it), and
  `lastFocus` is cleared when focus moves to an element outside the section;
  before, a stale `lastFocus` pulled focus back from body or panel-scroll.
  (3) While frozen, each snapshot's fresh DTOs are folded back into the freeze,
  so a frozen row that leaves keeps its latest values, not those from the
  freeze's start. (4) AC-4's payload test now builds disjoint top 20s (memory
  falls, CPU rises with the app index) and asserts 40 rows × 20 processes
  before the < 96 KB check.
- Rebase onto SPEC-0010 (merged first): deviations (1) and (2) are closed.
  `snapshot-apps-cpu.json` gains §3.3's single `cpuBusy` reason (culprit `yes`,
  the fixture's top CPU app, no cause); SPEC-0010's six `snapshot-health-*.json`
  gain this spec's `apps` fields (one process per row, both orders,
  `appCount`, totals, `systemBucketCpuPct` = the System culprit's CPU or 2.0,
  16 GiB `ramBytes`); `defaultDimension` reads `health.reasons[0]` directly.
  Both sections share the panel: the `apps` slot is `TopAppsSection` next to
  SPEC-0010's `VerdictCard`/`WhySection`; `verdict-card.test.tsx` answers
  `get_app_icons` with `{}` and counts `.why-list > li` instead of every list
  item; `health_tests.rs` passes `processes_unavailable: false` to `build`.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M3 planning. Decisions: tagged `AppsDto` with both orders and totals; per-process rows inline (≤ 50, union of top 25 by memory and CPU) instead of a `get_app_processes` command; `ProcUsage` added to SPEC-0005's `AppUsage`; `processes_unavailable` in `AppState`; icons lazily via `get_app_icons(keys)`, rendered one per main-thread job to a 40 px PNG `data:` URL, cached in Rust (128 entries) and the WebView; paths never leave Rust; TS port of `format.rs` with shared vectors; native radios for the switch, roving focus, frozen order while the user is in the list; CPU level on the rounded % (UX example corrected) |
| 2026-12-20 | Revised after independent review | Binding M3 decisions: additive to SPEC-0009's envelope (`apps: Vec<AppRowDto>` kept, new `appsMeta`, `AppRowDto` gains `hasIcon`/`processCount`/`processes`) instead of a tagged `AppsDto` [superseded by the cross-spec pass below: tagged `AppsDto` with `TopAppsDto`, no `appsMeta`]; rows = union of top 20 by memory and top 20 by CPU; `format.ts`/`format-vectors.json` imported from SPEC-0009, `cpuLevel` in `top-apps.ts`; merge order in header; `LocaleProvider`, `applyTextSize` (three sizes), `--bb-*` tokens, `Meter`, `icons.ts`, `use-list-navigation`, home-view reset on hide. Review fixes: processes per row = top 10 by memory ∪ top 10 by CPU; freeze zone is the whole section and keeps missing rows' last data; `get_app_icons` is an `async fn` that waits in `spawn_blocking`, jobs cache late results, retryable keys are omitted from the reply; meter moved out of the disclosure button; memory system row always shown ("não medido agora" at 0); plural keys; aggregate CPU rows without level word, zero-max bars, `health` handling [superseded by the cross-spec pass: `health` is non-null]; components in `src/app/sections/top-apps/`; tooltip risk restated with an AC-11 hover step; AC-19 reworded; NFR-1 claim and "paths never reach the WebView" corrected; dependencies listed |
| 2026-12-20 | Cross-spec consistency pass (M3) | §3.3 rewritten on SPEC-0009's tagged `AppsDto`: `Unavailable` variant added, orders/totals/`systemBucketCpuPct`/`ramBytes` are `TopAppsDto` fields, `apps::build` returns `AppsDto`; `appsMeta`, `AppsStatusDto` and `MAX_APP_ROWS` dropped for `TOP_PER_ORDER`; TS mirror, selectors, AC-2, AC-4, §6 and docs list follow. All rows in memory order (stated identically with SPEC-0009 §3.1). `formatPercent(pct)` takes one argument. `health` is non-null (header, rule 1, AC-8). `units.*` dropped for SPEC-0009's `spokenSize`. `snapshot-apps-cpu.json`'s `health` block specified to satisfy SPEC-0010 AC-4. Folder convention cited from SPEC-0009 |
| 2026-12-20 | Implemented (see §8 deviations) | `snapshot-apps-cpu.json` without `reasons` until SPEC-0010 merges; defensive read of `reasons`; switch focus ring on `:focus-within`; aggregate values span the bar column |
| 2026-12-20 | Code review fixes | Switch segment hit target = `--bb-hit`; focus handoff only for a focused row removed while focused; frozen rows keep their latest DTO; AC-4 payload test at the 40-row worst case (see §8) |
| 2026-12-20 | Changed by SPEC-0014 | `AppRowDto` gains `canQuit`, `ownRow`, `quit` (`quitting`/`stillRunning`/`forcing`/`failed`/`done`, null when idle; `canQuit` is false while `done`), `quitExtra` (≤ 5) and `quitExtraCount`; `apps::build` gains `quit: &QuitInputs`. Rule 9 (shared with SPEC-0015 §3.8): every app row whose expanded region is not empty is expandable; the region holds, in order, the quit action bar or confirmation (`canQuit` or a quit phase), the process list (`processCount ≥ 2`), then SPEC-0015's mute toggle; a one-process row with neither stays plain. Rule 8: a frozen row missing from the snapshot whose last phase was `quitting`/`forcing`/`done` shows "{app} fechou." and no Sair; Rust holds `done` for 10 s so a lagging snapshot does too. `ProcessList` lost its `id`/`hidden` props (the row's region wraps it) | Quit and force quit (SPEC-0014 §3.1, §3.2) |
| 2026-12-20 | Changed by SPEC-0015 | Rule 9: expandable ⇔ app row (not an aggregate), whatever `processCount`, `canQuit` or deny-list; the disclosure's `aria-controls` names one region `<div class="apps-region">` holding actions (SPEC-0014, `canQuit`) → process list (≥ 2) → the "Não avisar sobre este app" toggle (always). Tab: row button → quit control → checkbox → next row; Up/Down stay on row buttons |
| 2026-12-20 | O-7 follow-up: AC-13, AC-18, AC-19 re-checked on `main` (§7) | AC-18 passes (dev preview at xlarge, light and dark, contrast values recorded); AC-19 passes (two clean 5-minute closed-panel windows without `icons:` lines; closed-panel CPU 0,168 % → 0,178 %, footprint 23 → 24 MB before/after §3.2); AC-13 stays open: CpuBusy is the first reason under `yes` × 10 and the switch logic follows it, but the on-screen open of the debug bundle was not done (other Breathbar instances with the same bundle id were running); status header lists what is left |
| 2026-12-21 | Status: AC-11's hover is listed as an owner check (it is in the owner checklist's SPEC-0011 section), no longer as an agent check | Bookkeeping: the header and the owner checklist disagreed ([requirements sweep](../process/requirements-sweep-v1.0.md)) |
| 2026-12-21 | AC-18 evidence note: contrast was taken from computed CSS colours over the panel surface (WCAG formula) in the dev preview, not sampled from screenshot pixels; accepted in place of "measured on screenshots". The dev preview has no vibrancy, so the rendered colours over the real panel were not measured; the owner's light/dark look on the device (owner checklist) covers that | Review finding: the AC names screenshot measurement |
| 2026-12-21 | Agent checks AC-13 and AC-15 (agent part) pass on a debug bundle of `main` (§7) | AC-13: panel opened with `open <bundle path>` while `verdict Ok → Strained (top=CpuBusy)` (09:26:39) showed **Processador** selected; after `Strained → Ok` (09:30:07) the reopened panel showed **Memória**. AC-15: the top 3 memory rows' expanded processes (Chrome, Claude, Slack; 28 processes) match `top -l 1 … -stats pid,mem` within ± 10 % (first pass: 25 of 28 equal to the MB, the others +4 %, −3,5 %, +6,7 %; the `-pid` re-run's worst case +10 % on an 11 MB helper, whole-M truncation in `top`); 26 of 28 matched by pid, 2 inferred. Accepted deviations: AC-13's panel was opened 10 s after CpuBusy began (2 min 17 s after `yes` started), not after 3 min, since the AC's intent is CpuBusy as first reason; AC-15's two Slack XPC helpers the panel shows without a pid (`SetStoreUpdateService`, `com.apple.audio.SandboxHelper`, many instances on the Mac at 2,3–3,5 M) are matched to pids 1157 and 1163 by name, value and Slack's pid range, and same-name helpers by descending value, instead of a pid read from the panel. Status: only owner checks remain |
| 2026-12-24 | AC-20 and AC-21 follow the two cards of SPEC-0025; the switch parts are dropped, not passed. AC-8 (its default-dimension part), AC-9, AC-12, AC-13 and AC-16 to AC-18 stay ticked as history: the switch and the "Quem mais usa" heading they used passed before they were removed. SPEC-0025 AC-2 covers the cards | SPEC-0025 §3.2 (owner decision, 2026-12-21). Post-release audit: checks must match the UI that ships |
| 2026-12-25 | Changed by [SPEC-0029](SPEC-0029-memory-level.md) §3.3: a reason line under the header while the card's level is not OK (`usage-reason.tsx`). It is frozen while the pointer or the keyboard focus is anywhere in the panel, because it moves the cards below; rule 8 stays per card | Owner decision D2 |
| 2026-12-25 | Changed by [SPEC-0032](SPEC-0032-windows-linux-processes-and-quit.md) §3.8 and §3.9: `AppRowDto` gains `quitNote`, which is never there on macOS; Windows and Linux have their own icon renderers behind the same command, limits and cache | The port (SPEC-0030). macOS keeps its renderer and its JSON |
