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
> Every milestone of the [roadmap](docs/roadmap.md) is implemented, and the
> signing identity and updater key are in place. What is left is the owner's
> final checks on a real Mac (VoiceOver and the other pre-publish checks),
> approving the requirements sweep (O-7), and publishing v1.0.0. There
> is no app to download yet: the first public release will be **v1.0.0**. The
> current app icon is a placeholder until a real one is designed. The project
> is built in the open following a [spec-driven process](docs/process/spec-driven-development.md).
>
> Breathbar will always be free. Releases will be published on GitHub Releases,
> signed with the project's own certificate but **not notarized by Apple**. The
> way to install it is **one line in Terminal**; a manual download also works,
> with one extra command. See
> [ADR-0011](docs/architecture/decisions/0011-free-distribution-self-signed.md).

<a id="install"></a>
## Install

**Available from v1.0.0.** Until then there is no release to install, and the
terminal script stops with "no release published yet".

You need **macOS 14 Sonoma or later**, a Mac with **Apple silicon** (M1 or
later) and an **admin account**. On a standard account, add
`--dir ~/Applications` (below).

**Install with one line in Terminal (recommended).** Open **Terminal**
(Applications › Utilities), paste this line and press Return:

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
- copies `Breathbar.app` to `/Applications`, makes sure it carries no
  quarantine attribute, and opens it;
- asks for no password and never runs anything as administrator.

On a standard (non-admin) account, install into your own Applications folder:

```sh
curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash -s -- --dir ~/Applications
```

**Why Terminal?** Breathbar is free, so it has no paid Apple developer account:
it is signed with the project's own certificate but **not notarized by Apple**
([why](docs/architecture/decisions/0011-free-distribution-self-signed.md)). A
browser marks every download as "from the internet" (the quarantine
attribute). On macOS 27, opening a marked app that is not notarized makes macOS
say it was not opened and **move it to the Trash**, with no "Open Anyway"
button. A file the script downloads is not marked, so this does not happen. If
you prefer not to use the script, [install it by hand](#manual-install).

If the script stops, it says why in one line. The last row is a macOS message,
not the script's:

| Message | What to do |
| --- | --- |
| no release published yet | Wait for v1.0.0. |
| Breathbar is running | Quit it (panel › Quit Breathbar) and run the command again. |
| cannot write to /Applications | Use an admin account, or add `--dir ~/Applications`. |
| checksum mismatch / not signed by the Breathbar project certificate | Nothing was installed. Try again later; if it repeats, [open an issue](https://github.com/guilhermeeng99/breathbar/issues). |
| a newer Breathbar is installed | You already have a newer version; nothing to do. |
| this copy of the installer is not configured yet | You have an old copy of the script. Download it again with the command above. |
| could not reach GitHub Releases / could not download … | Check your connection (and any proxy or VPN) and run the command again. |
| needs a Mac with Apple silicon / needs macOS 14 Sonoma or later | Breathbar does not run on this Mac. |
| … is not Breathbar …; move it away first | Another app is named `Breathbar.app` in that folder. Rename it or move it to the Trash, then run the command again. |
| could not move the old Breathbar.app aside (is it open?) | Quit Breathbar and run the command again; the old version was kept. |
| warning: could not remove the previous version at … | Breathbar was installed. Move the `.Breathbar.app.old` folder it names to the Trash yourself. |
| macOS: "Breathbar" Not Opened, and the app (or the DMG) is moved to the Trash | It was downloaded in a browser and opened while still marked as quarantined. You do not need to get it back from the Trash: run the one-line install above (or follow [Manual install](#manual-install) from step 1). |

<!-- Option C, Homebrew: uncommented by the agent once the owner creates the tap (SPEC-0023 §3.7, O-8).
Not before it is re-tested on macOS 27: Homebrew always marks cask downloads as
quarantined, so the un-notarized app may be moved to the Trash (SPEC-0023 §3.11).
**Option C — Homebrew.**

```sh
brew install --cask guilhermeeng99/tap/breathbar
```

Homebrew asks you to trust the tap once. To uninstall:
`brew uninstall --cask breathbar` (add `--zap` to remove settings and history too).
-->

<a id="manual-install"></a>
## Manual install (without the script)

This does by hand what the script does. Use the **zip**, not the DMG.

1. In Terminal, in an empty folder, download `Breathbar_X.Y.Z_aarch64.zip`
   and `SHA256SUMS.txt` from the
   [latest release](https://github.com/guilhermeeng99/breathbar/releases/latest)
   with `curl -fLO <link>` (copy each link from the release page). Chrome or
   Firefox also work. Avoid Safari: by default it unzips the download and
   deletes the zip, so step 2 has nothing to check. If that happened, delete
   what Safari extracted and download the zip again with `curl -fLO`.
2. In Terminal, in that folder, check the download; the zip's line must say
   `OK`:

   ```sh
   shasum -a 256 -c SHA256SUMS.txt --ignore-missing
   ```

3. Double-click the zip to extract it and move **Breathbar** to
   **Applications**. **Do not open it yet.**
4. Check that it is signed by the project certificate. This must print
   `signature OK` and no error; if it prints anything else, delete the app
   and stop:

   ```sh
   codesign --verify --strict --deep -R='identifier "io.github.guilhermeeng99.breathbar" and certificate root = H"837aebe81bc46485be5924fcbf434da4593345fa"' /Applications/Breathbar.app && echo 'signature OK'
   ```
5. Remove the quarantine attribute from Breathbar, then open it from
   Applications:

   ```sh
   xattr -dr com.apple.quarantine /Applications/Breathbar.app
   ```

   If macOS asks whether Terminal may modify apps (App Management), allow it.

Why step 5: Breathbar is signed but **not notarized**, because notarization
needs a paid Apple account and the project is free. Without this step, macOS 27
says Breathbar was not opened and moves it to the Trash. The command removes
the "downloaded from the internet" mark from this one app only; it is the same
thing the installer does. Run it only on a `Breathbar.app` whose checksum and
signature you checked.

**Do not** change "Allow applications from" in System Settings › Privacy &
Security, and do not turn off Gatekeeper (`spctl --master-disable`). That
lowers the protection for every app on your Mac, and Breathbar does not need
it.

On older macOS versions, System Settings › Privacy & Security may show an
**Open Anyway** button after a blocked open. Do not rely on it: macOS 27 shows
none for an app that is not notarized.

The release also has a DMG with the same app. If you use it, run
`xattr -d com.apple.quarantine Breathbar_X.Y.Z_aarch64.dmg` in its folder
**before** opening it (otherwise macOS 27 moves the DMG to the Trash), drag
Breathbar to Applications, eject, then do steps 4 and 5.

<a id="first-launch"></a>
## First launch

Breathbar has no Dock icon: look for it in the **menu bar**. Click the icon to
see what is slowing your Mac down; everything else is in **Settings**.

If macOS instead says "Breathbar" Not Opened and moves it to the Trash, it was
opened while still quarantined: see the last row of the table in
[Install](#install).

<a id="updates"></a>
## Updates

Breathbar updates itself. Updates need no extra step and no Gatekeeper prompt,
and keep Full Disk Access, because every version is signed with the same
certificate and files Breathbar downloads itself are not quarantined. Checking
for updates is the only network call Breathbar makes (no telemetry).

Running the terminal install again also updates Breathbar (quit it first). If
macOS asks whether Terminal may modify apps (App Management), allow it.

<a id="verify"></a>
## Verify your download

Optional, for the careful. In the folder where you downloaded the zip (or DMG)
and `SHA256SUMS.txt` from the release:

```sh
shasum -a 256 -c SHA256SUMS.txt --ignore-missing
```

Each file you have must print `OK`. To check that the installed app is
intact and signed by the project certificate (use
`~/Applications/Breathbar.app` if you installed with `--dir ~/Applications`):

```sh
codesign --verify --strict --deep -R='identifier "io.github.guilhermeeng99.breathbar" and certificate root = H"837aebe81bc46485be5924fcbf434da4593345fa"' /Applications/Breathbar.app && echo 'signature OK'
```

It must print `signature OK` and no error. The hash
`837aebe81bc46485be5924fcbf434da4593345fa` is the SHA-1 of the project
certificate,
[`packaging/macos/breathbar-codesign.cer`](packaging/macos/breathbar-codesign.cer).
`codesign -d -r- /Applications/Breathbar.app` only prints the requirement
stored in the signature (for information); it does not check it.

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

- **VoiceOver cannot open the panel from the menu bar icon.** The icon is
  announced (e.g. "Breathbar: Under strain — …"), but pressing it does nothing.
  Workaround: open Breathbar again from Finder or Spotlight, which shows the
  panel. Not fixed in v1.0.
- The app icon and the menu bar glyph are placeholders until a real design.

## Contributing

Contributions are welcome. Please read
[CONTRIBUTING.md](CONTRIBUTING.md) — in short: **no code without a spec**.

## License

[MIT](LICENSE) © 2026 Guilherme Passos.

Breathbar is an independent project. It is not affiliated with Apple, OpenUsage
or Pacebar.
