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
- Release tags are the agent's job (owner decision, 2026-12-21): after the
  version-bump PR is merged, the agent runs `scripts/release.sh --tag X.Y.Z`
  with the owner's admin account and `BREATHBAR_RELEASE_CONFIRM=vX.Y.Z`. Agents
  still never publish or edit a GitHub release, and never upload or read a
  secret ([SPEC-0021](docs/specs/SPEC-0021-release-workflow.md) §3.2,
  [releasing](docs/process/releasing.md)).
- No telemetry, no new network calls ([ADR-0005](docs/architecture/decisions/0005-no-telemetry.md)).
- No new dependency without a one-line justification in the PR.
- Language: code, comments, commits and docs in English; user-facing strings in
  `locales/pt-BR.json` **and** `locales/en.json`. Public material (README, install
  guide, website, release notes) is **English only** (owner decision, 2026-12-22).

## Tech notes
- Stack: Tauri 2, Rust (edition 2024, `objc2`), React 19, TypeScript strict,
  Tailwind 4, Zustand 5, Bun, Vite, Vitest.
- Rust owns sampling, health engine, tray and notifications; the WebView only
  renders while visible ([ADR-0003](docs/architecture/decisions/0003-rust-owns-sampling.md)).
- IPC arguments from JS are **camelCase**; Rust DTOs use
  `#[serde(rename_all = "camelCase")]`.
- AppKit calls must run on the main thread (`run_on_main_thread`).

## Commands

Requirements: Bun (version in `package.json` → `packageManager`), Node 24+
(`.node-version`; Vitest runs on Node), Rust from `rust-toolchain.toml` (rustup
installs it), Xcode command line tools.

```bash
bun install            # first time; CI uses: bun install --frozen-lockfile
bun run site:dev       # the website, http://localhost:1430/breathbar/ (SPEC-0028)
bun tauri dev          # run the app (no CSP in dev; check CSP on `bun tauri build --debug`)
scripts/sign-local.sh  # build signed with the project identity (needs it in your keychain; docs/process/code-signing.md)
scripts/release/dry-run-local.sh  # whole release path, no secret, output in a temp dir (docs/process/releasing.md)
scripts/release.sh X.Y.Z          # version bump on a branch; after its merge, `--tag X.Y.Z` (SPEC-0021 §3.2)
```

The same checks CI runs (`.github/workflows/ci.yml`), job by job, in order:

```bash
# Frontend
scripts/check-no-private-keys.sh       # no private key or keychain tracked (SPEC-0024)
scripts/release/check-version-sync.sh  # package.json, tauri.conf.json, Cargo.toml, Cargo.lock agree (SPEC-0021)
bash scripts/check-readme.sh          # README and docs/install.md (SPEC-0023, SPEC-0028)
bash scripts/check-install-script.sh  # install.sh rules (SPEC-0023)
bun install --frozen-lockfile
bun run typecheck
bun run test
bun run build
bun run site:build                    # website (SPEC-0028); .github/workflows/site.yml publishes it

# Rust (from the repo root)
mkdir -p dist
cd src-tauri
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cd ..
bash scripts/test-install.sh          # install.sh on fake file:// releases (SPEC-0023)

# App build
bun tauri build --debug --no-bundle -- --locked

# Windows and Linux (they report, they do not block a merge; their tests and builds run only in CI)
scripts/check-other-systems.sh        # clippy for both systems, from a Mac (SPEC-0030)
bash scripts/test-preview.sh          # the preview scripts, with a fake gh and curl (SPEC-0035)
```

## Branches and pull requests

`main` is protected by a ruleset (`.github/rulesets/main.json`): every change,
docs included, goes through a branch and a pull request, is squash-merged, and
needs the **Frontend**, **Rust** and **App build** checks to pass. Nobody pushes
to `main` directly, AI agents included.
