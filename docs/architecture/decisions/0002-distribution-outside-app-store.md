# ADR-0002: Distribute outside the Mac App Store — no sandbox, Developer ID, notarized

- **Status:** Accepted; signing and notarization superseded by [ADR-0011](0011-free-distribution-self-signed.md)
- **Date:** 2026-12-19

## Context

Breathbar must inspect other processes (`proc_pid_rusage`), group them with the
private `responsibility_get_pid_responsible_for_pid` symbol, quit other apps, and
size folders outside its container. The App Sandbox blocks or cripples all of
these, and the Mac App Store rejects private symbols.

Gatekeeper on macOS 15+ removed the Control-click › Open bypass for unsigned apps,
Homebrew 5 requires casks to be signed and notarized, and TCC grants (Full Disk
Access) of ad-hoc signed apps are lost on every update.

## Decision

Ship **outside the Mac App Store**, **not sandboxed**, with **hardened runtime**,
signed with a **Developer ID** certificate and **notarized**. Distribute a DMG via
GitHub Releases with Tauri's updater (`latest.json`, minisign) and, later, a
Homebrew cask.

## Consequences

- Requires an Apple Developer Program membership (US$ 99/year) before the first
  public release (M6). Until then, builds are for development only (ad-hoc signed).
- CI release job needs secrets: `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`,
  `APPLE_SIGNING_IDENTITY`, and an App Store Connect API key trio
  (`APPLE_API_KEY`, `APPLE_API_ISSUER`, `APPLE_API_KEY_PATH`), plus
  `TAURI_SIGNING_PRIVATE_KEY` for updates.
- Private API use is acceptable but must degrade gracefully (`dlsym` + fallbacks).

## Alternatives considered

- **Mac App Store**: impossible with the needed APIs.
- **Unsigned / ad-hoc releases** (as Pacebar does today): too hard to open for
  non-expert users on macOS 15+, and FDA is lost on each update.
