# Security policy

Breathbar reads system information (running apps, memory, folder sizes) and can
quit apps on request, so security reports are taken seriously.

## Reporting a vulnerability

Please **do not open a public issue**. Use GitHub's
[private vulnerability reporting](https://github.com/guilhermeeng99/breathbar/security/advisories/new).
You will get an acknowledgement within 7 days.

## Scope and design commitments

- No telemetry and no network calls other than the updater
  ([ADR-0005](docs/architecture/decisions/0005-no-telemetry.md)).
- No local servers or open ports.
- Nothing is deleted or quit without explicit user confirmation.
- Releases are signed with the project's self-signed certificate and published
  with SHA-256 checksums. They are **not notarized** by Apple
  ([ADR-0011](docs/architecture/decisions/0011-free-distribution-self-signed.md)).
  Updates are verified with the updater's minisign key.

## Supported versions

Only the latest release receives fixes.
