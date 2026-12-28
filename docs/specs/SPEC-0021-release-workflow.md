# SPEC-0021: Release workflow

| Field | Value |
| --- | --- |
| Status | In progress (AC-1 to AC-12 pass; v1.0.0, v1.0.1 and v1.0.2 were published with this workflow, 2026-12-21, 2026-12-22 and 2026-12-27; only AC-13 is open: it waits for O-7 and O-4, see the [release exception](../roadmap.md#release-exception-v100)). Approved (autonomous mode, 2026-12-20) |
| Milestone | M6 |
| Requirements | NFR-9 (signed release, SHA-256 checksums), FR-65 (the release side only: signed updater artifacts and `latest.json`; the in-app updater is SPEC-0022) |
| Related ADRs | [ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md), [ADR-0002](../architecture/decisions/0002-distribution-outside-app-store.md) |
| Depends on | SPEC-0001 (versions, bundle id), SPEC-0003 (`ci.yml`, ruleset, SHA pinning), SPEC-0024 (identity, `signing` environment, `ci-import-signing-identity.sh`, `check-signature.sh`, CI signing order). **Consumed by** SPEC-0022 (pubkey, endpoint, `latest.json`), SPEC-0023 (asset names, `SHA256SUMS.txt`) |
| Branch / PR | `spec/0021-release-workflow` / #33 |
| Created / Done | 2026-12-20 / — |

## 1. Summary

Pushing a tag `vX.Y.Z` builds Breathbar for Apple silicon on GitHub Actions,
signs it with the project's self-signed certificate (SPEC-0024, no
notarization, ADR-0011), and attaches to a **draft** GitHub Release: a DMG, a
zip, the updater archive with its minisign signature, `latest.json` and
`SHA256SUMS.txt`. The owner reviews the draft and publishes it; nothing becomes
public by itself. A version-sync check keeps `package.json`, `Cargo.toml`,
`Cargo.lock`, `tauri.conf.json` and the tag equal, and `scripts/release.sh`
bumps them. A dry-run path builds the same artifacts **without any secret**
(ad-hoc signature, throwaway updater key) on every PR that touches the release
files and on the agent's Mac, so the whole pipeline is proven before the owner
pushes the first tag. Before v1.0.0 nothing is published (roadmap release
policy): a tag only ever produces a draft, and the spec is done only with the
v1.0.0 release (AC-13).

## 2. Scope

**In scope**
- `.github/workflows/release.yml` (tag release + dry run); `.github/rulesets/release-tags.json`.
- `scripts/release.sh` (bump; `--tag` for the owner), `scripts/create-updater-key.sh`
  (owner's one command + `--self-test`), `scripts/release/{check-version-sync,bundle,assemble,dry-run-local}.sh`.
- `tauri.conf.json`: `plugins.updater.pubkey` (after the owner step).
- A version-sync step in `ci.yml`'s *Frontend* job (job name unchanged).
- Docs: `docs/process/releasing.md` runbook (the only release runbook, with a
  section for SPEC-0023's items), owner checklist, AGENTS.md line.
- The release-notes generator (`assemble.sh`), which includes SPEC-0023's
  `packaging/release-notes-install.md` fragment, and the hook that runs
  SPEC-0023's `scripts/check-install-script.sh --release` in the `verify` job.

**Out of scope**
- The updater plugin, endpoints config, UI and key rotation (SPEC-0022).
- README install guide, terminal install script, Homebrew tap and roadmap Q4
  (SPEC-0023). Homebrew 5 removed `--no-quarantine` and wants official casks to
  pass Gatekeeper (review.md); that decision is not made here.
- Notarization, Developer ID, `APPLE_CERTIFICATE*` (forbidden, SPEC-0024 §3.1-2).
- x86_64 / universal builds (aarch64 only, review.md §3).
- Publishing a release, pushing a tag, uploading secrets: **owner actions** (§3.2).

## 3. Design

### 3.1 Facts this design rests on (verified 2026-12-20)

Read in the tauri source at the tag of our CLI (tauri-cli 2.13.1, tauri-bundler
2.11.1), in `tauri-plugin-updater` 2.14.1 (`plugins-workspace`, `updater.rs`),
and with scratch runs of `tauri signer` 2.13.1 and `cargo update`.

1. `tauri bundle` (`crates/tauri-cli/src/bundle.rs`) runs `beforeBundleCommand`
   (unset, SPEC-0024 AC-6), `tauri_bundler::bundle_project`, then
   `sign_updaters`. It does not compile. `--bundles app,dmg` builds the `.app`
   (signed), the DMG from it (signed too, unless the identity is `-`), and, when
   updater artifacts are on, `Breathbar.app.tar.gz` from the `.app`.
2. Updater artifacts need `bundle.createUpdaterArtifacts` ≠ `false` **and**
   `plugins.updater` in the config (else "plugins > updater doesn't exist"), and
   then `TAURI_SIGNING_PRIVATE_KEY` (else "A public key has been found, but no
   private key"). So `createUpdaterArtifacts` is **never set in the committed
   config**: a plain `bun tauri build` and `scripts/sign-local.sh` must keep
   working without the key. Release scripts turn it on with `--config <file>`
   (merged over `tauri.conf.json`).
3. A private key that does not match `plugins.updater.pubkey` only logs a
   **warning**. Our scripts check the key number themselves (§3.7).
4. The `.sig` is base64 of a minisign signature whose trusted comment is
   `timestamp:…\tfile:Breathbar.app.tar.gz\tversion:<version>`; the updater
   verifies the signature, then rejects a `latest.json` whose `version` differs
   from the signed one. Signature line 2 and pubkey line 2, base64-decoded,
   carry the 8-byte key number at bytes 2–9.
5. The updater reads `version` (a leading `v` is stripped), `notes`, `pub_date`
   (RFC 3339) and `platforms`, looking up `darwin-aarch64-app` then
   `darwin-aarch64`; `signature` is the `.sig` file content.
6. `--no-sign` also skips updater signing, so the dry run signs ad-hoc
   (`APPLE_SIGNING_IDENTITY=-`, tauri then runs `codesign -s - --options runtime`
   and skips the DMG) with a throwaway updater key instead.
7. DMG creation runs `bundle_dmg.sh`, which drives **Finder through AppleScript**
   (an Automation TCC prompt) unless `CI=true`, which adds `--skip-jenkins`. The
   DMG still has the app and the `/Applications` link, without the icon layout.
   Every local run of ours sets `CI=true`, so no TCC prompt can appear.
8. `tauri signer generate -w <path> -p <pw> --ci` writes `<path>` (0600) and
   `<path>.pub`; the `.pub` content is the base64 string `plugins.updater.pubkey` takes.
9. After a `Cargo.toml` version change, `cargo update --workspace --offline`
   changes exactly one line of `Cargo.lock` (the `breathbar` entry); without it
   every `--locked` command fails.
10. `https://github.com/<repo>/releases/latest/download/<asset>` resolves only to
    the latest **published, non-prerelease** release: drafts and prereleases are
    invisible to the updater.

### 3.2 Who does what (autonomous mode)

| Step | Who |
| --- | --- |
| Write scripts, workflow, ruleset file, docs; run `--self-test`s and the dry runs; open the PR | agent |
| Create the `release-tags` ruleset from the file after merge (tightens only) | agent (`gh api`, as SPEC-0003 §3.6) |
| Run `scripts/create-updater-key.sh [--set-github-secrets]` once; store the key and password in the password manager; delete the output folder | **owner** |
| Commit the pubkey the owner's run wrote into `tauri.conf.json` | agent |
| Add the `v*` tag rule to the `signing` environment and upload the two updater secrets (same run's flag, or the printed `gh` commands) | **owner** (widens who gets secrets) |
| Bump: `scripts/release.sh X.Y.Z` on a branch, PR, merge | agent or owner |
| `scripts/release.sh --tag X.Y.Z` (creates and pushes the tag) | **agent** (owner decision, 2026-12-21; the owner can too) |
| Check the draft (§3.8 list), download, install; then delete or keep the draft (before v1.0.0) or **Publish** (v1.0.0 and later) | **owner** |

The agent pushes `v*` tags with `scripts/release.sh --tag` (owner decision,
2026-12-21), using the owner's admin account and, since it has no terminal for
the prompt, `BREATHBAR_RELEASE_CONFIRM=vX.Y.Z` naming the same tag (§3.4). The
agent **never** publishes or edits a published release, uploads or reads a
secret, or runs the other owner modes except under the dry-run guards of §3.4
and §3.5. This rule is enforced by this section and AGENTS.md, not by GitHub:
the owner's admin `gh` account is also in the keyring on the agent's Mac
(§3.10).

### 3.3 Version sync: `scripts/release/check-version-sync.sh [--tag vX.Y.Z]`

Bash 3.2-compatible (macOS `/bin/bash`), `jq`, `awk`; < 100 lines. Reads
`package.json .version`, `src-tauri/tauri.conf.json .version`, the first
`version =` of `[package]` in `src-tauri/Cargo.toml`, and the `version` of the
`name = "breathbar"` entry in `src-tauri/Cargo.lock`. PASS only if all four are
equal, match `^[0-9]+\.[0-9]+\.[0-9]+(-rc\.[0-9]+)?$`, and, with `--tag`, the tag
is exactly `v<version>`. With `--tag` it also requires a `## [<version>] - YYYY-MM-DD`
section in `CHANGELOG.md`. Prints one line per source and exits non-zero on
mismatch. Runs in `ci.yml` *Frontend* (no tag) and in the release `verify` job.

### 3.4 `scripts/release.sh`

**Bump** (`scripts/release.sh X.Y.Z`, < 200 lines with `--tag`): requires a
clean tree, a branch other than `main` (creates `release/vX.Y.Z` from the
current `main` if run on `main`), the format of §3.3, a version strictly greater
than the current one (numeric compare of X.Y.Z; `-rc.N` sorts before its
X.Y.Z), and a non-empty `## [Unreleased]` in `CHANGELOG.md`, except in the rc
cases below. It rewrites the
`version` line in place (`perl -pi`, first top-level match only, so formatting
is untouched) in `package.json`, `tauri.conf.json` and `Cargo.toml`, runs
`cargo update --workspace --offline` in `src-tauri`, moves the Unreleased
entries under `## [<new version>] - <today UTC>` leaving an empty `## [Unreleased]`,
then runs §3.3 and checks `git diff --numstat` touches exactly those five files
(Cargo.lock: 1 line). It does not commit; it prints the commit and PR commands.

rc cases (current version `X.Y.Z-rc.N`):
- to `X.Y.Z-rc.M` (M > N): an empty Unreleased is allowed; the new section then
  holds the single line `- No changes since X.Y.Z-rc.N.`
- to `X.Y.Z`: an empty Unreleased is allowed; every `## [X.Y.Z-rc.*]` section
  plus Unreleased is **folded** into one `## [X.Y.Z] - <today UTC>` (entries
  merged per `### ` subheading, newest first, the rc headings and the
  "No changes since" lines removed), so the final notes cover the whole version.
  The fold result must be non-empty.
- to any version with another base (`0.1.0-rc.1` → `1.0.0-rc.1` or `1.0.0`):
  the current line was never published (§3.8), so its `## [X.Y.Z-rc.*]`
  sections are folded the same way into the new section (and, for a final
  version, its own rc sections too). No unpublished rc section is left behind.

**`--tag X.Y.Z`** (owner): requires `main`, a clean tree, `HEAD` equal to
`origin/main` after `git fetch`, §3.3 with `--tag vX.Y.Z`, no existing local or
remote tag (a local-only tag left by a deleted remote one: `git tag -d vX.Y.Z`),
`gh auth status` and an **admin** active account (`gh api repos/{owner}/{repo}
--jq .permissions.admin`, as §3.5; only admins may create or delete `v*`
tags, §3.10). Prints what will happen ("pushes tag vX.Y.Z;
CI builds a signed draft release; nothing is published"), asks
`Push tag vX.Y.Z? [y/N]`, then `git tag -a vX.Y.Z -m "Breathbar X.Y.Z"` and
`git push origin vX.Y.Z`. Guards, as SPEC-0024 §3.4: with
`BREATHBAR_RELEASE_DRY_RUN=1` it stops after the preflight whatever the answer,
and it never treats a missing or non-tty stdin as "y". Without a terminal (the
agent, §3.2) `BREATHBAR_RELEASE_CONFIRM=vX.Y.Z` naming the same tag stands for
the "y"; any other value stops it.

### 3.5 The updater key: `scripts/create-updater-key.sh`

Usage: `[--set-github-secrets] | --preflight-only | --self-test`. Bash,
`set -euo pipefail`, `umask 077`, < 200 lines. Owner mode:
1. Preflight: in this repo; `tauri.conf.json` has no `plugins.updater.pubkey`;
   output dir `~/Breathbar-updater-YYYYMMDD/` absent and outside the repo.
   With `--set-github-secrets`, also, before any write anywhere: `gh auth
   status` passes; `gh api repos/{repo} --jq .permissions.admin` is `true` for
   the active account (else: "switch to the owner account with `gh auth
   switch`"); a live ruleset named `release-tags` exists and matches
   `.github/rulesets/release-tags.json` (target, include, rules, bypass), so
   `signing` is never widened to `v*` tags before tags are restricted (§3.10).
   `--preflight-only` (and `BREATHBAR_RELEASE_DRY_RUN=1`) stop here.
2. `Continue? [y/N]`. Password: `/usr/bin/openssl rand -base64 24` into a 0600
   file. `bun tauri signer generate --ci -w <dir>/breathbar-updater.key -p "$pw"`
   (argv for the moment of the call, as SPEC-0024 accepts for `security import`).
3. Self-check: sign a temp file with `bun tauri signer sign -f … -p …`, compare
   key numbers with the `.pub` (fact 4).
4. Write the `.pub` content to `plugins.updater.pubkey` in `tauri.conf.json`
   (`jq`, then re-indent with 2 spaces; diff must add only that key).
5. With `--set-github-secrets`: `gh api -X POST …/environments/signing/deployment-branch-policies -f name='v*' -f type=tag`
   (skipped if present), then `gh secret set TAURI_SIGNING_PRIVATE_KEY --env signing < key`
   and `gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --env signing < pw-file`
   (stdin, never `--body`, never repository secrets). Without it, print them.
6. Summary: key number, output folder, owner to-dos (password manager, secrets,
   delete the folder). Losing the key or password means no installed copy can
   auto-update again; users would reinstall by hand once (runbook).

`--self-test` (agent): steps 2–3 in a `mktemp -d` with a random password, then
deletes it; never touches the repo, `$HOME` or GitHub.

### 3.6 `.github/workflows/release.yml`

> **Amended at implementation (§3.13, §9):** the `release` job below is split
> into `build`, `sign`, `updater-sign` and `release` jobs so that no install,
> build or tauri-cli run shares a runner with the code-signing identity
> (SPEC-0024 §3.10 as revised by its security review). Triggers, permissions,
> event guards, pins and the no-cache rule are as written here.

```yaml
on:
  push: { tags: ["v*"] }
  pull_request:
    paths: [".github/workflows/release.yml", "scripts/release.sh", "scripts/release/**",
            "scripts/ci-import-signing-identity.sh", "scripts/check-signature.sh",
            "scripts/lib/signing.sh", "src-tauri/tauri.conf.json"]
  workflow_dispatch: {}          # dry run only (needs the file on main)
permissions: { contents: read }
concurrency: { group: "release-${{ github.ref }}", cancel-in-progress: false }
```

Actions pinned by SHA (SPEC-0003 §3.3; new: `actions/upload-artifact` v7.0.2
`cf430e030ddbb5b0abf93d22962f4752f3646cd9`), `persist-credentials: false`. **No
tauri-action**: it builds and bundles in one step with the secrets in its
environment, which breaks SPEC-0024's signing order. **No caches** in the
`release` job: `actions-rust-lang/setup-rust-toolchain` with `cache: false` and
`oven-sh/setup-bun` with `no-cache: true` (its default caches the `bun`
executable and saves it in a post step; a tag run could restore a binary cached
on `main` and run it with the p12 and updater key present). A poisoned cache
would end up signed. The `dry-run` job uses the same two inputs, so it proves
exactly the release path (it holds no secret, so this is for fidelity, not
safety).

Event guards (the `When` column below is enforced, not descriptive; the
environment policy matches the ref, not the event, so a `workflow_dispatch
--ref v1.2.3` would otherwise reach `signing`):
- `verify`: `if: github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')`
- `release`: the same `if:`, plus `needs: verify`
- `dry-run`: `if: github.event_name != 'push'`

| Job | When | Runner | Environment | Permissions |
| --- | --- | --- | --- | --- |
| `verify` | tag push | ubuntu-latest | none | `contents: read` |
| `release` | tag push, `needs: verify` | macos-26 | `signing` | `contents: write` |
| `dry-run` | `pull_request`, `workflow_dispatch` | macos-26 | none | `contents: read` |

**`verify`**: checkout with `fetch-depth: 0`; §3.3 with `--tag "$GITHUB_REF_NAME"`;
`git merge-base --is-ancestor "$GITHUB_SHA" origin/main` (the tagged commit was
merged); `Cargo.toml` `repository` equals `https://github.com/$GITHUB_REPOSITORY`;
`plugins.updater.pubkey` is present, non-empty and decodes as a minisign
public key with the same rules as SPEC-0022 AC-1's decoder (inline `jq` +
`base64 -d`: the value decodes to an `untrusted comment:` line, then a line
that decodes to exactly 42 bytes starting with `Ed`; a value that fails is
refused before any build); if `scripts/check-install-script.sh`
exists (SPEC-0023), `bash scripts/check-install-script.sh --release` passes
(this job has no secrets and no environment).

**`release`**, steps in this order (SPEC-0024 §3.10 contract; `timeout-minutes: 45`):
1. checkout, Bun (`no-cache: true`), Node, Rust (as App build, `cache: false`), `bun install --frozen-lockfile`;
2. `bun tauri build --no-bundle -- --locked` (all third-party build code runs
   here, before any secret exists on the runner); check `lipo -archs
   ${CARGO_TARGET_DIR:-src-tauri/target}/release/breathbar` is `arm64` (CI leaves
   `CARGO_TARGET_DIR` unset);
3. `scripts/ci-import-signing-identity.sh import` (only step with the p12 secrets);
4. `scripts/release/bundle.sh signed` with `TAURI_SIGNING_PRIVATE_KEY` and
   `…_PASSWORD` in **this step's** `env` only;
5. `scripts/check-signature.sh src-tauri/target/release/bundle/macos/Breathbar.app`;
6. `scripts/ci-import-signing-identity.sh cleanup` (`if: always()`);
7. `scripts/release/assemble.sh --version <v> --out "$RUNNER_TEMP/release"` (§3.7);
8. draft release (§3.8) with `GH_TOKEN: ${{ github.token }}`.

**`dry-run`**: the same steps 1–2, then `scripts/release/bundle.sh dry-run`,
`assemble.sh --dry-run`, and `actions/upload-artifact` of the output folder
(retention 7 days). No environment, no `secrets.*`, no release.

### 3.7 `bundle.sh` and `assemble.sh`

> **Amended at implementation (§3.13, §9):** tauri bundles only the unsigned
> `.app`; `package.sh` signs it and makes the DMG, zip and tar.gz with Apple
> tools; `updater-sign.sh` writes the `.sig` with `tauri signer sign
> --app-version`. Asset names, `latest.json`, `SHA256SUMS.txt`, notes and the
> six checks are as written here.

**Bundle dir.** Both scripts read `BUNDLE_DIR =
${CARGO_TARGET_DIR:-src-tauri/target}/release/bundle` (a relative
`CARGO_TARGET_DIR` resolved against `src-tauri/`, as cargo does) and never
hard-code `src-tauri/target`. CI leaves `CARGO_TARGET_DIR` unset; the local dry
run sets it (§3.9).

**`scripts/release/bundle.sh signed|dry-run`** (< 120 lines): unsets the
`APPLE_*` names of SPEC-0024 §3.1-2 (keeps `APPLE_SIGNING_IDENTITY` in signed
mode, requires it to equal the committed certificate's SHA-1); exports
`CI=true` (fact 7). Writes `$tmp/release.conf.json` =
`{"bundle":{"createUpdaterArtifacts":true}}`. Dry-run mode also sets
`APPLE_SIGNING_IDENTITY=-`, generates a throwaway key (`tauri signer generate
--ci -w $tmp/dry.key -p ""`), exports it as `TAURI_SIGNING_PRIVATE_KEY` and adds
its pubkey to the override (`plugins.updater.pubkey`). Then
`bun tauri bundle --bundles app,dmg --config "$tmp/release.conf.json"` and
writes the pubkey used to `$BUNDLE_DIR/updater.pub` for
`assemble.sh`. Signed mode fails if the bundle log contains "does not match the public key".

**`scripts/release/assemble.sh --version V [--dry-run] --out DIR`** (< 250
lines), only after cleanup, no secrets in its env.

**Notes source.** Signed mode: the `## [V] - …` section of `CHANGELOG.md`; it
fails if the section is missing or has no non-blank line. `--dry-run`: that
section if present, else the `## [Unreleased]` section, else (empty) the fixed
text `Dry run: no release notes.`, with a `NOTE` line saying which was used
(today `CHANGELOG.md` has only `## [Unreleased]` and every version is 0.0.0).
The same text goes to `latest.json` `notes` and to `release-notes.md`.

Assets (V = version):

| Asset | Made by |
| --- | --- |
| `Breathbar_V_aarch64.dmg` | tauri (`bundle/dmg/`), copied |
| `Breathbar_V_aarch64.zip` | `ditto -c -k --sequesterRsrc --keepParent Breathbar.app` (keeps the signature) |
| `Breathbar_V_aarch64.app.tar.gz` + `.sig` | tauri (`bundle/macos/Breathbar.app.tar.gz[.sig]`), renamed |
| `latest.json` | `jq`, below |
| `SHA256SUMS.txt` | `shasum -a 256` of the five files above, `shasum -a 256 -c` format |
| `release-notes.md` | not uploaded; the release body |

`latest.json`:
```json
{ "version": "V", "notes": "<CHANGELOG section of V>", "pub_date": "<UTC RFC 3339>",
  "platforms": {
    "darwin-aarch64-app": { "signature": "<.sig content>", "url": "<base>/Breathbar_V_aarch64.app.tar.gz" },
    "darwin-aarch64":     { "signature": "<same>",         "url": "<same>" } } }
```
`<base>` = `https://github.com/<owner>/<repo>/releases/download/vV`, repo from
`Cargo.toml` `repository`. URLs point at the tag, which resolves once published.

Checks, each a PASS/FAIL line, any FAIL exits non-zero before upload:
1. The `.app` from the bundle dir, the one unpacked from the zip, the one from
   the tar.gz and the one in the DMG (`hdiutil attach -readonly -nobrowse
   -mountpoint $tmp/mnt`, then detach) have the same CDHash. Signed mode:
   `check-signature.sh` PASSes on each. Dry run: `codesign --verify --strict`,
   `runtime` flag, `adhoc`.
2. The DMG: signed mode `codesign --verify --strict` and `Authority=` the
   project CN; dry run: unsigned (expected). It contains `Breathbar.app` and an
   `Applications` symlink.
3. `Info.plist` `CFBundleShortVersionString` = V, `CFBundleIdentifier` = the bundle id;
   `lipo -archs` = `arm64`.
4. `.sig` key number = pubkey key number (committed pubkey; dry run: the
   throwaway one); trusted comment has `version:V`.
5. `latest.json` parses; `version` = V; both `signature` values = the `.sig`
   content; both URLs = `<base>/<tar.gz name>`.
6. `shasum -a 256 -c SHA256SUMS.txt` passes in the output folder.

`release-notes.md` (`assemble.sh` is its **only** generator; no other script
renders release notes): the notes source above; then the install part, which is
the verbatim content of SPEC-0023's `packaging/release-notes-install.md` when
that file exists, else a minimal two-line fallback (link to the README install
section's one-line installer, since macOS 27 trashes a browser-downloaded copy;
"macOS 14+, Apple silicon"; amended 2026-12-21, was "first install needs Open
Anyway once");
then "Not notarized; signed with the project's self-signed certificate (SHA-1
`<identity_sha1>`)" and the `SHA256SUMS.txt` content in a code block. Signed
mode prints which install part it used.

### 3.8 The draft release

Step 8: if no release exists for the tag, `gh release create vV --draft
--verify-tag --title "Breathbar V" --notes-file release-notes.md
[--prerelease if -rc.N] <6 assets>`. If a **draft** exists (a re-run), `gh
release upload --clobber` and `gh release edit --notes-file`. If a **published**
release exists, fail: published assets are never replaced. Nothing else is
written to GitHub. A draft is invisible to the updater and to
`releases/latest` (fact 10). The `--prerelease` flag on an rc draft is only a
safety net: if one were published by mistake it would still not become Latest.

The owner's draft check (runbook and owner checklist): assets are the six of
§3.7; `shasum -a 256 -c` on the downloads; install from the DMG on their Mac with
"Open Anyway" (amended 2026-12-21: on macOS 27 there is no Open Anyway; the
check installs the draft's zip with `scripts/install.sh` from a `file://`
copy, AC-12 and SPEC-0023 §3.11); the app runs and Full Disk Access granted to the previous version
is still granted (NFR-9, M5/M6 exit criterion). Then:
- **Before v1.0.0** (any rc, and any `0.x` tag): **never publish**, not even as
  a prerelease (roadmap release policy: no public releases before v1.0.0). The
  owner deletes the draft and its tag (`gh release delete vV --cleanup-tag`),
  or keeps the draft. The **tag itself is public** once pushed (the repo is
  public), even while its release is a draft; the owner checklist says so.
- **v1.0.0 and later**: **Publish** (not prerelease, Latest).

Tests that need a release on GitHub before v1.0.0 (for example SPEC-0023's
install script) use a local or fake release, not a published rc.

### 3.9 Dry run on the agent's Mac: `scripts/release/dry-run-local.sh`

< 80 lines. Refuses if `TAURI_SIGNING_PRIVATE_KEY` or any `MACOS_CERTIFICATE*`
variable is set. Exports `CARGO_TARGET_DIR=src-tauri/target/release-dry-run`
(absolute path), so the ad-hoc `Breathbar.app` it builds never replaces the
signed bundle `scripts/sign-local.sh` leaves in `src-tauri/target/release/bundle/macos/`
for the TCC checks of SPEC-0015/0016/0019 (SPEC-0024 §6, copies sharing the
bundle id). As a second guard it refuses if `$CARGO_TARGET_DIR` resolves to
`src-tauri/target`. Runs §3.6 steps 1–2 locally (`bun install --frozen-lockfile`,
`bun tauri build --no-bundle -- --locked`), then `bundle.sh dry-run` and
`assemble.sh --dry-run --out <mktemp -d>`, prints the folder. Touches no
keychain, no TCC (fact 7), no GitHub. This is how the agent proves §3.7 before
the PR; the `dry-run` job proves it on the runner.

### 3.10 Who can trigger a signed build

The `signing` environment releases its secrets to a job on `main` (SPEC-0024)
or, after the owner step, on a tag matching `v*`. Anyone with write access could
push such a tag at any commit, and the workflow at that commit runs, so the
`verify` ancestry check alone is no protection. **`.github/rulesets/release-tags.json`**
(target `tag`, include `refs/tags/v*`, rules `creation`, `update`, `deletion`,
`non_fast_forward`, bypass actor: repository role *admin*, mode `always`) lets
only repository admins (the owner) create, move or delete release tags. The agent creates it with
`gh api --method POST repos/{owner}/{repo}/rulesets --input …` after merge and
before the owner's key step; `create-updater-key.sh --set-github-secrets`
refuses to widen `signing` until it exists (§3.5). Remaining risk: an admin
token pushing a tag. **The owner's admin credentials are present on the agent's
Mac** (the `gh` keyring holds the owner's admin account next to the agent's
non-admin active one), so the agent's own tooling could satisfy the bypass: the
ruleset restricts other writers, and the agent's behaviour is governed by §3.2
and AGENTS.md, not by the ruleset. The `verify` job catches a tag off `main` by
mistake.

### 3.11 Docs

- `docs/process/releasing.md` (< 200 lines), the **only** release runbook (it
  holds NFR-9's release checklist; no separate `release-checklist.md`): bump,
  PR, owner tags, draft check, delete/keep (before v1.0.0) or publish; the
  updater key (create, back up, loss = manual reinstall once); re-run a failed
  release; never edit a published release, ship a new patch version instead;
  the dry runs; an empty **"Install guide (SPEC-0023)"** section that SPEC-0023
  fills with its items.
- SPEC-0022 §3.2, §3.9 and §9: the release build as amended in §3.13.
- Owner checklist: "SPEC-0021, about 10 minutes" (key step, secrets and tag rule,
  first `-rc.1` tag, draft check, then delete or keep the draft; **a pushed rc
  tag is publicly visible** even though its release stays a draft) and "each
  release from v1.0.0" (tag, draft check, publish).
- `AGENTS.md` *Commands*: `scripts/release/dry-run-local.sh`.
- SPEC-0024: §9 row noting the `v*` tag rule and the two updater secrets in
  `signing` (its AC-13 then reads "`main`, plus `v*` tag after SPEC-0021"; its
  AC-6 `rg MACOS_CERTIFICATE .github` also finds `release.yml`).
- SPEC-0003 §9 row: Frontend version-sync step, second ruleset file.
- Roadmap: SPEC-0021 links here.

### 3.12 Contract summary

| Contract | Used by |
| --- | --- |
| Versions in `package.json`, `tauri.conf.json`, `Cargo.toml`, `Cargo.lock` (and tag `v<version>`) are equal; checked in CI Frontend; changed only by `scripts/release.sh` | everyone |
| `plugins.updater.pubkey` in `tauri.conf.json` is the only updater public key; `bundle.createUpdaterArtifacts` stays unset in the committed config | SPEC-0022 (must not set it either) |
| Endpoint: `https://github.com/guilhermeeng99/breathbar/releases/latest/download/latest.json`, format of §3.7, keys `darwin-aarch64-app` and `darwin-aarch64` | SPEC-0022 |
| Assets `Breathbar_<v>_aarch64.{dmg,zip,app.tar.gz,app.tar.gz.sig}`, `latest.json`, `SHA256SUMS.txt`; the version is read from `latest.json` | SPEC-0023 |
| Secrets `TAURI_SIGNING_PRIVATE_KEY`, `…_PASSWORD` only in the `signing` environment, which allows `main` and tag `v*`; `v*` tags restricted by `release-tags.json` | SPEC-0024 (amended) |
| Releases are drafts; the agent tags (owner decision, 2026-12-21), only the owner publishes; nothing is published before v1.0.0 (rc drafts are deleted or kept as drafts, never published); v1.0.0 is published after M6 exits 2–4 pass, exit 1 is checked on the published release (AC-13) | process, SPEC-0022, SPEC-0023 |
| `verify` refuses a release unless `plugins.updater.pubkey` is present, non-empty and decodes (§3.6) | SPEC-0022 |
| `assemble.sh` is the only generator of `release-notes.md`; it includes `packaging/release-notes-install.md` verbatim when present (else a minimal pointer) | SPEC-0023 (supplies the fragment) |
| The `verify` job runs `bash scripts/check-install-script.sh --release` when the file exists | SPEC-0023 (supplies the script) |
| `docs/process/releasing.md` is the only release runbook; SPEC-0023 adds its items to its "Install guide (SPEC-0023)" section | SPEC-0023 |
| Jobs guarded by event: `verify`/`release` only on `push` of `refs/tags/v*`; `dry-run` never on `push` | SPEC-0024 (who gets `signing`) |

### 3.13 Amendment: job layout and scripts as implemented (2026-12-20)

**Confirmed by the owner on 2026-12-20:** keep this layout.

Why: SPEC-0024's security review (its §3.8, §3.10, §9) made "no install,
build, `bun`, `cargo` or third-party code ever runs on a runner that holds the
identity" a contract, because a process started by an install or build step
can outlive its step. §3.6's single `release` job (build, then import, then
`bun tauri bundle`) predates that and would break it. The same reasoning
applies to the updater key.

| Job | Runner | Environment | Does |
| --- | --- | --- | --- |
| `verify` | ubuntu | none | §3.6 checks; pubkey via `scripts/release/check-pubkey.sh` |
| `build` | macOS | none | install, `bun tauri build --no-bundle -- --locked`, `scripts/release/bundle.sh` (arm64 check, `bun tauri bundle --bundles app` with no `APPLE_SIGNING_IDENTITY`, `ditto` zip), upload |
| `sign` | macOS | `signing` | download, `ci-import-signing-identity.sh import`, `scripts/release/package.sh signed` (`codesign --force --options runtime`, `check-signature.sh`, DMG with `hdiutil` + `codesign`, zip with `ditto`, tar.gz with `tar`), cleanup (`if: always()`), upload. Only pinned GitHub actions, repository scripts and Apple tools |
| `updater-sign` | ubuntu | `signing` | `bun install --frozen-lockfile --ignore-scripts`, `scripts/release/updater-sign.sh signed` (`tauri signer sign --app-version V`, key number = committed pubkey); updater secrets in that step only; never the p12 |
| `release` | macOS | none, `contents: write` | `scripts/release/assemble.sh` (§3.7 checks), `scripts/release/draft.sh` (§3.8) |
| `dry-run` | macOS | none | same scripts in one job: `package.sh adhoc`, `updater-sign.sh dry-run`, `assemble.sh --dry-run` |

Consequences:
- `bundle.createUpdaterArtifacts` and `--config` overrides are not used at all
  (facts 2, 6, 7 no longer matter): tauri never makes the DMG or the
  tar.gz. No Finder automation can happen anywhere (no `bundle_dmg.sh`).
- The tar.gz has one top-level `Breathbar.app/` (no AppleDouble files, no
  xattrs, owner root), as the updater expects (SPEC-0022 §3.1-5). The DMG is a
  compressed UDZO with the app and an `Applications` link.
- `assemble.sh` takes `--in DIR --out DIR` (the packaged assets) and gains
  `--check DIR` (re-run the checks on an assembled folder, used for AC-8);
  `--dry-run` takes `--pubkey FILE` (the throwaway key). Check 1 compares the
  app in the zip, the tar.gz and the DMG (the bundle-dir app lives on the
  `build` runner and is unsigned).
- New helpers: `scripts/release/lib.sh` (shared functions),
  `scripts/release/changelog.pl` (§3.4 CHANGELOG edits),
  `scripts/release/check-pubkey.sh` (§3.6 decoder, testable on scratch copies).

## 4. Acceptance criteria

Agent, before the owner step:
- [x] AC-1: `check-version-sync.sh` passes on the repo; fails (non-zero, names
      the file) when any one of the four versions differs, on a bad format
      (`1.0`, `v1.0.0`), and with `--tag` on a wrong tag or a missing CHANGELOG
      section (scratch copies). `ci.yml` Frontend runs it; job names unchanged.
- [x] AC-2: `release.sh 0.1.0` in a temp clone changes exactly the five files,
      Cargo.lock by one line, moves Unreleased under `## [0.1.0] - <date>`, and
      then `cargo metadata --locked` and §3.3 pass; it refuses an equal or lower
      version, a dirty tree and an empty Unreleased. rc case: `0.1.0-rc.1`, then
      `0.1.0-rc.2` with an empty Unreleased (section has the "No changes since"
      line), then `0.1.0` with an empty Unreleased folds both rc sections into
      one non-empty `## [0.1.0] - <date>` with no rc headings left.
- [x] AC-3: `release.sh --tag` with `BREATHBAR_RELEASE_DRY_RUN=1` and
      `</dev/null` in a temp clone stops after the preflight: no tag created
      (`git tag -l 'v*'` empty), nothing pushed; it refuses a tree not equal to
      `origin/main`.
- [x] AC-4: `create-updater-key.sh --self-test` passes (key numbers match, temp
      dir gone); `--preflight-only` with a scratch `HOME` writes nothing and
      exits before step 2; `--preflight-only --set-github-secrets` fails before
      any write when the active `gh` account is not admin, or (scratch, with a
      stubbed `gh`) when no matching `release-tags` ruleset is returned.
- [x] AC-5: `dry-run-local.sh` at version 0.0.0 (no `## [0.0.0]` section)
      produces the six assets, with notes from `[Unreleased]` or the fixed
      placeholder and a `NOTE` line saying which; every §3.7 check PASSes;
      `shasum -a 256 -c` passes; the build went to
      `src-tauri/target/release-dry-run` and `src-tauri/target/release/bundle/macos/Breathbar.app`
      (if present) is unchanged (same CDHash before and after); no Finder
      automation prompt appeared and `tccutil`/System Settings were not touched.
- [x] AC-6: the `dry-run` job is green on this spec's PR and its artifact holds
      the six assets; the run log shows no `secrets.` use and no environment.
- [x] AC-7: `release.yml` review: triggers and permissions of §3.6; the three
      `if:` event guards of §3.6 present verbatim on `verify`, `release` and
      `dry-run`, and `release` has `needs: verify`; the
      `release` job's step order (no install or build step between import and
      cleanup, updater secrets only in the bundle step); no tauri-action;
      `oven-sh/setup-bun` has `no-cache: true` and `setup-rust-toolchain` has
      `cache: false` in `release` and `dry-run`; no `actions/cache`; all `uses:` SHA-pinned;
      `verify` runs `check-install-script.sh --release` guarded by file existence;
      `verify` refuses a missing, empty or non-decoding pubkey (checked on
      scratch copies of `tauri.conf.json`: absent, `""`, `"abc"`, and the
      SPEC-0022 fixture `test.pub` content, which passes); `rg APPLE_CERTIFICATE .github` finds only
      the unset list; `rg 'secrets\.' .github` finds only `release` and
      `signing-check.yml`; `tauri.conf.json` has no `createUpdaterArtifacts`.
- [x] AC-8: a deliberate mismatch fails `assemble.sh`: wrong pubkey (key number),
      `latest.json` version ≠ signed version, tampered asset (`shasum -c`);
      and signed mode fails when the `## [V]` CHANGELOG section is missing or
      empty (while `--dry-run` falls back, AC-5).
- [x] AC-9: after merge, `release-tags.json` is applied and
      `gh api repos/{owner}/{repo}/rulesets/<id>` matches the file. CI green;
      every new script < 400 lines; docs of §3.11 updated.

After the owner step (owner checklist; spec stays *In progress* until done):
- [x] AC-10: the pubkey is committed; `gh api …/environments/signing/deployment-branch-policies`
      lists `main` (branch) and `v*` (tag); `gh secret list --env signing` lists
      the four secrets; `gh secret list` (repository) lists none of them.
- [x] AC-11: the owner's first tag (`v0.1.0-rc.1`) produces a green run
      and a draft with the six assets; `check-signature.sh` in the log shows the
      same DR as SPEC-0024 AC-9; `gh release view vV --json isDraft` gives
      `true`; `curl -sI …/releases/latest/download/latest.json` returns 404 (no
      published release). The owner then deletes the draft and tag or keeps the
      draft; it is not published.
- [x] AC-12: the owner fetches the draft's zip and `SHA256SUMS.txt` (with
      `gh release download`, so no quarantine) and installs them with the
      terminal installer from that local copy:
      `BREATHBAR_RELEASES_URL=file://<dir> bash scripts/install.sh --version <V>`
      with the real `CERT_SHA1`. It prints "checksum OK" and "signature OK",
      installs Breathbar and the app launches with no Gatekeeper prompt and
      runs (onboarding shown, log normal). (Amended 2026-12-21, §9: was "downloads the DMG
      and zip, `shasum -a 256 -c` passes, the app installs with Open Anyway",
      which cannot pass on macOS 27: a browser-downloaded, un-notarized app is
      moved to the Trash and there is no Open Anyway, SPEC-0023 §3.11.)
- [ ] AC-13 (**after publishing**, does not block O-7): met **only by the v1.0.0 release**, in the release sequence of
      SPEC-0023 §3.9: **before publishing**, SPEC-0022 AC-15 (M6 exits 2 and
      3), SPEC-0023 O-7 (exit 4), the §3.8 draft check of the v1.0.0 draft and
      SPEC-0023's draft-asset install (O-3a) pass; then the owner publishes
      v1.0.0 and `releases/latest/download/latest.json` returns the §3.7 JSON.
      M6 exit 1 needs a published Latest release (README links and
      `install.sh` resolve `/releases/latest`), so it is checked **after**
      publishing (SPEC-0023 O-4); a failure there is fixed in v1.0.1, never by
      editing v1.0.0. The update itself is SPEC-0022's AC. Until then this
      spec stays *In progress*.
      **State on 2026-12-24:** v1.0.0 was published on 2026-12-21 at the owner's
      request and `latest.json` is served (§7). Not all of it was met before
      publishing: O-7 was not signed and O-3a was not recorded
      ([release exception](../roadmap.md#release-exception-v100)). Left: O-7 and O-4, on the
      current version; the owner then decides whether to tick this without O-3a.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | script on repo + scratch copies; CI Frontend log | yes (script) + manual |
| AC-2, AC-3 | temp clone under the scratchpad; `git status`, `git tag -l`, `cargo metadata --locked` | manual, by agent |
| AC-4 | `--self-test`; `--preflight-only` with scratch `HOME` | manual, by agent |
| AC-5 | `dry-run-local.sh` output kept in §7 | manual, by agent |
| AC-6 | PR checks, `gh run download` | CI |
| AC-7 | read the workflow; `rg` | manual, by agent |
| AC-8 | `assemble.sh` on doctored copies of the AC-5 output | manual, by agent |
| AC-9 | `gh api` read; CI; `wc -l` | manual, by agent |
| AC-10 | `gh api`, `gh secret list` (read-only) | manual, by agent |
| AC-11 | `gh run watch`, `gh release view vV --json isDraft,assets`, `curl -sI` | manual, by agent |
| AC-12, AC-13 | owner checklist; agent then `curl` + `jq` | owner + agent |

## 6. Risks and open questions

- **Secret exposure to a tag at an unreviewed commit.** Closed by the tag
  ruleset (§3.10) and the event guards (§3.6); residual: the owner's own
  credentials, **which are present on the agent's Mac** (owner's admin account
  in the `gh` keyring). The agent's restraint (§3.2, AGENTS.md) is the control
  there, not the ruleset. The `verify` job is a mistake guard, not a security
  control.
- **Long tail to Done.** AC-13 needs the published v1.0.0, so this spec stays
  *In progress* from merge until v1.0.0 is published and SPEC-0023 O-4 (M6
  exit 1) has run on it; M6 exits 2–4 are checked before publishing (AC-13).
  ACs 1–12 are what proves the pipeline before then.
- **Coordination with SPEC-0023 (aligned 2026-12-20).** SPEC-0023 names
  this spec's `assemble.sh` and `releasing.md` as sole generator and runbook,
  publishes no rc (its rc install test downloads the draft's assets and runs
  `install.sh` against a `file://` copy with the real certificate pin), and
  places `check-install-script.sh --release` in this spec's `verify` job.
- **tauri-cli changes `tauri bundle`** (compiles again, signs DMGs differently,
  renames artifacts). AC-6 runs on every PR touching the release files; Dependabot
  bumps of `@tauri-apps/cli` touch `bun.lock` only, so the runbook asks for
  `dry-run-local.sh` (or a dispatch) after each tauri-cli bump.
- **Updater key loss** = no auto-update for installed copies; one manual
  reinstall each. Password-manager backup (owner checklist).
- **Unstyled DMG** (no Finder layout on CI, fact 7). Acceptable for v1; a
  `bundle.macOS.dmg` background/positions spec can come later.
- **Draft upload races** on re-run: the job uses `--clobber` only on drafts and
  `concurrency` serialises runs of the same tag.
- **Prerelease ordering**: only `-rc.N` is allowed so the bump script's compare
  stays trivial; other suffixes are rejected.
- Open: none blocking. Homebrew (Q4) stays with SPEC-0023.

## 7. Verification

Agent part run on 2026-12-20 on the agent's Mac (macOS 27, Apple silicon,
`/bin/bash` 3.2.57, bun 1.4.3 on `PATH`, tauri-cli 2.13.1). No signing identity
and no updater key exist yet; every run used temp folders under the session
scratchpad. No tag, release, environment, secret or ruleset was created; no
`gh` write was made.

| AC | Result | Evidence |
| --- | --- | --- |
| AC-1 | Pass | Repo: `PASS  version sync: 0.0.0`. Scratch copies (`--root`): one file at `0.0.1` → `FAIL  <that file>: '0.0.1' differs from the other files ('0.0.0')`, exit 1, for each of `package.json`, `tauri.conf.json`, `Cargo.toml`, `Cargo.lock`; `1.0`, `v1.0.0`, `1.0.0-beta.1` → "is not X.Y.Z or X.Y.Z-rc.N", exit 1; `--tag v0.0.0` without a section → "CHANGELOG.md: no '## [0.0.0] - YYYY-MM-DD' section", exit 1; with the section → PASS; `--tag v0.0.1` and `--tag 0.0.0` → FAIL. `ci.yml` Frontend runs it right after `check-no-private-keys.sh`; job names unchanged |
| AC-2 | Pass | Temp clone with a local bare `origin`: dirty tree, `0.0.0` (equal), `v1.0.0`, `1.0.0-beta.1`, an empty Unreleased → refused, exit 1, nothing changed, no branch made. `0.1.0` on `main` → branch `release/v0.1.0`, `git diff --numstat` = CHANGELOG `2 0`, the other four `1 1`; `cargo metadata --locked` ok; §3.3 PASS; `## [0.1.0] - 2026-12-20` under an empty Unreleased; then `0.0.9` → refused. rc: `0.1.0-rc.1` (move), `0.1.0-rc.2` with an empty Unreleased → section `- No changes since 0.1.0-rc.1.`, `0.1.0` with an empty Unreleased → one `## [0.1.0] - 2026-12-20`, no `rc.` left in the file, 18 entries (19 before minus the "No changes" line), five files changed. A synthetic file with entries under `Added`/`Changed`/`Fixed` in Unreleased, rc.2 and rc.1 folded per subheading, newest first |
| AC-3 | Pass | Same temp clone after merging the bump into its `main` and pushing to the local bare `origin`: `BREATHBAR_RELEASE_DRY_RUN=1 scripts/release.sh --tag 0.1.0 </dev/null` → "Preflight passed.", the plan, "stopping after the preflight; no tag created, nothing pushed", exit 0; `git tag -l 'v*'` and `git ls-remote --tags origin 'v*'` empty. One commit ahead of `origin/main` → "HEAD is not origin/main", exit 1. Also refused: `--tag 0.2.0` (tag ≠ version) and a non-`main` branch |
| AC-4 | Pass | `--self-test` (TMPDIR in the scratchpad): key `205C59F016E534D9`, "signature key number = public key number", `SELF-TEST PASSED`, temp folder gone, repo untouched (`git status` unchanged). `--preflight-only` with a scratch `HOME` → "Preflight passed.", plan, stop, exit 0; the scratch `HOME` gained no file. `--preflight-only --set-github-secrets` with the real `gh` (active account non-admin; read-only `GET`s) → "the active gh account is not a repository admin: switch to the owner account with `gh auth switch`", exit 1. With a stubbed `gh` (admin `true`, writes refused): no `release-tags` ruleset → exit 1; a ruleset whose rules differ → "does not match", exit 1; the file's own ruleset → passes, exit 0. The stub log shows only `auth status` and `GET`s |
| AC-5 | Pass | `TMPDIR=<scratchpad>/dry scripts/release/dry-run-local.sh` (twice; second run after the last script change): six assets plus `release-notes.md`; `NOTE  release notes from CHANGELOG.md [Unreleased]`; `NOTE  install part: minimal fallback`; 14 `PASS` lines (one top-level `Breathbar.app` in the tar.gz; same CDHash `45e4c6a6…` in zip, tar.gz and DMG; `flags=0x10002(adhoc,runtime)` on all three; DMG layout; DMG unsigned; version, bundle id, `arm64`; `.sig` key = throwaway key; `version:0.0.0` in the trusted comment; `latest.json`; `shasum -c`), exit 0; `shasum -a 256 -c SHA256SUMS.txt` by hand: 5 × OK. Build in `src-tauri/target/release-dry-run`. A stand-in bundle placed at `src-tauri/target/release/bundle/macos/Breathbar.app` before the run kept its CDHash and its mtime (19:56:34, run's own bundle 19:56:51). `log show --predicate 'subsystem == "com.apple.TCC"'` since the run's start: 0 `AUTHREQ_PROMPTING`; no keychain, `tccutil` or System Settings use (the DMG is made by `hdiutil`, no Finder) |
| AC-6 | Pass | PR #33 (rebased on `main` with SPEC-0019/0015/0016), Release run 50674560102: job "Release dry run" success on the hosted macOS runner; `verify`, `build`, `sign`, `updater-sign`, `release` skipped (event guards). Artifact `breathbar-release-dry-run` (`gh run download`) holds the six assets plus `release-notes.md`; `shasum -a 256 -c SHA256SUMS.txt` → 5 × OK. Log: `all release checks passed (dry run)`, `NOTE  install part: minimal fallback` (SPEC-0023 not merged yet); no `secrets.` use, no environment, no `MACOS_CERTIFICATE*`/`TAURI_SIGNING_PRIVATE_KEY` value. CI (Frontend, Rust, App build) green on the same head |
| AC-7 | Pass (by reading) | Triggers, `permissions: contents: read`, concurrency as §3.6. The same `if:` guard verbatim on `verify`, `build`, `sign`, `updater-sign` and `release`; `dry-run` has `if: github.event_name != 'push'`; `release` has `needs: [verify, build, sign, updater-sign]`. `sign`: download → import (only step with the p12) → `package.sh signed` (Apple tools and repo scripts) → cleanup `if: always()` → upload; updater secrets only in `updater-sign`'s signing step. No tauri-action, no `actions/cache`; `no-cache: true`, `cache: false` and `package-manager-cache: false` in `build` and `dry-run` (`updater-sign` has `no-cache: true`); every `uses:` pinned by a 40-hex SHA with a version comment (tags re-resolved with `gh api`). `check-install-script.sh --release` guarded by `-f`. `check-pubkey.sh` on scratch copies: absent and `""` → "missing or empty", `"abc"` and a base64 of a 3-byte key line → "does not decode", a `tauri signer generate` `.pub` (as SPEC-0022's `test.pub` will be) → PASS. `rg APPLE_CERTIFICATE .github` → two header comments; `rg 'secrets\.' .github` → `release.yml` (`sign`, `updater-sign`) and `signing-check.yml`; no `createUpdaterArtifacts`. YAML parses (`ruby -ryaml`); no actionlint on this Mac |
| AC-8 | Pass | `assemble.sh --check` on doctored copies of the AC-5 output: other throwaway pubkey → `FAIL  .sig key number 'B215…' vs public key 'BF8E…'`; assets renamed to 0.0.1 with a consistent `latest.json` 0.0.1 and fresh sums → `FAIL CFBundleShortVersionString` and `FAIL trusted comment … lacks version:0.0.1`; `latest.json` version changed → `FAIL latest.json does not match`; a byte appended to the zip → `Breathbar_0.0.0_aarch64.zip: FAILED`, `FAIL shasum`; to the DMG → attach, CDHash, layout and `shasum` FAIL; to the `.sig` → `latest.json` and `shasum` FAIL. Each exit 1. Signed mode: no `## [0.0.0]` section → "CHANGELOG.md has no non-empty '## [0.0.0]' section", exit 1, no output folder; an empty `## [0.0.0] - …` section (temp clone) → same; `--dry-run` with that empty section falls back (NOTE line) |
| AC-9 | Pass | Ruleset `release-tags` (id 30068266) created on 2026-12-20, after the merge (#33), by the agent with `gh api --method POST repos/guilhermeeng99/breathbar/rulesets --input .github/rulesets/release-tags.json`. Read back with `gh api repos/guilhermeeng99/breathbar/rulesets/30068266`: `target: tag`, `enforcement: active`, include `refs/tags/v*`, exclude none, rules `creation`, `update`, `deletion`, `non_fast_forward`, bypass `RepositoryRole` 5 (admin) `always`: the same as the file (compared field by field with `jq`). CI green on #33. Line counts: `release.sh` 127, `create-updater-key.sh` 172, `release/assemble.sh` 175, `release/package.sh` 91, `release/updater-sign.sh` 68, `release/lib.sh` 81, `release/changelog.pl` 90, `release/draft.sh` 57, `release/check-version-sync.sh` 53, `release/bundle.sh` 54, `release/dry-run-local.sh` 48, `release/check-pubkey.sh` 20, runbook 147. §3.11 docs updated |
| AC-10 | Pass | Owner ran `scripts/create-updater-key.sh --set-github-secrets` on 2026-12-20: key number `99FFF3C4B8AFBF6C`. The agent committed the `plugins.updater.pubkey` it wrote (the diff added only that key) and pinned the key number in SPEC-0022's `EXPECTED_KEYNUM`; `scripts/release/check-pubkey.sh` → `PASS  plugins.updater.pubkey decodes (key number 99FFF3C4B8AFBF6C)`. Read-only `gh api repos/guilhermeeng99/breathbar/environments/signing/deployment-branch-policies` → `main` (branch), `v*` (tag); `gh secret list --env signing` → `MACOS_CERTIFICATE_P12`, `MACOS_CERTIFICATE_PASSWORD`, `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; `gh secret list` (repository) → none. Backup of the private key: the owner's private Google Drive folder "Projetos/Breathbar/Chave de atualização (updater)" (password, `.pub` and a README there; the key file being added by the owner) |
| AC-11 | Pass | 2026-12-20: bump PR #44, then `scripts/release.sh --tag 0.1.0-rc.1` run by the agent at the owner's explicit request (admin account; the `release-tags` ruleset logged "Bypassed rule violations… creations being restricted", i.e. only the admin bypass let it through). Release run 50688273122 green: Verify tag, Build (unsigned), Sign and package (log: `check-signature.sh` PASS, DR `identifier "io.github.guilhermeeng99.breathbar" and certificate root = H"837aebe81bc46485be5924fcbf434da4593345fa"`, same as SPEC-0024 AC-9), Updater signature, Draft release; Release dry run skipped. `gh release view v0.1.0-rc.1`: `isDraft: true`, `isPrerelease: true`, six assets (dmg, zip, tar.gz, .sig, latest.json, SHA256SUMS.txt). Downloaded: `shasum -a 256 -c` 5 × OK; the zip's app passes `check-signature.sh` 8/8 and reports 0.1.0-rc.1; the `.sig` key number is `99FFF3C4B8AFBF6C` (the committed pubkey). `curl -sI …/releases/latest/download/latest.json` → 404. The draft is kept (not published) for SPEC-0023 O-2 (download the DMG in a browser, Open Anyway) |
| AC-12 | Pass (amended wording, §9) | 2026-12-20, owner's Mac (macOS 27.0.1), draft `v0.1.0-rc.1`: the zip and `SHA256SUMS.txt` fetched with `gh`, then `BREATHBAR_RELEASES_URL=file://<dir> bash scripts/install.sh --version 0.1.0-rc.1` (real `CERT_SHA1`) printed "checksum OK", "signature OK", "Breathbar 0.1.0-rc.1 is installed"; the installed app has only `com.apple.provenance`, launched with no Gatekeeper prompt, showed the onboarding and logged normally; Full Disk Access was later Granted on this Mac (`privacy: fda=Granted`, SPEC-0022 AC-15 run). Evidence: SPEC-0023 §3.11 evidence 4 and PR #46, [devlog 2026-12-20-gatekeeper-macos27](../devlog/2026-12-20-gatekeeper-macos27.md). The browser DMG/zip with Open Anyway (the old wording) failed: trashed, no Open Anyway (§3.11 evidence 1–3) |
| AC-13 | Open, partly met | Met: SPEC-0022 AC-15 (2026-12-20); v1.0.0 published 2026-12-21 15:18 UTC and v1.0.1 2026-12-22 14:12 UTC, each with six assets, not draft, not prerelease (`gh release view`, read on 2026-12-24); `releases/latest/download/latest.json` returns a valid manifest (version 1.0.1, both platform keys, signature), and `/releases/latest` opens the v1.0.1 page. Not met before publishing: O-7 and O-3a ([release exception](../roadmap.md#release-exception-v100)). The check of the v1.0.0 draft (§3.8) was not recorded. Pending: O-7, O-4 |

`draft.sh` (step 8) with a stubbed `gh` and a fake `GITHUB_ACTIONS`/`GITHUB_REF`:
no release → `gh release create v0.0.0 --draft --verify-tag --title "Breathbar 0.0.0" --notes-file … <6 assets>`;
an rc → `--prerelease` added; an existing draft → `upload --clobber` + `edit --notes-file`;
a published release → "already published", exit 1; any other `gh` error → exit 1;
outside Actions → refused.

Local checks: `bun install --frozen-lockfile`, `bun run typecheck`,
`bun run test` (37 files, 632 tests), `bun run build`: pass. No Rust source
and no `tauri.conf.json` change, so the cargo steps were not needed (the dry
run compiled the release binary with `--locked`). `bash -n` on every script,
`perl -c` on `changelog.pl`; `scripts/check-no-private-keys.sh` passes.

## 8. Implementation log

- **Done (agent part):** `.github/workflows/release.yml`,
  `.github/rulesets/release-tags.json`, `scripts/release.sh`,
  `scripts/create-updater-key.sh`, `scripts/release/{lib.sh,check-version-sync.sh,check-pubkey.sh,bundle.sh,package.sh,updater-sign.sh,assemble.sh,draft.sh,dry-run-local.sh,changelog.pl}`,
  the version-sync step in `ci.yml` *Frontend*, `.gitignore`
  (`Breathbar-updater-*/`), `docs/process/releasing.md`, owner checklist (the
  old Release section rewritten, no duplicates), `AGENTS.md` (commands and the
  release rule), roadmap, docs index, SPEC-0003 and SPEC-0024 §9 rows.
- **Deviation (job layout), see §3.13:** SPEC-0024's security review came after
  this spec's §3.6 and forbids any install, build or third-party code on a
  runner that holds the identity. So tauri bundles only the unsigned app in a
  secret-free job; the DMG, zip and tar.gz are made after `codesign` with Apple
  tools; the updater signature is a separate job on a fresh runner whose
  install runs no lifecycle script. `createUpdaterArtifacts` is never used.
- **Choices inside the spec:**
  - `check-version-sync.sh` takes the most common value as the reference, so
    the odd file out is the one named; `--root` lets it run on scratch copies.
  - `release.sh` computes the new CHANGELOG in a temp file before it switches
    branch or edits anything, so a refused fold or an empty Unreleased leaves
    no branch and no change. `perl` per file (a shared `$d` across files
    skipped `tauri.conf.json` in the first test run).
  - `create-updater-key.sh` compares the live ruleset and the file on target,
    enforcement, include/exclude, rule types and bypass actors (the API adds
    ids and other fields). Owner mode refuses a non-tty stdin, like `--tag`.
  - `assemble.sh` has `--check DIR`; `draft.sh` treats only gh's "release not
    found" as "no release" and refuses to run outside Actions on the tag.
  - `codesign` output in `assemble.sh` is read with `|| true` so a failed
    mount is a FAIL line and not a silent `set -e` exit (found in AC-8).
- **Not run by the agent (by design):** owner modes (`release.sh --tag`
  without the dry-run guard except one run in the temp clone whose `origin`
  is a local bare repo, which the tty guard refused; `create-updater-key.sh`
  without `--preflight-only`/dry-run except one stub-`HOME` run the tty guard
  refused), any `gh` write, the ruleset creation (after merge, AC-9).
- **Code review fixes (2026-12-20):**
  - `release.sh --tag` preflight requires an admin active `gh` account (the
    `release-tags` ruleset lets only admins create or delete `v*` tags); the
    "already exists locally" message names `git tag -d`. Runbook §2/§4/§5 and
    the owner checklist keep the admin account active through the rc tag and
    `gh release delete --cleanup-tag`, add `git tag -d`, and switch back after.
  - CHANGELOG fold: a bump from an rc to a version with another base
    (`0.1.0-rc.1` → `1.0.0-rc.1`) folds the old line's rc sections into the new
    section (`changelog.pl fold [BASE]`), so no unpublished rc section survives
    into the v1.0.0 notes (§3.4).
  - `create-updater-key.sh`: preflight checks `bun tauri --version`; after the
    output folder is made, an EXIT handler prints the state left and either the
    `gh` commands still to run (GitHub stage) or how to start again; runbook §6
    "Interrupted run".
  - `release.yml` `pull_request.paths` adds `scripts/lib/signing.sh` (sourced by
    `bundle.sh`, `package.sh`, `assemble.sh`); §3.6 and runbook §7 updated.
  - SPEC-0022 §3.2/§3.9/§9 now cite §3.13 (unsigned app, `package.sh` tar.gz,
    `updater-sign.sh` `.sig`).
  - Checks (scratch clone with a local bare `origin`, stub `gh`, scratch
    `HOME`; all deleted): synthetic `changelog.pl` folds (same base keeps
    `0.1.0-rc.1`; cross base folds it, also with an empty Unreleased);
    `release.sh` 0.0.0 → `0.1.0-rc.1` (move) → `1.0.0-rc.1` (fold) → `1.0.0`
    (fold) leaves one `## [1.0.0]` with all 18 original entries plus the new
    one and no rc heading; `--tag` with `BREATHBAR_RELEASE_DRY_RUN=1` refuses a
    non-admin stub and names `git tag -d`; key script preflight refuses without
    `node_modules`; owner mode run through `expect` with a stub `gh` whose
    `secret set` fails printed the INTERRUPTED summary and the three `gh`
    commands (throwaway key, scratch `HOME`, scratch clone only); `--self-test`
    and `--preflight-only` pass.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M6 release workflow (roadmap, ADR-0011, NFR-9) |
| 2026-12-20 | Revised after independent review: rc drafts never published before v1.0.0, AC-13 only at v1.0.0, rc tag public (§3.8, §3.11, AC-11, AC-13); `assemble.sh` sole notes generator including SPEC-0023's `packaging/release-notes-install.md`, `check-install-script.sh --release` in `verify`, `releasing.md` sole runbook with a SPEC-0023 section (§2, §3.6, §3.7, §3.11, §3.12); explicit `if:` event guards (§3.6, AC-7); `setup-bun` `no-cache: true` (§3.6, AC-7); dry-run notes fallback and signed-mode missing-section failure (§3.7, AC-5, AC-8); AC-11 checks `latest.json` 404 and `isDraft`; key script preflight requires admin and a live `release-tags` ruleset, owner credentials on agent's Mac noted (§3.2, §3.5, §3.10, §6); rc→final CHANGELOG fold (§3.4, AC-2); local dry run uses its own `CARGO_TARGET_DIR` (§3.7, §3.9, AC-5) | Independent review findings; roadmap release policy (no public release before v1.0.0); SPEC-0023 split of release responsibilities |
| 2026-12-20 | Cross-spec consistency pass (M5/M6) | `verify` checks the pubkey is present, non-empty and decodes as a minisign public key (SPEC-0022 AC-1 rules), AC-7 case added, contract row (§3.6, §3.12); AC-13 reworded to the shared release sequence: SPEC-0022 AC-15 (exits 2–3), SPEC-0023 O-7 (exit 4), the v1.0.0 draft check and the draft-asset install before publishing, then publish, then SPEC-0023 O-4 (exit 1) on the published release with any fix in v1.0.1 (AC-13, §3.12, §6 "Long tail"); §6 coordination item marked aligned (SPEC-0023 no longer publishes an rc and runs the install-script guard in `verify`) | Verified cross-spec findings (prerelease contradiction, opposite owner order, release gate wording) |
| 2026-12-20 | Implementation (agent part); status In progress (owner step pending). Job layout amended (§3.13, notes in §3.6/§3.7): `build` / `sign` / `updater-sign` / `release` jobs instead of one `release` job; `package.sh`, `updater-sign.sh`, `draft.sh`, `check-pubkey.sh`, `lib.sh`, `changelog.pl` added; `assemble.sh` gains `--in`, `--check`, `--pubkey`; tauri no longer makes the DMG or updater artifacts (`createUpdaterArtifacts` unused) | SPEC-0024's later security review (its §3.10 contract) forbids install, build and third-party code on a runner holding the identity; the single job of §3.6 would have broken it. §7, §8 filled; AC-1…AC-5, AC-7, AC-8 pass; AC-6 and AC-9 need the PR and the merge |
| 2026-12-20 | Code review fixes: `--tag` needs an admin account and the runbook/checklist keep it active through tag and delete, with `git tag -d` (§3.4); rc fold across bases (§3.4); key script `bun tauri` preflight and interrupted-run report (§8, runbook §6); `scripts/lib/signing.sh` in the dry-run path filter (§3.6); SPEC-0022 updated for §3.13 (§3.11) | Verified code review findings |
| 2026-12-20 | SPEC-0023 merged after this spec: `packaging/release-notes-install.md` exists (the install part `assemble.sh` includes verbatim), `docs/process/releasing.md` §8 holds its "Install guide (SPEC-0023)" items, and the `verify` job's `bash scripts/check-install-script.sh --release` now runs instead of being skipped | One owner per artifact (SPEC-0023 §3.8); no change to this spec's design |
| 2026-12-20 | AC-9 Pass: `release-tags` ruleset (id 30068266) live and matching `.github/rulesets/release-tags.json` (§7); PR number recorded | Post-merge step of the agent part |
| 2026-12-20 | AC-10 Pass: owner's updater key `99FFF3C4B8AFBF6C` created; pubkey committed and pinned (SPEC-0022 AC-1); `signing` policies `main` + `v*`, four environment secrets, no repository secrets (§7); status updated | Post-owner-step commit of the pubkey (§3.2) |
| 2026-12-20 | Owner confirmed the §3.13 job layout (keep `verify` / `build` / `sign` / `updater-sign` / `release`); updater key backup complete in the private Drive folder | Owner decision asked by the checklist's "Start here" step 3 |
| 2026-12-20 | AC-11 Pass: `v0.1.0-rc.1` draft (run 50688273122) | First rc tag pushed by the agent at the owner's request; draft kept for O-2 |
| 2026-12-21 | Review fix: AC-12's "runs (tray, panel, log)" narrowed to "runs (onboarding shown, log normal)", what the rc.1 install recorded (the tray icon and panel were not recorded on that install); owner checklist line matches | Review finding: the evidence did not cover tray and panel |
| 2026-12-21 | AC-12 amended and Pass: the draft's zip installed by `scripts/install.sh` from a `file://` copy ("checksum OK", "signature OK", installed, launched with no Gatekeeper prompt) instead of "installs with Open Anyway"; §3.8 draft check noted; AC-13 marked "after publishing" (does not block O-7); status updated | Owner approved (O-7 decisions 1 and 2): on macOS 27 a browser-downloaded, un-notarized app is trashed with no Open Anyway (SPEC-0023 §3.11, PR #46, devlog 2026-12-20-gatekeeper-macos27); the installer path was run on `v0.1.0-rc.1` on 2026-12-20 |
| 2026-12-21 | §3.2: the agent pushes `v*` tags (`release.sh --tag` with the owner's admin account); without a terminal `release.sh --tag` pushes only with `BREATHBAR_RELEASE_CONFIRM` equal to the tag (§3.4); publishing and secrets stay the owner's | Owner decision: the agent tags every release (first used for `v1.0.0-rc.1`) |
| 2026-12-21 | §3.7 `assemble.sh` fallback install text points at the README's one-line installer instead of "Open Anyway" (script string changed to match) | Docs refresh: open Next item of the 2026-12-20 gatekeeper devlog; macOS 27 shows no Open Anyway |
| 2026-12-24 | AC-13 and the header record what v1.0.0 (2026-12-21) and v1.0.1 (2026-12-22) proved, and that v1.0.0 was published with O-7 and O-3a open; AC-13 stays unticked | Owner request in PR #58; [release exception](../roadmap.md#release-exception-v100) |
| 2026-12-27 | The header names v1.0.2: six assets, not draft, not prerelease; `/releases/latest` opens it and `latest.json` says 1.0.2. The draft check of §3.8 was done without the install, and an agent published it, both for this release only. AC-13 is about v1.0.0 and does not change | Owner decision; [release exception](../roadmap.md#release-exception-v102) |
