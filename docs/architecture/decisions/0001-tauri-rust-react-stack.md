# ADR-0001: Tauri 2 + Rust core + React UI, following Pacebar

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

We need a menu bar app with a polished popover panel, native macOS API access
(sysctl, mach, AppKit) and a small footprint. The project owner likes the choices
made by [Pacebar](https://github.com/ThizeTools/pacebar) (a fork of OpenUsage), which
solves the same shell problem: tray icon + non-activating panel + settings window.

## Decision

Use the Pacebar stack: **Tauri 2** with a **Rust** backend (native APIs through
`objc2`, no Swift), **React 19 + TypeScript + Tailwind CSS 4 + Zustand 5** for the UI,
**Bun + Vite + Vitest** for tooling, and `tauri-nspanel` for the panel window.
Reuse (MIT, with attribution) Pacebar's panel positioning, activation-policy
switching and settings-store patterns. Do **not** reuse its name, icons,
identifiers, analytics or keep-alive hacks (see ADR-0003, ADR-0005).

## Consequences

- Fast UI iteration with web tech; a WebView costs tens of MB, which we must keep
  honest about (NFR-1) and minimise while hidden.
- Rust gives safe access to low-level metrics and easy unit testing of the health
  engine.
- `tauri-nspanel` is a git dependency: pin a `rev` and watch compatibility with new
  Tauri / `tray-icon` versions.
  *Note 2026-12-20:* it is now published on crates.io (2.1.1), so SPEC-0001 uses
  the crates.io release and no git pin is needed. The decision is unchanged.

## Alternatives considered

- **Swift + SwiftUI (`MenuBarExtra`)**: most native and lightest, but diverges from
  the stack the owner chose and loses the Pacebar head start.
- **Electron**: far heavier — unacceptable for a tool that judges others' weight.
