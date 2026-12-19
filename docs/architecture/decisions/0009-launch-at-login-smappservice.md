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

A few lines of Rust instead of a plugin. Requires a bundled `.app` (an ad-hoc
signature is enough for development), so test it with `bun tauri build`, not
`tauri dev`.
