# 2026-12-24 — Post-release audit: docs and records

**Context:** v1.0.0 and v1.0.1 are public. The owner asked for a general check of
the project: are the docs really spec-driven, organized and up to date, and does
the app have bugs? The agent audited docs, specs and code; each finding was
checked by a second reviewer against the source. This entry covers the docs and
records. The code fixes are in another PR.

## Steps
1. Compared the roadmap, the owner checklist, the spec headers and the
   requirements sweep with GitHub (releases, PRs, CI), with the shipped UI and
   with the app's log on the owner's Mac (read only).
2. Fixed what was stale. No check was ticked without evidence: SPEC-0023 AC-3 and
   AC-10 are ticked with the rendered README pictures; checks for UI that
   SPEC-0025 and SPEC-0026 removed are marked dropped, not passed.
3. No code, string or script changed.

## Late record: the v1.0.0 release
No entry was written on the day. v1.0.0 was published on 2026-12-21 at 15:18 UTC
(PR #58), at the owner's request, with O-1, O-3a and O-7 not recorded as done.
The full record is in the
[roadmap](../roadmap.md#release-exception-v100). v1.0.1, with the new icon,
followed on 2026-12-22 (PR #62).

## Problems and solutions

| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| The roadmap and the owner checklist still said "publish v1.0.0" two releases later | No step of the runbook asks to update them after a release | The runbook has that step; both now describe the project after v1.0.1; what is left is one short list at the top of the [owner checklist](../owner-checklist.md) |
| v1.0.0 went out with three planned steps open and no document said so | The decision was only in the body of a PR | Recorded once, in the roadmap, and linked from the other docs; the [runbook](../process/releasing.md) now asks to record a skipped step the same day |
| The owner checklist asked to check a "Por que está assim" list, a switch, a disk bar and a welcome window that no longer exist | SPEC-0025 and SPEC-0026 did not list which checks of older specs they cancelled, or did not update them everywhere | Those checks are marked dropped, with date and reason, in the specs, the checklist and the sweep; SPEC-0025 has a "Supersedes" line |
| "SPEC-0025" meant two different specs | The number was reserved for a notification fallback and then used for the visual refresh | The fallback is now "a future spec", with no number |
| SPEC-0025 had no checkboxes and no record of how its ACs were checked; SPEC-0026 was Done with an open owner check | The template sections (test plan, verification, changes) were left out, and the process rule on open owner checks was not applied | Checkboxes, test plan and verification added; SPEC-0026 is back to In progress until its check is done |
| "In progress" on almost every spec looked like unfinished work | The legend did not say that these specs are shipped | The legend in the roadmap and in the [spec index](../specs/README.md) says so |
| The requirements sweep called four panel requirements covered by ACs for removed UI | It was not checked again after SPEC-0025 | FR-12, FR-14 and FR-16 checked against the shipped UI, FR-13 marked removed, counts corrected |
| SPEC-0022 AC-16 (real update from v1.0.0 to v1.0.1) was described as future | It ran on the owner's Mac on 2026-12-22, after the last docs PR | The log lines are in SPEC-0022 §7; only the owner's confirmation is open |
| Two links in the public v1.0.0 notes open a 404 page | SPEC-0028 removed `README.pt-BR.md`, which the notes link to | Only the owner edits a published release: item O-10 in the owner checklist |
| The CHANGELOG of 1.0.0 lists features that 1.0.0 does not have | The release-candidate sections were folded without removing what later entries undid | A dated note in that section; a new step in the runbook |
| This index missed two entries | They were added without their row | Rows added |

## Notes
- In [2026-12-20-m6-wrap-up](2026-12-20-m6-wrap-up.md) and
  [2026-12-20-spec-0015](2026-12-20-spec-0015.md), "SPEC-0025" means the
  notification fallback, not the visual refresh. They stay as written.
- Checked and still true: no Dependabot PR yet, so the agent half of SPEC-0003
  AC-10 is open.

## Next
- The code-fix PR of this audit: small bugs found in the app and in the install
  script, with tests.
- SPEC-0029, for the owner to approve: what makes the memory level Critical, and
  showing the reason in the panel. It comes from a red memory figure seen with
  about 10 of 16 GB in use and no visible reason.
- Owner: the short list at the top of the [owner checklist](../owner-checklist.md).
