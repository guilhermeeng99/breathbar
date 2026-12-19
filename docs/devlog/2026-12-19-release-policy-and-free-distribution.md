# 2026-12-19 — Release policy and free distribution

**Context:** After the kickoff, before M0. The owner answered two open questions.

## Steps

1. **Q5 (bring a basic disk view forward to M3): no.** The owner will only use
   Breathbar when the whole roadmap is done, so there is no value in an early
   usable build. Storage insights stay in M5.
2. **Release policy.** No public releases before v1.0.0. M0–M5 end in internal
   checkpoints (a local bundle that proves the milestone). Updated the roadmap
   table, milestone headings and exit criteria, and redefined P0/P1 in the
   requirements (P0 = core, P1 = also needed for v1.0; both ship together).
3. **Q1 (Apple Developer Program, US$ 99/yr): no.** The project must cost
   nothing, like Pacebar, which ships from GitHub Releases without notarization.
   Wrote [ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md),
   which supersedes the signing part of ADR-0002.
4. Updated NFR-9, FR-65, SECURITY.md, ADR-0009, storage scanning notes, both
   READMEs and the changelog to match.

## Problems and solutions

| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| Without notarization, a downloaded app will not open on macOS 15+ with a plain double-click | Gatekeeper; Control-click › Open bypass was removed | Document "Open Anyway" with screenshots, and offer a readable one-line terminal install that checks the SHA-256 and removes the quarantine attribute (SPEC-0023) |
| Full Disk Access would be lost on every update | Ad-hoc signatures use the cdhash as designated requirement | Sign with a free **self-signed** certificate: the requirement becomes `identifier + certificate leaf`, stable across builds (SPEC-0024, verified in M4/M5 exit criteria) |
| Every update would hit Gatekeeper again | Quarantine attribute on downloaded files | Updates come through Tauri's updater, which does not set quarantine; verified at M6 exit |
| Homebrew 5 requires notarized casks in `homebrew/cask` | Homebrew policy change | Homebrew becomes optional: own tap only if third-party taps still allow it (Q4) |
| `SMAppService` and notifications might behave differently on a self-signed app | Not yet tested | M4 exit criterion; fallback for launch at login is a LaunchAgent plist |

## Next

- Start M0 when the owner says so: write SPEC-0001…SPEC-0003 first.
