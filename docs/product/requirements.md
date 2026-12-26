# Requirements

Numbered so specs, issues, PRs and tests can reference them (`FR-12`, `NFR-3`).
Priority: **P0** = core, built first (M0–M4); **P1** = also required for v1.0 (built in M3–M6); **P2** = later.
The milestone column says when each one was built.
There are no public releases before v1.0: P0 and P1 together are the first usable version (P1 rows of M7 came after it).
The milestone column maps to the [roadmap](../roadmap.md).

## Functional requirements

### Menu bar

| ID | Requirement | Priority | Milestone |
| --- | --- | --- | --- |
| FR-1 | Breathbar runs as a menu bar–only app (no Dock icon, no Cmd-Tab entry), except while the Settings window is open. On Windows and Linux it has an icon near the clock and no entry in the taskbar; the first start by hand also opens the panel, because new icons start hidden there, and a Linux desktop without tray icons gets the panel as a normal window ([SPEC-0033](../specs/SPEC-0033-windows-linux-tray-and-panel.md)) | P0 | M0 |
| FR-2 | The menu bar icon reflects the overall verdict with a distinct **shape and color** per level; monochrome template glyph when OK | P0 | M1 |
| FR-3 | Display modes: (A) icon only — default; (B) icon + word when not OK; (C) icon + one number (user picks memory pressure, CPU or free disk); (D) compact text for power users. On Windows and Linux only (A) exists, because the system shows no text beside an icon | P0 (A, B) / P1 (C, D) | M1 / M4 |
| FR-4 | The status item has an accessibility label stating the verdict and main reason | P0 | M1 |
| FR-5 | Hovering the icon shows a native tooltip with at most 4 lines: verdict, top reason, storage, "click for details" | P0 | M1 |
| FR-6 | Rich hover card (small non-activating panel) instead of the native tooltip | P2 | Later |

### Panel

| ID | Requirement | Priority | Milestone |
| --- | --- | --- | --- |
| FR-10 | Clicking the icon toggles a panel anchored under it; it closes on click-outside, Esc, or clicking the icon again. On Windows and Linux the panel opens beside the taskbar, near the icon and without an arrow; the right button opens a small menu, and on GNOME one click opens that menu and a double click the panel | P0 | M0 |
| FR-11 | The panel opens over full-screen apps and on every Space | P0 | M0 |
| FR-12 | **Verdict** for VoiceOver: level word, one-sentence reason, "since N min". Not visible in the panel (owner decision 2026-12-21, [SPEC-0025](../specs/SPEC-0025-visual-refresh.md)): the menu bar icon already shows the level (FR-2) | P0 | M3 |
| FR-13 | ~~**Why** section: up to 3 ranked reasons, "temporary" tag where applicable, "Nothing heavy right now" when OK~~ Removed from the panel (owner decision 2026-12-21, [SPEC-0025](../specs/SPEC-0025-visual-refresh.md)): the top reason is in the tooltip (FR-5). Back in a reduced form (owner decision 2026-12-25, [SPEC-0029](../specs/SPEC-0029-memory-level.md)): one reason line in the Memory and Processor cards while they are not OK | — | — |
| FR-14 | **Top apps** in two cards, Memory and Processor, with no switch (owner decision 2026-12-21, [SPEC-0025](../specs/SPEC-0025-visual-refresh.md)). Each header shows "used / total" in the colour of its level. Each card: top 5 apps grouped per app, with icon, name, heat bar and one human value; the rest folded into "Other apps" and "macOS (system)" rows | P0 | M3 |
| FR-15 | Expanding an app shows its individual processes | P1 | M3 |
| FR-16 | **Storage** card: "used / total" in the colour of its level, then the largest categories (FR-17) and an "Others" row for the rest. No disk bar, free-space line or forecast (owner decision 2026-12-21, [SPEC-0025](../specs/SPEC-0025-visual-refresh.md)): the free space and the forecast are in the tooltip (FR-5, FR-43) | P0 | M3 |
| FR-17 | Storage section lists top space consumers by category (see FR-40) | P1 | M5 |
| FR-18 | Footer: open Activity Monitor, open System Settings › Storage, settings, quit Breathbar. On Windows and Linux the first two open Task Manager and Settings › Storage, or the installed system monitor and disk usage tool; without such a tool on Linux there is no button ([SPEC-0034](../specs/SPEC-0034-windows-linux-storage.md)) | P0 | M3 |
| FR-19 | Panel height adapts to content, up to 80% of the screen, then scrolls | P0 | M3 |
| FR-20 | While open, the panel refreshes live (every 2 s) | P0 | M3 |

### Actions

| ID | Requirement | Priority | Milestone |
| --- | --- | --- | --- |
| FR-30 | "Quit" on an app row: graceful quit (`NSRunningApplication.terminate`) after confirmation. On Windows and Linux the windows of the app are asked to close; an app without a window that can be asked is ended, and the confirmation says before that unsaved work is lost or may be lost ([SPEC-0032](../specs/SPEC-0032-windows-linux-processes-and-quit.md)) | P0 | M4 |
| FR-31 | If the app is still running ~5 s after quit, offer "Force quit" with a second confirmation. On Windows and Linux it is the same, and on Windows it is called "End task" | P1 | M4 |
| FR-32 | A deny-list prevents quitting Finder, Dock, WindowServer, loginwindow, SystemUIServer and Breathbar itself. On Windows and Linux the list is that of [SPEC-0032](../specs/SPEC-0032-windows-linux-processes-and-quit.md) §3.10 | P0 | M4 |
| FR-33 | "Show in Finder" for any storage item. On Windows and Linux it opens File Explorer or the file manager ([SPEC-0034](../specs/SPEC-0034-windows-linux-storage.md)) | P1 | M5 |
| FR-34 | Destructive cleanups (empty Trash, delete unused simulators, clear DerivedData) — always to Trash or via the official tool, always confirmed | P2 | Later |

### Storage insights

| ID | Requirement | Priority | Milestone |
| --- | --- | --- | --- |
| FR-40 | Category scan of known heavy locations: Trash, Downloads, app caches, iOS backups, Docker, Xcode (DerivedData, Archives, DeviceSupport, simulators), `node_modules` (bounded), package-manager caches, Mail/Messages attachments, local Time Machine snapshots. On Windows and Linux the places are those of [SPEC-0034](../specs/SPEC-0034-windows-linux-storage.md) §3.5, with system update files, WSL disks, Flatpak and Snap apps and system logs, and without what only a Mac has | P1 | M5 |
| FR-41 | Scans run in the background at low priority, are cached, and refresh on demand or daily | P1 | M5 |
| FR-42 | Locations blocked by macOS privacy (TCC) are reported as "N places I can't see" with a guided Full Disk Access flow; never fail silently. On Windows and Linux there is no such flow: the list has Downloads while its switch is off and, on Linux, the Docker folder that only the administrator can read ([SPEC-0034](../specs/SPEC-0034-windows-linux-storage.md) §3.6) | P1 | M5 |
| FR-43 | Disk-full forecast as specified in the [health model](health-model.md#4-storage) | P0 | M2 |

### Notifications

| ID | Requirement | Priority | Milestone |
| --- | --- | --- | --- |
| FR-50 | Notifications follow the [notification policy](health-model.md#notification-policy) (events, hysteresis, cooldown, daily cap) | P0 | M4 |
| FR-51 | Settings: turn notifications off; mute per app | P1 | M4 |
| FR-52 | Notification action buttons ("Quit Docker", "Ignore today") | P2 | Later |

### Settings and lifecycle

| ID | Requirement | Priority | Milestone |
| --- | --- | --- | --- |
| FR-60 | Launch at login (off by default, offered in Settings) via `SMAppService`. On Windows and Linux it uses the user's `Run` key and an autostart file ([SPEC-0035](../specs/SPEC-0035-windows-linux-packages.md) §3.2) | P0 | M4 |
| FR-61 | Language: system default, override pt-BR / English | P0 | M3 |
| FR-62 | Text size: Normal / Large / Extra large | P0 | M3 |
| FR-63 | Theme follows the system (light/dark) | P0 | M3 |
| FR-64 | ~~First-run onboarding explaining the three states in one screen~~ Removed (owner decision 2026-12-21, [SPEC-0026](../specs/SPEC-0026-remove-onboarding.md)): first launch only shows the menu bar icon | — | — |
| FR-65 | Automatic updates (minisign-verified, background download, "restart to update"). On Windows and Linux there are none yet: the page Updates says so ([SPEC-0035](../specs/SPEC-0035-windows-linux-packages.md) §3.3) | P1 | M6 |
| FR-66 | Reopening the app (e.g. from Finder/Spotlight) opens the panel — fallback when the icon is hidden behind the notch. On Windows and Linux a second start does this: it opens the panel (or Settings, if open) of the copy that runs, and ends | P0 | M0 |
| FR-67 | Breathbar runs on **Windows** 10 22H2 and 11 (x64) with the same panel, levels and actions, in words that fit the system; what Windows cannot do is left out, not imitated ([SPEC-0030](../specs/SPEC-0030-windows-and-linux-foundation.md) §3.1) | P1 | M7 |
| FR-68 | Breathbar runs on **Linux** x86_64 (GNOME and KDE first, X11 and Wayland), same rule; it stays usable on a desktop with no tray | P1 | M7 |

## Non-functional requirements

| ID | Requirement | How it is checked |
| --- | --- | --- |
| NFR-1 | **Lightweight**: average CPU < 1% and memory footprint < 150 MB (including WebView) with the panel closed | Measured in Activity Monitor during M1/M3 exit; documented in devlog |
| NFR-2 | **No App Nap defeat**: sampling runs in Rust at utility QoS; the WebView is not kept awake while hidden | Code review + ADR-0003 |
| NFR-3 | **Accurate**: per-**process** footprint matches Activity Monitor's "Memory" column (± 10%) for same-user processes (per-app values are their sum); "available" storage matches Finder | Manual comparison checklist at M1, M3 and M5 exits |
| NFR-4 | **Private**: no telemetry, no analytics, no network calls except the updater endpoint | Code review; CSP denies other origins |
| NFR-5 | **Accessible**: VoiceOver labels everywhere, keyboard navigation, WCAG AA contrast in light and dark, never color alone | Checklist per UI spec |
| NFR-6 | **Bilingual**: every user-facing string exists in pt-BR and English; one shared catalog for Rust and React | CI check for missing keys |
| NFR-7 | **Tested**: the health engine and formatting logic have unit tests; CI runs `cargo fmt`, `clippy`, `cargo test`, `tsc`, `vitest` on every PR | CI |
| NFR-8 | **Platform**: macOS 14+ on Apple Silicon. Since M7 also Windows 10 22H2 or later and Linux with glibc 2.35 or later, both x64 ([ADR-0012](../architecture/decisions/0012-windows-and-linux.md)) | `minimumSystemVersion` in bundle config; CI jobs `Windows` and `Linux` |
| NFR-9 | **Free, verifiable releases**: signed with the project's self-signed certificate (stable identity, so TCC grants survive updates), SHA-256 checksums, a documented one-time Gatekeeper step; no paid Apple account ([ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md)) | Release checklist (M6) |
| NFR-10 | **Small files**: source files stay under ~400 lines; split when bigger | Review |
| NFR-11 | **Never destructive by default**: nothing is deleted or killed without explicit confirmation | Review + tests for deny-list |
| NFR-12 | **macOS is not affected by the port**: same behaviour, same texts, same files in a release, same dependencies | The proof of [SPEC-0030](../specs/SPEC-0030-windows-and-linux-foundation.md) §3.2 in every port pull request |
