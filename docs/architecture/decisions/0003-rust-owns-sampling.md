# ADR-0003: Rust owns sampling and the menu bar; the WebView sleeps when hidden

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

Pacebar polls from JavaScript, so it disables App Nap (`NSProcessInfo
beginActivityWithOptions`), WebKit inactive scheduling, and Tauri
`backgroundThrottling`. For a health monitor that would be self-defeating: the
monitor itself would show up as a background energy consumer.

## Decision

- All sampling, the health engine, tray icon/title/tooltip updates and
  notifications run in **Rust**, on a dedicated thread at `QOS_CLASS_UTILITY`.
- The WebView renders only the panel and settings. Rust emits `health:update`
  events **only while the panel is visible**; the UI fetches a snapshot on open.
- We do **not** copy Pacebar's `app_nap.rs`, `webkit_config.rs` or
  `backgroundThrottling: "disabled"`.

## Consequences

- Menu bar stays live with the WebView idle; low energy impact (NFR-1, NFR-2).
- Strings for the tray and notifications must be available in Rust → shared i18n
  catalog (ADR-0007).
- If hidden-WebView memory proves too high, we may destroy and recreate the panel
  WebView on demand (measure first).

## Alternatives considered

- **JS polling like Pacebar**: simpler UI code, worse energy and credibility.
