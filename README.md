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
> **Status: early development (M0).** There is no app to download yet. The
> current app icon is a placeholder until a real one is designed. The project is being
> built in the open following a [spec-driven process](docs/process/spec-driven-development.md).
> See the [roadmap](docs/roadmap.md) for what comes next. The first public
> release will be **v1.0.0**, when the whole roadmap is done.
>
> Breathbar will always be free. Releases will be published on GitHub Releases,
> signed with the project's own certificate but **not notarized by Apple**, so the
> first launch needs one extra step (System Settings › Privacy & Security ›
> **Open Anyway**, or a one-line terminal install). See
> [ADR-0011](docs/architecture/decisions/0011-free-distribution-self-signed.md).

## What it will look like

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
