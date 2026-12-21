# 2026-12-20 — Updater e2e passes on the owner's Mac (SPEC-0022 AC-12/13/15)

**Context:** [SPEC-0022](../specs/SPEC-0022-updater.md) AC-12, AC-13 and AC-15,
which answer M6 exit criteria 2 (no Gatekeeper prompt after an update) and 3
(Full Disk Access survives an update). PRs #47, #49 and #50. Written on
2026-12-21 during the docs refresh. This supersedes the "`updater-e2e.sh`
cannot run here" row of [SPEC-0022's entry](2026-12-20-spec-0022.md): the
signing identity now exists and all three ACs pass.

## Steps
1. #47: owner mode of `scripts/updater-e2e.sh --owner` installs like
   `scripts/install.sh`: it `ditto`s the signed 0.0.0 into `/Applications`
   (no quarantine), checks quarantine and signature, waits for the owner's
   FDA grant, relaunches with the endpoint overrides and ends with six
   PASS/FAIL lines. Before, AC-15 used a browser-downloaded DMG and `xattr`.
2. #49: agent-mode run on the owner's Mac: `PASS: AC-12/AC-13 (agent mode)`,
   RSS idle 91.3 MB → Ready 109.0 MB (+17,664 KB) against a 13,215 KB
   package.
3. #50: owner run: 0.0.0 in `/Applications`, FDA granted, in-app update to
   0.0.1, reopened from Finder. All six checks PASS: version, no quarantine,
   signature, DR unchanged, FDA kept (`fda=Granted` after the relaunch), no
   Gatekeeper, App Management or password prompt. Recorded SPEC-0022 AC-15,
   SPEC-0019 AC-16, O-5 and O-6.

## Problems and solutions

| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| First run died at AC-13 with "is not running" although 0.0.0 had started | macOS `TMPDIR` ends with "/", so the path was `…/T//breathbar-updater-e2e…` and `pgrep -f` never matched the binary | Canonical temp path with `pwd -P`; regression test in `src/test/updater-e2e-checks.test.ts` (#49) |
| In the owner run, `quit_seen` never became true | An unanchored `pgrep -f "$apps/Contents/MacOS/"` matched the monitoring shell whose command line contained the path | Every `pgrep -f`/`pkill -f` anchored with `^`; regression test (#50) |
| The owner's "quit" was undone | Turning on Full Disk Access makes System Settings quit and reopen Breathbar | The flow quits it again before continuing (documented in the prompts) |

## Next
- AC-16 after v1.0.1 is public (O-5b): the same check with real releases.
