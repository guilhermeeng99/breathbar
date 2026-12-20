# Breathbar

> Is your Mac out of breath? Breathbar tells you — in plain words — right from the menu bar.

*[Leia em português](README.pt-BR.md)*

Breathbar is a free, open-source macOS menu bar app for people who just want to know:

- **Why is my Mac slow right now?** — and which app is to blame.
- **Am I about to run out of storage?** — before it happens, not after.

Activity Monitor answers these questions only if you already know how to read
memory pressure graphs, per-core CPU percentages and 400 cryptic process names.
Breathbar does the reading for you and gives you a **verdict**, the **reasons**
behind it, and **one honest action**.

> [!NOTE]
> **Status: feature-complete for v1.0, awaiting the owner's release steps.**
> Every milestone of the [roadmap](docs/roadmap.md) is implemented; what is
> left is checks on a real Mac, the signing keys and the release itself. There
> is no app to download yet: the first public release will be **v1.0.0**. The
> current app icon is a placeholder until a real one is designed. The project
> is built in the open following a [spec-driven process](docs/process/spec-driven-development.md).
>
> Breathbar will always be free. Releases will be published on GitHub Releases,
> signed with the project's own certificate but **not notarized by Apple**, so the
> first launch needs one extra step (System Settings › Privacy & Security ›
> **Open Anyway**, or a one-line terminal install). See
> [ADR-0011](docs/architecture/decisions/0011-free-distribution-self-signed.md).

<a id="install"></a>
## Install

**Available from v1.0.0.** Until then there is no release to install, and the
terminal script stops with "no release published yet".

You need **macOS 14 Sonoma or later**, a Mac with **Apple silicon** (M1 or
later) and an **admin account**. On a standard account, use the terminal
install with `--dir ~/Applications` (below).

**Option A — download (DMG).** Download `Breathbar_X.Y.Z_aarch64.dmg` from the
[latest release](https://github.com/guilhermeeng99/breathbar/releases/latest),
open it, drag **Breathbar** to **Applications**, then eject the disk image.
Then follow [First launch](#first-launch) once.

**Option B — terminal (one line).**

```sh
curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash
```

Prefer to read it first (it is short)?

```sh
curl -fsSLO https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh
less install.sh
bash install.sh
```

The script:

- downloads the latest release and its `SHA256SUMS.txt` from GitHub;
- checks the SHA-256 and that the app is signed by the Breathbar project
  certificate, and installs nothing if either check fails;
- copies `Breathbar.app` to `/Applications` and removes the quarantine
  attribute, so there is no "Open Anyway" step;
- asks for no password and never runs anything as administrator.

On a standard (non-admin) account, install into your own Applications folder:

```sh
curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash -s -- --dir ~/Applications
```

If the script stops, it says why in one line:

| Message | What to do |
| --- | --- |
| no release published yet | Wait for v1.0.0. |
| Breathbar is running | Quit it (panel › Quit Breathbar) and run the command again. |
| cannot write to /Applications | Use an admin account, or add `--dir ~/Applications`. |
| checksum mismatch / not signed by the Breathbar project certificate | Nothing was installed. Try again later; if it repeats, [open an issue](https://github.com/guilhermeeng99/breathbar/issues). |
| a newer Breathbar is installed | You already have a newer version; nothing to do. |
| this copy of the installer is not configured yet | No signed release exists yet; wait for v1.0.0, or use the DMG once it is out. |
| could not reach GitHub Releases / could not download … | Check your connection (and any proxy or VPN) and run the command again. |
| needs a Mac with Apple silicon / needs macOS 14 Sonoma or later | Breathbar does not run on this Mac. |
| … is not Breathbar …; move it away first | Another app is named `Breathbar.app` in that folder. Rename it or move it to the Trash, then run the command again. |
| could not move the old Breathbar.app aside (is it open?) | Quit Breathbar and run the command again; the old version was kept. |
| warning: could not remove the previous version at … | Breathbar was installed. Move the `.Breathbar.app.old` folder it names to the Trash yourself. |

<!-- Option C, Homebrew: uncommented by the agent once the owner creates the tap (SPEC-0023 §3.7, O-8).
**Option C — Homebrew.**

```sh
brew install --cask guilhermeeng99/tap/breathbar
```

Homebrew asks you to trust the tap once. The app is not notarized, so the first
launch still needs [Open Anyway](#first-launch). To uninstall:
`brew uninstall --cask breathbar` (add `--zap` to remove settings and history too).
-->

<a id="first-launch"></a>
## First launch

Breathbar is free and has no paid Apple developer account, so it is signed with
the project's own certificate but **not notarized by Apple**
([why](docs/architecture/decisions/0011-free-distribution-self-signed.md)).
After a DMG install, macOS asks you to confirm it once:

1. Open **Breathbar** from Applications. macOS says it cannot verify that
   Breathbar is free of malware. Press **Done** (not Move to Trash).
   <!-- ![macOS dialog saying it cannot verify Breathbar, with the Done button highlighted](docs/images/readme/gatekeeper-1-blocked-en.png) -->
2. Open **System Settings › Privacy & Security** and scroll down to
   **Security**. Next to "Breathbar was blocked to protect your Mac", press
   **Open Anyway**.
   <!-- ![System Settings, Privacy & Security, with the Open Anyway button next to "Breathbar was blocked"](docs/images/readme/gatekeeper-2-open-anyway-en.png) -->
3. Confirm with your password or Touch ID, then press **Open Anyway** again in
   the last dialog.
   <!-- ![Final dialog asking to open Breathbar, with the Open Anyway button highlighted](docs/images/readme/gatekeeper-3-confirm-en.png) -->

The **Open Anyway** button stays there for about an hour after you tried to
open the app; if it is gone, open Breathbar again and repeat step 2.

Breathbar has no Dock icon: look for it in the **menu bar**. The first time, a
welcome window explains the icon.

<a id="updates"></a>
## Updates

Breathbar updates itself. Updates need no "Open Anyway" step and keep Full
Disk Access, because every version is signed with the same certificate. Checking
for updates is the only network call Breathbar makes (no telemetry).

Running the terminal install again also updates Breathbar (quit it first). If
macOS asks whether Terminal may modify apps (App Management), allow it.

<a id="verify"></a>
## Verify your download

Optional, for the careful. In the folder where you downloaded the DMG (or zip)
and `SHA256SUMS.txt` from the release:

```sh
shasum -a 256 -c SHA256SUMS.txt --ignore-missing
```

Each file you have must print `OK`. To check who signed the installed app
(use `~/Applications/Breathbar.app` if you installed with `--dir ~/Applications`):

```sh
codesign -d -r- /Applications/Breathbar.app
```

<!-- Shown once packaging/macos/breathbar-codesign.cer is committed (SPEC-0024); check-install-script.sh keeps it equal to install.sh's CERT_SHA1.
The output must end with `certificate root = H"<CERT_SHA1>"` (the SHA-1 of the
project certificate, [`packaging/macos/breathbar-codesign.cer`](packaging/macos/breathbar-codesign.cer)).
-->

<a id="uninstall"></a>
## Uninstall

1. In the panel, open **Settings** and turn off **Open at login**. Then choose
   **Quit Breathbar** in the panel.
2. Drag `Breathbar.app` from `/Applications` (or `~/Applications` if you
   installed with `--dir ~/Applications`) to the Trash.
3. Optional, to remove settings and history too: in Finder choose
   **Go › Go to Folder**, and move each of these to the Trash if it exists:
   - `~/Library/Application Support/io.github.guilhermeeng99.breathbar`
   - `~/Library/Logs/io.github.guilhermeeng99.breathbar`
   - `~/Library/Caches/io.github.guilhermeeng99.breathbar`
   - `~/Library/WebKit/io.github.guilhermeeng99.breathbar`
   - `~/Library/LaunchAgents/io.github.guilhermeeng99.breathbar.plist`
     (only on Macs where the login-item fallback was used)
4. Optional: in **System Settings › Privacy & Security › Full Disk Access**,
   select Breathbar and press **−**. Its notification settings go away with the
   app.

Finder and the Trash, not a terminal command, so a slip can be undone.

## What it will look like

<!-- App screenshots (SPEC-0023 §3.6), uncommented in the owner's screenshot PR:
![The Breathbar panel in light mode: the verdict, its reasons, the apps using the most memory and the storage summary](docs/images/readme/panel-light-en.png)
![The Breathbar panel in dark mode](docs/images/readme/panel-dark-en.png)
![The menu bar icon in its three levels: all good, under strain and critical, each with its own shape](docs/images/readme/menubar-levels.png)
-->

| Where | What you get |
| --- | --- |
| **Menu bar** | A quiet icon while everything is fine. It changes shape and color only when your Mac is under strain or the disk is filling up. |
| **Hover** | A short summary: *"Under strain — low memory: Chrome is using 6.1 GB · 38 GB free"* |
| **Click** | A panel with the verdict, up to three reasons, the apps using the most memory/CPU (grouped per app, with icons), and what is taking your storage. |
| **Notifications** | Rare and actionable: disk almost full, a critical slowdown that lasts, or an app burning CPU in the background. Never spam. |

## Principles

1. **Answer first, data second.** Every screen starts with a sentence, not a chart.
2. **Interpret, don't report.** "92% RAM used" is normal on a Mac; memory *pressure* is what matters.
3. **Apps, not processes.** 30 "Chrome Helper" processes are one app: Chrome.
4. **Honest actions only.** No fake "free up RAM" buttons. No automatic deletion.
5. **Quiet by default, readable always.** Big text, words + shapes (never color alone), pt-BR and English.
6. **Private.** No telemetry, no accounts, no network calls except checking for updates.

Read the full [product vision](docs/product/vision.md).

## Tech stack

Breathbar follows the proven architecture of
[Pacebar](https://github.com/ThizeTools/pacebar) / OpenUsage:

- **[Tauri 2](https://tauri.app)** shell with a **Rust** core (metrics sampling, health engine, native macOS APIs via `objc2`)
- **React 19 + TypeScript + Tailwind CSS 4 + Zustand** for the panel UI
- **Bun + Vite + Vitest** for tooling

Target: **macOS 14 Sonoma or later, Apple Silicon.** See the
[architecture overview](docs/architecture/overview.md).

## Documentation

Everything is documented before it is built. Start at the
[documentation index](docs/README.md).

| Doc | Purpose |
| --- | --- |
| [Vision](docs/product/vision.md) | Problem, audience, goals and non-goals |
| [Requirements](docs/product/requirements.md) | Numbered functional and non-functional requirements |
| [Health model](docs/product/health-model.md) | How Breathbar decides "All good / Under strain / Critical" |
| [UX spec](docs/product/ux-spec.md) | Menu bar, hover, panel, notifications, accessibility, language |
| [Architecture](docs/architecture/overview.md) | Modules, data flow, threads, IPC |
| [Decisions (ADRs)](docs/architecture/decisions/README.md) | Why things are the way they are |
| [Roadmap](docs/roadmap.md) | Milestones and exit criteria |
| [Dev log](docs/devlog/README.md) | Step-by-step history, problems and solutions |

## Known limitations

- **VoiceOver cannot open the panel from the menu bar icon yet.** The icon is
  announced as "Breathbar", but pressing it does nothing. Workaround: open
  Breathbar again from Finder or Spotlight, which shows the panel. Planned for M1.
- The app icon and the menu bar glyph are placeholders until a real design.

## Contributing

Contributions are welcome once the foundation (milestone M0) lands. Please read
[CONTRIBUTING.md](CONTRIBUTING.md) — in short: **no code without a spec**.

## License

[MIT](LICENSE) © 2026 Guilherme Passos.

Breathbar is an independent project. It is not affiliated with Apple, OpenUsage
or Pacebar.
