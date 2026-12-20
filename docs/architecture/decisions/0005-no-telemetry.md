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

## Note (2026-12-20, SPEC-0022)

Appended after the decision; the decision is unchanged. The updater's only
requests are a `GET` of
`https://github.com/guilhermeeng99/breathbar/releases/latest/download/latest.json`
and of the asset it names (`github.com`, which redirects to GitHub's release-asset host). They
carry the plugin's fixed `User-Agent` and `Accept` header only: no cookies, no
identifiers, no version in the URL. GitHub sees the IP address, as with any
download. The request is made by Rust, so the WebView CSP has no remote origin
(`connect-src ipc: http://ipc.localhost`). Automatic checks (once a day, 60 s
after launch, or on opening the panel when stale) can be turned off in
Settings › Atualizações; debug builds never reach GitHub.
