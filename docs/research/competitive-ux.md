# Competitive UX research

> Research snapshot from 2026-12-19 used to write the product and architecture docs. How existing tools present system health, and the resulting UX proposal. It is kept for traceability and is **not** maintained; the docs in `docs/product` and `docs/architecture` are the source of truth.

BREATHBAR: PRODUCT/UX RESEARCH (opinionated, concise)

Verified sources: exelban/stats (MIT, about 44k stars, active), Modules/RAM/readers.swift and notifications.swift. eul: gao-sun/eul (SwiftUI, about 10k stars, last push May 2024, effectively dormant). MenuMeters: yujitach/MenuMeters (about 3.1k stars). pacebar package.json and Cargo.toml. Everything else comes from product knowledge and is not re-verified.

== 1. COMPETITIVE TEARDOWN ==

macOS Activity Monitor (why it confuses)
- Five tabs (CPU, Memory, Energy, Disk, Network), each with about 10–15 columns, and a flat list of 400+ processes with daemon names (kernel_task, WindowServer, mds_stores, "Google Chrome Helper (Renderer)" x30). There is no verdict anywhere.
- "Memory Used" against a full RAM bar makes people think RAM is the problem. macOS fills RAM on purpose (cache, compression). The one useful signal, the Memory Pressure graph (green/yellow/red), is a small widget at the bottom of the Memory tab.
- %CPU is per-core (values like 400% appear). "Energy Impact" has no unit. A high kernel_task CPU reading is actually thermal throttling, and the tool presents it as an offender.
- Helpers are not grouped under their app, so Chrome's real total is hidden. Windows show "Not Responding" only in red text.
- What to keep: the memory pressure concept, the "Quit Process" action, and the System Memory footer numbers (for an advanced view only).

Stats (exelban/stats)
- Menu bar: one widget per module (CPU, GPU, RAM, Disk, Sensors, Net, Battery, Bluetooth, Clock), each configurable as mini chart, bar, percentage, speed or text. Most users end up with 4–6 tiny widgets.
- Popup per module: line or pie charts, detail rows (App/Wired/Compressed/Swap, pressure level), and a top-N process list.
- Useful implementation facts from its code:
  - Memory pressure: sysctl `kern.memorystatus_vm_pressure_level` (1 normal, 2 warning, 4 critical) and `kern.memorystatus_level` (pressure % = 100 − level).
  - Swap: `vm.swapusage` (xsw_usage), plus swapins and swapouts from `host_statistics64` / `vm_statistics64`.
  - Top processes: it shells out to `/usr/bin/top -l 1 -o mem -stats pid,command,mem`.
  - Per-app grouping: the private `responsibility_get_pid_responsible_for_pid` via dlsym, then `NSRunningApplication.localizedName`.
  - Notifications: plain threshold checks (utilization %, free %, swap size, pressure level) with no hysteresis.
- What works: free, native, low overhead, the process grouping, and the pressure level.
- What overwhelms: one popup per metric, so there is no single answer. Many settings, charts without explanation, and units for experts.

iStat Menus 7 (Bjango, paid)
- Menu bar: highly customizable combined or separate items (graphs, percentages, temperatures).
- Dropdowns: rich, with history graphs (1h to 30d), top 5 processes per resource, sensors and fans.
- What works: polish, history, the "combined" menu bar item, and notifications rules.
- What overwhelms: a power-user design with a dense, graph-heavy layout. It still never tells you why the Mac is slow.

eul (SwiftUI)
- Menu bar: compact text or icons per module. Popover: a stacked card per module (CPU, GPU, memory, battery, disk, network).
- What works: a clean card layout and readable typography. This is the closest visual reference.
- What fails: still a raw data dump with no interpretation, and the project is dormant.

MenuMeters
- Menu bar: tiny sparkline graphs, sometimes in multiple colors. Menus are long NSMenu text lists.
- Feels like 2005: unreadable at a glance, with no meaning or verdict. This is the anti-pattern for non-experts.

CleanMyMac (MacPaw) menu
- Menu bar: an app icon. The dropdown shows "Mac Health" summary tiles (Storage, Memory, CPU/temperature, Battery, Network, Protection), each with a big number and one action button ("Free Up", "Clean").
- What works: plain-language tiles, a single health feel, action-oriented design, and big type. This is the best non-expert UX in the category.
- What is bad:
  - The "Free Up RAM" button (purge) is a placebo and erodes trust.
  - It upsells, and it pushes alarmist notifications ("Heavy memory usage", "app X is using a lot of memory") that users report as spam.
- Lesson for us: copy the tile clarity and the verdict. Never offer fake fixes. Throttle notifications.

Sensei (Cindori, paid)
- A full-window dashboard (CPU/GPU temps, SSD health/SMART, battery cycles, cleaner, uninstaller), plus a menu bar monitor with temps and usage.
- What works: a good-looking dashboard and SSD/battery health in plain words.
- What overwhelms: the main value sits in a big window, not the menu bar, and it tends toward an enthusiast feature list.

Windows Task Manager, "Fewer details" view (the key reference)
- Only a list of open apps, each with one "End task" button. One click on "More details" reveals the full view.
- The full view groups processes under their app (Apps / Background processes / Windows processes). Each app expands to show its children.
- A column heat map (light yellow to dark orange) shows what is heavy without reading numbers. Status appears as "Not responding" or "Efficiency mode".
- Lessons: progressive disclosure, grouping per app, a heat-map instead of graphs, and one safe action per row.

== 2. PRINCIPLES FOR BREATHBAR ==

1. Answer first, data second. Every surface leads with a verdict and a reason in a full sentence ("Seu Mac está pesado porque falta memória: o Chrome está usando 6,1 GB").
2. Interpret, don't report. Never show "RAM 92% used" as bad. Use memory pressure, swap growth, sustained CPU, thermal state and free disk.
3. Show apps, not processes. Group by responsible app using the app's own name and icon. Hide system daemons behind friendly labels ("Indexação do Spotlight (temporário)").
4. Use one or two numbers per row, in human units: GB in decimal to match Finder, CPU as 0–100% of the whole Mac plus a word (Baixo/Médio/Alto). No per-core percentages.
5. Only honest actions: "Sair do app" (graceful quit), "Mostrar no Finder", "Esvaziar Lixeira" with confirmation, and links to System Settings > Storage. No RAM purging and no auto-delete.
6. Stay quiet by default. A monochrome template icon when OK. Color, shape or text appears only when something is wrong. Notifications are rare, hysteretic and actionable.
7. Every state has a word and a shape, never color alone.
8. Ship pt-BR and English from day 1. Big readable type, with an in-app text-size setting.

== 3. HEALTH MODEL AND HEURISTICS ==

Verdict levels
- OK = "Tudo certo" / "All good"
- Pesado = "Pesado" / "Under strain"
- Crítico = "Crítico" / "Critical"
- Storage is a separate dimension that can raise the verdict: "Disco quase cheio" / "Disk almost full".
- Overall verdict = worst dimension. Show up to 3 reasons, ranked by severity, then by how long they have lasted.

Sampling and smoothing
- Sample every 2s while the panel is open and every 5s when it is closed. Process lists are refreshed only every 5–10s, or when the panel is open.
- Use an EWMA or rolling windows. A condition must hold for the stated duration before the verdict changes.
- Hysteresis: leaving a state requires the condition to be clear for at least 3 min.

Memory (primary "slow" signal)
- Pesado: pressure level ≥ 2 (warning) sustained for 60s, OR swap grew > 1 GB in the last 10 min while pressure % ≥ 70.
- Crítico: pressure level 4 (critical) for 30s or more, OR swapouts > 100 MB/min sustained for 2 min, OR swap used > 50% of physical RAM and still growing.
- Context only, never a trigger: compressed memory > 40% of RAM.
- Reason text: "Falta memória — o Mac está usando o disco como memória extra (swap: 8 GB). Maiores: Chrome 6,1 GB, Docker 4,0 GB."
- Per-app memory: use `ri_phys_footprint` from `proc_pid_rusage(RUSAGE_INFO_V4+)`. This matches Activity Monitor's "Memory" column; RSS does not.

CPU
- Normalize total CPU to 0–100% of all cores.
- Pesado: total ≥ 85% sustained for 2 min, OR load average(1m) > 1.5 × core count for 2 min.
- Crítico: total ≥ 95% for 5 min, OR combined with thermal ≥ serious.
- Runaway rule (highest-value insight): one app ≥ 90% of one core for 5 min or more while it is not frontmost. The reason reads "X está usando o processador em segundo plano há 7 min".
- Per-app CPU: deltas of `ri_user_time + ri_system_time` across samples (`proc_pid_rusage` via the libproc crate, or the sysinfo crate as a baseline), grouped by responsible PID.

Thermal and power
- `ProcessInfo.thermalState` (objc2-foundation NSProcessInfo, which pacebar already enables). Subscribe to `NSProcessInfoThermalStateDidChangeNotification`.
- fair: informational only. serious: Pesado ("O Mac está quente e reduziu a velocidade"). critical: Crítico.
- Also show `isLowPowerModeEnabled` as an explanatory reason ("Modo de Pouca Energia ativo — o Mac fica mais lento de propósito").

Known transient causes (a friendly dictionary; these lower alarm and add a "temporário" tag)
- mds/mds_stores/mdworker: Spotlight indexing
- backupd: Time Machine
- photoanalysisd/mediaanalysisd: Fotos analisando
- softwareupdated: atualização
- bird/cloudd/fileproviderd: iCloud sincronizando
- kernel_task with high CPU: explain it as "o sistema está segurando o processador para esfriar"
- WindowServer: "desenho da tela; muitas janelas ou monitores"

Disk
- Use `volumeAvailableCapacityForImportantUsageKey`, which includes purgeable space and matches what Finder and System Settings show. Also show the plain `volumeAvailableCapacityKey` as a secondary figure, and explain "purgeable" in one sentence.
- Atenção (yellow): free < max(10% of volume, 20 GB).
- Crítico: free < max(5%, 10 GB). Hard floor below 5 GB: "macOS pode travar e não consegue atualizar".
- Forecast: keep 14 days of daily free-space samples in tauri-plugin-store and fit a linear trend. If days-to-full < 14, show "No ritmo atual, o disco enche em ~6 dias". This is the unique proactive feature.

== 4. MENU BAR DISPLAY MODES ==

Use Tauri TrayIcon: `set_icon` + `set_icon_as_template` + `set_title` (text next to the icon on macOS).
- Mode A, icon only (default): a template monochrome glyph when OK.
  - Pesado: amber glyph with a half-filled shape.
  - Crítico: red glyph with an exclamation shape.
  - Disk warning: adds a small disk badge.
  - Shapes differ per state, so the icon works without color.
- Mode B, icon + word: the word appears only when not OK ("Pesado", "Disco 8%"). This is the best mode for non-experts who want explicitness.
- Mode C, icon + %: one number, the dominant metric (memory pressure % by default, or the user picks CPU or free disk).
- Mode D, compact text: "CPU 32% · Mem 71% · 48 GB". For power users, opt-in.
- Use tabular-nums, keep the text width stable to avoid menu bar jitter, and limit the title to 12 characters or fewer.

== 5. HOVER TOOLTIP ==

Version 1 uses the native tooltip (`TrayIcon::set_tooltip`, multi-line). It has a system delay and is plain text, and it is fine for a start. Version 2 can be a rich hover card: Tauri 2 emits `TrayIconEvent::Enter/Leave` on macOS, which can show a small non-activating NSPanel (tauri-nspanel is already in pacebar).

Content, at most 4 lines:
  "Breathbar — Pesado"
  "Pouca memória: Chrome usa 6,1 GB"
  "Disco: 38 GB livres (8%) — enche em ~12 dias"
  "Clique para ver detalhes"

When OK: "Tudo certo · Memória ok · Processador 12% · 210 GB livres".

== 6. CLICK PANEL (about 360 × 560 pt, NSPanel via tauri-nspanel, closes on blur or Esc) ==

1. Verdict card. A big word at 28–32 px with the state color and shape, then one sentence of reason, then "há 4 min". If the level is not OK, add one primary suggestion button (for example "Sair do Docker" or "Ver o que ocupa o disco").
2. "Por que está assim". Up to 3 reason rows, each with an icon, a sentence and a "temporário" tag where it applies. Hidden when OK and replaced by "Nada pesando agora".
3. "Quem mais usa". A segmented control: Memória | Processador.
   - Top 5 apps, grouped per app, each with app icon, name, a horizontal bar (heat color in the Windows style), a value ("6,1 GB" / "Alto · 140%→35% do Mac"; show only the latter) and a hover action "Sair".
     - "Sair" uses `NSRunningApplication.terminate()` with a confirmation. Never force quit by default.
     - Force quit is offered only if the app is not responding.
   - "Outros processos do sistema: 2,3 GB" collapsed into a single row.
   - Expanding an app (chevron) shows its helper processes for curious users.
4. "Armazenamento".
   - A single stacked bar: used / purgeable / free, with "38 GB livres de 494 GB" and the forecast line.
   - Top space consumers as categories (each with size and an action):
     - Lixeira
     - Downloads older than 90 days
     - Caches de apps (~/Library/Caches)
     - iPhone backups (~/Library/Application Support/MobileSync/Backup)
     - Docker (Docker.raw)
     - Xcode DerivedData / Simulators
     - node_modules
     - Mail/Messages attachments
     - Fotos library
     - Local Time Machine snapshots (`tmutil listlocalsnapshots /`)
   - Actions per row: "Mostrar no Finder" and safe cleanups with confirmation ("Esvaziar Lixeira", "Apagar simuladores sem uso" = `xcrun simctl delete unavailable`, "Limpar DerivedData").
   - Scanning is async and cached. The full home-dir scan runs only on demand.
   - Some paths (Trash, MobileSync, Mail, Messages) are TCC-protected and need Full Disk Access. Show "Conceder acesso para ver mais" instead of failing silently.
5. Footer: "Abrir Monitor de Atividade", "Armazenamento do macOS" (deep link to System Settings), a gear for settings (display mode, text size, notifications, language, launch at login).

No charts by default. At most one optional 30-min sparkline of the verdict history inside the verdict card.

== 7. NOTIFICATION POLICY (anti-spam) ==

Notify only for:
(a) Disk crossing into Atenção or Crítico.
(b) Crítico sustained for 2 min or more.
(c) A runaway background app for 5 min or more.
Never notify on "Pesado" alone, on spikes, or on recovery. Recovery is shown only in the icon.

- Hysteresis:
  - Disk alert at < 20 GB re-arms only once free > 25 GB.
  - Crítico re-arms only after 10 min continuously ≤ OK.
- Cooldown:
  - Same type and same app: at most 1 per 4 h.
  - Disk: at most 1 per 24 h unless it drops to a worse tier.
  - Global cap: 3 notifications per day.
- Respect Focus and Do Not Disturb (UNUserNotificationCenter does this). Suppress while the panel is open.
- Every notification names the cause and one action: "Docker está usando 4 GB de memória há 10 min. [Sair do Docker] [Ignorar hoje]". tauri-plugin-notification has limited action-button support on macOS, so a small Swift/objc2 UNUserNotificationCenter bridge may be needed.
- Add a per-app "Não avisar sobre este app" setting.
- A first-run onboarding screen explains the three states.

== 8. ACCESSIBILITY ==

- Tray: set the NSStatusBarButton accessibilityLabel/title to "Breathbar: Pesado — pouca memória". Never just an icon.
- Panel (WKWebView):
  - Semantic HTML (h1 verdict, lists for top apps, real buttons) and a visible focus ring.
  - Tab order, with Esc to close and arrow keys within lists.
  - Bars use role="meter" or a progressbar with aria-valuetext ("6,1 gigabytes, 38% da memória").
  - Verdict changes go to an aria-live="polite" region, throttled to at most 1 announcement per minute.
- Contrast: WCAG AA 4.5:1 for text. Amber text on white fails, so use a dark amber text color or a filled amber chip with dark text. Test both light and dark mode.
- Never use color alone (shape plus word in every state). Honor `prefers-reduced-motion`, `prefers-contrast: more` and `prefers-color-scheme`.
- Type size:
  - Base 15–16 px, rows 15 px, secondary text 13 px minimum.
  - macOS has no Dynamic Type for web content, so offer an in-app size setting (Normal / Grande / Muito grande) that scales the root rem by 1.0 / 1.15 / 1.3. The panel height grows and scrolls.
- Hit targets of 28 px or more. Truncate long app names with a full-name tooltip.

== 9. i18n ==

- pt-BR first, en second. Detect the language with `NSLocale.preferredLanguages` (via Rust or navigator.languages) and offer an override in settings.
- pacebar has no i18n library. Options:
  - i18next + react-i18next with ICU plurals.
  - A tiny typed key map in a Zustand store, which is fine at this size.
- Keep one JSON catalog per locale (locales/pt-BR.json, en.json) and load it from Rust too (serde_json). Notification and tray strings are produced by Rust while the webview is hidden.
- Format all numbers, sizes and times with Intl.NumberFormat / Intl.RelativeTimeFormat. pt-BR gives "6,1 GB" and "há 4 min". Byte sizes are base-10 to match Finder.
- Write in plain language with the user addressed as "você", using everyday words: "memória", "processador", "disco"; avoid "swap/RAM/CPU" in primary text and put technical terms in a "Detalhes" disclosure.
- Translators get reason templates with placeholders: "{app} está usando {size} de memória".

== 10. STACK NOTES (relevant to UX) ==

- Reuse the pacebar patterns:
  - tauri `tray-icon` + `macos-private-api`, and tauri-nspanel (ahkohd, branch v2.1) for the popover panel.
  - objc2 / objc2-foundation (NSProcessInfo) / objc2-app-kit (NSRunningApplication, NSWorkspace, NSStatusItem).
  - tauri-plugin-store for history and settings, and tauri-plugin-autostart.
- Data crates: sysinfo (baseline CPU, memory, disks), libproc (proc_pid_rusage / phys_footprint), mach2 (host_statistics64), and direct sysctl reads (`sysctl` crate or libc::sysctlbyname) for `kern.memorystatus_vm_pressure_level`, `kern.memorystatus_level` and `vm.swapusage`. Prefer in-process APIs over spawning `top`, as Stats does.
- pacebar includes Aptabase telemetry (@aptabase/tauri). For a system-health tool, drop it or make it strictly opt-in.
