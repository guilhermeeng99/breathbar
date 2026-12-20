# SPEC-0021: Release workflow

| Field | Value |
| --- | --- |
| Status | Approved (autonomous mode, 2026-12-20) |
| Milestone | M6 |
| Requirements | NFR-9 (signed release, SHA-256 checksums), FR-65 (the release side only: signed updater artifacts and `latest.json`; the in-app updater is SPEC-0022) |
| Related ADRs | [ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md), [ADR-0002](../architecture/decisions/0002-distribution-outside-app-store.md) |
| Depends on | SPEC-0001 (versions, bundle id), SPEC-0003 (`ci.yml`, ruleset, SHA pinning), SPEC-0024 (identity, `signing` environment, `ci-import-signing-identity.sh`, `check-signature.sh`, CI signing order). **Consumed by** SPEC-0022 (pubkey, endpoint, `latest.json`), SPEC-0023 (asset names, `SHA256SUMS.txt`) |
| Branch / PR | `spec/0021-release-workflow` / #? |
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
| `scripts/release.sh --tag X.Y.Z` (creates and pushes the tag) | **owner** |
| Check the draft (§3.8 list), download, install; then delete or keep the draft (before v1.0.0) or **Publish** (v1.0.0 and later) | **owner** |

The agent **never** pushes a `v*` tag, publishes or edits a published release,
uploads or reads a secret, or runs the owner modes except under the dry-run
guards of §3.4 and §3.5. This rule is enforced by this section and AGENTS.md,
not by GitHub: the owner's admin `gh` account is also in the keyring on the
agent's Mac (§3.10).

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

**`--tag X.Y.Z`** (owner): requires `main`, a clean tree, `HEAD` equal to
`origin/main` after `git fetch`, §3.3 with `--tag vX.Y.Z`, no existing local or
remote tag, and `gh auth status`. Prints what will happen ("pushes tag vX.Y.Z;
CI builds a signed draft release; nothing is published"), asks
`Push tag vX.Y.Z? [y/N]`, then `git tag -a vX.Y.Z -m "Breathbar X.Y.Z"` and
`git push origin vX.Y.Z`. Guards, as SPEC-0024 §3.4: with
`BREATHBAR_RELEASE_DRY_RUN=1` it stops after the preflight whatever the answer,
and it never treats a missing or non-tty stdin as "y".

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

```yaml
on:
  push: { tags: ["v*"] }
  pull_request:
    paths: [".github/workflows/release.yml", "scripts/release.sh", "scripts/release/**",
            "scripts/ci-import-signing-identity.sh", "scripts/check-signature.sh",
            "src-tauri/tauri.conf.json"]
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
section; "first install needs Open Anyway once; macOS 14+, Apple silicon");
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
"Open Anyway"; the app runs and Full Disk Access granted to the previous version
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
| Releases are drafts; only the owner tags and publishes; nothing is published before v1.0.0 (rc drafts are deleted or kept as drafts, never published); v1.0.0 is published after M6 exits 2–4 pass, exit 1 is checked on the published release (AC-13) | process, SPEC-0022, SPEC-0023 |
| `verify` refuses a release unless `plugins.updater.pubkey` is present, non-empty and decodes (§3.6) | SPEC-0022 |
| `assemble.sh` is the only generator of `release-notes.md`; it includes `packaging/release-notes-install.md` verbatim when present (else a minimal pointer) | SPEC-0023 (supplies the fragment) |
| The `verify` job runs `bash scripts/check-install-script.sh --release` when the file exists | SPEC-0023 (supplies the script) |
| `docs/process/releasing.md` is the only release runbook; SPEC-0023 adds its items to its "Install guide (SPEC-0023)" section | SPEC-0023 |
| Jobs guarded by event: `verify`/`release` only on `push` of `refs/tags/v*`; `dry-run` never on `push` | SPEC-0024 (who gets `signing`) |

## 4. Acceptance criteria

Agent, before the owner step:
- [ ] AC-1: `check-version-sync.sh` passes on the repo; fails (non-zero, names
      the file) when any one of the four versions differs, on a bad format
      (`1.0`, `v1.0.0`), and with `--tag` on a wrong tag or a missing CHANGELOG
      section (scratch copies). `ci.yml` Frontend runs it; job names unchanged.
- [ ] AC-2: `release.sh 0.1.0` in a temp clone changes exactly the five files,
      Cargo.lock by one line, moves Unreleased under `## [0.1.0] - <date>`, and
      then `cargo metadata --locked` and §3.3 pass; it refuses an equal or lower
      version, a dirty tree and an empty Unreleased. rc case: `0.1.0-rc.1`, then
      `0.1.0-rc.2` with an empty Unreleased (section has the "No changes since"
      line), then `0.1.0` with an empty Unreleased folds both rc sections into
      one non-empty `## [0.1.0] - <date>` with no rc headings left.
- [ ] AC-3: `release.sh --tag` with `BREATHBAR_RELEASE_DRY_RUN=1` and
      `</dev/null` in a temp clone stops after the preflight: no tag created
      (`git tag -l 'v*'` empty), nothing pushed; it refuses a tree not equal to
      `origin/main`.
- [ ] AC-4: `create-updater-key.sh --self-test` passes (key numbers match, temp
      dir gone); `--preflight-only` with a scratch `HOME` writes nothing and
      exits before step 2; `--preflight-only --set-github-secrets` fails before
      any write when the active `gh` account is not admin, or (scratch, with a
      stubbed `gh`) when no matching `release-tags` ruleset is returned.
- [ ] AC-5: `dry-run-local.sh` at version 0.0.0 (no `## [0.0.0]` section)
      produces the six assets, with notes from `[Unreleased]` or the fixed
      placeholder and a `NOTE` line saying which; every §3.7 check PASSes;
      `shasum -a 256 -c` passes; the build went to
      `src-tauri/target/release-dry-run` and `src-tauri/target/release/bundle/macos/Breathbar.app`
      (if present) is unchanged (same CDHash before and after); no Finder
      automation prompt appeared and `tccutil`/System Settings were not touched.
- [ ] AC-6: the `dry-run` job is green on this spec's PR and its artifact holds
      the six assets; the run log shows no `secrets.` use and no environment.
- [ ] AC-7: `release.yml` review: triggers and permissions of §3.6; the three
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
- [ ] AC-8: a deliberate mismatch fails `assemble.sh`: wrong pubkey (key number),
      `latest.json` version ≠ signed version, tampered asset (`shasum -c`);
      and signed mode fails when the `## [V]` CHANGELOG section is missing or
      empty (while `--dry-run` falls back, AC-5).
- [ ] AC-9: after merge, `release-tags.json` is applied and
      `gh api repos/{owner}/{repo}/rulesets/<id>` matches the file. CI green;
      every new script < 400 lines; docs of §3.11 updated.

After the owner step (owner checklist; spec stays *In progress* until done):
- [ ] AC-10: the pubkey is committed; `gh api …/environments/signing/deployment-branch-policies`
      lists `main` (branch) and `v*` (tag); `gh secret list --env signing` lists
      the four secrets; `gh secret list` (repository) lists none of them.
- [ ] AC-11: the owner's first tag (`v0.1.0-rc.1`) produces a green run
      and a draft with the six assets; `check-signature.sh` in the log shows the
      same DR as SPEC-0024 AC-9; `gh release view vV --json isDraft` gives
      `true`; `curl -sI …/releases/latest/download/latest.json` returns 404 (no
      published release). The owner then deletes the draft and tag or keeps the
      draft; it is not published.
- [ ] AC-12: the owner downloads the DMG and zip, `shasum -a 256 -c` passes,
      the app installs with "Open Anyway" and runs (tray, panel, sampler log).
- [ ] AC-13: met **only by the v1.0.0 release**, in the release sequence of
      SPEC-0023 §3.9: **before publishing**, SPEC-0022 AC-15 (M6 exits 2 and
      3), SPEC-0023 O-7 (exit 4), the §3.8 draft check of the v1.0.0 draft and
      SPEC-0023's draft-asset install (O-3a) pass; then the owner publishes
      v1.0.0 and `releases/latest/download/latest.json` returns the §3.7 JSON.
      M6 exit 1 needs a published Latest release (README links and
      `install.sh` resolve `/releases/latest`), so it is checked **after**
      publishing (SPEC-0023 O-4); a failure there is fixed in v1.0.1, never by
      editing v1.0.0. The update itself is SPEC-0022's AC. Until then this
      spec stays *In progress*.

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

Filled when implementation is complete.

## 8. Implementation log

Filled during/after implementation.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M6 release workflow (roadmap, ADR-0011, NFR-9) |
| 2026-12-20 | Revised after independent review: rc drafts never published before v1.0.0, AC-13 only at v1.0.0, rc tag public (§3.8, §3.11, AC-11, AC-13); `assemble.sh` sole notes generator including SPEC-0023's `packaging/release-notes-install.md`, `check-install-script.sh --release` in `verify`, `releasing.md` sole runbook with a SPEC-0023 section (§2, §3.6, §3.7, §3.11, §3.12); explicit `if:` event guards (§3.6, AC-7); `setup-bun` `no-cache: true` (§3.6, AC-7); dry-run notes fallback and signed-mode missing-section failure (§3.7, AC-5, AC-8); AC-11 checks `latest.json` 404 and `isDraft`; key script preflight requires admin and a live `release-tags` ruleset, owner credentials on agent's Mac noted (§3.2, §3.5, §3.10, §6); rc→final CHANGELOG fold (§3.4, AC-2); local dry run uses its own `CARGO_TARGET_DIR` (§3.7, §3.9, AC-5) | Independent review findings; roadmap release policy (no public release before v1.0.0); SPEC-0023 split of release responsibilities |
| 2026-12-20 | Cross-spec consistency pass (M5/M6) | `verify` checks the pubkey is present, non-empty and decodes as a minisign public key (SPEC-0022 AC-1 rules), AC-7 case added, contract row (§3.6, §3.12); AC-13 reworded to the shared release sequence: SPEC-0022 AC-15 (exits 2–3), SPEC-0023 O-7 (exit 4), the v1.0.0 draft check and the draft-asset install before publishing, then publish, then SPEC-0023 O-4 (exit 1) on the published release with any fix in v1.0.1 (AC-13, §3.12, §6 "Long tail"); §6 coordination item marked aligned (SPEC-0023 no longer publishes an rc and runs the install-script guard in `verify`) | Verified cross-spec findings (prerelease contradiction, opposite owner order, release gate wording) |
