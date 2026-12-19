# ADR-0005: No telemetry, no analytics, no local server

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

Pacebar ships Aptabase analytics and a local HTTP API on `127.0.0.1` with
`Access-Control-Allow-Origin: *`. Breathbar sees the list of running apps and
folder sizes — sensitive data. Trust is a core goal (G4).

## Decision

No telemetry or analytics of any kind, no local HTTP server, strict CSP. The only
network call is the updater checking GitHub Releases.

## Consequences

We learn about usage only from GitHub issues and discussions. That is acceptable.

## Alternatives considered

- Opt-in anonymous analytics — possible future ADR if there is a clear need.
