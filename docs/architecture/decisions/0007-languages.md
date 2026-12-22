# ADR-0007: Docs and code in English; app in pt-BR first + English

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

The project owner and first users speak Brazilian Portuguese; the project is open
source and should be approachable to contributors worldwide.

## Decision

- Code, comments, commit messages, issues and docs: **English**.
  ~~`README.pt-BR.md` mirrors the README for Portuguese readers.~~ Amended
  2026-12-22 (owner decision, SPEC-0028): public material (README, install guide,
  website, release notes) is English only.
- The app UI ships **pt-BR first and English** from day one, using one JSON catalog
  per locale in `locales/`, loaded by both Rust and React.

## Consequences

Every user-facing string needs both translations (CI-checked, NFR-6).
