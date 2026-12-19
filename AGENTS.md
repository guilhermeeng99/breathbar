# AGENTS.md

Guidance for AI coding agents (and humans) working on Breathbar.

## Read first
1. [`docs/process/spec-driven-development.md`](docs/process/spec-driven-development.md)
2. [`docs/roadmap.md`](docs/roadmap.md) — find the current milestone and spec
3. The spec you are implementing in `docs/specs/`, plus the product/architecture
   docs and ADRs it links

## Rules
- **No feature code without an approved spec.** If none exists, write one from
  [`docs/specs/_template.md`](docs/specs/_template.md) and stop for review.
- **Keep docs in sync** in the same change: spec status, acceptance criteria,
  implementation log, roadmap checkboxes, devlog entry, `CHANGELOG.md`.
- **Document problems**: anything non-obvious goes into `docs/devlog/` as
  symptom → cause → solution.
- Reference requirements by ID (`FR-14`, `NFR-3`) in specs, commits and tests.
- Thresholds live only in `health::thresholds` and must match
  [`docs/product/health-model.md`](docs/product/health-model.md).
- Keep files under ~400 lines; split when bigger. Don't over-engineer.
- Every bug fix gets a regression test.
- Errors: explicit `Result` types for expected failures; fail loudly on unexpected
  ones. No silent fallbacks (except documented graceful degradation, e.g. private
  API via `dlsym`).
- Never delete user data or kill processes without explicit confirmation flows.
- No telemetry, no new network calls ([ADR-0005](docs/architecture/decisions/0005-no-telemetry.md)).
- No new dependency without a one-line justification in the PR.
- Language: code, comments, commits and docs in English; user-facing strings in
  `locales/pt-BR.json` **and** `locales/en.json`.

## Tech notes
- Stack: Tauri 2, Rust (edition 2024, `objc2`), React 19, TypeScript strict,
  Tailwind 4, Zustand 5, Bun, Vite, Vitest.
- Rust owns sampling, health engine, tray and notifications; the WebView only
  renders while visible ([ADR-0003](docs/architecture/decisions/0003-rust-owns-sampling.md)).
- IPC arguments from JS are **camelCase**; Rust DTOs use
  `#[serde(rename_all = "camelCase")]`.
- AppKit calls must run on the main thread (`run_on_main_thread`).

## Commands (once M0 lands)
```bash
bun install
bun tauri dev
bun run typecheck     # tsc --noEmit
bun run test          # vitest
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
```
