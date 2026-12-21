# 2026-12-20 — First rc tag: v0.1.0-rc.1 draft release

**Context:** SPEC-0021 AC-11 (the first tag produces a green release run and
a draft), PRs #44 and #45. Written on 2026-12-21 during the docs refresh;
the facts come from [SPEC-0021](../specs/SPEC-0021-release-workflow.md) §7.

## Steps
1. Version bump with `scripts/release.sh 0.1.0-rc.1` on a branch, merged as
   #44 (CHANGELOG section `## [0.1.0-rc.1]` plus the four version files).
2. `scripts/release.sh --tag 0.1.0-rc.1`, run by the agent at the owner's
   explicit request with the owner's admin account active.
3. Release run 50688273122 green: Verify tag, Build (unsigned), Sign and
   package (`check-signature.sh` PASS, same DR as SPEC-0024 AC-9), Updater
   signature, Draft release.
4. Checked the draft read-only: `isDraft: true`, `isPrerelease: true`, six
   assets (dmg, zip, tar.gz, .sig, latest.json, SHA256SUMS.txt);
   `shasum -a 256 -c` 5 × OK; the zip's app passes `check-signature.sh` 8/8
   and reports 0.1.0-rc.1; the `.sig` key number is `99FFF3C4B8AFBF6C` (the
   committed pubkey); `…/releases/latest/download/latest.json` → 404, so no
   installed app can see it.
5. Recorded AC-11 in SPEC-0021 and the owner checklist (#45). The draft is
   kept unpublished.

## Problems and solutions

| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| The tag push went through only because of an admin bypass ("Bypassed rule violations… creations being restricted") | The `release-tags` ruleset restricts `v*` creation; the owner's admin account was active | Recorded in SPEC-0021 §7. AGENTS.md still says agents never push a `v*` tag; whether an explicit owner request is an exception is an open owner decision (see [docs refresh](2026-12-21-docs-refresh.md)) |
| The draft was kept for SPEC-0023 O-2's Gatekeeper screenshots | — | Those shots were dropped later (macOS 27 trashes the browser download, [gatekeeper entry](2026-12-20-gatekeeper-macos27.md)); the draft is now kept only as a record and can be deleted |

## Next
- SPEC-0021 AC-12 (terminal install of the draft) — passed later, see
  [O-7 adjustments](2026-12-21-o7-adjustments.md).
- AC-13 after v1.0.0 is published (O-3).
