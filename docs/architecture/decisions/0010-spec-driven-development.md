# ADR-0010: Spec-driven development

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

The owner wants every step documented — what was built, why, the problems found
and how they were solved — so the project stays organized and easy to resume,
including by AI coding agents.

## Decision

No feature code without an approved spec in `docs/specs/`. Each spec links its
requirements, defines acceptance criteria and test plan, and is closed with an
implementation log. Problems and solutions go to the devlog. Process:
[spec-driven development](../../process/spec-driven-development.md).

## Consequences

Slower start, much better traceability. Small fixes (typos, dependency bumps) are
exempt and go straight to a PR.
