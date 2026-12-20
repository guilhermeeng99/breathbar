# Code signing (runbook)

Breathbar is signed with one free, **self-signed** code-signing certificate
([ADR-0011](../architecture/decisions/0011-free-distribution-self-signed.md),
[SPEC-0024](../specs/SPEC-0024-self-signed-identity.md)). It is not trusted by
macOS and does not need to be: what matters is that every build carries the same
**designated requirement** (DR):

```text
identifier "io.github.guilhermeeng99.breathbar" and certificate root = H"<sha1 of the certificate>"
```

macOS ties Full Disk Access, notifications and the login item to that
requirement, so users keep those grants when they update. An ad-hoc signature
(a plain `bun tauri build`) has a `cdhash` requirement that changes on every
build.

| Piece | Where |
| --- | --- |
| Public certificate (DER) | `packaging/macos/breathbar-codesign.cer`, committed. The only source of the identity hash and the expected DR (`expected_dr` in `scripts/lib/signing.sh`) |
| Private key | the owner's login keychain; the `signing` environment's secrets on GitHub; the owner's backup (password manager, or since 2026-12-20 the owner's private Google Drive folder "Projetos/Breathbar", owner-only). **Nowhere else**, never in the repository |
| Validity | 10 years from creation (no timestamp in signatures) |

Scripts:

| Script | What it does |
| --- | --- |
| `scripts/create-signing-identity.sh` | creates the identity, once (owner). `--preflight-only` checks only; `--self-test` proves the recipe in a throwaway keychain file |
| `scripts/sign-local.sh [--debug]` | signed `.app` build, then `check-signature.sh` |
| `scripts/check-signature.sh <app>` | verifies a bundle against the committed certificate |
| `scripts/ci-import-signing-identity.sh import\|cleanup` | CI only: imports the identity from the secrets into a temporary keychain |
| `scripts/check-no-private-keys.sh` | CI guard: no key or keychain file is tracked |

## Rules

- **Never set `APPLE_CERTIFICATE` or `APPLE_CERTIFICATE_PASSWORD`**, and never
  the notarization variables `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`,
  `APPLE_API_KEY`, `APPLE_API_ISSUER`, `APPLE_API_KEY_PATH`. Tauri's
  `APPLE_CERTIFICATE` path only finds Apple-named identities and fails with
  ours; the notarization variables make it try to notarize. We only set
  `APPLE_SIGNING_IDENTITY=<sha1>`; our scripts unset the others.
- `tauri.conf.json` keeps `signingIdentity` unset (a plain `bun tauri build`
  works without the key) and states `"hardenedRuntime": true`.
- No entitlements today. A spec that needs one adds `src-tauri/Entitlements.plist`
  and updates `check-signature.sh`. Entitlements are not part of the DR.
- Nothing is ever trusted: no trust settings, on the owner's Mac or on CI.
  `spctl --assess` says "rejected" because the app is not notarized; that is
  expected. It matters only for a quarantined copy (a browser download): on
  macOS 27 such a copy is moved to the Trash with no Open Anyway, so users
  install with the terminal installer or remove the quarantine before the
  first open (SPEC-0023 §3.11).

## Create (once, owner)

From the repository root, on your Mac, with the screen unlocked:

```bash
scripts/create-signing-identity.sh --preflight-only    # optional: checks only
scripts/create-signing-identity.sh --set-github-secrets # or without the flag
```

It asks `Continue? [y/N]`, then:

1. creates the key and certificate (`/usr/bin/openssl`, RSA 3072, 10 years);
2. writes `~/Breathbar-signing-YYYYMMDD/` (mode 0700): `breathbar-codesign.p12`,
   `p12-password.txt`, `breathbar-codesign.cer`, `README.txt`;
3. imports the p12 into your login keychain (`-T /usr/bin/codesign`);
4. copies the certificate to `packaging/macos/breathbar-codesign.cer`;
5. signs a tiny test app (120 s watchdog). **If the keychain asks, answer Always Allow**;
6. with `--set-github-secrets`: creates the `signing` environment (branch policy:
   `main` only) and uploads the two secrets. Without it, prints the `gh` commands
   (see [CI secrets](#ci-secrets)).

Then do the three to-dos it prints: back up, secrets (if not done), delete the
folder. Leave the `.cer` in the working tree; it gets committed in a PR.

The script refuses to run if a certificate with that name is already in the login
keychain, if the `.cer` already exists, or if the output folder exists. That
means an identity exists: see [Interrupted create](#interrupted-create),
[Restore](#restore-on-a-new-mac) or [Rotate](#rotate-before-expiry), never
create a second one by accident.

## Interrupted create

If the script stops after step 3 (Deny, locked keychain, a failed check or
`gh` call), it prints how to finish. Do not create another identity: check the
`.cer` is in `packaging/macos/` (else copy it from the backup folder), run
`scripts/sign-local.sh` until every check passes (its probe shows any prompt),
run the [CI secrets](#ci-secrets) commands from the backup folder, then
[back up](#back-up) and delete the folder.

## Back up

One password-manager entry, "Breathbar code signing": attach
`breathbar-codesign.p12` and store the content of `p12-password.txt` as its
password. Then delete `~/Breathbar-signing-YYYYMMDD/`. This backup is the only
copy outside the keychain and GitHub (GitHub secrets cannot be read back).

## Restore on a new Mac

Take the p12 and its password from the backup (Google Drive "Projetos/Breathbar"), then:

```bash
security import breathbar-codesign.p12 -k ~/Library/Keychains/login.keychain-db -f pkcs12 -T /usr/bin/codesign
scripts/sign-local.sh          # its keychain probe shows any prompt: Always Allow
```

`security import` asks for the p12 password. Delete the p12 copy afterwards.

## Local signed builds

```bash
scripts/sign-local.sh            # release: src-tauri/target/release/bundle/macos/Breathbar.app
scripts/sign-local.sh --debug    # debug (test hooks), same DR
```

It checks the identity is in your keychain, runs a keychain probe (signs a copy
of `/usr/bin/true` under a 60 s watchdog), builds with `APPLE_SIGNING_IDENTITY`,
then runs `check-signature.sh` and prints the DR and CDHash. Errors:

| Message | Fix |
| --- | --- |
| identity not in your keychain | create it (first time) or [restore](#restore-on-a-new-mac) it |
| keychain prompt pending | an access prompt is open: answer **Always Allow**, run again |
| the login keychain is locked (`errSecInternalComponent`) | unlock the screen (or the keychain, if over SSH) and run again |

It never falls back to an ad-hoc build.

## CI secrets

Two secrets, stored **only** as secrets of the GitHub environment `signing`,
never as repository secrets: repository secrets reach runs of any branch, and a
branch can edit the workflow it runs.

| Secret | Value |
| --- | --- |
| `MACOS_CERTIFICATE_P12` | `base64 -i breathbar-codesign.p12` |
| `MACOS_CERTIFICATE_PASSWORD` | content of `p12-password.txt` |

The environment's deployment branch policy allows `main` only (custom policy,
`protected_branches: false`); SPEC-0021 adds its release tag rule there. Create
the environment **before** the secrets:

```bash
gh api -X PUT 'repos/{owner}/{repo}/environments/signing' -F 'deployment_branch_policy[protected_branches]=false' -F 'deployment_branch_policy[custom_branch_policies]=true'
gh api -X POST 'repos/{owner}/{repo}/environments/signing/deployment-branch-policies' -f name=main -f type=branch
base64 -i breathbar-codesign.p12 | gh secret set MACOS_CERTIFICATE_P12 --env signing
gh secret set MACOS_CERTIFICATE_PASSWORD --env signing < p12-password.txt
```

Values go on stdin, never `--body`. Check with
`gh api 'repos/{owner}/{repo}/environments/signing/deployment-branch-policies'`,
`gh secret list --env signing` (both secrets) and `gh secret list` (neither).

Signing uses two jobs (contract, SPEC-0024 §3.10). A process left by a step
keeps running for the rest of its job, so no runner that built gets the key:
1. **build**, no `environment`, no secret: install, `bun tauri build --bundles
   app -- --locked` (unsigned), `ditto -c -k --keepParent` the `.app`, upload it;
2. **sign**, `environment: signing`, `needs: build`, fresh runner: checkout,
   download, `ditto -x -k`, `ci-import-signing-identity.sh import` (the only
   step with the secrets), `codesign --force --options runtime -s
   "$APPLE_SIGNING_IDENTITY" <app>`, `check-signature.sh <app>`, `cleanup`
   (`if: always()`). Only pinned GitHub actions (before the import), repository
   scripts and Apple tools: no `bun`, no `cargo`, no install.

Manual check: `gh workflow run signing-check.yml` (on `main`).

## Key lost

There is no way to sign with the old identity again. Create a new one: delete
the old identity (certificate and key) from the login keychain in Keychain
Access and the old `.cer` in a PR, run the create command, commit the new
`.cer`, replace the two secrets. The create command refuses while a certificate
named "Breathbar Self-Signed Code Signing" is in the login keychain. **Every user then grants Full Disk Access and the login item once
more**, because the DR changes. Say so plainly in the release notes of the first
release signed with the new key.

## Rotate before expiry

The certificate expires 10 years after creation
(`openssl x509 -inform der -in packaging/macos/breathbar-codesign.cer -noout -enddate`).
Whether macOS keeps honouring an expired self-signed signature for TCC is
unknown, so plan the rotation in year 9. The consequence is the same as a lost
key (one more grant for every user): announce it in the release notes ahead of
time. Check that the password manager holds the old p12 and its password, then
follow "Key lost" (it removes the old identity from the login keychain). Keep
the old password-manager entry until the first release with the new key; if
you need the old key before then, [restore](#restore-on-a-new-mac) it next to
the new one. Both have the same name, which is fine: every script selects the
identity by the SHA-1 of the committed `.cer`.

## If a key was committed

`scripts/check-no-private-keys.sh` fails CI if a tracked file has a key or
keychain extension (`.p12`, `.pfx`, `.pem`, `.key`, `.p8`, `.keychain`,
`.keychain-db`, any case), is `p12-password.txt` or under `Breathbar-signing-*/`,
is a `.cer`/`.crt`/`.der` other than the committed certificate, starts with a DER
PKCS#12 header (any name), or holds a PEM private-key armor line or base64
PKCS#12 data (the secret's form). It runs after the push, so check before you
commit too.
If a real private key was ever pushed, treat it as lost: rotate (above) and
replace the secrets.
