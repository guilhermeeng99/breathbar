# ADR-0011: Free distribution — self-signed, not notarized, GitHub Releases

- **Status:** Accepted
- **Date:** 2026-12-19
- **Supersedes:** the signing and notarization part of [ADR-0002](0002-distribution-outside-app-store.md)

## Context

[ADR-0002](0002-distribution-outside-app-store.md) assumed a paid Apple Developer
Program membership (US$ 99/year) for Developer ID signing and notarization. The
owner decided the project will cost nothing: it is open source, and people who
want it install it from GitHub Releases or the terminal, the way Pacebar ships
today.

Without Apple signing we face three known problems:

1. **Gatekeeper.** On macOS 15+ the Control-click › Open bypass is gone. A
   downloaded, un-notarized app opens only after System Settings › Privacy &
   Security › **Open Anyway**, or after removing the quarantine attribute
   (`xattr -dr com.apple.quarantine /Applications/Breathbar.app`).
2. **TCC grants (Full Disk Access) lost on update.** An *ad-hoc* signature's
   designated requirement is its cdhash, which changes with every build.
3. **Homebrew.** Homebrew 5 removed `--no-quarantine` and requires casks in the
   official `homebrew/cask` to pass Gatekeeper. Whether third-party taps can
   still ship un-notarized casks must be checked when we get there.

## Decision

- **No Apple Developer Program.** Releases are **not notarized**.
- Sign releases with a **free, self-signed code-signing certificate** owned by
  the project (long validity, e.g. 10 years), not ad-hoc. For a non-Apple
  certificate, `codesign` writes a designated requirement of the form
  `identifier "<bundle id>" and certificate leaf = H"<hash>"`, which stays the
  same across builds, so **TCC grants should survive updates** as long as the
  same certificate is used. The certificate's private key lives only in the
  owner's keychain and as a GitHub Actions secret.
- Keep **hardened runtime** on.
- Distribute a DMG (and zip) through **GitHub Releases**, with checksums.
- **Updates** use Tauri's updater with its own free minisign key
  (`TAURI_SIGNING_PRIVATE_KEY`). Files the app downloads itself do not get the
  quarantine attribute, so only the **first install** needs the Gatekeeper step.
- **Install paths**, documented in the README in pt-BR and English:
  1. Download the DMG, drag to Applications, then **Open Anyway** once.
  2. A one-line terminal install that downloads the latest release, checks its
     SHA-256, copies it to `/Applications` and removes the quarantine attribute.
     The script lives in this repository so anyone can read it first.
  3. Homebrew via our own tap, **only if** Homebrew still allows it (see Context).

## Consequences

- Zero cost. No Apple account, no notarization secrets in CI.
- First launch needs one extra, documented step. The README must show it with
  screenshots, because it is the first thing a new user sees.
- Losing the certificate's private key means TCC grants are lost once for every
  user, so it must be backed up (owner's password manager).
- Things to verify with real builds, each one an exit criterion:
  - Full Disk Access survives an update signed with the same certificate.
  - Launch at login (`SMAppService`) and notifications work with a self-signed app.
  - An update installed by the updater opens without a Gatekeeper prompt.
  If one fails, the fallback is written in the spec that found it (for launch at
  login: a LaunchAgent plist, as Tauri's autostart plugin does).

## Alternatives considered

- **Developer ID + notarization** (ADR-0002): best user experience, but costs
  US$ 99/year. Rejected by the owner.
- **Ad-hoc signature only** (Pacebar today): free, but Full Disk Access is lost
  on every update. A self-signed certificate costs nothing more and avoids that.
- **Mac App Store**: impossible, see ADR-0002.

## Note (2026-12, SPEC-0024)

Appended after the decision; the decision text above is unchanged. With a real
build, `codesign` writes `certificate root = H"…"`, not `certificate leaf`. For a
self-signed, one-certificate chain the root and the leaf are the same
certificate (`codesign --verify -R=` accepts both forms), so the decision
stands. The exact expected requirement is `expected_dr` in
`scripts/lib/signing.sh`, derived from the committed
`packaging/macos/breathbar-codesign.cer` and checked by
`scripts/check-signature.sh`. Runbook:
[code signing](../../process/code-signing.md).

## Note (2026-12-20, SPEC-0022)

Appended after the decision; the decision is unchanged. Facts the in-app
updater relies on for the third exit criterion ("an update installed by the
updater opens without a Gatekeeper prompt"):
- Files Breathbar writes itself carry no `com.apple.quarantine`: the plugin
  writes with `std::fs`/`tar` and our `Info.plist` has no
  `LSFileQuarantineEnabled` (only `com.apple.provenance` appears). The
  swapped-in bundle keeps the same self-signed identity, so TCC grants such as
  Full Disk Access stay.
- `requireSignedVersion: true`: the minisign trusted comment must carry
  `version:<v>` equal to the manifest's version, so a tampered `latest.json`
  cannot pair a new version number with an older signed package.
- Confirmed on real bundles: SPEC-0022 AC-15 passed 2026-12-20 on the
  owner's Mac (macOS 27.0.1): an update installed by the updater opened with
  no Gatekeeper, App Management or password prompt, and Full Disk Access and
  the designated requirement were kept. AC-16 (after v1.0.1 is public, O-5b)
  remains as the post-release confirmation.

## Consequences update (2026-12-20)

Appended after the decision; **the decision is unchanged** (no paid Apple
account, no notarization). The owner tested the draft `v0.1.0-rc.1` on macOS
27.0.1 with the default Gatekeeper setting: a DMG or zip downloaded in a
browser (so carrying `com.apple.quarantine`) and then opened is **moved to the
Trash** by macOS ("Not Opened" dialog with Done), and System Settings ›
Privacy & Security shows **no Open Anyway** button. So install path 1 above
("download the DMG, then Open Anyway once") does not work on macOS 27, and the
"one extra, documented step" is no longer Open Anyway.

Distribution now relies on:
- the **terminal installer** (path 2), which downloads with `curl` (no
  quarantine), checks the SHA-256 and the certificate pin, and is the first,
  recommended path in both READMEs;
- a **manual** alternative for people who avoid the script: download the zip,
  check its checksum and its signature (`codesign --verify -R=` against the
  pinned requirement, as the installer does), and run `xattr -dr com.apple.quarantine /Applications/Breathbar.app`
  before the first open (the same thing the installer does). Users are never
  told to change "Allow applications from" or to disable Gatekeeper;
- **in-app updates** (SPEC-0022), which write no quarantine and so need no
  Gatekeeper step.

Homebrew (path 3) always quarantines cask downloads, so a tap is expected to
hit the same behaviour and must be re-tested before it ships. Details and
evidence: [SPEC-0023](../../specs/SPEC-0023-install-guide.md) §3.11 and the
[devlog](../../devlog/2026-12-20-gatekeeper-macos27.md).
