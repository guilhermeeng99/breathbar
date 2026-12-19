# Contributing to Breathbar

Thanks for your interest! Breathbar is in its planning phase; code contributions
open once milestone M0 (foundation) lands. Ideas, feedback and doc fixes are welcome
now.

## How we work

Breathbar follows [spec-driven development](docs/process/spec-driven-development.md):

1. Pick an item from the [roadmap](docs/roadmap.md) or open an issue.
2. Write or update a spec in `docs/specs/` (template provided) and get it approved.
3. Implement on a branch named `spec/NNNN-short-name`.
4. Verify every acceptance criterion; update the spec, roadmap, devlog and changelog.
5. Open a PR using the template.

Small fixes (typos, dependency bumps, CI) don't need a spec.

## Guidelines

- One concern per PR. No feature creep — read the [non-goals](docs/product/vision.md#non-goals).
- No new dependency without justification.
- Visual changes need before/after screenshots (light and dark).
- Every user-facing string in both `pt-BR` and `en`.
- Run the checks before pushing (see [AGENTS.md](AGENTS.md#commands-once-m0-lands)).
- Be kind — see the [Code of Conduct](CODE_OF_CONDUCT.md).
