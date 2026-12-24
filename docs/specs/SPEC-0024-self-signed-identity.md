# SPEC-0024: Self-signed code-signing identity

| Field | Value |
| --- | --- |
| Status | Done (2026-12-20): every AC passes; AC-10 on the owner's Mac (signed release bundle from `/Applications`; the debug-level `sampler: sample` line was not seen, accepted on substitute evidence: `sampler: started` plus the panel's live per-app numbers, §7). Approved (autonomous mode, 2026-12-20) |
| Milestone | M4 |
| Requirements | NFR-9 (the identity part: stable signature so TCC grants survive updates; checksums and the Gatekeeper guide are SPEC-0021/0023) |
| Related ADRs | [ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md), [ADR-0009](../architecture/decisions/0009-launch-at-login-smappservice.md), [ADR-0002](../architecture/decisions/0002-distribution-outside-app-store.md) |
| Depends on | SPEC-0001 (`tauri.conf.json`, bundle id `io.github.guilhermeeng99.breathbar`, `.gitignore`), SPEC-0003 (`ci.yml`, ruleset, action pinning rules). **Consumed by** SPEC-0014 (AC-14, hardened-runtime quit check), SPEC-0015 and SPEC-0016 (bundle checks on a signed app; SPEC-0015 uses `--debug` for its test hooks), SPEC-0019 (Full Disk Access survives an update), SPEC-0021 (release workflow) |
| Branch / PR | `spec/0024-self-signed-identity` / #21; certificate: #38 |
| Created / Done | 2026-12-20 / 2026-12-20 |

## 1. Summary

Breathbar gets one free, self-signed code-signing certificate, valid for 10
years, so every build we ship carries the same designated requirement:
`identifier "io.github.guilhermeeng99.breathbar" and certificate root = H"<sha1>"`.
macOS ties TCC grants (Full Disk Access, notifications, the login item) to that
requirement, so they survive updates, which an ad-hoc signature (cdhash) does
not. The agent writes everything: the scripts, the docs, a manual CI check. The
private key is created **once, by the owner**, with one command, into the
owner's login keychain. That command also writes a backup file for the owner's
password manager and, if the owner asks, uploads the two GitHub Actions secrets
to a `signing` environment that only `main` can use.
The private key never enters the repository. Only the public certificate is
committed, and it is the single source of truth for the expected signature.

## 2. Scope

**In scope**
- `scripts/create-signing-identity.sh`: the owner's one command, plus a
  `--self-test` mode the agent runs against a throwaway keychain file.
- `scripts/sign-local.sh`: `bun tauri build` signed with the project identity, then
  checked.
- `scripts/check-signature.sh`: verifies a bundle against the committed
  certificate (used locally, by the manual CI check and later by SPEC-0021).
- `scripts/ci-import-signing-identity.sh`: imports the identity from secrets on a
  CI runner. Written and proven here; the release workflow (SPEC-0021) reuses it.
- `scripts/lib/signing.sh` (shared helpers), `scripts/check-no-private-keys.sh`
  (CI guard).
- `.github/workflows/signing-check.yml` (manual, `workflow_dispatch` only).
- `packaging/macos/breathbar-codesign.cer` (public certificate, DER), produced by
  the owner's run and committed by the agent.
- `tauri.conf.json`: `bundle.macOS.hardenedRuntime: true` stated explicitly.
- GitHub environment `signing` (deployment branches: `main` only) holding the two
  secrets, created in the owner's step (§3.8).
- Docs: `docs/process/code-signing.md` (runbook), owner checklist, a dated note
  appended to ADR-0011, the SPEC-0016 DR row, `.gitignore`, roadmap.

**Out of scope**
- Notarization, Developer ID, Apple accounts (ADR-0011).
- DMG, zip, checksums, `latest.json`, tag-driven releases (SPEC-0021).
- The updater's minisign key `TAURI_SIGNING_PRIVATE_KEY` (SPEC-0022). It is a
  different key; this spec does not create it.
- Verifying launch at login, notifications and Full Disk Access themselves
  (SPEC-0016, SPEC-0015, SPEC-0019). This spec gives them the signed bundle.
- Trusting the certificate in System Settings or the keychain: not needed (§3.2).
- Entitlements: none today (§3.6).

## 3. Design

### 3.1 Facts this design rests on (verified 2026-12-20)

Checked in the tauri source at the tag of our CLI (tauri-cli 2.13.1, tauri-bundler
2.11.1, tauri-macos-sign 2.5.0) and in a scratch experiment on macOS 27.0.1 with a
temporary keychain file (never on the search list, deleted after).

1. **Tauri accepts a non-Apple identity, but only through
   `APPLE_SIGNING_IDENTITY` / `bundle.macOS.signingIdentity`.** `tauri-cli`
   `interface/rust.rs` reads the env var first, then the config.
   `tauri-bundler` `bundle/macos/sign.rs::keychain()` wraps it as
   `Keychain::with_signing_identity`, and `tauri-macos-sign` `keychain.rs::sign`
   runs `codesign --force -s <identity> [--options runtime] [--entitlements f] <path>`
   with no `--keychain`, so the identity must be on the user's keychain search
   list. The string goes straight to `codesign -s`, so a SHA-1 hash works.
   `--options runtime` is added when `hardenedRuntime` is true (default `true`).
   No `--timestamp` is passed.
2. **The `APPLE_CERTIFICATE` path does not work for us.** With
   `APPLE_CERTIFICATE` + `APPLE_CERTIFICATE_PASSWORD` set, tauri imports the p12
   into a temporary keychain and then resolves the identity with
   `keychain/identity.rs::list`, which only looks for certificates whose name
   starts with an Apple prefix (`Developer ID Application:` and others) and needs
   an OU (team id). Ours has neither, so it fails with "failed to resolve signing
   identity". **Rule: nothing in this project sets `APPLE_CERTIFICATE`,
   `APPLE_CERTIFICATE_PASSWORD`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`,
   `APPLE_API_KEY`, `APPLE_API_ISSUER` or `APPLE_API_KEY_PATH`.** Our scripts
   unset them. The notarization names would make tauri try to notarize
   (`notarize_auth()`), which must not happen.
3. **No identity → no tauri signing.** `bundle/macos/app.rs` signs only if
   `keychain()` returns `Some`. Today's bundles keep the linker's ad-hoc
   signature (`flags=adhoc,linker-signed`, DR `cdhash H"…"`), as SPEC-0001 found.
4. **`codesign` signs with an untrusted self-signed identity.** The test identity
   showed as `(CSSMERR_TP_NOT_TRUSTED)` under "Matching identities" and
   `0 valid identities`, yet `codesign --force -s <name or sha1> --options runtime`
   succeeded, `codesign --verify --strict` said "valid on disk / satisfies its
   Designated Requirement", and `spctl --assess` said "rejected" (expected).
   So **no trust setting is changed**, on the owner's Mac or on CI.
5. **The designated requirement is stable.** Codesign wrote
   `identifier "<id>" and certificate root = H"<sha1 of the DER certificate>"`,
   the same for two different binaries and versions. For a one-certificate chain
   `root` and `leaf` are the same certificate: `codesign --verify -R=` accepted
   both forms. ADR-0011's decision says "leaf"; §3.9 appends a dated note
   (the decision text itself is not edited).
6. **The SHA-1 is computable from the public certificate**:
   `shasum -a 1 breathbar-codesign.cer` equals the identity hash shown by
   `security find-identity` and the `H"…"` in the requirement.
7. **The certificate recipe works with `/usr/bin/openssl` (LibreSSL 3.3.6)**: an
   x509 with `keyUsage = critical, digitalSignature` and
   `extendedKeyUsage = critical, codeSigning`, RSA 3072, SHA-256, `-days 3650`.
   Its p12 imported with `security import -f pkcs12 -T /usr/bin/codesign`.
   A p12 from Homebrew OpenSSL 4 imported too, but we pin `/usr/bin/openssl` so
   the owner needs nothing extra and the p12 uses the older, widely accepted
   encryption.
8. `security create-keychain <path>` does not add the keychain to the search
   list; `codesign --keychain <path>` finds an identity in a keychain that is not
   on it. This is what makes `--self-test` safe.

### 3.2 The certificate

| Field | Value |
| --- | --- |
| Subject | `CN=Breathbar Self-Signed Code Signing, O=Breathbar` (deliberately no Apple prefix, see §3.1-2) |
| Key | RSA 3072, generated by `/usr/bin/openssl req -x509 -newkey rsa:3072 -sha256 -days 3650 -nodes` |
| Extensions | `basicConstraints = critical, CA:false`; `keyUsage = critical, digitalSignature`; `extendedKeyUsage = critical, codeSigning`; `subjectKeyIdentifier = hash` |
| Validity | 3650 days from creation (10 years) |
| Trust | none added. It stays "not trusted"; signing does not need trust |
| Public part | `packaging/macos/breathbar-codesign.cer` (DER), committed |
| Private part | owner's login keychain; GitHub Actions environment secret (`signing`); backup in the owner's password manager. Nowhere else |

Derived values, never typed by hand (helpers in `scripts/lib/signing.sh`):
`identity_sha1` = `shasum -a 1` of the `.cer`, lowercase hex;
`bundle_id` = `plutil -extract identifier raw -o - src-tauri/tauri.conf.json`;
`expected_dr` = `identifier "<bundle_id>" and certificate root = H"<identity_sha1>"`.

### 3.3 Who does what (autonomous mode)

The [process](../process/spec-driven-development.md#autonomous-mode) says nothing
irreversible happens without the owner, and the secrets backup is an owner item.
Creating the key is both, so it is split:

| Step | Who | Notes |
| --- | --- | --- |
| Write scripts, docs, workflow, run `--self-test`, open the PR | agent | no real key involved |
| Run `scripts/create-signing-identity.sh` once | **owner** | ~3 min; may show one keychain prompt, answer **Always Allow** |
| Store the p12 and its password in the password manager, then delete the output folder | **owner** | the script prints the exact paths |
| Create the `signing` environment (branch policy `main` only), then upload the two secrets into it | **owner** | `--set-github-secrets` on the same run, or the printed `gh` commands (§3.4-9) |
| Commit `packaging/macos/breathbar-codesign.cer` in a PR | agent | public file, left in the working tree by the owner's run |
| Build with `scripts/sign-local.sh`, run AC-8…AC-11 and AC-13, run `gh workflow run signing-check.yml` | agent | uses the key only through `codesign`; never exports it |

The agent **never**: creates or imports a real identity; reads the owner's output
folder; runs `security export`, `security dump-keychain` or
`security find-generic-password -w`; prints or logs a secret; answers a keychain
prompt; changes keychain trust settings or the search list on the owner's Mac.
Until the owner's step is done the spec stays *In progress* and AC-8…AC-13 are
"waiting for the owner"; SPEC-0015/0016 record their signed-bundle checks as not
yet verified, SPEC-0014 AC-14 uses its ad-hoc `--options runtime` fallback and
an owner re-check, and the next spec does not wait. Consumers gate on "the
identity exists and `sign-local.sh` passes its keychain probe without a
prompt", not on this spec having merged.

### 3.4 `scripts/create-signing-identity.sh`

Usage: `scripts/create-signing-identity.sh [--set-github-secrets] | --preflight-only | --self-test`.
Bash, `set -euo pipefail`, `umask 077`, macOS only, < 300 lines.

**Owner mode** (default):
1. Preflight, failing with a clear message: `/usr/bin/openssl`, `security`,
   `codesign`, `clang` exist; the working tree is this repo; no certificate named
   `Breathbar Self-Signed Code Signing` is already in the login keychain
   (`security find-certificate -c … login.keychain-db`); `packaging/macos/breathbar-codesign.cer`
   does not exist. Either one existing means an identity was already made:
   stop and point to the runbook's "interrupted create", "restore" and
   "rotate" sections. Rotation therefore removes the old identity from the
   login keychain first (its p12 stays in the password manager); every script
   selects the identity by SHA-1, so a restored old one with the same CN can
   sit next to the new one.
2. Print what will happen (one key in the login keychain, files in
   `~/Breathbar-signing-YYYYMMDD/`, nothing trusted, nothing uploaded unless the
   flag is set) and ask `Continue? [y/N]`. With `--preflight-only` the script
   runs steps 1–2, prints the plan and exits (0 if the preflight passed, 1
   otherwise) **before** step 3 whatever the answer, and it never reads the
   prompt answer as permission to continue. This is the only owner-mode path the
   agent ever runs (AC-2); a second guard refuses step 3 whenever
   `BREATHBAR_SIGNING_DRY_RUN=1` is set.
3. Work dir `mktemp -d` (removed by `trap … EXIT`). Write the `openssl` config of
   §3.2, generate key and certificate, generate the p12 password with
   `/usr/bin/openssl rand -base64 24` into a 0600 file, export
   `breathbar-codesign.p12` with `-passout file:…` (not on argv).
4. Output dir `~/Breathbar-signing-YYYYMMDD/` (mode 0700; refuse if it is inside
   the repo or already exists): `breathbar-codesign.p12`, `p12-password.txt`,
   `breathbar-codesign.cer`, `README.txt` (what each file is, which password
   manager entry to make, and "delete this folder after backup").
5. `security import breathbar-codesign.p12 -k ~/Library/Keychains/login.keychain-db
   -f pkcs12 -P "$pw" -T /usr/bin/codesign`. The password is on argv for the
   moment of the import, as tauri itself does; acceptable on a single-user Mac.
6. Check: `security find-identity -p codesigning` lists `identity_sha1`. Fail
   loudly otherwise, so a bad import never surfaces later as a `codesign` error.
7. Delete the unencrypted `key.pem` (the work dir trap removes the rest), copy
   the `.cer` to `packaging/macos/breathbar-codesign.cer` (right after the
   import, so a later failure leaves only steps 8–10 to finish).
8. Smoke test: build a tiny bundle in the work dir (`clang` hello world plus an
   `Info.plist` with `CFBundleIdentifier=io.github.guilhermeeng99.breathbar.selftest`),
   sign it with `codesign --force -s <sha1> --options runtime` under a 120 s
   watchdog, run `check-signature.sh --bundle-id … --cert …` on it. Any
   keychain prompt appears here, with the owner at the keyboard.

   If anything fails after step 5, the `EXIT` trap prints a recovery block (the
   identity is in the keychain, the backup in the output folder, the `.cer` in
   place; run `sign-local.sh`, then the `gh` commands, then back up), matching
   the runbook's "Interrupted create" section.
9. With `--set-github-secrets`: require `gh auth status`, then, in this order
   (the branch policy exists before any secret does):
   `gh api -X PUT repos/{owner}/{repo}/environments/signing -F 'deployment_branch_policy[protected_branches]=false' -F 'deployment_branch_policy[custom_branch_policies]=true'`;
   `gh api -X POST repos/{owner}/{repo}/environments/signing/deployment-branch-policies -f name=main -f type=branch`
   (skipped if a `main` policy already exists); then
   `base64 -i p12 | gh secret set MACOS_CERTIFICATE_P12 --env signing` and
   `gh secret set MACOS_CERTIFICATE_PASSWORD --env signing < p12-password.txt`
   (stdin, never `--body`). Without the flag, print those four commands. Never
   repository-level secrets (`--app actions`): see §3.8.
10. Print the summary: SHA-1, SHA-256, expiry date, the output folder, and the
    three owner to-dos (password manager, secrets if not done, delete the folder).

**`--self-test`** (the agent's mode): the same steps 3, 6, 8 against a
throwaway keychain `"$work/selftest.keychain-db"` with a random password and a
random CN suffix, using `codesign --keychain` and `security find-identity … "$kc"`.
It signs the tiny bundle twice with different code (`return 0` / `return 1`) and
asserts: different CDHash, identical DR equal to `expected_dr` for the test cert,
`runtime` flag, `spctl --assess` rejects (printed, informational). Then it
deletes the keychain and checks that `security list-keychains -d user` and
`security default-keychain` are unchanged from before the run. Never touches the
login keychain, the repo tree or GitHub.

### 3.5 Local signed builds: `scripts/sign-local.sh`

Usage: `scripts/sign-local.sh [--debug] [-- <extra tauri build args>]`. < 120 lines.

1. Require `packaging/macos/breathbar-codesign.cer`; derive `identity_sha1`.
2. Require `security find-identity -p codesigning` (default search list) to list
   it; otherwise stop with "identity not in your keychain: run
   scripts/create-signing-identity.sh (first time) or restore it
   (docs/process/code-signing.md)". No fallback to ad-hoc.
2a. **Keychain probe**, before any build: copy `/usr/bin/true` to a `mktemp -d`
   dir and run `codesign --force -s <sha1>` on the copy in the background under
   a 60 s watchdog (background process plus `kill`; macOS has no `timeout`). If
   the watchdog fires, kill `codesign`, print "keychain prompt pending: the owner
   must answer Always Allow (docs/process/code-signing.md)" and exit non-zero. If
   `codesign` fails with `errSecInternalComponent`, print the "keychain locked"
   message below and exit non-zero. The temp dir is removed by a trap.
3. `unset` the eight variables of §3.1-2, `export APPLE_SIGNING_IDENTITY=<sha1>`.
4. `bun tauri build [--debug] --bundles app -- --locked` from the repo root.
5. `scripts/check-signature.sh src-tauri/target/{release|debug}/bundle/macos/Breathbar.app`.
6. Print the bundle path, the DR and the CDHash.

`tauri.conf.json` keeps `signingIdentity` unset. A plain `bun tauri build`
(contributors, CI `App build`) still works without the key and gives the
linker's ad-hoc signature. The only config change is the explicit
`"hardenedRuntime": true` in `bundle.macOS` (same as the default, stated so a
later edit cannot drop it silently).

If `codesign` fails with `errSecInternalComponent`, the login keychain is locked
(SSH session, screen locked): the script says so and stops. An open access
prompt does not fail `codesign`, it blocks it until answered, which is why the
probe of step 2a has a watchdog: the agent's run never hangs on, or answers, a
prompt. Local builds keep the build-then-sign order of a plain `bun tauri build`:
the identity is the owner's own login keychain item, which third-party build
code on that Mac could reach anyway; the CI ordering rule of §3.8 is about the
runner, where the identity exists only for the job.

### 3.6 Hardened runtime and entitlements

Hardened runtime stays on (ADR-0011). **No entitlements file**, because nothing
in the app needs one today:
- WKWebView runs JavaScript in Apple's WebContent process, not ours, so no
  `allow-jit` / `allow-unsigned-executable-memory`.
- The bundle has one executable and no frameworks or dylibs of ours
  (`Contents/{Info.plist, MacOS/breathbar, Resources/icon.icns}`), so library
  validation only meets Apple-signed system libraries.
- `dlsym(RTLD_DEFAULT, …)` for the private responsibility SPI (SPEC-0005) is a
  symbol lookup, not a library load.
- `proc_pid_rusage`, `proc_pidinfo` and sysctl on same-user processes do not
  need `task_for_pid` or the debugger entitlement.

AC-10 checks the signed bundle actually runs and samples. If a later spec needs
an entitlement (for example SPEC-0014 if `NSRunningApplication.terminate()`
under hardened runtime turns out to need `com.apple.security.automation.apple-events`),
that spec adds `src-tauri/Entitlements.plist` and `bundle.macOS.entitlements`,
and updates `check-signature.sh`'s entitlement check. **Entitlements are not part
of the designated requirement**, so adding one keeps TCC grants.

### 3.7 `scripts/check-signature.sh`

Usage: `scripts/check-signature.sh <app> [--bundle-id <id>] [--cert <der>]`
(defaults: the bundle id from `tauri.conf.json`, the committed `.cer`). < 120
lines. Prints one `PASS`/`FAIL` line per check and exits non-zero on any `FAIL`:

1. `codesign --verify --strict --deep --verbose=2 <app>`.
2. DR from `codesign -d -r- <app>` (the `designated =>` line) equals
   `expected_dr` byte for byte, and `codesign --verify -R="<expected_dr>" <app>`
   passes.
3. `codesign -dvvv` shows `runtime` in `flags`, `Authority=Breathbar Self-Signed Code Signing`
   (the CN read from the `.cer`) as the only authority, `TeamIdentifier=not set`,
   and no `adhoc`.
4. `codesign -d --entitlements - --xml <app>` contains no `<key>` (no
   entitlements; §3.6 says who changes this).
5. Info only, never `FAIL`: `spctl --assess --type execute` result (expected
   "rejected" because not notarized) and the CDHash.
   Note (2026-12-20, SPEC-0023 §3.11): this rejection is harmless for a copy
   without `com.apple.quarantine` (installer, updater, local build). For a
   quarantined copy (a browser download) macOS 27 goes further than a prompt:
   it moves the app or DMG to the Trash and offers no Open Anyway. The
   identity is unchanged; only the install guide changed.

### 3.8 CI: secrets, import script, manual check

**Secrets**: `MACOS_CERTIFICATE_P12` (base64 of the p12) and
`MACOS_CERTIFICATE_PASSWORD`, stored as **environment secrets** of a GitHub
environment `signing` (`gh secret set NAME --env signing`, value on stdin), never
as repository secrets. Not `APPLE_CERTIFICATE*` (§3.1-2). Why: repository
secrets reach every workflow run in a non-fork context, including `pull_request`
runs from same-repo branches (every agent PR) and `push`/`workflow_dispatch`
runs on any branch, which run that branch's copy of the workflow file. A branch
that edits a workflow could use the key before any review. Environment secrets
are released only to a job that declares `environment: signing` **and** runs on
a ref the environment's deployment branch policy allows. The policy allows
`main` only (custom branch policy, `protected_branches: false`); SPEC-0021 adds
its release tag rule to the same environment. The owner creates the environment
and its policy before the secrets (§3.4-9).

**`scripts/ci-import-signing-identity.sh`** (< 120 lines; refuses to run unless
`CI=true` and `RUNNER_TEMP` are set, so it never edits a developer's search list):
- `import`: keychain `"$RUNNER_TEMP/breathbar-signing.keychain-db"` with a random
  password; `unlock-keychain`; `set-keychain-settings -lut 21600`; decode the p12
  into its own `mktemp -d` folder under `$RUNNER_TEMP` (`umask 077`, so mode
  0700; deleted right after); `security import -f pkcs12 -k … -P …
  -T /usr/bin/codesign`; `set-key-partition-list -S apple-tool:,apple:,codesign: -s -k …`
  (no UI on a runner); prepend it to the user search list keeping the existing
  entries; check `security find-identity -p codesigning "$kc"` lists the
  committed `identity_sha1` (so a wrong secret fails here, not at `codesign`);
  write `APPLE_SIGNING_IDENTITY=<sha1>` to `$GITHUB_ENV`. Every secret value is
  passed through `::add-mask::` and never echoed. `security import` takes the
  p12 password only on argv (`-P`); that is safe only because the job runs no
  other process of ours or of a dependency (the two-job layout below), which
  is why the layout is a contract.
- `cleanup`: delete the keychain, restore the saved search list. Runs in an
  `if: always()` step.

**`.github/workflows/signing-check.yml`**: `on: workflow_dispatch` only,
`permissions: contents: read`, `runs-on: macos-26`, actions pinned by SHA like
`ci.yml` (plus `actions/upload-artifact` v7.0.2 `cf430e03…`, the pin SPEC-0021
uses, and `actions/download-artifact` v8.0.2 `9000827c…`),
`persist-credentials: false`. **Two jobs**, because on a GitHub runner a
process started by one step (a `postinstall` script, a Cargo `build.rs`, a Vite
plugin) can keep running through every later step of the same job; it could
then copy the decoded p12, read the password from `security import`'s argv, or
call `codesign` against the unlocked keychain. Splitting install and build
from the earlier single job's later steps is not enough.
1. **`build`**, no `environment`, so no secret: checkout, Bun, Node, Rust (as
   App build), `bun install --frozen-lockfile`, `bun tauri build --bundles app
   -- --locked` (no `APPLE_SIGNING_IDENTITY`, so tauri does not sign, §3.1-3),
   `ditto -c -k --keepParent` of `Breathbar.app` (the artifact zip loses file
   modes and symlinks; `ditto` keeps them), `actions/upload-artifact`
   (retention 1 day).
2. **`sign`**, `needs: build`, `environment: signing` (so a dispatch on any ref
   other than `main` gets no secrets and the job is rejected), a fresh runner:
   checkout, `actions/download-artifact`, `ditto -x -k` into `$RUNNER_TEMP/app`,
   `scripts/ci-import-signing-identity.sh import` (the only step with the
   secrets in its `env`), `codesign --force --options runtime -s
   "$APPLE_SIGNING_IDENTITY" "$RUNNER_TEMP/app/Breathbar.app"` (the call tauri
   makes, §3.1-1; the bundle has one executable, so the bundle signature covers
   it; a spec that adds nested code signs it first here and in its own job),
   `scripts/check-signature.sh` on it, `scripts/ci-import-signing-identity.sh
   cleanup` with `if: always()`.

Rule: **the job that imports the identity runs no install, no build, no `bun`,
no `cargo` and no third-party code**: only pinned GitHub-owned actions (before
the import), repository scripts and Apple tools. Otherwise a compromised
dependency could exfiltrate the key or sign arbitrary code with the project
certificate, which carries the same DR and so inherits users' TCC grants. What
it signs was built by the `build` job, so a compromised dependency can still
put code into the app (as in any build); it cannot reach the key or sign
anything else. The only artifact is the unsigned app between the two jobs. Proves the secret works and that a CI-built bundle
has **the same DR** as a local one, which is what keeps TCC grants when users
move from one release to the next.

**`scripts/check-no-private-keys.sh`**, a new step in `ci.yml`'s *Frontend* job
(job name unchanged, so the ruleset is untouched). It fails if a tracked file:
- ends in `.p12`, `.pfx`, `.pem`, `.key`, `.p8`, `.keychain` or `.keychain-db`,
  in any case (`git ls-files | grep -iE`);
- is named `p12-password.txt` or sits under a `Breathbar-signing-*/` folder (the
  owner's backup);
- ends in `.cer`, `.crt` or `.der` and is not `packaging/macos/breathbar-codesign.cer`;
  that one file must parse as a DER X.509 certificate
  (`openssl x509 -inform der`). Its SHA-1 is not pinned in the script: the
  file is itself the source of the hash (§3.10);
- starts (index blob, any name, binary included) with a DER PKCS#12 header:
  SEQUENCE with any length form, then `INTEGER 3` (bytes `30 … 02 01 03`), so a
  renamed p12 is caught although `git grep -I` skips binary files;
- has a real PEM private-key armor line, found with
  `git grep -I -E '^-----BEGIN ([A-Z0-9]+ )*PRIVATE KEY-----'`, or the base64
  form of a p12 (the CI secret's value), found with
  `git grep -I -E 'MII[A-Za-z0-9+/]{3}IBAz'` (the encoding of `30 82 LL LL 02 01 03 30`).

The armor pattern is anchored at the start of the line and needs the five
dashes on both sides, and the base64 pattern needs a bracket that base64 never
contains at that place, so docs and scripts that mention them do not match; no
tracked doc may contain a full armor line at the start of a line or real
base64 p12 data. The guard runs after the push, so the runbook also asks for a
look before committing. `.gitignore` gains
`*.pem`, `*.pfx`, `*.keychain`, `*.keychain-db` and `Breathbar-signing-*/`
(it has `*.p12` and `*.key` already).

### 3.9 Docs

- `docs/process/code-signing.md` (< 200 lines), the runbook: create (the one
  command), back up, restore on a new Mac (`security import <p12> -k
  ~/Library/Keychains/login.keychain-db -f pkcs12 -T /usr/bin/codesign`, then
  `scripts/sign-local.sh`), the CI secrets, what to do if the key is lost (new
  identity; every user grants Full Disk Access and the login item once more; say
  so in the release notes), rotation before expiry (plan it at year 9, same
  consequence as loss, announce it), and the "never set `APPLE_CERTIFICATE`" rule.
- ADR-0011: the Decision text is **not edited** (accepted ADRs are never edited,
  decisions/README.md). Append a dated note at the end, "Note (2026-12,
  SPEC-0024)": codesign writes `certificate root = H"…"`; for a self-signed
  one-certificate chain root and leaf are the same certificate, so the decision
  stands; the exact expected requirement is `expected_dr` from
  `scripts/lib/signing.sh`, checked by `scripts/check-signature.sh`.
- SPEC-0016 §3 table row "release, SPEC-0024 certificate": `certificate leaf` →
  `certificate root`, pointing to `expected_dr` / `check-signature.sh` as the
  source. (The 2026-12-19 devlog stays as written; devlogs are history.)
- Owner checklist: a "SPEC-0024, about 5 minutes" section with the three owner
  to-dos of §3.3.
- `AGENTS.md` *Commands*: one line for `scripts/sign-local.sh`.
- Roadmap: SPEC-0024 links to this spec.

### 3.10 Contract summary

| Contract | Owner | Used by |
| --- | --- | --- |
| `packaging/macos/breathbar-codesign.cer` is the only source of the identity hash and the expected DR | this spec | every script, SPEC-0021 |
| `APPLE_SIGNING_IDENTITY=<sha1>`; `APPLE_CERTIFICATE*` and notarization variables never set | this spec | SPEC-0021 |
| Secrets `MACOS_CERTIFICATE_P12`, `MACOS_CERTIFICATE_PASSWORD` exist only as secrets of the `signing` environment (branch policy `main`; SPEC-0021 adds its tag rule there, never repository secrets); jobs that sign declare `environment: signing`; `ci-import-signing-identity.sh import\|cleanup` | this spec | SPEC-0021 |
| CI signing layout: a `build` job with no `environment` and no secret does every install and build and uploads the unsigned `.app` (`ditto` zip); a separate `sign` job (`needs: build`, `environment: signing`, fresh runner) runs only pinned GitHub-owned actions before the import, then import, `codesign --force --options runtime -s <sha1>`, check, cleanup (`if: always()`); no install, build, `bun`, `cargo` or third-party code ever runs on a runner that holds the identity | this spec | SPEC-0021 |
| `scripts/sign-local.sh` gives the signed bundle for manual checks; `--debug` gives a signed debug bundle with the same DR (AC-9), used where debug-only hooks are needed | this spec | SPEC-0014 (AC-14), SPEC-0015 (AC-20a/b, `--debug`), 0016, 0019 |
| `scripts/check-signature.sh <app>` must pass on every shipped bundle | this spec | SPEC-0021 |
| `hardenedRuntime: true`, no entitlements; entitlements added only by the spec that needs them | this spec | SPEC-0014 (if needed) |

## 4. Acceptance criteria

Agent, before the owner step:
- [x] AC-1: `scripts/create-signing-identity.sh --self-test` passes: identity
      created in a throwaway keychain, two signatures with different CDHash and
      the same DR equal to `expected_dr`, `runtime` flag, keychain deleted,
      search list and default keychain unchanged.
- [x] AC-2: owner-mode preflight, run **only** as `--preflight-only` with
      `BREATHBAR_SIGNING_DRY_RUN=1` and `</dev/null`, refuses without changing
      anything when the `.cer` already exists and when the output folder would be
      inside the repo, and with no answer it exits before step 3 (stubbed `.cer`
      / `HOME`; `security list-keychains -d user` and the login keychain's
      `find-certificate -c` result identical before and after). Step 3 is also
      refused with `BREATHBAR_SIGNING_DRY_RUN=1` and no `--preflight-only`.
- [x] AC-3: `scripts/sign-local.sh` with no identity in the keychain stops with
      the §3.5-2 message and exits non-zero; it never builds unsigned. The §3.5-2a
      probe's watchdog is shown to fire by running the probe function with a stub
      `codesign` that sleeps (no real prompt involved) and printing the "keychain
      prompt pending" message with a non-zero exit within ~60 s.
- [x] AC-4: `scripts/check-signature.sh` FAILs on today's ad-hoc bundle (DR is a
      cdhash) and PASSes on the self-test bundle with `--bundle-id`/`--cert`.
- [x] AC-5: `scripts/check-no-private-keys.sh` passes on the repo (this spec and
      the runbook included) and fails on a scratch commit, in a temp clone, that
      adds a text file with a PEM private-key header line generated at test time,
      and likewise on a throwaway p12 renamed to `.bin`, its base64 in a text
      file, `p12-password.txt`, an upper-case `.P12`, a second `.cer`, and a p12
      at the allowed `.cer` path; a real DER certificate there passes.
- [x] AC-6: `ci-import-signing-identity.sh` refuses to run without `CI=true` and
      `RUNNER_TEMP`; `signing-check.yml` has only `workflow_dispatch`,
      `contents: read`, SHA-pinned actions, the two jobs of §3.8 (`build` with
      no `environment` does install and build; only `sign` has
      `environment: signing`, and it runs no `bun`, `cargo` or install), and no `APPLE_CERTIFICATE`
      (`rg APPLE_CERTIFICATE .github scripts` only finds the unset list and docs);
      `tauri.conf.json` has no `beforeBundleCommand`; `rg 'MACOS_CERTIFICATE' .github`
      finds it only in `signing-check.yml`.
- [x] AC-7: `tauri.conf.json` has `bundle.macOS.hardenedRuntime: true` and no
      `signingIdentity`; CI (Frontend, Rust, App build) is green; scripts each
      < 400 lines; docs of §3.9 updated.

After the owner step (owner checklist; the spec stays *In progress* until done):
- [x] AC-8: the owner ran the command; `security find-identity -p codesigning`
      lists the identity; the `.cer` is committed; its SHA-1 matches; the
      certificate's `notAfter` is 10 years after creation.
- [x] AC-9 (M4 exit criterion): two bundles from `scripts/sign-local.sh`, one
      release and one `--debug` (or two releases with a one-line code change),
      have different CDHash and **the same** DR, equal to `expected_dr`;
      `check-signature.sh` PASSes on both.
- [x] AC-10: the signed release bundle launches from `/Applications` after
      "Open Anyway" (or `xattr -dr com.apple.quarantine` for a local copy), shows
      the tray icon, opens the panel, and the log shows `sampler: sample` and a
      process snapshot with footprints, i.e. hardened runtime breaks nothing.
      (Recorded 2026-12-20: `sampler: sample` was not seen, it is debug-level;
      accepted on substitute evidence, `sampler: started` plus the panel's live
      verdict and per-app numbers; §7.)
- [x] AC-11: `gh workflow run signing-check.yml` on `main` succeeds and its
      `check-signature.sh` output shows the same DR as AC-9.
- [x] AC-13: `gh api repos/{owner}/{repo}/environments/signing` shows
      `deployment_branch_policy` with `custom_branch_policies: true` and
      `protected_branches: false`; `gh api repos/{owner}/{repo}/environments/signing/deployment-branch-policies`
      lists `main` (type `branch`) and, after SPEC-0021, `v*` (type `tag`);
      `gh secret list --env signing` lists `MACOS_CERTIFICATE_P12` and
      `MACOS_CERTIFICATE_PASSWORD` (plus SPEC-0021's two `TAURI_SIGNING_*`
      secrets); `gh secret list` (repository) lists none of them.
- [x] AC-12: the owner confirms the p12 and its password are in the backup (password
      manager or the private Drive folder) and the output folder is deleted.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1 | run `--self-test`, keep its output in §7 | yes (script) |
| AC-2 | `--preflight-only` runs with `BREATHBAR_SIGNING_DRY_RUN=1`, `</dev/null`, `HOME` pointing to a scratch dir and a stub `.cer`; one dry-run guard run; `security list-keychains` before/after | manual, by agent |
| AC-3 | run on the agent's Mac before the owner step; probe with a sleeping stub `codesign` on `PATH` | manual, by agent |
| AC-4 | `check-signature.sh` on `target/debug/bundle/macos/Breathbar.app` and on the self-test bundle | manual, by agent |
| AC-5 | script on the repo; temp clone with a fake key file | manual, by agent |
| AC-6 | run with `env -u CI`; read the workflow; `rg` | manual, by agent |
| AC-7 | `plutil -extract bundle.macOS.hardenedRuntime raw`; CI on the PR; `wc -l` | CI + manual |
| AC-8 | `security find-identity`, `shasum -a 1`, `openssl x509 -inform der -noout -dates` | manual, by agent |
| AC-9 | two `sign-local.sh` runs; compare `codesign -d -r-` and CDHash | manual, by agent |
| AC-10 | launch the bundle, read the log | manual, by agent |
| AC-11 | `gh workflow run`, `gh run watch`, read the log | manual, by agent |
| AC-12 | owner checklist tick | owner |
| AC-13 | `gh api` and `gh secret list` reads (read-only) | manual, by agent |

## 6. Risks and open questions

- **Key loss** = one more grant for every user (TCC, login item). Mitigated by
  the password-manager backup (AC-12) and the runbook. There is no other copy.
- **Expiry in 2036.** Signatures carry no timestamp. Whether macOS keeps
  honouring an expired self-signed signature for TCC is unknown; the runbook
  plans a rotation at year 9, announced in release notes. Not worth more now.
- **Keychain prompt on first use** of the key by `codesign` from the login
  keychain. `-T /usr/bin/codesign` should avoid it; if it shows, it shows during
  the owner's smoke test (§3.4-7), where the owner answers it. The agent never
  answers it. A pending prompt does not make `codesign` fail, it blocks it; the
  §3.5-2a probe detects it with a 60 s watchdog, kills `codesign` and stops
  `sign-local.sh` with "keychain prompt pending". A locked keychain fails fast
  with `errSecInternalComponent` and stops it too.
- **A branch could read the secrets.** Not with this design: they are
  environment secrets of `signing`, released only to a job that declares that
  environment and runs on `main` (later also SPEC-0021's tags). A same-repo
  branch that edits `ci.yml` or `signing-check.yml`, or is dispatched with
  `--ref <branch>`, gets no secrets, before or after review. Remaining risks: a
  change merged to `main` that adds `environment: signing` to another job (review
  blocker; AC-6's `rg` check), and anyone with admin rights on the repository
  changing the branch policy (AC-13 reads it).
- **Supply-chain code using the identity on CI.** Mitigated by the §3.8
  two-job layout: every install and build step, so all npm and Cargo build code
  and tauri-cli itself, runs in the `build` job, which has no secret; the
  identity is imported only on the fresh runner of the `sign` job, which runs
  `codesign` and repository scripts only. An earlier single-job order (build
  before import) was not enough: a process left behind by a build step keeps
  running for the rest of the job (security review, 2026-12-20). Residual: the
  pinned GitHub-owned checkout and artifact actions in the `sign` job (they run
  before the import and finish), and a malicious dependency adding code to the
  app it builds, which signing cannot prevent.
- **The agent tripping the real owner mode while testing.** AC-2 only uses
  `--preflight-only` plus `BREATHBAR_SIGNING_DRY_RUN=1` and no stdin, so no prompt
  answer can reach step 3 (the import into the real login keychain). Decision on
  review finding 4 (uncertain): adopted, both guards, since the cost is a few
  lines.
- **Tauri behaviour can change** in a CLI update (for example if it starts to
  require Apple-style names or passes `--timestamp`). AC-9 and AC-11 run again
  in SPEC-0021; a failing `check-signature.sh` catches it.
- **Launch at login and notifications** with this signature are not proven here.
  ADR-0011 makes them exit criteria of SPEC-0016 / SPEC-0015, with the
  LaunchAgent fallback for the login item and a conditional future spec
  (`UNUserNotificationCenter` delivery, SPEC-0015 §6) for notifications. Both
  use `sign-local.sh` (SPEC-0015 with `--debug`, since its test hooks and
  scratchpad state paths are debug-only; the DR is the same, AC-9); until the
  owner step is done they are recorded as not verified. The roadmap's exit
  criterion wording "(`bun tauri build`)" is read as "built by `sign-local.sh`,
  release or `--debug`" (SPEC-0015 lists the roadmap update).
- **Copies registered with Launch Services.** AC-10's `/Applications` install
  is the owner's, and `sign-local.sh` leaves `src-tauri/target/{release,debug}/bundle/macos/Breathbar.app`;
  all share the production bundle id. Checks that depend on which copy Launch
  Services resolves (SPEC-0015 AC-14) verify the resolved copy and never
  unregister or delete the `/Applications` one.

## 7. Verification

Agent part run on 2026-12-20 on the agent's Mac (macOS 27.0.1, Apple Silicon,
tauri-cli 2.13.1, `/usr/bin/openssl` = LibreSSL 3.3.6, `/bin/bash` 3.2.57). No
real identity exists yet; AC-8…AC-13 wait for the owner step (§3.3). The
owner created the identity later on 2026-12-20; AC-7…AC-9 and AC-13 were then run
(rows below).

| AC | Result | Evidence |
| --- | --- | --- |
| AC-1 | Pass | `TMPDIR=<scratchpad>/selftest scripts/create-signing-identity.sh --self-test`: identity `bc8f7601…7d8b` (CN `Breathbar Self-Signed Code Signing selftest-59951c6e`) in `<scratchpad>/selftest/breathbar-signing.kFC299/selftest.keychain-db`; both bundles 8/8 `PASS` in `check-signature.sh`; CDHash `860bc759…` vs `53af2bf7…`; both DR `identifier "io.github.guilhermeeng99.breathbar.selftest" and certificate root = H"bc8f7601aaa01f1a2dc09a7e4e7b778771907d8b"`; `flags=0x10000(runtime)`; `spctl`: rejected; "test keychain deleted; search list and default keychain unchanged", `SELF-TEST PASSED`. Independently, `security list-keychains -d user`, `security list-keychains` and `security default-keychain` were identical before and after, and the scratch folder was empty afterwards. An earlier run (before `mktemp` honoured `TMPDIR`) put the throwaway keychain under `/var/folders/…/T/`; it passed the same way and was deleted by the script |
| AC-2 | Pass | All runs `BREATHBAR_SIGNING_DRY_RUN=1 … </dev/null`, `HOME` = a scratch folder. Stub `.cer` present → "packaging/macos/breathbar-codesign.cer already exists", exit 1. `HOME` inside the repo → "the output folder … would be inside the repository", exit 1. `--preflight-only` with no answer → "stopping before any change", exit 1 (see below). No `--preflight-only` → exits before the prompt and step 3, exit 1. Before/after: `security list-keychains -d user`, `security list-keychains`, `security default-keychain` identical, login keychain `find-certificate -c "Breathbar Self-Signed Code Signing"` exit 44 (not found) both times; no `Breathbar-signing-*` folder created. With a stubbed `HOME` macOS cannot resolve the login keychain, so the preflight now fails on that too ("could not find or search your login keychain"); in the first run, before that check existed, the preflight passed with the stubbed `HOME` and the `BREATHBAR_SIGNING_DRY_RUN` guard refused step 3 ("BREATHBAR_SIGNING_DRY_RUN=1: refusing to create the identity", exit 1). A run with the real `HOME` was not made (blocked by the agent's own safety policy; it is owner mode) |
| AC-3 | Pass | No `.cer` → "no packaging/macos/breathbar-codesign.cer: run scripts/create-signing-identity.sh (first time)…", exit 1. Throwaway public `.cer` (no key anywhere) copied in → "identity not in your keychain: run scripts/create-signing-identity.sh (first time) or restore it (docs/process/code-signing.md)", exit 1, no build started. Probe: `signing_probe 0000… 60` with a stub `codesign` (`exec sleep 600`) first on `PATH` → "keychain prompt pending: the owner must answer Always Allow (…)", exit 124 after 60 s, stub killed (no `sleep 600` left) |
| AC-4 | Pass | `check-signature.sh src-tauri/target/debug/bundle/macos/Breathbar.app --cert <throwaway .cer>`: 6 `FAIL` (verify: "code has no resources but signature indicates they must be present"; DR `cdhash H"065a90ee…"`; `flags=0x20002(adhoc,linker-signed)`; ad-hoc; no authority), exit 1. Self-test bundles with `--bundle-id`/`--cert`: all `PASS` (AC-1) |
| AC-5 | Pass | On this branch's tracked files (spec and runbook included): "No private keys or keychains are tracked.", exit 0. Temp clone with the script: clean → 0; a commit adding a text file whose armor line is built at test time with `printf` → `FAIL` (exit 1, file named); a tracked `id.p12` → exit 1; the same armor text indented and in backticks → exit 0 |
| AC-6 | Pass | `env -u CI -u RUNNER_TEMP … import`, `CI=true` without `RUNNER_TEMP`, and `CI=false RUNNER_TEMP=… cleanup`: all "refusing to run outside CI", exit 1. `signing-check.yml`: only `workflow_dispatch`, `environment: signing`, `permissions: contents: read`, the four actions pinned by the same SHAs as `ci.yml`, `persist-credentials: false`, steps install → `bun tauri build --no-bundle -- --locked` → import (only step with secrets) → `bun tauri bundle --bundles app` → `check-signature.sh` → cleanup `if: always()`. `rg APPLE_CERTIFICATE .github scripts`: only comments and the unset list (`scripts/lib/signing.sh`, `sign-local.sh`, the workflow header). `rg MACOS_CERTIFICATE .github`: only `signing-check.yml`. No `beforeBundleCommand`. Locally, `bun tauri bundle --debug --bundles app` after a `--debug` build only printed "Bundling…/Finished" (no compile, no `beforeBuildCommand`) |
| AC-7 | Pass locally; CI on the PR | `plutil -extract bundle.macOS.hardenedRuntime raw` → `true`; `signingIdentity` absent. Lines: `create-signing-identity.sh` 249, `ci-import-signing-identity.sh` 78, `check-signature.sh` 83, `sign-local.sh` 52, `lib/signing.sh` 98, `check-no-private-keys.sh` 32, runbook 180. Local CI commands: see §8. §3.9 docs updated. Frontend/Rust/App build on GitHub run when the PR is opened |
| AC-7 | Pass | CI on #21: Frontend, Rust, App build all `SUCCESS` (merged) |
| AC-8 | Pass | Owner ran `scripts/create-signing-identity.sh --set-github-secrets` on 2026-12-20. `security find-identity -p codesigning` lists `837AEBE81BC46485BE5924FCBF434DA4593345FA "Breathbar Self-Signed Code Signing"` (`CSSMERR_TP_NOT_TRUSTED`, expected: nothing is trusted). `shasum -a 1 packaging/macos/breathbar-codesign.cer` = `837aebe81bc46485be5924fcbf434da4593345fa`; DER public certificate only (`openssl x509 -inform der`: subject `CN=Breathbar Self-Signed Code Signing, O=Breathbar`, RSA 3072, Key Usage Digital Signature, EKU Code Signing), `notBefore` Dec 20 21:09:37 2026 GMT, `notAfter` Dec 17 21:09:37 2036 GMT (3650 days). Committed in `signing/commit-certificate`; `check-no-private-keys.sh` passes with it tracked. `CERT_SHA1` in `scripts/install.sh` and both READMEs set to it (SPEC-0023 AC-9, `check-install-script.sh --release` passes) |
| AC-9 | Pass | Agent's Mac (macOS 27.0.1), `scripts/sign-local.sh --debug` then `scripts/sign-local.sh` (bun 1.4.5): keychain probe passed with no prompt; `check-signature.sh` 8/8 `PASS` on both (`flags=0x10000(runtime)`, authority only "Breathbar Self-Signed Code Signing", no TeamIdentifier, no entitlements, `spctl` rejected as expected). CDHash debug `3e683ee5…510ec`, release `d0a774af…99817`; both DR `identifier "io.github.guilhermeeng99.breathbar" and certificate root = H"837aebe81bc46485be5924fcbf434da4593345fa"` = `expected_dr`. `src-tauri/target` deleted afterwards |
| AC-10 | Pass | Owner's Mac, 2026-12-20 (macOS 27): the release bundle from `scripts/sign-local.sh` (CDHash `e0db85387a916392e366f745f120d59ea6a81012`, DR `identifier "io.github.guilhermeeng99.breathbar" and certificate root = H"837aebe81bc46485be5924fcbf434da4593345fa"` = `expected_dr`) copied to `/Applications` and opened. No Gatekeeper prompt: a locally built copy carries no `com.apple.quarantine` (only `com.apple.provenance`), so "Open Anyway" was not needed; that flow stays with SPEC-0023 O-2 on a downloaded DMG. Log: `Breathbar 0.0.0 started`, `sampler: started`, `onboarding: shown (first launch)`, `privacy: fda=Denied`, process snapshots refreshed (the owner reported these lines; AC-10's `sampler: sample` wording is covered by `sampler: started` plus the live verdict and per-app numbers in the panel). Tray icon in the menu bar; the panel opened from it ("All good", top apps by memory and by processor, i.e. process footprints, storage "25 GB free of 494 GB"). A user-requested scan finished in 26.5 s (CPU 15.0 s): 7 categories, 4 blocked, 0 TCC `AUTHREQ_PROMPTING` lines (Xcode 35 GB, developer tool downloads 23 GB, temporary app files at least 17 GB, "Places I can't see (5)"). Settings opened from the panel; display modes A/B/C applied live; mode D hid the item behind the notch/overflow as the notch note warns. 91–112 MB RSS, 0.0 % CPU idle. The updater checked GitHub after onboarding and got `NotFound` (no release published yet; expected). Hardened runtime broke nothing. Two UI defects found in the same run (onboarding button clipped, "Checking folders…" twice) are fixed under SPEC-0016 and SPEC-0020 §8 |
| AC-11 | Pass | `gh workflow run signing-check.yml --ref main` on `fe1854c` (#38 merged): run 50681008165 `success`; jobs "Build (unsigned)" and "Sign and check" both `success`. `check-signature.sh` 8/8 `PASS`, DR `identifier "io.github.guilhermeeng99.breathbar" and certificate root = H"837aebe81bc46485be5924fcbf434da4593345fa"` (same as AC-9), CDHash `206876c8…22ee96` |
| AC-13 | Pass | Read-only: `gh api …/environments/signing` → `deployment_branch_policy` `{"custom_branch_policies":true,"protected_branches":false}`; `…/deployment-branch-policies` → exactly `[{"name":"main","type":"branch"}]`; `gh secret list --env signing` → `MACOS_CERTIFICATE_P12`, `MACOS_CERTIFICATE_PASSWORD`; `gh secret list` (repository) → neither. Re-read 2026-12-21: policies `main` (branch) and `v*` (tag); four environment secrets (SPEC-0021 AC-10). |
| AC-12 | Pass | 2026-12-20: the owner chose a private Google Drive folder ("Projetos/Breathbar", owner-only, inherited sharing off) instead of a password manager. The agent uploaded `p12-password.txt`, the `.cer` and `README.txt` by file reference (contents never shown to the agent); the owner added the `.p12` (the client refuses to send private-key files). All four sizes checked against the local copies, then `~/Breathbar-signing-20261220/` was moved to the Trash |

Commands (agent):

```bash
TMPDIR=<scratchpad>/selftest scripts/create-signing-identity.sh --self-test      # AC-1
BREATHBAR_SIGNING_DRY_RUN=1 HOME=<scratch> scripts/create-signing-identity.sh --preflight-only </dev/null   # AC-2
scripts/sign-local.sh                                                             # AC-3 (no identity)
PATH=<stub dir>:$PATH bash -c 'source scripts/lib/signing.sh; signing_probe 0000000000000000000000000000000000000000 60'   # AC-3 probe
scripts/check-signature.sh src-tauri/target/debug/bundle/macos/Breathbar.app --cert <throwaway .cer>   # AC-4
scripts/check-no-private-keys.sh                                                  # AC-5
env -u CI -u RUNNER_TEMP scripts/ci-import-signing-identity.sh import             # AC-6
```

After the owner step (agent): `security find-identity -p codesigning`,
`shasum -a 1 packaging/macos/breathbar-codesign.cer`,
`openssl x509 -inform der -in packaging/macos/breathbar-codesign.cer -noout -dates`
(AC-8); `scripts/sign-local.sh` and `scripts/sign-local.sh --debug`, compare
`codesign -d -r-` and CDHash (AC-9); launch the release bundle, read the log
(AC-10); `gh workflow run signing-check.yml`, `gh run watch` (AC-11); the
read-only `gh api` / `gh secret list` calls of AC-13.

## 8. Implementation log

- **Done (agent part):** `scripts/lib/signing.sh` (derived values, watchdog,
  keychain probe, unset list), `scripts/create-signing-identity.sh` (owner mode,
  `--preflight-only`, `--self-test`), `scripts/sign-local.sh`,
  `scripts/check-signature.sh`, `scripts/ci-import-signing-identity.sh`,
  `scripts/check-no-private-keys.sh` (new step in `ci.yml`'s Frontend job, job
  name unchanged), `.github/workflows/signing-check.yml`,
  `tauri.conf.json` `"hardenedRuntime": true`, `.gitignore`, the runbook
  `docs/process/code-signing.md`, the ADR-0011 note, SPEC-0016's DR row, owner
  checklist, `AGENTS.md`, roadmap, docs index.
- **Local checks:** `bun run typecheck`, `bun run test`, `bun run build`,
  `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
  `cargo test --locked`, `bun tauri build --debug --no-bundle -- --locked`: all
  passed (Vitest 46 tests; cargo 158 passed, 8 ignored). No Rust or frontend source changed; only `tauri.conf.json`.
- **Choices inside the spec:**
  - macOS ships bash 3.2: the scripts avoid bash 4 features and expand possibly
    empty arrays with `${a[@]+"${a[@]}"}`.
  - The watchdog uses `$SECONDS` for the deadline; a counter of `sleep 0.1`
    steps overshot to 66 s.
  - `--self-test` also runs `set-key-partition-list` on its throwaway keychain
    (with that keychain's own password) and puts each `codesign` under the 60 s
    watchdog, so a prompt can neither appear for nor block an unattended run.
    It checks the search lists right after `create-keychain` too, so a macOS
    that starts adding new keychains to the list (against §3.1-8) is caught at
    once and the keychain removed.
  - Its work folder is `mktemp -d "${TMPDIR:-/tmp}/breathbar-signing.XXXXXX"`:
    plain `mktemp -d` on macOS ignored `TMPDIR`.
  - The login keychain path comes from `security login-keychain` (same file as
    `~/Library/Keychains/login.keychain-db`). If macOS cannot resolve it, the
    preflight fails instead of letting `find-certificate` fall back to the search
    list (found in AC-2 with a stubbed `HOME`).
  - With `--set-github-secrets` and `gh` not logged in, the script prints the
    `gh` commands instead of failing after the identity already exists.
  - `check-signature.sh` reads the CN from the `.cer` with
    `openssl x509 -nameopt RFC2253`.
- **Security review fixes (2026-12-20):**
  - CI signing split into two jobs (§3.8, §3.10, §6, AC-6, workflow header):
    `build` (no environment, no secret) installs, builds the unsigned `.app`
    with `bun tauri build --bundles app`, zips it with `ditto` and uploads it;
    `sign` (`needs: build`, `environment: signing`, fresh runner) downloads it,
    imports, signs with `codesign --force --options runtime -s <sha1>`, checks,
    cleans up. A leftover process from a build step can no longer see the key,
    its password on `security import`'s argv, or the unlocked keychain. New
    pins: `actions/upload-artifact` v7.0.2 `cf430e030ddbb5b0abf93d22962f4752f3646cd9`
    (as SPEC-0021) and `actions/download-artifact` v8.0.2
    `9000827ccba6bdab643e8b6fd33ac0654aef8333` (tag resolved with `gh api`).
    Not run on GitHub yet (needs the owner's secrets, AC-11); YAML parses.
  - `ci-import-signing-identity.sh`: `umask 077`; the p12 is decoded into its
    own `mktemp -d` folder under `$RUNNER_TEMP` and removed with it; cleanup
    removes any such folder. The password stays on argv (`security` has no
    other way), now covered by the job isolation, as its header says.
  - `create-signing-identity.sh`: the `.cer` is copied into the repo right
    after the import; the smoke `codesign` runs under a 120 s watchdog; an
    `EXIT` trap prints a recovery block if owner mode stops after the import;
    the preflight message names "Interrupted create". The file is now 269
    lines, so §3.4's limit went from 250 to 300.
  - Runbook: new "Interrupted create" section; "Key lost" and "Rotate" now
    remove the old identity from the login keychain before running create
    (the preflight refuses otherwise; option (b) of the finding) and keep the
    password-manager entry until the first release with the new key; CI
    section describes the two jobs; guard section lists the new checks. 199
    lines.
  - `check-no-private-keys.sh` (§3.8): case-insensitive extensions (plus
    `.p8`), `p12-password.txt` and `Breathbar-signing-*/` paths, any `.cer`/
    `.crt`/`.der` other than the committed one, which must parse as DER X.509,
    a DER PKCS#12 header check on every index blob (binary included), and a
    base64 PKCS#12 pattern. Takes about 2.6 s on 191 files. The `.cer` SHA-1 is
    not pinned in the script (the file is the source of the hash); the DER
    parse plus the p12 header check stand in for it.
  - Re-checked: `bash -n` on every script; `check-no-private-keys.sh` on this
    branch → exit 0; in a temp clone with a throwaway key made at test time,
    clean → 0, renamed p12 (`.bin`) → 1, base64 p12 in a `.txt` and in an
    assignment → 1, `X.P12` → 1, `p12-password.txt` → 1, real DER cert at the
    allowed path → 0, a p12 at the allowed path → 1, `other.cer` → 1, armor
    line → 1. `--self-test` with `TMPDIR` in the scratchpad → `SELF-TEST
    PASSED`; `security list-keychains -d user`, `security list-keychains` and
    `security default-keychain -d user` identical before and after.
    `ci-import-signing-identity.sh` without `CI` → refused, exit 1. The `rg`
    checks of AC-6 give the same results (`MACOS_CERTIFICATE` only in the
    `sign` job of `signing-check.yml`). Owner mode not run.
- **Not run by the agent (by design):** owner mode, any `security` command on
  the login keychain other than the read-only `find-certificate -c` /
  `find-identity` / `login-keychain` / `list-keychains` lookups, any `gh`
  write. No shellcheck on this Mac (not installed); `bash -n` on every script.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | Draft | M4 signing identity (ADR-0011, roadmap Q8) |
| 2026-12-20 | Revised after independent review | Secrets moved to a `signing` environment limited to `main` (§3.4-9, §3.8, §3.10, AC-13, §6): repository secrets reached same-repo branch runs. CI order is now build `--no-bundle` → import → `tauri bundle` → check → cleanup, so no third-party build code runs with the identity (verified in tauri-cli 2.13.1 `bundle.rs`); made a §3.10 contract. Private-key guard matches only anchored PEM armor lines; AC-5 no longer quotes the header. `sign-local.sh` gains a 60 s keychain probe, since a pending prompt blocks `codesign` and does not fail it. `--preflight-only` and `BREATHBAR_SIGNING_DRY_RUN` guards for AC-2 (uncertain finding, adopted). ADR-0011 gets an appended dated note in place of a Decision edit; the SPEC-0016 DR row is corrected too |
| 2026-12-20 | Cross-spec consistency pass (M4) | Consumers named consistently: SPEC-0014 AC-14 added to Consumed by and the §3.10 contract row; SPEC-0015 uses `sign-local.sh --debug` (debug-only hooks, same DR per AC-9); consumers gate on the identity existing and the keychain probe passing, not on this spec's merge (§3.3); §6 names the conditional `SPEC-0025` notification fallback, reads the roadmap's "(`bun tauri build`)" as `sign-local.sh` release or `--debug`, and notes the several Launch Services copies sharing the bundle id (`/Applications` never unregistered or deleted by the agent) | Verified cross-spec review findings (SPEC-0014, SPEC-0015, roadmap M4) |
| 2026-12-20 | Implementation (agent part); status In progress (owner step pending) | §7, §8 filled; AC-1…AC-6 pass, AC-7 local; AC-8…AC-13 wait for the owner |
| 2026-12-20 | Security review fixes | CI signing split into a secret-free `build` job and a `sign` job that runs only Apple tools and repo scripts (§3.8, §3.10, §6, AC-6): a leftover build process could read the p12, its argv password or use the unlocked keychain. Import script decodes the p12 into a 0700 `mktemp -d`. Owner mode copies the `.cer` right after the import, watchdogs the smoke `codesign` and prints recovery steps if interrupted; runbook gains "Interrupted create" and a rotation that works with the preflight (§3.4, limit 300 lines). Private-key guard: any-case extensions, backup file names, extra `.cer`, DER and base64 PKCS#12 by content (§3.8, AC-5). Details in §8 |
| 2026-12-20 | SPEC-0021 (release workflow) consumes this spec | The `signing` environment gains a `v*` **tag** deployment rule and two more secrets, `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, both added by the owner's `scripts/create-updater-key.sh` run (AC-13 then reads "`main`, plus `v*` tag after SPEC-0021"). `release.yml` follows §3.10: its `sign` job is the second job that imports the identity and, like `signing-check.yml`, runs no install, build, `bun` or `cargo`; so AC-6's `rg MACOS_CERTIFICATE .github` also finds `release.yml` (`sign` job) |
| 2026-12-20 | Owner created the identity; certificate committed | SHA-1 `837aebe8…45fa`, expires 2036-12-17. AC-7, AC-8, AC-9, AC-13 pass (§7); `CERT_SHA1` and README verify lines set (SPEC-0023). AC-11 runs on `main` after merge; AC-10, AC-12 owner |
| 2026-12-20 | AC-12 recorded | Backup in the owner's private Google Drive folder; local output folder moved to the Trash. AC-10 remains (owner) |
| 2026-12-20 | AC-11 recorded | `signing-check.yml` on `main` green, same DR as AC-9; AC-10 and AC-12 remain (owner) |
| 2026-12-20 | AC-10 recorded; status Done | The owner opened the signed release bundle from `/Applications` (CDHash `e0db8538…1012`, DR = `expected_dr`): tray, panel, sampler, process snapshot, scan without TCC prompts, Settings and display modes all worked under the hardened runtime (§7). Every AC passes |
| 2026-12-20 | §3.7 step 5: note on macOS 27 Gatekeeper behaviour for quarantined copies | SPEC-0023 §3.11 (owner's `v0.1.0-rc.1` test); no change to the identity or checks |
| 2026-12-21 | AC-13 reworded to the live `signing` environment (`main` branch and `v*` tag policies; SPEC-0021's two `TAURI_SIGNING_*` secrets next to this spec's two); §7 re-read noted | Docs refresh: §9 already said AC-13 reads `main` plus `v*` after SPEC-0021, but §4 was never amended |
| 2026-12-24 | §6: the conditional notification fallback is "a future spec" with no number; it was called SPEC-0025, a number the [visual refresh](SPEC-0025-visual-refresh.md) uses | One number named two specs (post-release audit) |
