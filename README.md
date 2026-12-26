<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Breathbar icon: a white ring with a breath wave, on green" width="112">

# Breathbar

**Is your computer out of breath?** Breathbar is a small icon that tells you why, in plain words.

For **Mac**, and as a preview for **Windows** and **Linux**.

[**Website and live demo**](https://guilhermeeng99.github.io/breathbar/) · [Install](#install)

<a href="https://guilhermeeng99.github.io/breathbar/">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/hero-dark.png">
    <img src="docs/images/readme/hero-light.png" alt="The Breathbar panel open under its icon, showing Google Chrome using 6.1 GB of memory, next to the question: Is your computer out of breath?" width="900">
  </picture>
</a>

<sub>The app's real panel, as on a Mac, with made-up data.</sub>

</div>

Breathbar is a free, open-source app for people who just want to know:

- **Why is my computer slow right now?** And which app is to blame.
- **Am I about to run out of storage?** Before it happens, not after.

Activity Monitor and Task Manager can answer that, if you know how to read their
graphs and 400 cryptic process names. Breathbar reads them for you.

<a id="install"></a>
## Install

On Windows or Linux? [Go to the preview](#windows-and-linux-preview).

### Mac

Open **Terminal** (Applications › Utilities), paste this line and press Return:

```sh
curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash
```

You need **macOS 14 Sonoma or later**, a Mac with **Apple silicon** (M1 or later)
and an **admin account** ([no admin account?](docs/install.md#install)).

[The script](scripts/install.sh) downloads the latest release, checks its checksum
and signature, copies Breathbar to Applications and opens it. If a check fails, it
installs nothing. It never asks for your password.

**Why not a download button?** Breathbar is free, so it has no paid Apple account:
it is signed with the project's own certificate but **not notarized by Apple**.
macOS 27 moves such an app to the Trash if it was downloaded in a browser
([more](docs/architecture/decisions/0011-free-distribution-self-signed.md)).

<a id="manual-install"></a>
<a id="first-launch"></a>
<a id="updates"></a>
<a id="verify"></a>
#### After that, and other ways

- **First launch:** there is no Dock icon. Look for Breathbar in the menu bar.
- **Updates:** Breathbar downloads new versions by itself. When one is ready, click
  **Restart to update** at the bottom of the panel.
- **Something went wrong?** [What each message means](docs/install.md#install).
- **No script?** [Install by hand](docs/install.md#manual-install).
- **Careful?** [Verify your download](docs/install.md#verify).

### Windows and Linux (preview)

| Your computer | Download | Guide |
| --- | --- | --- |
| **Windows** 10 (22H2) or 11, Intel or AMD | [Installer](https://guilhermeeng99.github.io/breathbar/#install-windows) | [Installing on Windows](docs/install-windows.md) |
| **Linux** with glibc 2.35 or later, Intel or AMD: Ubuntu 22.04, Mint 21, Debian 12, Fedora 36 or newer | [`.deb` or AppImage](https://guilhermeeng99.github.io/breathbar/#install-linux) | [Installing on Linux](docs/install-linux.md) |

A preview is new and unproven:

- It is built and tested automatically, but **not yet tried on a real computer**: nobody on
  the project has one with Windows or Linux.
- It is **not signed**. Compare the file with its published checksum before you open it;
  the guides show how, and what Windows will ask.
- It **does not update itself**. Come back for the next one.

Want to help? [12 things to try](docs/test-preview.md): about 20 minutes, then a few days
of normal use.

## What you get

| Where | What it shows |
| --- | --- |
| **The icon** | In the menu bar of a Mac, or near the clock on Windows and Linux. Quiet while everything is fine; it changes shape and color only when your computer is under strain or the disk is filling up. |
| **Hover** | The short answer: *"Under strain. Low memory: Google Chrome uses 6.1 GB. Disk: 38 GB free."* Some Linux desktops don't show it. |
| **Click** | Memory, processor and storage, each with what uses the most. Helper processes are grouped under their app, and you can quit an app from there. |
| **Notifications** | Rare and useful: disk almost full, a critical slowdown that lasts, or an app burning CPU in the background. |

## Principles

1. **Answer first, data second.** The icon and its summary give the verdict; the numbers come after.
2. **Interpret, don't report.** "92% RAM used" can be perfectly normal; being *short* of memory is what matters.
3. **Apps, not processes.** 30 "Chrome Helper" processes are one app: Chrome.
4. **Honest actions only.** No fake "free up RAM" button. No automatic deletion.
5. **Quiet by default, readable always.** Big text, words and shapes (never color alone), English and Brazilian Portuguese.
6. **Private.** No telemetry, no accounts, no network calls except checking for updates (the preview does not even do that).
   On Windows, Microsoft's WebView2, which draws the panel, sends Microsoft its own diagnostic data.

## Known limitations

- **Mac: VoiceOver cannot open the panel from the menu bar icon.** The icon is
  announced (e.g. "Breathbar: Under strain — …"), but pressing it does nothing.
  Workaround: open Breathbar again from Finder or Spotlight, which shows the panel.
- **GNOME: one click on the icon opens its menu**, and a double click opens the panel.
  Without the AppIndicator extension there is no icon; opening Breathbar again shows the
  panel.
- **Linux with Wayland: no notification about an app burning CPU in the background.**
  Wayland does not tell Breathbar which app is in front.

## How it is built

**[Tauri 2](https://tauri.app)** with a **Rust** core, **React 19 + TypeScript +
Tailwind CSS 4 + Zustand** for the panel, **Bun + Vite + Vitest** for tooling. The
architecture follows [Pacebar](https://github.com/ThizeTools/pacebar) / OpenUsage.

Everything is documented before it is built:
[vision](docs/product/vision.md) ·
[how it decides "Under strain"](docs/product/health-model.md) ·
[architecture](docs/architecture/overview.md) ·
[decisions](docs/architecture/decisions/README.md) ·
[roadmap](docs/roadmap.md) ·
[dev log](docs/devlog/README.md) ·
[all docs](docs/README.md)

Contributions are welcome: read [CONTRIBUTING.md](CONTRIBUTING.md). In short,
**no code without a spec**.

<a id="uninstall"></a>
## Uninstall

**Mac:** in the panel, open **Settings** and turn off **Open at login**, then quit Breathbar
and drag it from Applications to the Trash.
[Removing its settings and history too](docs/install.md#uninstall).

**Windows** and **Linux:** see the end of the guide for
[Windows](docs/install-windows.md#remove) or [Linux](docs/install-linux.md#remove).

## License

[MIT](LICENSE) © 2026 [Guilherme Passos](https://www.linkedin.com/in/guigapassos/).
Breathbar is an independent project, not affiliated with Apple, Microsoft, OpenUsage or Pacebar.
