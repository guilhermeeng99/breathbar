# Breathbar documentation

Start here. Everything is written before it is built
([why](architecture/decisions/0010-spec-driven-development.md)).

## Using it
- [Installing on a Mac](install.md) — messages, manual install, updates, verify, uninstall
- [Installing a preview on Windows](install-windows.md) and [on Linux](install-linux.md) — public since 2026-12-26, unsigned, no automatic updates
- [Testing a preview on Windows or Linux](test-preview.md) — 12 steps for any friend, more for a careful tester
- [Website](https://guilhermeeng99.github.io/breathbar/) — source in `site/`

## Product — what and why
- [Vision](product/vision.md) — problem, audience, goals, non-goals, principles
- [Requirements](product/requirements.md) — numbered `FR-*` / `NFR-*`
- [Health model](product/health-model.md) — signals, thresholds, hysteresis, notifications
- [UX spec](product/ux-spec.md) — menu bar, tooltip, panel, settings, writing style, a11y, i18n

## Architecture — how
- [Overview](architecture/overview.md) — stack, layout, data flow, sampling, IPC
- [Metrics collection](architecture/metrics-collection.md) — where every number comes from
- [Storage scanning](architecture/storage-scanning.md) — M5 design constraints
- [Decisions (ADRs)](architecture/decisions/README.md)

## Planning and process
- [Roadmap](roadmap.md) — milestones M0–M7, exit criteria, open questions
- [Spec-driven development](process/spec-driven-development.md) — how we work
- [Code signing](process/code-signing.md) — the self-signed identity: create, back up, restore, CI, rotate
- [Releasing](process/releasing.md) — bump, tag, draft check, publish; the updater key; dry runs; install-guide items (SPEC-0023); previews for Windows and Linux
- [Requirements sweep v1.0](process/requirements-sweep-v1.0.md) — every P0/P1 requirement mapped to its specs and ACs (O-7, M6 exit 4)
- [Specs](specs/README.md) — one per unit of work
- [Devlog](devlog/README.md) — steps, problems and solutions
- [Owner checklist](owner-checklist.md) — checks and decisions waiting for the owner
- [Research](research/README.md) — background notes

## Glossary

| Term | Meaning |
| --- | --- |
| Verdict | Overall health level: OK / Under strain (*Pesado*) / Critical (*Crítico*) |
| Reason | A plain-language explanation attached to a verdict, often naming an app |
| Memory pressure | Kernel's measure of how hard it is to find free memory (normal/warn/critical) |
| Swap | Disk space used as extra memory when RAM runs out — slow |
| Footprint | Memory attributed to a process the way Activity Monitor counts it (`phys_footprint`) |
| Available (disk) | Free space as Finder shows it, including purgeable space |
| Purgeable | Space macOS can free on its own (caches, local snapshots, evictable iCloud files) |
| Responsible process | The app a helper process works for (e.g. Chrome for "Chrome Helper") |
| TCC | macOS privacy permission system (Full Disk Access, Downloads, …) |
