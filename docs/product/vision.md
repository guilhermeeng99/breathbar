# Product vision

## The problem

Two things keep catching people by surprise, on a Mac and on any other computer:

1. **The computer gets slow and laggy** and there is no obvious reason. Usually one app
   is eating memory, something is burning CPU in the background, or the computer is hot
   and throttling itself.
2. **The disk fills up** and the user only notices when something breaks: an update
   refuses to install, apps crash, the computer becomes unusable.

The system has the data to explain both, but it hides it. On a Mac, where Breathbar began
(Task Manager and the system monitors of Linux are much the same):

- **Activity Monitor** shows 5 tabs × 10+ columns × 400+ processes, with no verdict.
  The single most useful signal (memory pressure) is a small graph at the bottom
  of one tab. It shows "Memory Used" against a full bar, which makes people think
  RAM is always the problem. Helper processes are not grouped under their app.
- **System Settings › Storage** is slow, buried and unhelpful about *what* grew.
- Third-party monitors (Stats, iStat Menus, MenuMeters) are built for enthusiasts:
  many tiny widgets, charts and units, but still no answer to *"why is it slow?"*.
- "Cleaner" apps answer with fake fixes ("Free up RAM") and alarming notifications.

## Who it is for

**Primary persona — "the busy user".** Uses a computer all day for work (browser with many
tabs, Slack, Zoom, maybe Docker or Xcode). Not a systems expert. Wants to glance,
understand in two seconds and act, or be warned *before* trouble.

**Secondary persona — "the curious developer".** Knows what swap is. Wants the same
quick answer, plus the option to expand into details (helper processes, technical
numbers) without opening Activity Monitor.

## What Breathbar is

A small, native-feeling app that lives in the menu bar of a Mac, or near the clock on Windows
and Linux, and:

- **Watches** memory pressure, CPU, temperature/throttling and free storage, cheaply.
- **Decides** a single health verdict — *All good*, *Under strain* (*Pesado*) or
  *Critical* (*Crítico*) — with up to three plain-language reasons.
- **Points** at the culprit apps (grouped per app, with their icons) and at what
  is using the disk.
- **Warns** ahead of time: disk running out, with a forecast ("at this pace, full in
  ~6 days"), and slowdowns that persist.
- **Offers honest actions**: quit an app, show a folder, open the right page of the
  system's settings.

## Goals

| # | Goal | How we will know |
| --- | --- | --- |
| G1 | Understand the computer's state in under 2 seconds | The menu bar icon and the hover tooltip are readable without prior knowledge |
| G2 | Name the culprit when the computer is slow | When the verdict is not OK, at least one reason names an app or a concrete cause |
| G3 | Never be surprised by a full disk | Warning when available space drops below 25 GB, plus a forecast before it reaches 10 GB (on Linux 10 GB and 3 GB) |
| G4 | Be trustworthy | No fake actions, no telemetry, numbers match what the system itself shows |
| G5 | Be light | Breathbar itself uses < 1% CPU on average and < 150 MB memory (including its WebView) |
| G6 | Be accessible and bilingual | VoiceOver-labelled, WCAG AA contrast, adjustable text size, pt-BR and English |

## Non-goals

- **Not a cleaner.** No "free RAM", no "optimize", no automatic deletion. Cleanup
  actions, if ever added, always move to Trash and always ask first.
- **Not an enthusiast dashboard.** No per-core graphs, fan speeds, temperatures in
  °C, network throughput or 30-day histories in v1.
- **macOS first.** Windows and Linux have had a preview since M7
  ([ADR-0012](../architecture/decisions/0012-windows-and-linux.md)), but they never
  change how Breathbar works on a Mac.
- **Not in the Mac App Store.** The sandbox blocks the APIs we need
  (see [ADR-0002](../architecture/decisions/0002-distribution-outside-app-store.md)).
- **No accounts, no cloud, no telemetry.**

## Principles

1. **Answer first, data second.** The icon and its tooltip give the verdict. Numbers
   support it.
2. **Interpret, don't report.** Use memory *pressure*, swap growth, sustained CPU,
   thermal state and free disk — never "RAM % used" as a problem signal.
3. **Apps, not processes.** Group helpers under the app responsible for them.
   Translate system daemons into friendly explanations.
4. **Human units.** Disk in decimal GB (like Finder), memory in Activity Monitor
   units (binary, shown as GB), CPU as 0–100% *of the whole computer*, plus a word
   (Low / Medium / High).
5. **Honest actions only.**
6. **Quiet by default.** Monochrome icon when OK. Rare, hysteretic, actionable
   notifications.
7. **Never color alone.** Every state has a word and a shape.
8. **pt-BR and English from day one**, big readable text, adjustable size.
9. **Cheap to run.** A monitor must not become the thing slowing the computer down.

## Name

*Breathbar*: a **bar** (menu bar) that tells you whether your computer can still
**breathe**. In Portuguese: *"o computador está sem fôlego?"*.
