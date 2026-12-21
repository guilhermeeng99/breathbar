# 2026-12-21 — Docs refresh after M6 and the owner checks

**Context:** after M6, the signing identity, the updater key, the
`v0.1.0-rc.1` draft, the updater end-to-end test and the O-7 adjustments
(#38–#52), the docs were audited against the code, `gh` and each other.
Docs only, plus one release-script string (below).

## Steps
1. Audited the root docs (READMEs, CHANGELOG, AGENTS, CONTRIBUTING), the
   roadmap and specs, the owner checklist and process docs, architecture and
   product docs, and the devlog.
2. Fixed every stale statement found (list below), keeping the same fact
   consistent across files.
3. Added the missing devlog entries and repaired this index.

## What was stale and what changed
- **Status notes** (README, README.pt-BR, roadmap "Where things stand"):
  still listed the signing keys and updater key as to do. Now: identity, key,
  rc draft and updater e2e done; left are the owner's pre-publish checks, O-7
  and publishing v1.0.0.
- **Roadmap exit criteria**: M4 #4 (same DR, SPEC-0024 AC-9), M5 #4 (FDA
  survives an update) and M6 #2/#3 (SPEC-0022 AC-15 = O-5/O-6) ticked. Spec
  status lines for SPEC-0009, 0011, 0012, 0021, 0022, 0023 aligned with the
  spec headers; M0 specs annotated and a CSP / Web Inspector owner box added
  (SPEC-0001 was reopened); "GitHub milestones" (none exist) replaced by the
  spec index and the owner checklist; VoiceOver press on the status item
  added to the Later list.
- **Known limitation** (both READMEs): "Planned for M1" for the VoiceOver
  press; it was never built and is not planned. Now "Not fixed in v1.0", and
  the label example carries the verdict.
- **Installer troubleshooting row** "not configured yet": the installer on
  `main` is configured, so the advice is now "download the script again".
- **CHANGELOG**: added the release format and signing entry (SPEC-0021,
  SPEC-0024) under rc.1, where it belongs (it predates the tag). The rc.1
  Install guide entry keeps its DMG / "Open Anyway" wording, because that is
  what rc.1 shipped; the terminal-first change (#46, after the tag) stays
  under Unreleased "Changed". `scripts/release.sh` folds both into 1.0.0.
- **Contributing**: README and CONTRIBUTING still said "early development
  (M0)"; README.pt-BR had no Contributing section and said the app "will
  have" pt-BR.
- **AGENTS.md** CI list: the first two Frontend steps
  (`check-no-private-keys.sh`, `check-version-sync.sh`) were missing.
- **Specs**: SPEC-0007 header lists AC-23 (optional); SPEC-0017 AC-9/AC-10
  unticked (owner parts open); "no scrollbar" in SPEC-0013 AC-15, SPEC-0016
  AC-19, SPEC-0017 AC-10 and SPEC-0019 AC-20 replaced by "fits the work area,
  content scrolls, every group reachable" (`height_for` 1500 / 1860 / 2170
  clamps on most screens); SPEC-0013 AC-24 follows SPEC-0017 (no greyed C/D);
  SPEC-0013 §7 points AC-25 at SPEC-0024 AC-10's run for the owner to
  confirm; SPEC-0018 AC-13 row updated now that the certificate exists;
  SPEC-0019 §7 records AC-16; SPEC-0022 cross-references (O-5b tracks
  AC-16) and the App Management risk marked answered; SPEC-0023 §3.9 O-2,
  O-5, O-6, O-7 rows; SPEC-0024 AC-13 matches the live `signing` environment.
- **Owner checklist**: done items ticked (p12 backup, SPEC-0019 AC-16,
  `gh auth switch`); conditions on "once the SPEC-0024 identity exists"
  removed; done notes pasted mid-sentence moved to the end; SPEC-0002 AC-11
  (hidden icon) added; O-7 summary counts updated (1 † row, one agent
  re-check); the rc.1 draft reason updated.
- **Requirements sweep**: SPEC-0017 AC-9/AC-10 owner parts listed; SPEC-0007
  status row matches the header.
- **Architecture and product**: ADR-0011 and ADR-0009 notes; overview layout
  (i18n/, privacy/, state.rs, onboarding window, capabilities, workflows),
  command table (`allow_downloads`, `relaunch_breathbar`, pane enum,
  `get_settings` fields); storage-scanning catalog matches `catalog.rs`;
  metrics-collection icons; health-model runaway unit; ux-spec format port
  and Settings history; requirements priority legend; releasing.md "four
  version files".
- **Review fixes**: SPEC-0002 (§2, §6, §8) and SPEC-0006 §2 still said the
  VoiceOver press was planned for M1 / moved to SPEC-0009; now "not in v1.0,
  roadmap Later, workaround: reopen the app (AC-6)", with history rows. The
  owner checklist's SPEC-0019 AC-20 line dropped the stale "~1180 pt" and now
  says the window fits the screen and scrolls. Roadmap SPEC-0023 line lists
  O-3 as the publish step, not after publishing.
- **Release script**: `scripts/release/assemble.sh`'s fallback install text
  (used only without `packaging/release-notes-install.md`) still said
  "Open Anyway"; now it points at the one-line installer (SPEC-0021 §3.7
  amended). This closes that Next item of the
  [gatekeeper entry](2026-12-20-gatekeeper-macos27.md).

## Problems and solutions

| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| Four index rows sat inside the entry template's code block; the M2–M6 spec devlogs were missing from the index | A merge or rebase resolution in #14/#19 put them under the template's table header | Template restored; rows inserted into the real table in merge order |
| No devlog for #44/#45, #47/#49/#50, #51 and #52 | Those PRs changed specs and the checklist only | Added [rc.1 rehearsal](2026-12-20-rc1-rehearsal.md), [updater e2e on the owner's Mac](2026-12-20-updater-e2e-owner-mac.md), [O-7 adjustments](2026-12-21-o7-adjustments.md), [SPEC-0011 agent checks](2026-12-21-spec-0011-agent-checks.md) |

## Next
- Owner decision: AGENTS.md says agents never push a `v*` tag, but the agent
  pushed `v0.1.0-rc.1` at the owner's explicit request (SPEC-0021 AC-11).
  Either allow an explicit per-tag request in AGENTS.md and SPEC-0021 §3.2,
  or record rc.1 as a one-time exception. Left unchanged here.
- Owner: confirm whether SPEC-0024 AC-10's run covers SPEC-0013 AC-25.
- SPEC-0021: decide whether to keep the DMG asset (carried over from the
  gatekeeper entry).
