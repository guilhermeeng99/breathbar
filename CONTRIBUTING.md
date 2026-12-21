# Contributing to Breathbar

Thanks for your interest! Breathbar is feature-complete for v1.0 and is going
through its final checks before the first public release.
Ideas, feedback, doc fixes and small code fixes are welcome; larger changes start
with a spec (below).

## How we work

Breathbar follows [spec-driven development](docs/process/spec-driven-development.md):

1. Pick an item from the [roadmap](docs/roadmap.md) or open an issue.
2. Write or update a spec in `docs/specs/` (template provided) and get it approved.
3. Implement on a branch named `spec/NNNN-short-name`.
4. Verify every acceptance criterion; update the spec, roadmap, devlog and changelog.
5. Open a PR using the template. CI must pass (**Frontend**, **Rust**, **App
   build**); PRs are squash-merged. `main` cannot be pushed to directly.

Small fixes (typos, dependency bumps, CI) don't need a spec.

## Guidelines

- One concern per PR. No feature creep — read the [non-goals](docs/product/vision.md#non-goals).
- No new dependency without justification.
- Visual changes need before/after screenshots (light and dark).
- Every user-facing string in both `pt-BR` and `en`.
- Run the same checks as CI before pushing. They are listed job by job in
  [AGENTS.md](AGENTS.md#commands).
- Be kind — see the [Code of Conduct](CODE_OF_CONDUCT.md).
