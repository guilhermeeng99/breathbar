# 2026-12-20 — macOS 27 trashes the browser download; the installer leads

**Context:** M6, [SPEC-0023](../specs/SPEC-0023-install-guide.md) (install
guide), first real test of a CI-built release: the draft `v0.1.0-rc.1`
(signed with the project identity, certificate SHA-1 `837aebe8…45fa`, not
notarized), on the owner's Mac, macOS 27.0.1 (`26A434`), Gatekeeper setting
"App Store & Known Developers" (the default).

## Steps
1. Owner: downloaded the DMG in Chrome (`com.apple.quarantine` set; SHA-256
   equal to `SHA256SUMS.txt`) and double-clicked it in Finder.
2. Owner: downloaded the zip in Chrome, Archive Utility extracted it,
   `Breathbar.app` moved to `/Applications`, opened.
3. Owner: looked for **Open Anyway** in System Settings › Privacy & Security ›
   Security after each attempt (also after reopening System Settings).
4. Owner: installed with the terminal installer from a `file://` copy of the
   draft's zip and `SHA256SUMS.txt` fetched with `gh`:
   `BREATHBAR_RELEASES_URL=file://<dir> bash scripts/install.sh --version 0.1.0-rc.1`.
   It printed "checksum OK", "signature OK", "Breathbar 0.1.0-rc.1 is
   installed"; the app had only `com.apple.provenance`, opened with no
   prompt, showed the onboarding with the fixed footer ("Get started" fully
   visible), and logged normally. `spctl --assess` on it says rejected, which
   does not matter without quarantine.
5. Agent: amended SPEC-0023 (§3.11), both READMEs, the release-notes fragment,
   `check-readme.sh`, ADR-0011, the owner checklist, the shot list, the
   runbook's draft check, SPEC-0022's owner AC-15 steps and the roadmap.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| Opening the browser-downloaded DMG showed a "Not Opened"-style dialog with Done, and the DMG was already in the Trash (`Breathbar_0.1.0-rc.1_aarch64.dmg 10-40-26-477 PM.dmg`, timestamped at the moment of opening, before Done). Twice. | macOS 27 Gatekeeper with a quarantined, un-notarized item: `spctl --assess --type open --context context:primary-signature` rejected (origin "Breathbar Self-Signed Code Signing"); `syspolicy_check distribution`: "Notary Ticket Missing" (Fatal). | No Apple account (owner decision, ADR-0011), so no notarization. The READMEs lead with the terminal installer, whose `curl` download has no quarantine. |
| The browser-downloaded zip's app ran briefly under App Translocation, then the same dialog, then it was in the Trash (`Breathbar 10-41-57-843 PM.app`). | Archive Utility propagates the quarantine to the extracted app; same Gatekeeper decision. | Manual path kept only with `xattr -dr com.apple.quarantine /Applications/Breathbar.app` **before** the first open (what the installer does), after checking the checksum and the signature. |
| No **Open Anyway** button and no "was blocked" message in Privacy & Security. | macOS 27 offers no override for this case. | The README's Open Anyway steps and screenshots are dropped; Open Anyway is mentioned only as something older macOS versions may show. Users are told never to change "Allow applications from" or run `spctl --master-disable`. |

## Decision
- The one-line terminal installer is **the** install path, first in both
  READMEs and in the release notes. It matches the owner's intent of
  2026-12-19 ("quem quiser instalar, instala pelo terminal… baixa a release
  pelo github").
- Manual alternative: zip (not DMG) with `curl -fLO`, checksum,
  `codesign --verify --strict --deep -R='<DR>'` (printing `signature OK`; review
  fix: `codesign -d -r-` only prints the requirement), `xattr -dr`
  before the first open. The DMG stays a release asset for now (the cask and
  the `assemble.sh` cross-check use it); whether to drop it is SPEC-0021's
  call.
- In-app updates (SPEC-0022) are unaffected: the updater writes no
  quarantine.

## Next
- O-4 on v1.0.0 tests the manual path (browser zip + `xattr`) and the
  one-liner on a clean environment; the manual path itself was not yet run on
  a quarantined copy.
- SPEC-0021: decide on the DMG asset and fix the `assemble.sh` fallback text
  and its §3.7/§3.8/AC-12 "Open Anyway" wording.
- Homebrew (O-8): a cask install is quarantined, so re-test on macOS 27
  before shipping a tap.
