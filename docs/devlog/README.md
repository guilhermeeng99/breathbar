# Devlog

A dated, append-only log of what happened: steps taken, problems hit and how they
were solved. Newest first. One file per entry: `YYYY-MM-DD-short-title.md`.

Entry template:

```markdown
# YYYY-MM-DD — Title

**Context:** what we were doing (spec/milestone).

## Steps
1. …

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |

## Next
- …
```

| Date | Entry |
| --- | --- |
| 2026-12-28 | [SPEC-0037: the website opens with a story](2026-12-28-spec-0037-website-story.md) |
| 2026-12-27 | [Release 1.0.2](2026-12-27-release-1.0.2.md) |
| 2026-12-26 | [One macOS job in CI](2026-12-26-one-mac-job.md) |
| 2026-12-26 | [SPEC-0036: the three systems in public](2026-12-26-spec-0036-three-systems.md) |
| 2026-12-25 | [Quit for programs that live in a bundle but are not apps](2026-12-25-quit-rows-with-no-app.md) |
| 2026-12-25 | [Windows and Linux: notifications, login and packages](2026-12-25-windows-linux-packages.md) |
| 2026-12-25 | [Windows and Linux: storage scan and system links](2026-12-25-windows-linux-storage.md) |
| 2026-12-25 | [Windows and Linux: the icon and the panel](2026-12-25-windows-linux-panel.md) |
| 2026-12-25 | [Windows and Linux: programs and their rows](2026-12-25-windows-linux-processes.md) |
| 2026-12-25 | [Windows and Linux: metrics and levels](2026-12-25-windows-linux-metrics.md) |
| 2026-12-25 | [Windows and Linux: the foundation](2026-12-25-windows-linux-foundation.md) |
| 2026-12-25 | [Windows and Linux: the specs](2026-12-25-windows-linux-specs.md) |
| 2026-12-25 | [SPEC-0029: memory level and visible reason](2026-12-25-spec-0029-memory-level.md) |
| 2026-12-24 | [Post-release bug fixes](2026-12-24-post-release-bug-fixes.md) |
| 2026-12-24 | [Post-release audit: docs and records](2026-12-24-post-release-audit.md) |
| 2026-12-22 | [SPEC-0028: website and short README](2026-12-22-spec-0028-website.md) |
| 2026-12-22 | [SPEC-0027: app icon](2026-12-22-spec-0027-app-icon.md) |
| 2026-12-21 | [SPEC-0026: remove the first-launch onboarding](2026-12-21-spec-0026-remove-onboarding.md) |
| 2026-12-21 | [The agent pushes release tags](2026-12-21-agent-release-tags.md) |
| 2026-12-21 | [SPEC-0025: visual refresh](2026-12-21-spec-0025-visual-refresh.md) |
| 2026-12-21 | [Docs refresh after M6 and the owner checks](2026-12-21-docs-refresh.md) |
| 2026-12-21 | [SPEC-0011 agent checks (AC-13, AC-15) and SPEC-0003 AC-10 re-check](2026-12-21-spec-0011-agent-checks.md) |
| 2026-12-21 | [O-7 adjustments: owner decisions, after-publishing rule](2026-12-21-o7-adjustments.md) |
| 2026-12-20 | [Updater e2e passes on the owner's Mac (SPEC-0022 AC-12/13/15)](2026-12-20-updater-e2e-owner-mac.md) |
| 2026-12-20 | [v1.0 requirements sweep (O-7)](2026-12-20-requirements-sweep.md) |
| 2026-12-20 | [macOS 27 trashes the browser download; the installer leads](2026-12-20-gatekeeper-macos27.md) |
| 2026-12-20 | [First rc tag: v0.1.0-rc.1 draft release](2026-12-20-rc1-rehearsal.md) |
| 2026-12-20 | [Owner's Mac check of the signed release build](2026-12-20-owner-mac-check.md) |
| 2026-12-20 | [Updater key created, pubkey committed](2026-12-20-updater-key.md) |
| 2026-12-20 | [Signing identity created, certificate committed](2026-12-20-signing-identity.md) |
| 2026-12-20 | [M6 wrap-up: feature-complete for v1.0](2026-12-20-m6-wrap-up.md) |
| 2026-12-20 | [SPEC-0022: in-app updater](2026-12-20-spec-0022.md) |
| 2026-12-20 | [SPEC-0020: storage section v2](2026-12-20-spec-0020.md) |
| 2026-12-20 | [SPEC-0023: install guide, install script, release checklist](2026-12-20-spec-0023.md) |
| 2026-12-20 | [SPEC-0021: release workflow (agent part)](2026-12-20-spec-0021.md) |
| 2026-12-20 | [SPEC-0016: launch at login and onboarding](2026-12-20-spec-0016.md) |
| 2026-12-20 | [SPEC-0015: notifications](2026-12-20-spec-0015.md) |
| 2026-12-20 | [SPEC-0019: Full Disk Access flow](2026-12-20-spec-0019.md) |
| 2026-12-20 | [SPEC-0017: display modes C and D](2026-12-20-spec-0017.md) |
| 2026-12-20 | [SPEC-0014: quit and force quit](2026-12-20-spec-0014.md) |
| 2026-12-20 | [SPEC-0018: category scanner](2026-12-20-spec-0018.md) |
| 2026-12-20 | [SPEC-0013: settings window v1](2026-12-20-spec-0013.md) |
| 2026-12-20 | [SPEC-0012: storage summary](2026-12-20-spec-0012.md) |
| 2026-12-20 | [SPEC-0011: top apps](2026-12-20-spec-0011.md) |
| 2026-12-20 | [SPEC-0010: verdict card and reasons](2026-12-20-spec-0010.md) |
| 2026-12-20 | [SPEC-0009: panel shell and design tokens](2026-12-20-spec-0009.md) |
| 2026-12-20 | [SPEC-0024: self-signed signing identity tooling](2026-12-20-spec-0024.md) |
| 2026-12-20 | [SPEC-0007 + SPEC-0008: health engine and disk forecast](2026-12-20-spec-0007-0008.md) |
| 2026-12-20 | [M5 and M6 specs (autonomous mode)](2026-12-20-m5-m6-specs.md) |
| 2026-12-20 | [M4 specs (autonomous mode)](2026-12-20-m4-specs.md) |
| 2026-12-20 | [SPEC-0006: tray rendering and shared i18n](2026-12-20-spec-0006-tray.md) |
| 2026-12-20 | [M3 specs (autonomous mode)](2026-12-20-m3-specs.md) |
| 2026-12-20 | [SPEC-0005: process snapshot](2026-12-20-spec-0005-processes.md) |
| 2026-12-20 | [M2 specs (autonomous mode)](2026-12-20-m2-specs.md) |
| 2026-12-20 | [SPEC-0004: sampler and collectors](2026-12-20-spec-0004-sampler.md) |
| 2026-12-20 | [M1 specs (autonomous mode)](2026-12-20-m1-specs.md) |
| 2026-12-20 | [SPEC-0002: menu bar item and panel](2026-12-20-spec-0002-menu-bar-panel.md) |
| 2026-12-20 | [SPEC-0003: CI, Dependabot and branch rules](2026-12-20-spec-0003-ci.md) |
| 2026-12-20 | [SPEC-0001: project scaffold](2026-12-20-spec-0001-scaffold.md) |
| 2026-12-20 | [M0 specs written and reviewed](2026-12-20-m0-specs.md) |
| 2026-12-19 | [Release policy and free distribution](2026-12-19-release-policy-and-free-distribution.md) |
| 2026-12-19 | [Project kickoff](2026-12-19-project-kickoff.md) |
