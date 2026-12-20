# 2026-12-20 — Updater key created, pubkey committed

**Context:** M6, [SPEC-0021](../specs/SPEC-0021-release-workflow.md) AC-10 and
[SPEC-0022](../specs/SPEC-0022-updater.md) AC-1/AC-14. The owner ran
`scripts/create-updater-key.sh --set-github-secrets`; the agent commits what it
wrote into the repository.

## Steps
1. Owner: `scripts/create-updater-key.sh --set-github-secrets` with the admin
   account. Key number `99FFF3C4B8AFBF6C`; `plugins.updater.pubkey` written
   into `src-tauri/tauri.conf.json`; `v*` tag policy and the two updater
   secrets added to the `signing` environment.
2. Agent: checked the `tauri.conf.json` diff adds only `plugins.updater.pubkey`;
   `scripts/release/check-pubkey.sh` → PASS, key number `99FFF3C4B8AFBF6C`.
3. Pinned `EXPECTED_KEYNUM` in `src-tauri/src/updater/config_tests.rs` as the
   bytes of the key box (`6c bf af b8 c4 f3 ff 99`); minisign and
   `keynum_id` print them reversed.
4. Read-only `gh api`: `signing` policies `main` (branch) and `v*` (tag);
   environment secrets `MACOS_CERTIFICATE_P12`, `MACOS_CERTIFICATE_PASSWORD`,
   `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; no
   repository secrets.
5. Checks: bun install/typecheck/test (869 tests)/build; `cargo fmt --check`,
   clippy `-D warnings`, `cargo test --locked` (546 passed, 16 ignored);
   `check-version-sync.sh`, `check-no-private-keys.sh`; `bun tauri build
   --debug` (bundle only, no updater artifacts, no signing key needed);
   `scripts/release/dry-run-local.sh` (throwaway key, 14 PASS lines).
6. Docs: SPEC-0021 AC-10 Pass, SPEC-0022 §7/§9, owner checklist, runbook §6,
   roadmap.

## Problems and solutions

| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| Which byte order for `EXPECTED_KEYNUM` | The test compares the 8 bytes as they sit in the key box; minisign prints them little-endian | Decoded the committed pubkey with `pubkey_keynum` (`6cbfafb8c4f3ff99`) and checked `keynum_id` gives `99FFF3C4B8AFBF6C` |

Debug builds are unchanged: `env::decide` returns `DevBuild` before it looks
at any key, so a debug app without `BREATHBAR_UPDATER_ENDPOINT` still never
registers the plugin.

## Next
- Owner: add `breathbar-updater.key` to the private Google Drive folder
  "Projetos/Breathbar/Chave de atualização (updater)" (the password, `.pub`
  and README are already there), then delete `~/Breathbar-updater-20261220/`.
  Then tick SPEC-0022 AC-14.
- First rc tag (`0.1.0-rc.1`) after the bump PR (SPEC-0021 AC-11).
