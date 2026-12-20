# 2026-12-20 — Signing identity created, certificate committed

**Context:** M4/M6, [SPEC-0024](../specs/SPEC-0024-self-signed-identity.md)
owner step, then the agent's follow-up. Runbook:
[code signing](../process/code-signing.md).

## Steps
1. The owner ran `scripts/create-signing-identity.sh --set-github-secrets`.
   Identity SHA-1 `837aebe81bc46485be5924fcbf434da4593345fa`, RSA 3072, valid
   until 2036-12-17. It is in the login keychain; the GitHub environment
   `signing` (branch policy `main` only) holds `MACOS_CERTIFICATE_P12` and
   `MACOS_CERTIFICATE_PASSWORD`.
2. The agent checked the public certificate the run left in
   `packaging/macos/` (`shasum -a 1`, `openssl x509 -inform der`: DER, public
   only, Code Signing EKU) and committed it. `check-no-private-keys.sh` passes
   with it tracked. The agent never opened the backup folder.
3. Set `CERT_SHA1` in `scripts/install.sh` and showed the "verify" SHA-1 line
   in both READMEs (SPEC-0023 AC-9). `check-install-script.sh --release` now
   passes.
4. `scripts/sign-local.sh --debug` and `scripts/sign-local.sh`: the keychain
   probe passed with no prompt; both bundles pass `check-signature.sh`, with
   different CDHashes and the same DR (SPEC-0024 AC-9, the M4 exit
   criterion). `src-tauri/target` deleted afterwards. The app was not
   launched.
5. Read-only `gh api` / `gh secret list` checks of the environment
   (SPEC-0024 AC-13).
6. After merge (#38): `signing-check.yml` on `main` succeeded (run
   50681008165), same DR as the local bundles (AC-11), recorded in a
   follow-up PR.

## Problems and solutions

| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| `sign-local.sh` would build with Homebrew's bun 1.4.3 | the script calls `bun` from `PATH`; the project pins 1.4.5 | put the `npx` cache's bun 1.4.5 first on `PATH` for the run |

## Next
- Owner: password-manager backup, then delete `~/Breathbar-signing-20261220/`
  (AC-12); AC-10 launch check from `/Applications`.
- Owner checklist "Start here" step 2 (updater key) and the per-spec checks
  on signed builds.
