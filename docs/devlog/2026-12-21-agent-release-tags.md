# 2026-12-21 — The agent pushes release tags

**Context:** the owner asked the agent to tag `v1.0.0-rc.1` and to always do
it from now on. Until now AGENTS.md, the runbook and SPEC-0021 §3.2 said only
the owner pushes `v*` tags.

## Steps
1. `v1.0.0-rc.1` was tagged by the agent after the bump PR (#55): the
   `release.sh --tag` preflight ran with `BREATHBAR_RELEASE_DRY_RUN=1` and
   passed, then the agent created the annotated tag and pushed it with the
   owner's personal (admin) account, without switching the active `gh`
   account (it is a work account with no access to this repository).
2. The rule changed in AGENTS.md, `docs/process/releasing.md` (§2 now shows
   the owner's and the agent's commands) and SPEC-0021 §3.2/§3.4/§9.
3. `scripts/release.sh --tag` gains `BREATHBAR_RELEASE_CONFIRM=vX.Y.Z`: with no
   terminal to answer `Push tag vX.Y.Z? [y/N]`, naming the exact tag is the
   "y"; another value stops it. Next time the agent runs the script itself
   instead of repeating its last two commands by hand.

## Unchanged
- Publishing or editing a release, and every secret, stay the owner's.
- Nothing is published before v1.0.0; a tag only makes a draft.
