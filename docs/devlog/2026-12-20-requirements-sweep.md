# 2026-12-20 — v1.0 requirements sweep (O-7)

**Context:** M6 exit criterion 4 / owner checklist O-7: every P0/P1 row of
[requirements.md](../product/requirements.md) must map to a Done spec. The
agent prepares the table; the owner signs it off. Result:
[requirements sweep](../process/requirements-sweep-v1.0.md).

## Steps
1. Listed every P0/P1 row (34 FR rows, FR-3 split into its P0 modes A/B and
   P1 modes C/D) and the 11 NFRs (no priority column; treated as required).
2. Read the header (Status, Requirements) of all 24 specs and, for each spec,
   every AC checkbox in §4 and its row in §7.
3. Matched each requirement to the specs that implement it and the ACs that
   prove it; cross-checked the open ACs against the owner checklist.
4. Checked CI on `main` (read-only `gh run list`): the Rust job runs
   `scripts/test-install.sh` and is green (run 50691533946), which is the
   evidence SPEC-0023 AC-5 still waits for.

## Result
- 45 P0/P1 rows: 3 Covered (FR-43, NFR-8, NFR-10), 42 Covered with owner
  checks pending, **0 gaps**. Nothing was implemented.
- Done specs: SPEC-0001, SPEC-0003, SPEC-0008, SPEC-0024. The other 20 are
  "In progress" for owner checks, merged into 13 sessions in the sweep.

## Problems and solutions

| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| O-7 asks for Done specs before publishing, but SPEC-0021 AC-13, SPEC-0023 AC-11/12/13 and SPEC-0022 AC-16 can only pass after v1.0.0 (or v1.0.1) is public | The release sequence puts O-7 before O-3 | Listed as decision 1 with a recommendation; owner decides |
| SPEC-0021 AC-12 ("installs with Open Anyway") cannot pass on macOS 27 | No Open Anyway for a trashed browser download (SPEC-0023 §3.11) | Decision 2: amend AC-12 to the installer / `xattr` path |
| Some unticked ACs are agent checks that were deferred ("repeat with SPEC-0011", "re-run after SPEC-0010") and never repeated: SPEC-0005 AC-13, SPEC-0009 AC-20/21, SPEC-0011 AC-13/18/19, SPEC-0012 AC-15/16 | Specs merged in parallel; the deferred checks had no owner | Listed in the sweep; one verification pass (no code) closes them |
| SPEC-0001 and SPEC-0003 say Done with open boxes | AC-6/AC-7 moved to SPEC-0002's Web Inspector owner item; AC-10 waits for Dependabot's first PR | Recorded; header tidy-up recommended |

## Next
- Owner: answer the four decisions in the sweep, then tick O-7.
- Agent (when asked): the verification pass of decision 3 and the header fixes.
