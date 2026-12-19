# ADR-0009: Launch at login via `SMAppService`

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

`tauri-plugin-autostart` on macOS writes a LaunchAgent plist with an absolute path
(breaks if the app is moved, shows as a generic "Background item") or uses
AppleScript.

## Decision

Use `SMAppService.mainAppService().register()/unregister()/status()` through
`objc2-service-management` (macOS 13+). It appears under the app's own name in
System Settings › General › Login Items.

## Consequences

A few lines of Rust instead of a plugin. Requires a bundled `.app`, so test it
with `bun tauri build`, not `tauri dev`. Releases are self-signed, not notarized
([ADR-0011](0011-free-distribution-self-signed.md)); SPEC-0016 must confirm
`SMAppService` works with that signature, and fall back to a LaunchAgent plist if
it does not.
