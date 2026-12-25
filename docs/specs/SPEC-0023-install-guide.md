# SPEC-0023: Install guide, install script and release checklist

| Field | Value |
| --- | --- |
| Status | In progress (owner steps pending, after publishing: AC-11, AC-12 (O-4), AC-13 (O-9), AC-15 owner part (O-8, optional)); AC-17 (O-3a) not met, v1.0.0 was published without it ([release exception](../roadmap.md#release-exception-v100)); screenshots, the Portuguese README and the place of the guide superseded by [SPEC-0028](SPEC-0028-website.md) (2026-12-22) |
| Milestone | M6 |
| Requirements | NFR-9 (checksums, the documented one-time Gatekeeper step, the release checklist), NFR-6 (pt-BR and English), NFR-5 (screenshot alt text); roadmap M6 exit criterion 1; answers Q4's research question (the ship decision stays with the owner, O-8) |
| Related ADRs | [ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md), [ADR-0002](../architecture/decisions/0002-distribution-outside-app-store.md) |
| Depends on | SPEC-0021 (release assets, §3.1), SPEC-0022 (update wording), SPEC-0024 (`packaging/macos/breathbar-codesign.cer`, `check-signature.sh`), SPEC-0016 (login item, LaunchAgent fallback path), SPEC-0013 and SPEC-0008 (files in Application Support), SPEC-0019 (Full Disk Access wording), SPEC-0003 (`ci.yml`, ruleset job names) |
| Branch / PR | `spec/0023-install-guide` / #34 |
| Created / Done | 2026-12-20 / — |

## 1. Summary

Breathbar is not notarized (ADR-0011), so the first launch is the first thing a
new user can get wrong. This spec writes the install guide in both READMEs, with
screenshots of the **Open Anyway** step and of the app, plus a short, readable
`scripts/install.sh`. The script downloads the latest release, checks its SHA-256
and its code signature against the project certificate, copies it to
`/Applications` and removes the quarantine attribute. The spec also adds
uninstall steps, the install part of the release notes (a fragment SPEC-0021
includes), its items in SPEC-0021's release runbook, the final M6 exit checklist
for the owner, and an optional Homebrew cask. Research for Q4
says Homebrew still accepts it in a third-party tap (§3.7). The agent prepares
all of this. Publishing a release, pushing a release tag, creating the tap
repository and taking screenshots that need System Settings are **owner
actions** (§3.9).

**Amended 2026-12-20 (§3.11):** on macOS 27 a browser-downloaded,
un-notarized app is moved to the Trash with no Open Anyway, so the READMEs now
lead with the terminal installer; the browser path is a manual zip + `xattr`
alternative, and the Open Anyway screenshots are dropped.

## 2. Scope

**In scope**
- `README.md` and `README.pt-BR.md`: Install, First launch, Updates, Verify your
  download, Uninstall, Homebrew (hidden until the tap exists), app screenshots.
- `scripts/install.sh` (the one-line install) and `scripts/test-install.sh`.
- `scripts/check-install-script.sh` and `scripts/check-readme.sh`: CI guards.
- `docs/images/readme/`: screenshot shot list, file names and alt text (§3.6).
- `packaging/release-notes-install.md`: the install fragment SPEC-0021's
  `assemble.sh` puts in `release-notes.md` (§3.8). SPEC-0021 owns the generator.
- `packaging/homebrew/breathbar.rb.in` and `scripts/render-cask.sh` (§3.7).
- SPEC-0023's items in SPEC-0021's `docs/process/releasing.md` (§3.8); no
  separate checklist file.
- `docs/owner-checklist.md`: an "M6 exit" section (§3.9).
- Roadmap: the §3.7 research answer recorded under Q4; Q4 **stays open** until
  the owner decides whether to ship the tap (O-8). M6 spec list unchanged.

**Out of scope**
- The release workflow, asset building, `latest.json`, the release-notes
  generator and the release runbook (SPEC-0021); the updater
  (SPEC-0022). This spec only names what it needs from them (§3.1).
- An uninstall script. Uninstalling is documented steps only, so nothing is
  deleted by a command the user did not read (NFR-11).
- Automatic tap updates (would need a token secret: later, owner decision).
- Translating `install.sh` messages. They are English; the pt-BR README explains
  each error (§3.4).
- Any app code or app strings: none change.

## 3. Design

### 3.1 What this spec needs from SPEC-0021 (contract)

| Item | Value |
| --- | --- |
| Tag | `vX.Y.Z` for a public release; `vX.Y.Z-rc.N` for a release candidate (SPEC-0021 §3.3) |
| Release state | public: published, not draft, not prerelease, marked **Latest** (so `/releases/latest` resolves to it). `-rc.N` and anything before v1.0.0: **draft only, never published, not even as a prerelease** (SPEC-0021 §3.8); its assets are reached only by the owner (`gh release download` on the draft) and tested through a `file://` copy (O-3a) |
| Assets | `Breathbar_X.Y.Z_aarch64.dmg` (tauri-bundler's name: `{product}_{version}_{arch}.dmg`, checked in `tauri-bundler-v2.11.1` `bundle/macos/dmg/mod.rs`); `Breathbar_X.Y.Z_aarch64.zip` = `ditto -c -k --sequesterRsrc --keepParent Breathbar.app` of the signed bundle; `SHA256SUMS.txt` (SPEC-0021 §3.7 ships six assets; this spec reads only these three) |
| `SHA256SUMS.txt` | `shasum -a 256` output format (`<64 hex>  <file name>`), one line per asset, covering at least the DMG and the zip |
| Signature | every shipped bundle passes `scripts/check-signature.sh` (SPEC-0024) |
| Guards in SPEC-0021's `verify` job (no secrets, no environment) | `scripts/check-install-script.sh --release` passes (§3.5) |
| Release notes | SPEC-0021's `assemble.sh` is the only generator of `release-notes.md`; it includes `packaging/release-notes-install.md` (§3.8) as its install part |
| Runbook | SPEC-0021's `docs/process/releasing.md` is the only release runbook; SPEC-0023 adds its items there (§3.8) |

If SPEC-0021 is approved first with different names, this spec changes to match
in the same PR as its implementation (§9 row), not the other way round.

### 3.2 Facts this design rests on (checked 2026-12-20)

On this Mac (macOS 27.0.1, arm64), in a scratch folder:
1. `curl -fsSLI -o /dev/null -w '%{url_effective}' https://github.com/<o>/<r>/releases/latest`
   ends at `/releases/tag/<tag>`. With no release (this repo today) it
   redirects to `/releases`, which has no tag: the script must fail there.
2. Files downloaded by `curl` get `com.apple.provenance` but **no**
   `com.apple.quarantine`. So the script install needs no Gatekeeper step. The
   quarantine removal is still run (ADR-0011 names it) and checked.
3. `xattr -dr com.apple.quarantine <path>` exits 0 when the attribute is
   missing; `xattr -d` (no `-r`) exits 1. Use `-dr`.
4. `ditto -c -k --keepParent` then `ditto -x -k` keeps the code signature:
   `codesign --verify --strict --deep` passes on the extracted bundle.
   `codesign --verify -R='<requirement>'` exits 3 when the signer differs.
5. `/bin/bash` is 3.2.57: the script avoids bash 4 features (`mapfile`,
   associative arrays, `${x,,}`). `uname -m` lies under Rosetta;
   `sysctl -n hw.optional.arm64` prints 1 on Apple Silicon.
6. `/Applications` is `drwxrwxr-x root:admin`: admin users write it without
   `sudo`; standard users cannot. It is shared by every account on the Mac.
   So the README's DMG drag and the default one-liner assume an **admin
   account**; a standard user installs with `--dir ~/Applications` (README
   says so).
7. Homebrew facts: §3.7.
8. `pgrep` with no `-U` matches every user's processes. The release binary is
   `Contents/MacOS/breathbar` (`CFBundleExecutable`), the same name `bun tauri
   dev` runs, so the running-app check filters by the current user (§3.4 step 7).

### 3.3 Install paths in the README

> **Amended 2026-12-20 (§3.11):** the one-liner comes first, the DMG and
> Open Anyway steps below are replaced by a manual zip + `xattr` path, and a
> `manual-install` section sits between Install and First launch.

Both READMEs get the same sections, in this order, right after the intro:

1. **Install** (requirements: macOS 14+, Apple Silicon, an admin account;
   a standard user uses `--dir ~/Applications`, fact 6).
   - *Option A, download.* Download `Breathbar_X.Y.Z_aarch64.dmg` from the
     latest release (link to `/releases/latest`), open it, drag Breathbar to
     Applications, eject. Then **First launch**.
   - *Option B, terminal.* The one-liner (§3.4), plus the "read it first"
     variant: `curl -fsSLO …/install.sh`, `less install.sh`, `bash install.sh`.
     It says what the script does in four bullets and that it needs no
     password and no `sudo`, and gives the standard-user variant
     `… | bash -s -- --dir ~/Applications`.
   - *Option C, Homebrew.* Present only once the tap exists (§3.7). Until then
     the section is an HTML comment, so no reader sees a dead command.
2. **First launch** (Option A only). Numbered steps, each with its screenshot
   (§3.6): open Breathbar from Applications → macOS says it cannot verify it,
   press **Done** (not Move to Trash) → System Settings › Privacy & Security,
   scroll to Security, **Open Anyway** → confirm with password or Touch ID →
   **Open Anyway** again. Then: "Breathbar has no Dock icon; look for it in the
   menu bar. The first time, a welcome window explains the icon" (SPEC-0016).
   One sentence on why (free project, no paid Apple account, link ADR-0011);
   one sentence saying the button stays available for about an hour after the
   blocked attempt, else open the app again. pt-BR labels: Ajustes do Sistema ›
   Privacidade e Segurança, **Abrir Mesmo Assim**. Labels are copied from the
   screenshots, not from memory (AC-3).
3. **Updates.** Breathbar updates itself (SPEC-0022); updates need no Gatekeeper
   step and keep Full Disk Access (ADR-0011, SPEC-0024). The only network call
   it makes is that check (ADR-0005). Running `install.sh` again also updates
   (quit Breathbar first); if macOS asks to let Terminal modify apps (App
   Management), the README says to allow it, as recorded in the owner check
   of §3.8.
4. **Verify your download** (optional, for the careful). `shasum -a 256 -c
   SHA256SUMS.txt --ignore-missing` in the download folder; `codesign --verify
   --strict --deep -R='identifier "<bundle id>" and certificate root =
   H"<sha1>"' /Applications/Breathbar.app && echo 'signature OK'` must print
   `signature OK` (amended by §3.11: `codesign -d -r-` only prints the stored
   requirement and checks nothing), and the README prints that SHA-1 (from the
   committed `.cer`, AC-9 keeps it equal).
5. **Uninstall** (§3.10).

The "early development" note is replaced at release time, not by this spec's
PR: until v1.0.0 the Install section starts with "Available from v1.0.0" and the
script fails with "no release published yet" (fact 1). The release-prep step of
the release checklist removes that line (§3.8).

### 3.4 `scripts/install.sh`

Bash 3.2, `set -euo pipefail`, `umask 022`, < 200 lines, a comment before each
step so a reader can follow it. The whole body is inside `main()`, and the last
line is `[ "${BREATHBAR_INSTALL_NO_MAIN:-}" = 1 ] || main "$@"`, so a truncated
download through a pipe runs nothing, and tests can source the functions.

One-liner (both READMEs):
`curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash`
(`main` is protected by the ruleset, so the script changes only through review.)

Usage: `install.sh [--version X.Y.Z[-rc.N]] [--dir PATH] [--reinstall] [--no-open] [--help]`
(piped: `… | bash -s -- --dir ~/Applications`).

Constants at the top: `REPO=guilhermeeng99/breathbar`,
`BUNDLE_ID=io.github.guilhermeeng99.breathbar`, `CERT_SHA1=<40 hex>` (until the
owner creates the identity: the literal `UNSET`, and the script refuses to run
with "this copy of the installer is not configured yet"),
`EXPECTED_DR="identifier \"$BUNDLE_ID\" and certificate root = H\"$CERT_SHA1\""`.

Steps:
1. **Preflight.** `uname -s` is Darwin; `sysctl -n hw.optional.arm64` is 1;
   major of `sw_vers -productVersion` ≥ 14; `curl shasum ditto codesign xattr
   plutil` found. Each failure is one plain sentence and exit 1.
2. **Version.** `--version` if given (must match
   `^[0-9]+\.[0-9]+\.[0-9]+(-rc\.[0-9]+)?$`; an `-rc.N` is never published,
   so in practice it installs only from a `file://` copy of a draft's assets
   (O-3a), with the same checksum, signature and version checks);
   otherwise fact 1, tag must match `^v[0-9]+\.[0-9]+\.[0-9]+$` (latest is
   never a prerelease), else "no release published yet". Resolving the tag first (not
   `/releases/latest/download/…` twice) means the checksum file and the zip
   always come from the same release. The answer must also be HTTP 200, else
   "could not reach GitHub Releases" (see step 3).
3. **Download** into `mktemp -d` (removed by `trap … EXIT`) with
   `curl -fL --proto '=https' --tlsv1.2 --retry 3`: `SHA256SUMS.txt` and
   `Breathbar_<v>_aarch64.zip` from `/releases/download/v<v>/`. Each file must
   exist and not be empty, else "could not download …": the curl of macOS
   27.3.1 (8.14.1) exits 0 after an HTTP 404 when `--retry` is given, so its
   exit code alone is not enough.
4. **Checksum.** Exactly one line of `SHA256SUMS.txt` ends with
   `  Breathbar_<v>_aarch64.zip`; its hash equals `shasum -a 256` of the file.
   Otherwise "checksum mismatch, nothing was installed" and exit 1. Printed:
   "checksum OK". (This catches corruption and a swapped file; it does not
   prove the publisher, which step 6 does.)
5. **Extract** with `ditto -x -k`; the result must be exactly `Breathbar.app`.
6. **Signature.** `codesign --verify --strict --deep` and
   `codesign --verify -R="$EXPECTED_DR"` on the extracted bundle;
   `CFBundleIdentifier` = `BUNDLE_ID` and `CFBundleShortVersionString` = `<v>`
   (`plutil -extract … raw`). Failure: "this download is not signed by the
   Breathbar project certificate, nothing was installed". This makes the script
   stronger than the DMG path: it pins the publisher, not only the bytes.
7. **Running app.** If `pgrep -x -U "$(id -u)" "$PROCESS_NAME"` finds a
   process (`PROCESS_NAME=breathbar`; only this user's processes, fact 8): "Breathbar is
   running. Quit it (panel › Quit Breathbar) and run this again." Exit 1. The
   script never quits or kills anything (NFR-11).
8. **Existing install** at `<dir>/Breathbar.app`: a different bundle id → stop;
   same version and no `--reinstall` → "already installed", exit 0; newer than
   `<v>` and no `--version` → stop (no silent downgrade).
9. **Copy.** `<dir>` must be writable, else "cannot write to /Applications: use
   an admin account, or `--dir ~/Applications`" (never `sudo`). In order:
   remove a stale `<dir>/.Breathbar.app.installing` and `<dir>/.Breathbar.app.old`
   left by an interrupted run; `ditto` into `.Breathbar.app.installing`; if an
   old bundle exists, `mv Breathbar.app .Breathbar.app.old` (one rename);
   `mv .Breathbar.app.installing Breathbar.app`; if that fails, move `.old`
   back and exit 1. Last, remove `.Breathbar.app.old`; if that fails (e.g. App
   Management refuses), warn with its path and keep the new app. At no point
   is the old app half-deleted while no new one is in place.
10. **Quarantine.** `xattr -dr com.apple.quarantine <dir>/Breathbar.app`, then
    check `xattr -lr` shows none.
11. **Open** with `open` unless `--no-open`; print "Breathbar <v> is installed.
    Look for it in the menu bar."

Test hooks, honoured **only** when `BREATHBAR_RELEASES_URL` starts with
`file://` (so no environment can weaken a real network install):
`BREATHBAR_RELEASES_URL` replaces the release base URL (and `--proto` then
allows `file`), `BREATHBAR_CERT_SHA1` replaces `CERT_SHA1`,
`BREATHBAR_PROCESS_NAME` replaces `PROCESS_NAME` (step 7). `--version` is then
required. The process-name hook lets each case use a unique name, so
`test-install.sh` does not depend on a Breathbar (or `bun tauri dev`) running
on the same machine.

`scripts/test-install.sh` (macOS, bash 3.2, < 250 lines) builds a fake release
in a temp dir: a tiny `Breathbar.app` (clang hello, Info.plist with the bundle
id and a version), signed by a throwaway identity in a throwaway keychain
(SPEC-0024 `--self-test` technique, never the search list), zipped with `ditto`,
plus `SHA256SUMS.txt`. Cases (each into a temp `--dir`, `--no-open`):
good install; reinstall same version → exit 0 "already installed"; one changed
byte in the zip → checksum failure, `--dir` untouched; ad-hoc signed bundle →
signature failure; wrong bundle id; missing zip line; a process with the
case's unique `BREATHBAR_PROCESS_NAME` running (a renamed `sleep` copy) →
refused, and with no such process the case passes even if a real `breathbar`
runs; read-only `--dir`; upgrade over an existing older install in `--dir`
(new version in place, no `.old` or `.installing` left); a stale
`.Breathbar.app.installing` in `--dir` is removed and the install succeeds;
quarantine set on the fixture before zipping → none after install;
`BREATHBAR_CERT_SHA1` ignored with an `https://` base URL; `CERT_SHA1=UNSET`
refusal; truncated script (first half piped to `bash`) does nothing; tag
parsing of `/releases/tag/v1.0.0`, `/releases` and `/releases/tag/v1.0.0-rc.1`
(the last two rejected as latest) and `--version` parsing (`1.0.0` and
`1.0.0-rc.1` accepted; `1.0.0-rc1`, `v1.0.0`, `1.0` rejected) by sourcing with
`BREATHBAR_INSTALL_NO_MAIN=1`; an `-rc.1` fake release installs with
`--version 1.0.0-rc.1`.

### 3.5 CI guards

Steps added to existing jobs (job names unchanged, so the ruleset's required
checks stay `Frontend`, `Rust`, `App build`):
- **Frontend** (ubuntu): `bash scripts/check-readme.sh` and
  `bash scripts/check-install-script.sh`.
- **Rust** (macos-26): `bash scripts/test-install.sh`.

`check-install-script.sh`: `bash -n`; no `sudo`, `eval`, `rm -rf /` or `| sh`
in the script; if `packaging/macos/breathbar-codesign.cer` exists,
`CERT_SHA1` equals its `shasum -a 1` (lowercase), and both READMEs print the same
SHA-1; if it does not exist, `CERT_SHA1` is `UNSET`. With `--release`
(SPEC-0021's `verify` job) `UNSET` fails.

`check-readme.sh`: every relative link and image in both READMEs exists; every
file in `docs/images/readme/` is referenced; each image ≤ 400 KB; every image
has non-empty alt text. Each README puts a fixed, language-neutral anchor
before each section: `<a id="install"></a>`, `first-launch`, `updates`,
`verify`, `uninstall` (GitHub derives heading slugs from the heading text,
which differs by language). The script extracts the ordered list of these ids
from each file and requires both lists to equal exactly
`install first-launch updates verify uninstall` (since §3.11:
`install manual-install first-launch updates verify uninstall`, the one-liner
as the first command of Install, and no `.dmg` in Install).

### 3.6 Screenshots

> **Amended 2026-12-22 ([SPEC-0028](SPEC-0028-website.md) §3.6, §3.8):** the README
> pictures are rendered from the real panel with made-up data, so no owner shot is
> needed. The long install guide (this spec's sections) is in `docs/install.md`;
> the README keeps the one-liner and the anchors. Public material is English only
> (owner decision, 2026-12-22), so `README.pt-BR.md` and the Portuguese lines of the
> release notes are gone.

> **Amended 2026-12-20 (§3.11):** the three `gatekeeper-*` shots are dropped
> (macOS 27 shows no Open Anyway); the panel and menu bar shots stay.

Folder `docs/images/readme/`, PNG, captured on a Retina display, then
downscaled with `sips -Z 1600`; ≤ 400 KB each. Names end in
`-en` or `-pt-BR` (system language at capture time). Alt text describes the
action, not the picture ("System Settings, Privacy & Security, with the Open
Anyway button next to 'Breathbar was blocked'").

| Shot | Files | Who |
| --- | --- | --- |
| Blocked dialog after the first open | `gatekeeper-1-blocked-{en,pt-BR}.png` | owner |
| Privacy & Security with **Open Anyway** | `gatekeeper-2-open-anyway-{en,pt-BR}.png` | owner |
| Final confirmation dialog | `gatekeeper-3-confirm-{en,pt-BR}.png` | owner |
| Panel, light and dark | `panel-{light,dark}-{en,pt-BR}.png` | owner |
| Menu bar glyph, three levels | `menubar-levels.png` (one strip, no text) | owner |

All are owner shots: the Gatekeeper ones need a quarantined copy and clicking
Open Anyway (a security decision), and all of them must come from the clean
environment of O-1. **Screenshot rule (same in SPEC-0019 and SPEC-0020):** the
agent captures the screen only through a screen tool that is already granted
and never makes a new Screen Recording or other TCC grant; otherwise a
screenshot step is the owner's. Window shots with Cmd-Shift-4, Space need no
grant. Privacy rule: captured in the clean test environment of §3.9 (O-1), so the
panel shows no personal apps and the menu bar no personal icons; the owner
checks each shot before commit. Until the images exist, the README image tags
stay in HTML comments (check-readme passes), and the owner's PR uncomments them.

### 3.7 Homebrew (research for Q4)

**Q4 answer: yes, a third-party tap can still ship our un-notarized cask, but it
saves the user nothing on first launch.** Checked in Homebrew 7.0.18 (installed
here; docs at commit `5673bd6`, 2026-12-01):
- The Gatekeeper and notarization audit (`Cask::Audit#audit_signing`,
  `cask/audit.rb:644`) returns early unless the tap is official or
  `--signing` is passed. The message "requires all casks to be signed and
  notarized" is for `homebrew/cask` only. No install-time check refuses an
  un-notarized app.
- `--no-quarantine` is gone (no match in the brew source or `brew install
  --help`). Cask downloads always get `com.apple.quarantine`
  (`extend/os/mac/cask/quarantine.rb#cask!`), so a brew-installed Breathbar
  still needs **Open Anyway** once.
- Since Homebrew 6.0.0 non-official taps need explicit trust (`docs/Tap-Trust.md`).
  `brew install --cask guilhermeeng99/tap/breathbar` trusts only that cask.
- On `brew upgrade` Homebrew carries the user's approval forward only when the
  signer is unchanged (`cask/upgrade.rb`, `inherit_user_approval!`): our stable
  DR (SPEC-0024) qualifies. Breathbar updates itself anyway (`auto_updates true`).
- Third-party taps are an unsupported tier (`docs/Homebrew-Security-and-Supply-Chain.md`).

Proposal: **optional, owner's call (O-8), not an M6 exit criterion.** This
departs from the roadmap's "if yes, ship" wording, so Q4 stays open in the
roadmap as "answered: allowed, un-notarized casks still need Open Anyway; ship
the tap? owner decision, O-8" and moves to Resolved only when the owner decides. The agent
commits `packaging/homebrew/breathbar.rb.in` and `scripts/render-cask.sh <version>`
(reads the DMG's line from a downloaded `SHA256SUMS.txt`, fills `version` and
`sha256`, prints the cask). The cask: `url` of the DMG on GitHub Releases,
`name`, `desc`, `homepage`, `livecheck` with `strategy :github_latest`,
`auto_updates true`, `depends_on arch: :arm64`, `depends_on macos: :sonoma`,
`app "Breathbar.app"`, `zap trash:` the paths of §3.10, and `caveats` with the
Open Anyway steps and a README link. **No `postflight` that strips quarantine**:
that would be the bypass Homebrew removed, hidden from the user. Creating
`guilhermeeng99/homebrew-tap`, pushing the cask and each later bump are owner
actions (public). After the owner creates it, the agent uncomments README
Option C and adds `brew uninstall --cask breathbar` (`--zap` for everything).

### 3.8 Release notes fragment and release runbook items

**One owner per artifact.** SPEC-0021's `assemble.sh` is the only generator of
`release-notes.md` and already enforces the CHANGELOG section
(`check-version-sync.sh --tag`). SPEC-0021's `docs/process/releasing.md` is the
only release runbook and holds NFR-9's "release checklist". SPEC-0023 supplies
content to both and no generator or runbook of its own. SPEC-0021 gets a §9 row
recording this (its `release-notes.md` install pointer becomes "the contents of
`packaging/release-notes-install.md`").

`packaging/release-notes-install.md` (< 40 lines, Markdown, no placeholders, so
nothing to render): install (links to the README `#install` and `#first-launch`
anchors, both languages); "first install needs Open Anyway once, updates do
not"; how to verify (`shasum -a 256 -c SHA256SUMS.txt --ignore-missing`,
`codesign --verify … -R=` printing `signature OK`, amended by §3.11; the
SHA-1 itself is SPEC-0021's line); a two-line pt-BR
summary with a link to `README.pt-BR.md`. `check-readme.sh` also checks that
every README anchor the fragment links to exists.

SPEC-0023's items in `docs/process/releasing.md` (a short "Install guide"
subsection the agent adds in this spec's PR):
- *Release-prep PR (agent), first release only:* remove the README "Available
  from v1.0.0" line in both languages.
- *Release-prep PR (agent), every release:* `check-install-script.sh --release`
  passes locally (it also runs in SPEC-0021's `verify` job).
- *After Publish (owner):* the README one-liner over a previously launched
  older version in `/Applications` (quit it first); note any App Management
  prompt ("Terminal was prevented from modifying apps" or similar) and, if seen,
  the agent adds it to the README Updates text; `shasum -c` on the downloads;
  the updater picks it up (SPEC-0022); bump the tap if it exists (O-8).

### 3.9 Owner actions and the M6 exit checklist

> **Amended 2026-12-24:** the table keeps the plan. v1.0.0 was published on
> 2026-12-21 with O-1, O-3a and O-7 not recorded as done
> ([release exception](../roadmap.md#release-exception-v100)). O-3a can no
> longer be met; O-2 is not needed (SPEC-0028 §3.6). O-4 and O-9 run on the
> current version, following `README.md` and `docs/install.md` (English only);
> there is no welcome window (SPEC-0026).

The agent stops before each of these and lists them in `docs/owner-checklist.md`
under "M6 — first public release".

**Release sequence** (one order, the same in SPEC-0021 AC-13 and SPEC-0022
AC-15/AC-16): **before publishing** O-1, O-3a, O-2, O-5, O-6 and O-7 pass (M6
exits 2, 3 and 4 are met here, plus the draft-asset install); **then** O-3
publishes v1.0.0; **after publishing** O-4 checks M6 exit 1 on the published
Latest release (the README links to `/releases/latest` and `install.sh`
resolves it, so exit 1 cannot be checked earlier). A failure in O-4 is fixed
in v1.0.1, never by editing the published v1.0.0. O-8 and O-9 follow O-4.

**Reset O-1** after O-3a, after O-2, after O-5/O-6 and before each of the two
O-4 installs (or revert the VM snapshot): quit Breathbar; move
`/Applications/Breathbar.app` (and `~/Applications/Breathbar.app`), every
`~/Library/*/io.github.guilhermeeng99.breathbar` folder and the LaunchAgents
plist to the Trash; remove the Login Items and Full Disk Access entries.
Without it a later install is an upgrade: the DMG drag asks to Replace, and
`install.sh` stops at step 7 (running) or exits 0 at step 8 ("already
installed") after printing "checksum OK", so AC-11/AC-12 would not be tested.

| # | When | Action | Unblocks |
| --- | --- | --- | --- |
| O-1 | before | Prepare a **clean test environment** (record which): a macOS VM, a second Mac, or a new **admin** account on this Mac after removing `/Applications/Breathbar.app` first (and quitting Breathbar in the owner's session). Not a standard account: it cannot write `/Applications` (fact 6), so the README flow would not be the one tested | AC-11, AC-12, AC-17, screenshots |
| O-3a | before | Release-candidate assets: `scripts/release.sh --tag 1.0.0-rc.1`; SPEC-0021 §3.8's draft check (the draft is **not** published); `gh release download v1.0.0-rc.1 --pattern 'Breathbar_*_aarch64.zip' --pattern SHA256SUMS.txt --dir <dir>/download/v1.0.0-rc.1`; copy `<dir>` into O-1 and run `BREATHBAR_RELEASES_URL=file://<dir> bash scripts/install.sh --version 1.0.0-rc.1` with the real `CERT_SHA1` (no `BREATHBAR_CERT_SHA1` hook). This tests the CI-built zip, CI's `SHA256SUMS.txt` and the real certificate pin. Keep the draft until O-2 is done, then delete or keep it (SPEC-0021 §3.8). Reset O-1 | AC-17 |
| O-2 | before | (Amended §3.11: Gatekeeper shots dropped; panel and menu bar shots only, no quarantined DMG needed.) After O-3a: take the screenshots of §3.6 (panel, menu bar) in a reset O-1, both system languages; review for personal data; reset O-1 | AC-3, AC-10 |
| O-5 | before | Updater: SPEC-0022 AC-15 (`updater-e2e.sh --owner`: the script installs the signed 0.0.0 into `/Applications` with `ditto`, no quarantine, as `scripts/install.sh` does; FDA granted; update from the local server; no Gatekeeper prompt). Done 2026-12-20 | M6 exit 2 (SPEC-0022 AC-15) |
| O-6 | before | Full Disk Access granted before the update is still granted after it, in the same AC-15 run; reset O-1 afterwards. Done 2026-12-20 (SPEC-0019 AC-16) | M6 exit 3 (SPEC-0022 AC-15, SPEC-0019 AC-16) |
| O-7 | before | Requirements sweep ([requirements-sweep-v1.0.md](../process/requirements-sweep-v1.0.md)): every P0/P1 row in `requirements.md` maps to a spec whose pre-publish ACs pass; post-publish ACs (⏭) are tracked under O-4/O-9/O-5b (owner decision 2026-12-21). The agent prepares the table, the owner signs off | M6 exit 4 |
| O-3 | publish | Publish v1.0.0 (only after every "before" row): merge the release-prep PR; `scripts/release.sh --tag 1.0.0`; SPEC-0021 §3.8's draft check (its six assets); **Publish** (not prerelease, set as Latest); confirm `/releases/latest` redirects to `/releases/tag/v1.0.0` | O-4, O-8, O-9; SPEC-0021 AC-13 |
| O-4 | after | (Amended §3.11: "via the DMG" now means the manual zip + `xattr` path, zip downloaded with `curl -fLO` as the README says; also confirm Safari's default on macOS 27 unzips and deletes a downloaded zip, as the README warns.) Reset O-1, then install via the DMG following only `README.md` (English: no Replace prompt, welcome window on first run); reset O-1 again, then install via the one-liner following only `README.pt-BR.md`, which must end with "Breathbar 1.0.0 is installed" (not "already installed"); swap languages if time allows. Note any step that was unclear. This is the first run of the real HTTPS download path | M6 exit 1, AC-11, AC-12 |
| O-5b | later | When v1.0.1 is public: SPEC-0022 AC-16 (v1.0.0 → v1.0.1 through the real endpoint, no Gatekeeper prompt, FDA kept). Confirmation only, not an exit gate | SPEC-0022 AC-16 |
| O-8 | after | Optional: decide on Homebrew (closes Q4 in the roadmap either way); if yes, create `guilhermeeng99/homebrew-tap`, push the rendered cask, test `brew install --cask guilhermeeng99/tap/breathbar` in O-1 | Q4 |
| O-9 | after | Uninstall in O-1 following the README; nothing named `io.github.guilhermeeng99.breathbar` left in the listed places | AC-13 |

### 3.10 Uninstall (README text, both languages)

1. Panel › Settings: turn off **Open at login** (removes the Login Items entry;
   SPEC-0016). Then panel › **Quit Breathbar**.
2. Drag `/Applications/Breathbar.app` to the Trash.
3. Optional, to remove settings and history too: in Finder, Go › Go to Folder,
   and move to the Trash, if present:
   `~/Library/Application Support/io.github.guilhermeeng99.breathbar`,
   `~/Library/Logs/io.github.guilhermeeng99.breathbar`,
   `~/Library/Caches/io.github.guilhermeeng99.breathbar`,
   `~/Library/WebKit/io.github.guilhermeeng99.breathbar`, and
   `~/Library/LaunchAgents/io.github.guilhermeeng99.breathbar.plist` (exists
   only if SPEC-0016's fallback was used). The implementation confirms this list
   against a real install (AC-13) and the cask's `zap` uses the same list.
4. Optional: System Settings › Privacy & Security › Full Disk Access, select
   Breathbar, press **−**; Notifications: it disappears with the app.

Finder and Trash, not `rm -rf`, so a slip can be undone.

### 3.11 Amendment: the terminal installer leads, macOS 27 Gatekeeper (2026-12-20)

This section overrides §3.3 (Install paths, First launch), the Gatekeeper
shots of §3.6 and the DMG half of O-2/O-4 (§3.9) wherever they disagree.

**Evidence** (owner's Mac, 2026-12-20, macOS 27.0.1 `26A434`, Gatekeeper
setting "App Store & Known Developers", the default; draft release
`v0.1.0-rc.1`, signed with the project identity, certificate SHA-1
`837aebe8…45fa`, not notarized):
1. **DMG from a browser.** Downloaded in Chrome (`com.apple.quarantine` set;
   SHA-256 equal to `SHA256SUMS.txt`) and opened with a double-click in
   Finder. macOS showed a "Not Opened"-style dialog with **Done** and moved the
   DMG to the Trash by itself: the Trash entry
   `Breathbar_0.1.0-rc.1_aarch64.dmg 10-40-26-477 PM.dmg` carries the moment of
   opening, before the owner pressed Done. Twice, same result.
   `spctl --assess --type open --context context:primary-signature` on the
   DMG: rejected, origin "Breathbar Self-Signed Code Signing";
   `syspolicy_check distribution`: "Notary Ticket Missing" (Fatal).
2. **Zip from a browser.** Downloaded in Chrome, extracted by Archive Utility
   (quarantine propagated to `Breathbar.app`), moved to `/Applications`,
   opened: the app ran briefly under App Translocation, macOS showed the same
   dialog (owner pressed Done) and moved the app to the Trash
   (`Breathbar 10-41-57-843 PM.app`).
3. In both cases System Settings › Privacy & Security › Security showed **no**
   "Open Anyway" button and no blocked-app message (checked after reopening
   System Settings).
4. **Terminal installer.** `BREATHBAR_RELEASES_URL=file://<dir> bash
   scripts/install.sh --version 0.1.0-rc.1`, with the zip and
   `SHA256SUMS.txt` fetched by `gh` (so no quarantine), printed "checksum OK",
   "signature OK", "Breathbar 0.1.0-rc.1 is installed". The installed app has
   only `com.apple.provenance`, launched with no prompt, showed the onboarding
   (fixed footer layout, "Get started" fully visible), and its log was
   normal. `spctl --assess` on it says rejected, which does not matter without
   quarantine.

**Conclusion.** On macOS 27 the "download in a browser, then Open Anyway" path
of §3.3 does not work for an un-notarized app: Gatekeeper trashes the item and
offers no Open Anyway. That matches the owner's original intent (2026-12-19:
people who want it install it from the terminal, downloading the release from
GitHub). Notarization stays out: no Apple Developer account is a firm owner
decision (ADR-0011, consequences update of 2026-12-20).

**New rule.**
- Both READMEs lead with the terminal one-liner (§3.4) as **the** primary,
  recommended path: it is the first command of the Install section, before
  anything else, with a short "why Terminal" paragraph (not notarized because
  the project is free; a browser marks downloads as quarantined; macOS 27
  trashes such an app; the script's downloads carry no quarantine, fact 2).
- The browser path survives only as **Manual install** (new anchor
  `manual-install`, between `install` and `first-launch`): download the
  **zip** (not the DMG) with `curl -fLO` (Chrome or Firefox also work; not
  Safari, whose default "Open safe files after downloading" unzips the
  download and deletes the zip, so there is nothing left to checksum); check
  `shasum -a 256 -c SHA256SUMS.txt --ignore-missing`; extract; move to
  Applications; run `codesign --verify --strict --deep -R='identifier
  "io.github.guilhermeeng99.breathbar" and certificate root = H"<sha1>"'
  /Applications/Breathbar.app && echo 'signature OK'`, which must print
  `signature OK` (not `codesign -d -r-`, which only prints the requirement
  stored in the signature and checks nothing; any signer can embed a matching
  explicit requirement; `check-readme.sh` requires the `--verify` form);
  then, **before the first open**, run exactly
  `xattr -dr com.apple.quarantine /Applications/Breathbar.app` (allow the App
  Management prompt if one appears). The README says why in plain words: the
  app is signed but not notarized because the project is free; macOS 27 would
  otherwise move it to the Trash; this is the same thing the installer does
  (§3.4 step 10); run it only on a bundle whose checksum and signature were
  checked.
- The READMEs explicitly say **not** to change "Allow applications from" and
  **not** to turn off Gatekeeper (`spctl --master-disable`). They never
  suggest either.
- "Open Anyway" is mentioned only as something older macOS versions may show,
  which cannot be relied on (macOS 27 shows none). No README step depends on
  it.
- **First launch** keeps its anchor and becomes short: no Dock icon, look in
  the menu bar, the welcome window; if macOS says "Not Opened" and trashes
  the app, see the error table.
- The error table gains a last row, marked as a macOS message: "Breathbar"
  Not Opened and the app (or DMG) moved to the Trash → no need to restore it
  from the Trash; run the one-liner (or Manual install from step 1).
- Updates (SPEC-0022) are unchanged: the in-app updater writes no quarantine,
  so updates install with no Gatekeeper prompt. Uninstall is unchanged.
- `packaging/release-notes-install.md` follows the same order: one-liner
  first, then the manual zip + `xattr` path.

**The DMG asset: kept for now, not offered first.** It still has uses: the
Homebrew cask's `url` points to it (§3.7), SPEC-0021's `assemble.sh` checks
compare the app inside it with the zip and the tar.gz, and a DMG fetched with
`curl` or `gh` (no quarantine) opens normally. A browser-downloaded DMG needs
one more step than the zip (`xattr -d com.apple.quarantine <dmg>` before
opening it, then the app steps), so the README mentions it only at the end of
Manual install, with that step, and never in the Install section
(`check-readme.sh` fails on a `.dmg` there). Removing it from the release is
SPEC-0021 scope and is not done here (§8 follow-up).

**Homebrew (§3.7, Q4).** Homebrew always quarantines cask downloads and has no
`--no-quarantine`, so on macOS 27 a tapped un-notarized cask is expected to be
trashed the same way, and the caveat "press Open Anyway" in the template is
wrong. Not changed here (the tap does not exist); O-8 must re-test before any
tap ships (§8 follow-up).

**Checks.** `check-readme.sh` now requires the anchors `install
manual-install first-launch updates verify uninstall` in that order (§3.5 is
amended accordingly), that the first fenced command after the `install`
anchor is the one-liner, and that the Install section names no `.dmg`.

**Owner steps (§3.9).** O-2: the three Gatekeeper shots cannot be taken on
macOS 27 (there is only the dialog, and no Open Anyway pane) and are dropped;
the panel and menu bar shots stay. O-4: the DMG install is replaced by the
manual zip + `xattr` path following `README.md`; the one-liner follows
`README.pt-BR.md`. AC-3 and AC-11 change with them (§4).

## 4. Acceptance criteria

Since 2026-12-22 (SPEC-0028) there is one README, in English, and the long guide
is `docs/install.md`. Where an AC says "both READMEs", read `README.md` and
`docs/install.md`; `check-readme.sh` checks these two.

- [x] AC-1: Both READMEs have the anchors `install`, `manual-install`
      (§3.11), `first-launch`, `updates`, `verify`, `uninstall`, in that order, before sections with the same steps
      and commands; `check-readme.sh` passes in CI.
- [x] AC-2: The one-liner in both READMEs is byte-identical and points to
      `scripts/install.sh` on `main`; the "read it first" variant is next to it.
- [x] AC-3: ~~First launch shows the three Gatekeeper screenshots per language
      with alt text~~ (dropped, §3.11: macOS 27 has no Open Anyway pane to
      shoot). Now: the app screenshots of §3.6 (panel, menu bar) are shown
      with alt text. (Met on 2026-12-22 by the rendered pictures of SPEC-0028
      §3.6, §7.)
- [x] AC-4: `install.sh` is bash 3.2 compatible, < 200 lines, everything in
      `main()`, and passes `check-install-script.sh`.
- [x] AC-5: `test-install.sh` passes every case of §3.4 on macos-26 in the Rust
      job.
- [x] AC-6: A checksum or signature failure leaves `--dir` exactly as before
      (listing and modification times compared in the test).
- [x] AC-7: The script never calls `sudo`, `kill`, `pkill` or `osascript`, and
      refuses while the current user's Breathbar runs (`pgrep -U`).
- [x] AC-8: Test hooks are ignored unless the base URL is `file://` (test case).
- [x] AC-9: `CERT_SHA1` in `install.sh` and the SHA-1 printed in both READMEs
      equal `shasum -a 1 packaging/macos/breathbar-codesign.cer`, or are `UNSET`
      / hidden while it does not exist.
- [x] AC-10: All README images exist, are referenced, ≤ 400 KB, show no personal
      data (owner check).
- [ ] AC-11 (**after publishing**, does not block O-7): On the clean environment, the manual path (zip with `curl -fLO`,
      checksum, `codesign --verify … -R=` printing `signature OK`, `xattr -dr`
      before the first open, §3.11) works by
      following only the README (owner, O-4). Was: the DMG path.
- [ ] AC-12 (**after publishing**, does not block O-7): On the clean environment, the one-liner installs, prints "checksum
      OK", and Breathbar opens with no Gatekeeper prompt (owner, O-4).
- [ ] AC-13 (**after publishing**, does not block O-7): Following Uninstall leaves no Breathbar file in the listed places
      and no Login Items entry (owner, O-9); the list matches what a real
      install created.
- [x] AC-14: `packaging/release-notes-install.md` exists, every README anchor it
      links to exists (`check-readme.sh`), and SPEC-0021's `assemble.sh` dry run
      shows it in `release-notes.md`.
- [ ] AC-15: `render-cask.sh` output passes `ruby -c` and `brew style <file>`
      (agent, scratch folder; no tap created), has no `postflight`; `brew audit
      --cask --online` runs in the owner's tap (O-8; **after publishing**,
      optional, does not block O-7).
- [x] AC-16: The roadmap records the §3.7 answer under Q4, which stays open
      until O-8; `docs/process/releasing.md` has SPEC-0023's items (§3.8); the
      owner checklist's M6 section exists; SPEC-0021 has the §9 row on notes
      and runbook ownership.
- AC-17 (**not met**, closed 2026-12-24: v1.0.0 was published on 2026-12-21
      with no recorded run, so it can no longer be met; O-4 tests the install of
      the public version instead): Before v1.0.0 is published, on the clean environment, the
      `v1.0.0-rc.1` **draft's** zip and `SHA256SUMS.txt` (downloaded by the
      owner with `gh release download`) install with
      `BREATHBAR_RELEASES_URL=file://<dir> install.sh --version 1.0.0-rc.1`
      and the real `CERT_SHA1` (no certificate hook): "checksum OK", signature
      accepted, version 1.0.0-rc.1 installed (owner, O-3a). No rc is
      published.
- [x] AC-18: Upgrading over an existing install and a stale staging dir both
      succeed, and a failed final `mv` restores the old app (`test-install.sh`).

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1, AC-2, AC-9 | `check-readme.sh`, `check-install-script.sh` in CI | yes |
| AC-4, AC-7 | `check-install-script.sh` (grep rules, `bash -n`), `/bin/bash` 3.2 run in test | yes |
| AC-5, AC-6, AC-8, AC-18 | `test-install.sh` in the Rust job | yes |
| AC-14 | `check-readme.sh` (anchors); SPEC-0021 `dry-run-local.sh` output reviewed | partly |
| AC-15 | agent: `ruby -c`, `brew style` on the rendered file in the scratch folder; owner: `brew audit` in the tap | no |
| AC-3, AC-10 | owner screenshots + agent review of names and alt text | no |
| AC-11, AC-12, AC-13, AC-17 | owner on the clean environment (O-3a, O-4, O-9) | no |
| AC-16 | review | no |

## 6. Risks and open questions

- **macOS wording changes.** Apple renames panes and buttons between versions
  (macOS 27 here). Text follows the screenshots, which record the macOS version
  in the alt text; the release checklist re-checks on the current macOS.
- **`curl | bash` trust.** Mitigated by the read-first variant, the `main()`
  guard, reviewed `main`, and the certificate pin (step 6), which a compromised
  release asset alone cannot pass. A compromised repository can; the README says
  the script is short so people can read it.
- **English-only script messages.** Accepted for v1.0; the pt-BR README lists
  each message. Revisit if issues show confusion.
- **Contract drift with SPEC-0021** (asset names, `SHA256SUMS.txt`): §3.1;
  `check-install-script.sh --release` in SPEC-0021's `verify` job catches a
  mismatch before publishing.
- **Homebrew could tighten third-party taps later.** The cask is optional and
  not in the README until the tap exists; dropping it costs one README edit.
- **Clean environment as a second account** shares `/Applications` (admin-only
  write, fact 6), the running processes and the system's Gatekeeper policy. A
  standard account cannot follow the README, and a leftover
  `/Applications/Breathbar.app` would turn a fresh install into "already
  installed" or a Replace prompt. Hence O-1 requires a VM, a second Mac, or a
  new admin account after the owner removes the app and quits it; the
  running-app check only looks at the current user (`pgrep -U`), and the tests
  use their own process name. Quarantine, TCC and Login Items are per user.
  Recorded in §7.
- **Real HTTPS path first run on v1.0.0.** Nothing is published before
  v1.0.0 (SPEC-0021 §3.8), and test hooks are `file://` only, so the real
  download path (tag resolution through `/releases/latest`, GitHub asset URLs
  over HTTPS) is first run by O-4 on the published v1.0.0. O-3a narrows the
  gap: it runs the same script on the CI-built assets, CI's
  `SHA256SUMS.txt` and the real certificate pin, leaving only URL resolution
  and transport untested. A failure in O-4 is fixed in v1.0.1, never by an
  edit of the published release.
- **Update over an existing app in `/Applications`.** macOS App Management can
  block Terminal from changing an app bundle. The rename-swap of step 9 never
  leaves no app in place, and the owner's post-release check records any prompt
  for the README.
- **Review decisions (2026-12-20).** Notes generator and runbook: SPEC-0021 owns
  both (chosen over SPEC-0021 calling a SPEC-0023 renderer, to keep one
  generator next to the asset list). Q4: kept open rather than putting the tap
  in M6 scope, because shipping it is an owner decision with a public repo.

## 7. Verification

Agent part, 2026-12-20, on this Mac (macOS 27, arm64, `/bin/bash` 3.2.57).
Every install ran against **local fake releases** served through `file://`
from a temp folder, into temp `--dir` folders: no network, no GitHub release,
nothing written to `/Applications`, no quarantine removed from a real app.

| AC | Result | Evidence |
| --- | --- | --- |
| AC-1 | **Pass** (CI step added) | `bash scripts/check-readme.sh`: both READMEs `install first-launch updates verify uninstall`, links, alt text, fragment anchors. Negative run on a copy (missing image, no alt, removed anchor, 500 KB image): each fails |
| AC-2 | **Pass** | The one-liner is byte-identical in both READMEs (`grep -c` = the same 1 line each), `main` branch URL, read-first variant right after it |
| AC-3 | **Pass** (2026-12-22, SPEC-0028) | `README.md` shows `docs/images/readme/hero-light.png` / `hero-dark.png`: the menu bar glyph and the real panel, with alt text; `check-readme.sh` fails without alt text (CI Frontend). Before: 2026-12-20, image lines in HTML comments waiting for O-2; Gatekeeper shots dropped (§3.11) |
| AC-4 | **Pass** | `install.sh` 199 lines, run by `/bin/bash` 3.2 in every test, everything in `main()`; `check-install-script.sh` all PASS (negative run on a copy: a top-level `sudo` line fails three checks) |
| AC-5 | **Pass** (23/23 locally and in CI) | `bash scripts/test-install.sh` on this Mac; it runs as the last step of the Rust job. 2026-12-20, CI on `main`: run [50695919052](https://github.com/guilhermeeng99/breathbar/actions/runs/50695919052) (head `5052245`, #50), Rust job 156433552418 on image `macos-26-arm64` 20261215.0569.1, step "Run bash scripts/test-install.sh" success with `23 passed, 0 failed` (every §3.4 case listed as PASS). Same result in run [50691533946](https://github.com/guilhermeeng99/breathbar/actions/runs/50691533946) (`6a6995c`, #46), job 156419713737. `install.sh` and `test-install.sh` have not changed since #38 |
| AC-6 | **Pass** | Corrupt zip, missing zip line, ad-hoc signature, wrong bundle id, missing release, running app, read-only dir: `find … stat -f '%N %m %c %p'` of `--dir` identical before and after |
| AC-7 | **Pass** | `check-install-script.sh` word check (`sudo eval kill pkill killall osascript`), `pgrep -x -U`; test: a process with the case's own name → "Breathbar is running", none → install passes |
| AC-8 | **Pass** | Test sources the script with an `https://` base URL and all three hooks set: URL, `CERT_SHA1`, process name, `--proto` unchanged |
| AC-9 | **Pass** | First in the `UNSET` state (no certificate: both READMEs kept the SHA-1 line in a comment; `--release` failed as designed). 2026-12-20, after SPEC-0024's owner step: `CERT_SHA1=837aebe81bc46485be5924fcbf434da4593345fa` = `shasum -a 1 packaging/macos/breathbar-codesign.cer`, both READMEs print it; `check-install-script.sh` and `--release` pass |
| AC-10 | **Pass** (2026-12-22, SPEC-0028) | Two pictures, 166,746 and 163,711 bytes, both referenced (`check-readme.sh`, CI Frontend). No personal data: rendered from the website's demo with made-up apps and numbers (SPEC-0028 §3.6), and both were looked at on 2026-12-24 |
| AC-11, AC-12 | After publishing (do not block O-7); owner (O-4) | 2026-12-20, on `v0.1.0-rc.1` (draft, owner's Mac, macOS 27.0.1): the browser DMG and browser zip paths **fail** as §3.3 wrote them (trashed, no Open Anyway; §3.11 evidence 1–3), hence §3.11. The installer path (AC-12's core) passed from a `file://` copy: "checksum OK", "signature OK", installed, launched with no prompt, onboarding shown (§3.11 evidence 4). O-4 on the public version still pending |
| AC-13 | After publishing (do not block O-7); owner (O-9); list partly confirmed | This Mac's debug/dev builds created exactly `~/Library/{Application Support,Caches,Logs,WebKit}/io.github.guilhermeeng99.breathbar` (listed only, nothing removed); no `Preferences` plist. LaunchAgent path from SPEC-0016 §3.6 |
| AC-14 | **Pass** | Fragment exists, < 40 lines, no placeholders, anchors checked. After rebasing on SPEC-0021 (#33): `scripts/release/dry-run-local.sh` on this Mac printed `NOTE  install part: packaging/release-notes-install.md` and `all release checks passed (dry run)`; every line of the fragment appears in the generated `release-notes.md` (`diff` shows no fragment line missing) |
| AC-15 | **Agent part pass**; owner `brew audit` (O-8, after publishing, optional; does not block O-7) | `render-cask.sh 1.0.0` on a fake `SHA256SUMS.txt` in the scratch folder: `ruby -c` Syntax OK, `brew style` no offenses (after two fixes: no "Mac" in `desc`, `depends_on macos: :sonoma`), no `postflight`; rejects an rc version and a missing DMG line. No tap created |
| AC-16 | **Pass** | Roadmap Q4 row records the answer and stays open; `docs/process/releasing.md` "Install guide (SPEC-0023)" section; owner checklist "M6 — first public release"; SPEC-0021 §9 row |
| AC-17 | **Not met** (O-3a not recorded before publishing) | The `file://` path and `--version 1.0.0-rc.1` are covered by the test with a throwaway certificate. 2026-12-20: the same run on the `v0.1.0-rc.1` draft's CI-built zip and `SHA256SUMS.txt` with the real `CERT_SHA1` passed on the owner's Mac (§3.11 evidence 4); the `1.0.0-rc.1` run in a clean O-1 was not recorded before v1.0.0 was published on 2026-12-21 ([release exception](../roadmap.md#release-exception-v100)) |
| AC-18 | **Pass** | Tests: upgrade 0.9.0 → 1.0.0, stale `.installing`, an interrupted swap (only `.old` left) recovered, and a forced failure of the final `mv` (a shell function override) restores 0.9.0 with nothing left over |

Other checks: `bash -n` on every new script; `ruby -ryaml` loads `ci.yml`;
`bun install --frozen-lockfile`, `typecheck`, `test` (632 passed), `build`
pass. No Rust or `tauri.conf.json` change, so cargo was not run.
After rebasing on `main` (SPEC-0019, 0015, 0016, 0021): `test` 727 passed,
`build` pass; `cargo fmt --check`, `clippy -D warnings`, `cargo test` (492
passed); `check-install-script.sh`, `check-readme.sh`, `test-install.sh`
(23/23) and `scripts/release/check-version-sync.sh` pass.

## 8. Implementation log

- **Contract with SPEC-0021 (§3.1):** unchanged. SPEC-0021 is approved but not
  implemented: `docs/process/releasing.md` did not exist, so this PR creates
  it with only the "Install guide (SPEC-0023)" section and a header saying
  SPEC-0021 writes the rest. `assemble.sh` already plans to include
  `packaging/release-notes-install.md` verbatim.
- **Fragment links are absolute** (`https://github.com/…/blob/main/README.md#install`):
  a release body on GitHub does not resolve repository-relative links.
  `check-readme.sh` extracts `README(.pt-BR).md#anchor` from them.
- **Interrupted swap:** besides the stale `.installing`, step 8 first moves a
  lone `.Breathbar.app.old` back to `Breathbar.app` (a run stopped between the
  two renames), so the downgrade and same-version checks see the real old app.
  Not in §3.4; covered by a test.
- **Signature messages:** the requirement check pins the bundle id too, so a
  wrong id fails at `codesign -R` with the generic "not signed by the Breathbar
  project certificate" message; the Info.plist id/version checks remain as a
  second line.
- **Running-process fixture:** a copy of `/bin/sleep` under another name is
  killed at launch (SIGKILL) on macOS 27, so the test compiles a tiny sleeper
  with `clang` instead.
- **`version_key`** forces base 10 (`10#`), so a version part like `08` is not
  read as octal.
- **`check-install-script.sh`** also checks: the last line is the `main` guard;
  no top-level command outside functions (assignments without command
  substitution only); `BUNDLE_ID` equals `tauri.conf.json`; no bash 4 features.
- **Code review fixes (2026-12-20):** the owner checklist and §3.9 now define
  "reset O-1" and require it after O-3a, O-2 and O-5/O-6 and before each of
  the two O-4 installs; O-4's one-liner must end with "Breathbar 1.0.0 is
  installed". O-2 moved after O-3a and takes the Gatekeeper shots from the rc
  draft's DMG downloaded in a browser or sent by AirDrop (`SHOTS.md` says
  why). `check-install-script.sh` skips one-line functions whole (they hid
  the lines after them), accepts only `NAME=value` assignments (quoted or
  space-free values), and self-tests on fixtures (a command after a one-line
  function, `X=1 cmd`, command substitutions). Both READMEs name
  `~/Applications` in Verify and Uninstall, and their error tables now cover
  not configured, connection/download, Apple silicon/macOS 14, "is not
  Breathbar", "could not move the old … aside" and the leftover `.old`
  warning. The usage errors (`--version`, `--dir`, unknown argument), the
  missing-tool and extraction errors and "could not restore/remove a stale"
  are still left to the one-line message itself.
- **Rebase on SPEC-0021 (2026-12-20):** SPEC-0021 merged first and wrote the
  whole runbook, with a placeholder `## 8. Install guide (SPEC-0023)`; this
  spec's items replaced that placeholder (its own header paragraph, written
  for "SPEC-0021 not landed yet", was dropped), and the owner checklist link
  became `releasing.md#8-install-guide-spec-0023`. The owner checklist keeps
  SPEC-0021's "Release" section and its admin-account steps; its "Each release"
  item now points to "M6 — first public release" and the runbook's After
  Publish items, and the Homebrew line is O-8. `ci.yml` Frontend runs
  `check-version-sync.sh` (SPEC-0021), then `check-readme.sh` and
  `check-install-script.sh`. `release.yml`'s `verify` now runs
  `check-install-script.sh --release` instead of skipping it.
- **CI fix, `test-install.sh` (2026-12-20, PR #34):** the first CI run failed
  in the Rust job at "fake releases": on the hosted macos-26 runner
  `codesign --keychain <test keychain> -s <sha1>` printed `<sha1>: no identity
  found`, although `security find-identity -p codesigning` listed the identity
  in that keychain (`CSSMERR_TP_NOT_TRUSTED`, as locally, where it signs). The
  runner's codesign only finds identities in keychains on the search list. The
  test now prints codesign's error and the identities on failure, and when
  `GITHUB_ACTIONS=true` it prepends the test keychain to the user search list
  (as `ci-import-signing-identity.sh` does) and restores the saved list in
  `restore_list`, before the final unchanged-search-list check and in the EXIT
  trap. Off Actions nothing changed: the search list is never touched.
- **`brew style`** installed Homebrew's own style gems (rubygems, into
  Homebrew's vendor folder) on first use. No GitHub release contacted.
- **Homebrew source re-check:** `cask/audit.rb:644` still returns early for
  non-official taps; the approval carry-over lives in `cask/quarantine.rb`
  (§3.7 named `cask/upgrade.rb`).
- **macOS 27 Gatekeeper amendment (2026-12-20, §3.11):** both READMEs, the
  release-notes fragment, `check-readme.sh` (six anchors, one-liner first, no
  `.dmg` in Install), ADR-0011 (consequences update), the owner checklist
  (O-2, O-4, SPEC-0022 AC-15 steps), `SHOTS.md`, `docs/process/releasing.md`
  §4 (draft check installs with the installer or the manual path, not Open
  Anyway), `docs/process/code-signing.md`, the roadmap (M6 exit 1, Q4),
  SPEC-0022 §3.8/AC-15 and the `updater-e2e.sh --owner` prompt. Not verified
  yet: the manual zip + `xattr` path itself on a browser download (O-4).
  **Follow-ups, other specs' scope:** (1) SPEC-0021: decide whether the DMG
  stays a release asset (the cask and the `assemble.sh` cross-check use it);
  its `assemble.sh` fallback install text (used only without this fragment)
  and §3.7/§3.8 still say "Open Anyway". (2) Homebrew (§3.7, O-8): the cask
  caveat says "Open Anyway"; re-test a quarantined cask install on macOS 27
  before shipping a tap, and change or drop the cask then.
  Checks run for the amendment: `check-readme.sh` (plus a negative run on a
  copy: a `.dmg` in Install and a changed one-liner each fail),
  `check-install-script.sh` and `--release`, `test-install.sh` (23/23),
  `bash -n` on the changed scripts, `bun install --frozen-lockfile`,
  `typecheck`, `test` (879 passed), `build`.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | — |
| 2026-12-20 | Revised after independent review | O-1 needs a VM, second Mac or admin account without an installed app; standard users use `--dir ~/Applications`; `pgrep -U` and a file://-only process-name hook; `--version` accepts `-rc.N`, new O-3a and AC-17 (prerelease install before v1.0.0); O-3 follows SPEC-0021 (`release.sh --tag`, draft check, Publish, six assets); release notes and runbook owned by SPEC-0021, SPEC-0023 supplies `release-notes-install.md` and runbook items (render script and `release-checklist.md` dropped, AC-14 reduced); Q4 stays open until O-8; README sections use fixed language-neutral anchors; step 9 swaps by rename with rollback, new upgrade and stale-staging tests (AC-18) |
| 2026-12-20 | Cross-spec consistency pass (M5/M6) | No rc is ever published (SPEC-0021 §3.8): §3.1 tag and release-state rows, §3.4 step 2, O-3a and AC-17 rewritten to install the **draft's** assets (`gh release download`) through `BREATHBAR_RELEASES_URL=file://` with the real `CERT_SHA1`, §6 risk now says the real HTTPS path is first run by O-4 on v1.0.0; one release sequence shared with SPEC-0021 AC-13 and SPEC-0022 (before publishing: O-1, O-2, O-3a, O-5 = SPEC-0022 AC-15 for exits 2/3, O-6, O-7 exit 4; then O-3 publish; after: O-4 exit 1, fixes in v1.0.1; O-5b = SPEC-0022 AC-16 confirmation) (§3.9); `check-install-script.sh --release` runs in SPEC-0021's `verify` job (§3.1, §3.5, §3.8, §6); screenshot rule stated once and shared with SPEC-0019/0020 (§3.6) | Verified cross-spec findings (published-prerelease blocker, opposite owner order, guard job, screenshot rule) |
| 2026-12-20 | Implementation (agent part) | `docs/process/releasing.md` created by this spec with only its section, since SPEC-0021 is not implemented yet; fragment links absolute; step 8 also recovers a lone `.Breathbar.app.old`; shot list in `docs/images/readme/SHOTS.md`; Homebrew approval code is in `cask/quarantine.rb` (§7, §8) |
| 2026-12-20 | Code review fixes | "Reset O-1" defined in §3.9 and required after O-3a, O-2 and O-5/O-6 and before each O-4 install; O-4 one-liner must end with "Breathbar 1.0.0 is installed"; O-2 moved after O-3a, Gatekeeper shots from a browser- or AirDrop-downloaded rc draft DMG; §3.5 top-level guard handles one-line functions and strict assignments, with a self-test; READMEs cover `~/Applications` in Verify/Uninstall and list more installer messages (§8) | Verified code review findings |
| 2026-12-20 | Certificate committed (SPEC-0024 owner step) | `CERT_SHA1` set, README "verify" lines shown in both languages; AC-9 re-verified in the configured state |
| 2026-12-20 | Amendment §3.11: terminal installer leads (macOS 27 Gatekeeper) | Owner's test of `v0.1.0-rc.1`: browser-downloaded DMG and zip are moved to the Trash with no Open Anyway on macOS 27; the installer works. One-liner first, manual zip + `xattr` path, never disable Gatekeeper; new `manual-install` anchor; Gatekeeper shots dropped; AC-1, AC-3, AC-11 and O-2/O-4 amended; DMG kept as an asset (follow-up in §8) |
| 2026-12-20 | Review fixes to §3.11 | The manual signature step and Verify use `codesign --verify --strict --deep -R='<DR>' … && echo 'signature OK'` (a real check, like `install.sh`), not `codesign -d -r-`, which only prints the stored requirement; `check-readme.sh` requires it. Manual download is `curl -fLO` first (Safari's default unzips and deletes the zip); owner AC-15/O-5 turn off Safari's "Open safe files after downloading" or use Chrome; O-4 confirms the Safari behaviour | Verified review findings |
| 2026-12-20 | O-7 follow-up: AC-5 ticked from CI on `main` (run 50695919052, Rust job, `23 passed, 0 failed` on macos-26) | Requirements sweep v1.0, agent checks still open |
| 2026-12-21 | AC-11, AC-12 (O-4), AC-13 (O-9) and AC-15's owner part (O-8) marked "after publishing" in §4 and §7 (no tick); status lists the pre-publish steps (AC-3, AC-10, AC-17) apart from them | Owner approved the O-7 rule: O-7 needs every P0/P1 to map to a spec whose pre-publish ACs pass; post-publish ACs are tracked under O-4/O-9/O-5b ([requirements sweep](../process/requirements-sweep-v1.0.md)) |
| 2026-12-21 | §3.9: O-2 loses the leftover Gatekeeper-shot clause; O-5 describes AC-15 as run (`ditto` install, no quarantine) and O-5/O-6 marked done 2026-12-20; O-7 uses the owner's rule of 2026-12-21 (pre-publish ACs pass, post-publish ACs under O-4/O-9/O-5b) | Docs refresh: the table still described the pre-#47 method and the old "Done spec" gate |
| 2026-12-22 | §3.6 and the README parts changed by [SPEC-0028](SPEC-0028-website.md): rendered pictures instead of owner shots, a short `README.md`, the long guide in `docs/install.md`, no Portuguese README (row added on 2026-12-24) | Owner decision, 2026-12-22 |
| 2026-12-24 | §3.4 steps 2 and 3: the result of each `curl` is checked, not only its exit code; two new cases in `test-install.sh` (25 in all) | Post-release audit: on macOS 27.3.1 a missing version ended in an awk error, and the "missing release fails" case of AC-5 failed |
| 2026-12-24 | AC-3 and AC-10 ticked with the pictures of SPEC-0028 as evidence; AC-17 closed as not met; §3.9 says how v1.0.0 was really published; header and §7 follow | Post-release audit; [release exception](../roadmap.md#release-exception-v100) |
