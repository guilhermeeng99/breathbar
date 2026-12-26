# Releasing Breathbar

The only release runbook ([SPEC-0021](../specs/SPEC-0021-release-workflow.md);
NFR-9's release checklist lives here). Releases are free: signed with the
project's self-signed certificate ([code signing](code-signing.md)), not
notarized ([ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md)),
Apple silicon only, on GitHub Releases.

**Rules**
- A tag `vX.Y.Z` (or `vX.Y.Z-rc.N`) only ever produces a **draft** release.
  Nothing becomes public by itself.
- **The agent** pushes `v*` tags (owner decision, 2026-12-21), with the
  owner's admin account, after the bump PR is merged. **Only the owner**
  publishes releases and handles secrets; agents never do, even though the
  owner's admin `gh` account is in the keyring of the agent's Mac
  (SPEC-0021 §3.2, §3.10).
- **No public release before v1.0.0** (roadmap release policy): rc and `0.x`
  drafts are deleted or kept as drafts, never published, not even as a prerelease.
- A published release is never edited or re-uploaded: ship a new patch version.

## 1. Bump the version (agent or owner)

On a clean tree, with the release's entries under `## [Unreleased]` in
`CHANGELOG.md`:

```bash
scripts/release.sh 1.0.0          # or 1.0.0-rc.1
```

It creates `release/v1.0.0` when run on `main`, rewrites the version in
`package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and
`src-tauri/Cargo.lock` (one line), and moves the Unreleased entries under
`## [1.0.0] - <today, UTC>`. It refuses an equal or lower version and an empty
Unreleased, and it does not commit: it prints the `git` and `gh pr create`
commands. Release candidates:

- `1.0.0-rc.1` → `1.0.0-rc.2` with nothing new: allowed; the section says
  "No changes since 1.0.0-rc.1."
- `1.0.0-rc.N` → `1.0.0`: allowed with an empty Unreleased; every
  `## [1.0.0-rc.*]` section is folded into one `## [1.0.0]` section, so the
  final notes cover the whole version.
- An rc to another version (`0.1.0-rc.1` → `1.0.0-rc.1` or `1.0.0`): the
  unpublished `## [0.1.0-rc.*]` sections are folded into the new section too.

After a fold, read the whole new section before the PR: an entry that a later
entry cancels (added in one rc, removed before the release) describes something
that nobody will get. Delete it, with the entry that removed it, or merge the
two; keep only what the published version has. The section becomes the public
release notes. (v1.0.0 skipped this step, see its note in `CHANGELOG.md`.)

CI's *Frontend* job runs `scripts/release/check-version-sync.sh` on every PR,
so the four version files can't drift apart (the CHANGELOG section is checked
with `--tag` in the release `verify` job).

## 2. Tag (agent; owner can too)

After the bump PR is merged, on `main`, up to date, with a clean tree, with
the owner's **admin** `gh` account (only admins may create or delete `v*`
tags). The owner, in a terminal:

```bash
gh auth switch            # to your admin account
scripts/release.sh --tag 1.0.0
```

The agent, which has no terminal to answer the prompt and does not switch the
active account: the admin account's token for `gh`, its credentials for the
`git push`, and the tag named in `BREATHBAR_RELEASE_CONFIRM`:

```bash
GH_TOKEN="$(gh auth token --user <admin>)" BREATHBAR_RELEASE_DRY_RUN=1 scripts/release.sh --tag 1.0.0   # preflight
GH_TOKEN="$(gh auth token --user <admin>)" BREATHBAR_RELEASE_CONFIRM=v1.0.0 \
  GIT_CONFIG_COUNT=2 GIT_CONFIG_KEY_0=credential.helper GIT_CONFIG_VALUE_0= \
  GIT_CONFIG_KEY_1=credential.helper \
  GIT_CONFIG_VALUE_1='!f() { echo username=<admin>; echo "password=$(gh auth token --user <admin>)"; }; f' \
  scripts/release.sh --tag 1.0.0
```

It checks: on `main`, `HEAD` = `origin/main`, versions and CHANGELOG section
match the tag, the tag doesn't exist yet (locally or on `origin`), the active
`gh` account is a repository admin. Then it asks
`Push tag v1.0.0? [y/N]` (or, without a terminal, needs
`BREATHBAR_RELEASE_CONFIRM=v1.0.0`; any other value stops it). **A pushed tag is public** (the repository is
public), even while its release is still a draft.
`BREATHBAR_RELEASE_DRY_RUN=1` stops it after the checks.

## 3. What CI does (`.github/workflows/release.yml`)

| Job | Runner | Secrets | Does |
| --- | --- | --- | --- |
| `verify` | ubuntu | none | version sync + tag + CHANGELOG; tagged commit is on `main`; `Cargo.toml` `repository`; `plugins.updater.pubkey` decodes; `scripts/check-install-script.sh --release` when present |
| `build` | macOS | none | `bun install`, `bun tauri build --no-bundle`, `arm64` check, unsigned `.app` (`scripts/release/bundle.sh`) |
| `sign` | macOS, `signing` | p12 | import identity → `scripts/release/package.sh signed` (codesign, `check-signature.sh`, DMG, zip, tar.gz) → cleanup |
| `updater-sign` | ubuntu, `signing` | updater key | `bun install --ignore-scripts`, `scripts/release/updater-sign.sh signed` |
| `release` | macOS | `github.token` (write) | `scripts/release/assemble.sh` (all checks), `scripts/release/draft.sh` |

No install, build or third-party code runs on the runner that holds the
code-signing identity (SPEC-0024 §3.10). The job layout is a contract; read
the header of `release.yml` before changing it.

## 4. Check the draft (owner)

On the release page (or `gh release view v1.0.0`):

- [ ] Six assets: `Breathbar_1.0.0_aarch64.dmg`, `…_aarch64.zip`,
      `…_aarch64.app.tar.gz`, `…_aarch64.app.tar.gz.sig`, `latest.json`,
      `SHA256SUMS.txt`. The body is the CHANGELOG section, the install part,
      the certificate SHA-1 and the checksums.
- [ ] Download them into an empty folder and run `shasum -a 256 -c SHA256SUMS.txt`.
- [ ] Install it on your Mac with the terminal installer from the folder you
      downloaded (`BREATHBAR_RELEASES_URL=file://<dir> bash scripts/install.sh
      --version X.Y.Z`, the zip under `<dir>/download/vX.Y.Z/`), or by the
      manual path of `docs/install.md` (zip, checksum, `xattr -dr` before the first open).
      Not with a browser-downloaded DMG and Open Anyway: on macOS 27 that copy
      is moved to the Trash and there is no Open Anyway (SPEC-0023 §3.11). It
      runs: tray icon, panel, log lines.
- [ ] Full Disk Access granted to the previous version is still granted (NFR-9).

Then:
- **Before v1.0.0** (any rc, any `0.x`): do **not** publish. Delete the draft
  and its tag with `gh release delete v1.0.0-rc.1 --cleanup-tag` (admin account
  active), then `git tag -d v1.0.0-rc.1` for your local copy; or keep the
  draft.
- When done, `gh auth switch` back to the agent's account.
- **v1.0.0 and later**: **Publish** (not prerelease, *Set as the latest
  release*). The updater reads `releases/latest/download/latest.json`, which
  only resolves to a published, non-prerelease release. Then update
  "Where things stand" in the [roadmap](../roadmap.md) and the list at the top of
  the [owner checklist](../owner-checklist.md). If a step planned
  before publishing is skipped, record it the same day, as in the
  [v1.0.0 exception](../roadmap.md#release-exception-v100).

## 5. When something fails

- **A job failed before `release`**: fix it on `main` with a PR. A tag can't
  move (the `release-tags` ruleset); delete the tag and draft (owner, admin
  account active: `gh release delete vX --cleanup-tag`, or
  `git push --delete origin vX` if no draft exists), then the local tag
  (`git tag -d vX`), bump to the next patch or rc if the fix changed the app,
  tag again.
- **Only a flaky step failed** (runner, network): re-run the failed jobs from
  the Actions page. A re-run with an existing **draft** replaces its assets
  (`--clobber`) and notes; a re-run against a **published** release fails on
  purpose.
- **A published release is wrong**: never edit it or its assets. Ship
  `X.Y.(Z+1)`.

## 6. The updater key

Created once by the owner: `scripts/create-updater-key.sh --set-github-secrets`
(about 2 minutes; `--preflight-only` checks first). Before it, an agent creates
the `release-tags` ruleset from `.github/rulesets/release-tags.json` after the
SPEC-0021 merge; the `--set-github-secrets` preflight refuses to widen the
`signing` environment to `v*` tags until that ruleset is live and matches the
file, and it needs the owner's admin account (`gh auth switch`).

It writes `~/Breathbar-updater-YYYYMMDD/` (key, `.pub`, password), puts the
public key into `plugins.updater.pubkey` in `src-tauri/tauri.conf.json` (the
agent commits it), adds the `v*` tag rule to `signing` and uploads
`TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` as
environment secrets (stdin only). Without the flag it prints those `gh`
commands.

- **Interrupted run**: if the script stops after it began writing, it prints
  what it left. Stopped at the GitHub step (key and pubkey done): run the `gh`
  commands it prints, then back up. Stopped earlier: `git checkout
  src-tauri/tauri.conf.json`, delete `~/Breathbar-updater-YYYYMMDD/`, fix the
  error and run it again (the preflight refuses while either is left).
- **Back up**: one password-manager entry "Breathbar updater key" with the key
  file and the password, then delete the folder.
- **Status**: created 2026-12-20, key number `99FFF3C4B8AFBF6C`; the pubkey is
  committed and pinned (`EXPECTED_KEYNUM`, SPEC-0022 AC-1). The owner keeps the
  backup in a private Google Drive folder ("Projetos/Breathbar/Chave de
  atualização (updater)") instead of a password manager.
- **Lost key or password**: no installed copy can auto-update again. Users
  reinstall by hand once from the README; say so in the next release notes.
  Rotation is SPEC-0022's.

## 7. Dry runs

- **Local** (agent, before a PR that touches the release path):
  `scripts/release/dry-run-local.sh`. No secret, ad-hoc signature, unsigned
  DMG, throwaway updater key; builds into `src-tauri/target/release-dry-run`
  so the signed bundle from `scripts/sign-local.sh` stays untouched; no
  keychain, no TCC prompt (no Finder automation), no GitHub. Prints the output
  folder with the six assets and `release-notes.md`.
- **CI**: the `dry-run` job runs on every PR that touches
  `release.yml`, `scripts/release.sh`, `scripts/release/**`, the signing
  scripts (`ci-import-signing-identity.sh`, `check-signature.sh`,
  `scripts/lib/signing.sh`) or `tauri.conf.json`, and on `gh workflow run release.yml` (from
  `main`). Its artifact `breathbar-release-dry-run` holds the output for 7 days.
- After every `@tauri-apps/cli` bump (Dependabot touches `bun.lock` only, so
  the PR filter misses it): run `dry-run-local.sh` or dispatch the workflow.
- `scripts/release/assemble.sh --check DIR` re-runs every check on an
  assembled folder.

## 8. Install guide (SPEC-0023)

Items from [SPEC-0023](../specs/SPEC-0023-install-guide.md) §3.8. The owner's
first-release sequence (O-1 … O-9) is in the
[owner checklist](../owner-checklist.md#m6--first-public-release).

**Release-prep PR (agent), first release only**
- [x] Remove the "Available from v1.0.0" paragraph at the top of the Install
      section in `README.md` **and** `README.pt-BR.md`.

**Release-prep PR (agent), every release**
- [ ] `bash scripts/check-install-script.sh --release` passes (it also runs in
      SPEC-0021's `verify` job): `CERT_SHA1` in `scripts/install.sh` equals the
      SHA-1 of `packaging/macos/breathbar-codesign.cer`, and the install guide (`docs/install.md`) prints it.
- [ ] `bash scripts/check-readme.sh` passes; `packaging/release-notes-install.md`
      still matches `docs/install.md` (it is included verbatim in the release notes).

**After Publish (owner)**
- [ ] With an older, previously launched Breathbar in `/Applications` (quit it
      first), run the README one-liner. Note any App Management prompt
      ("Terminal was prevented from modifying apps" or similar); if one shows,
      tell the agent, who adds it to the Updates text of `docs/install.md`.
- [ ] In the download folder: `shasum -a 256 -c SHA256SUMS.txt --ignore-missing`
      prints `OK` for each downloaded file.
- [ ] The in-app updater offers the new version (SPEC-0022).
- [ ] If the Homebrew tap exists (O-8): from this repository,
      `scripts/render-cask.sh X.Y.Z <download folder>/SHA256SUMS.txt >
      <tap clone>/Casks/breathbar.rb`; in the tap, `brew audit --cask --online
      breathbar`, then commit and push.

## 9. Previews for Windows and Linux (owner)

Steps from [SPEC-0035](../specs/SPEC-0035-windows-linux-packages.md) §3.7. A preview is a
**pre-release** with the tag `preview-<N>` and five files; it has nothing to do with the
`v*` releases above. Only the owner publishes one, when the owner decides, in a terminal.
Agents never run `prerelease.sh`.

```bash
gh auth switch                                     # the admin account
gh workflow run preview.yml --ref main
gh run list --workflow preview.yml --limit 1       # wait for green; note the run id
scripts/preview/prerelease.sh draft <run-id>       # prints the tag, e.g. preview-7
# open the draft on GitHub and read it
scripts/preview/prerelease.sh publish preview-7    # asks you to type the tag
gh auth switch                                     # back
```

Then the website, which offers the preview that `site/preview.json` names
([SPEC-0036](../specs/SPEC-0036-three-systems-in-public.md) §3.3): change the tag and the
version there, in a pull request. The agent can do that. Until its merge, the website offers
the old preview, so **delete the old one only after the website has the new one**.
`scripts/preview/check-site.sh` says whether every download answers; the website is not
published while one does not.

Friends need only the website ([Windows](https://guilhermeeng99.github.io/breathbar/#install-windows),
[Linux](https://guilhermeeng99.github.io/breathbar/#install-linux)). It leads to the guides
([Windows](../install-windows.md), [Linux](../install-linux.md)) and to the
[list for testers](../test-preview.md).

- **Not with GitHub's web form.** Macs find updates at `releases/latest`. One box left
  unticked there makes a preview "the latest release", and then Macs say "Couldn't check
  right now" and get no update. The script cannot make that mistake.
- **Is it still right?** `scripts/preview/prerelease.sh check` reads what a Mac reads, at any
  time and without an account. After a publish, also click "Check now" on a Mac: it says
  "You're on the latest version."
- **If `check` fails and names a preview**, run the command it prints: it hides that preview.
  In every other case it prints no command, because a `v*` release is never edited or
  hidden: see section 5.
- **If `draft` stops at the upload**, GitHub keeps a draft with a file missing, and `publish`
  refuses it. Run the `delete` command that the script prints, then `draft` again.
- **A preview is never edited.** Publish a new one, change the website, and then remove the
  old one, again with the admin account (`gh auth switch` before and after):
  `scripts/preview/prerelease.sh delete preview-6`.
- The files of a run stay on GitHub for 30 days. After that, start a new run.
- The digest of the Ubuntu image in `preview.yml` is renewed by hand, in both jobs.
