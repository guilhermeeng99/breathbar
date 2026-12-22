<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Breathbar icon: a white ring with a breath wave, on green" width="112">

# Breathbar

**Is your Mac out of breath?** Breathbar lives in your menu bar and tells you why, in plain words.

[**Website and live demo**](https://guilhermeeng99.github.io/breathbar/) · [Install](#install) · [Leia em português](README.pt-BR.md)

<a href="https://guilhermeeng99.github.io/breathbar/">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/hero-dark-en.png">
    <img src="docs/images/readme/hero-light-en.png" alt="The Breathbar panel open under the menu bar, showing Google Chrome using 6.1 GB of memory, next to the question: Is your Mac out of breath?" width="900">
  </picture>
</a>

<sub>The app's real panel, with made-up data.</sub>

</div>

Breathbar is a free, open-source macOS app for people who just want to know:

- **Why is my Mac slow right now?** And which app is to blame.
- **Am I about to run out of storage?** Before it happens, not after.

Activity Monitor can answer that, if you know how to read memory pressure graphs
and 400 cryptic process names. Breathbar reads them for you.

<a id="install"></a>
## Install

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
### After that, and other ways

- **First launch:** there is no Dock icon. Look for Breathbar in the menu bar.
- **Updates:** Breathbar downloads new versions by itself. When one is ready, click
  **Restart to update** at the bottom of the panel.
- **Something went wrong?** [What each message means](docs/install.md#install).
- **No script?** [Install by hand](docs/install.md#manual-install).
- **Careful?** [Verify your download](docs/install.md#verify).

## What you get

| Where | What it shows |
| --- | --- |
| **Menu bar** | A quiet icon while everything is fine. It changes shape and color only when your Mac is under strain or the disk is filling up. |
| **Hover** | The short answer: *"Under strain. Low memory: Google Chrome uses 6.1 GB. Disk: 38 GB free."* |
| **Click** | Memory, processor and storage, each with what uses the most. Helper processes are grouped under their app, and you can quit an app from there. |
| **Notifications** | Rare and useful: disk almost full, a critical slowdown that lasts, or an app burning CPU in the background. |

## Principles

1. **Answer first, data second.** The icon and its summary give the verdict; the numbers come after.
2. **Interpret, don't report.** "92% RAM used" is normal on a Mac; memory *pressure* is what matters.
3. **Apps, not processes.** 30 "Chrome Helper" processes are one app: Chrome.
4. **Honest actions only.** No fake "free up RAM" button. No automatic deletion.
5. **Quiet by default, readable always.** Big text, words and shapes (never color alone), English and Brazilian Portuguese.
6. **Private.** No telemetry, no accounts, no network calls except checking for updates.

## Known limitations

- **VoiceOver cannot open the panel from the menu bar icon.** The icon is
  announced (e.g. "Breathbar: Under strain — …"), but pressing it does nothing.
  Workaround: open Breathbar again from Finder or Spotlight, which shows the panel.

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

In the panel, open **Settings** and turn off **Open at login**, then quit Breathbar
and drag it from Applications to the Trash.
[Removing its settings and history too](docs/install.md#uninstall).

## License

[MIT](LICENSE) © 2026 [Guilherme Passos](https://www.linkedin.com/in/guigapassos/).
Breathbar is an independent project, not affiliated with Apple, OpenUsage or Pacebar.
