# Architecture Decision Records

Short records of decisions that shape the project, so nobody has to rediscover
*why*. Format: [template](template.md). Status: `Proposed` → `Accepted` →
(`Superseded by ADR-XXXX`). Never edit an accepted ADR's decision; write a new one.

| # | Decision | Status |
| --- | --- | --- |
| [0001](0001-tauri-rust-react-stack.md) | Tauri 2 + Rust core + React UI, following Pacebar | Accepted |
| [0002](0002-distribution-outside-app-store.md) | Distribute outside the Mac App Store, no sandbox (signing part superseded by 0011) | Partly superseded |
| [0003](0003-rust-owns-sampling.md) | Rust owns sampling and the menu bar; the WebView sleeps when hidden | Accepted |
| [0004](0004-memory-pressure-and-footprint.md) | Memory pressure for health, `phys_footprint` for per-app memory | Accepted |
| [0005](0005-no-telemetry.md) | No telemetry, no analytics, no local server | Accepted |
| [0006](0006-storage-thresholds.md) | Storage thresholds on Finder's "available", absolute GB | Accepted |
| [0007](0007-languages.md) | Docs and code in English; app in pt-BR first + English | Accepted |
| [0008](0008-platform-target.md) | macOS 14+, Apple Silicon only | Accepted |
| [0009](0009-launch-at-login-smappservice.md) | Launch at login via `SMAppService` instead of the autostart plugin | Accepted |
| [0010](0010-spec-driven-development.md) | Spec-driven development | Accepted |
| [0011](0011-free-distribution-self-signed.md) | Free distribution: self-signed certificate, not notarized, GitHub Releases | Accepted |
| [0012](0012-windows-and-linux.md) | Windows and Linux from the same repository, without touching macOS (extends 0008) | Accepted |
