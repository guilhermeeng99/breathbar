# 2026-12-21 — O-7 adjustments: owner decisions, after-publishing rule

**Context:** O-7 (M6 exit criterion 4) and the owner's decisions of
2026-12-21 on the four questions of the
[requirements sweep](../process/requirements-sweep-v1.0.md). PR #51. Follows
[v1.0 requirements sweep](2026-12-20-requirements-sweep.md), whose counts this
entry corrects. Written during the docs refresh.

## Steps
1. O-7 rule: only **pre-publish** ACs block O-7. ACs that can only pass after
   a public release (SPEC-0021 AC-13, SPEC-0022 AC-16, SPEC-0023 AC-11/12/13
   and AC-15's owner part) are marked "after publishing" (⏭) in §4/§7 and
   tracked under O-3/O-4/O-9/O-8/O-5b.
2. SPEC-0021 AC-12 reworded from "installs with Open Anyway" to the terminal
   installer and passed on the `v0.1.0-rc.1` draft (onboarding shown, log
   normal).
3. Agent checks closed: SPEC-0005 and SPEC-0012 re-runs, SPEC-0009 AC-20
   (agent half) and AC-21, SPEC-0011 AC-18 and AC-19; the rest handed to the
   owner.
4. SPEC-0001 and SPEC-0003 reopened (Done → In progress); every status
   header and the [spec index](../specs/README.md) aligned.

## Result
- 45 P0/P1 rows: Covered 1 (FR-43), Covered with owner checks pending 43 (4
  with an open agent check), Covered after publishing only 1 (FR-65), Gap 0.

## Problems and solutions

| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| SPEC-0001 and SPEC-0003 said Done with open boxes | AC-6/AC-7 moved to the Web Inspector owner item; AC-10 waits for Dependabot's first PR | Reopened; NFR-8 moved from Covered to owner checks pending |
| SPEC-0021 AC-12's "Open Anyway" wording could not pass on macOS 27 | macOS 27 trashes a quarantined, un-notarized download with no Open Anyway ([gatekeeper entry](2026-12-20-gatekeeper-macos27.md)) | Reworded to the terminal installer; passed |
| O-7 asked for Done specs, which the release specs cannot be before publishing | The sequence puts O-7 before O-3 | The pre-publish rule above |

## Next
- Owner: the "Owner checks that block O-7" list in the sweep, then sign O-7
  off.
- Agent: the SPEC-0011 checks of decision 3 (done next, see
  [SPEC-0011 agent checks](2026-12-21-spec-0011-agent-checks.md)).
