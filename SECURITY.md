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
- Previews for Windows and Linux are **not signed** and do not update themselves. They
  come only from the pre-releases of this repository. Check the SHA-256 of the file before
  you open it ([Windows](docs/install-windows.md), [Linux](docs/install-linux.md)); we never
  ask you to turn off a protection of your system.

## Supported versions

Only the latest release receives fixes. A preview is fixed by the next preview.
