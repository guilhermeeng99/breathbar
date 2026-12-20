#!/usr/bin/env bash
# SPEC-0021 §3.5 (FR-65): creates Breathbar's updater (minisign) key.
# Usage: [--set-github-secrets] (OWNER, ONCE) | --preflight-only [--set-github-secrets]
#        | --self-test (temp dir only; never the repo, $HOME or GitHub)
# BREATHBAR_RELEASE_DRY_RUN=1 stops owner mode after the preflight.
# Runbook: docs/process/releasing.md ("The updater key")
set -euo pipefail
umask 077
# shellcheck source=release/lib.sh
source "$(dirname "$0")/release/lib.sh"
openssl_bin=/usr/bin/openssl
mode=owner set_secrets=0
for arg in "$@"; do
  case "$arg" in
    --set-github-secrets) set_secrets=1 ;;
    --preflight-only) mode=preflight ;;
    --self-test) mode=selftest ;;
    *) die "unknown argument '$arg' (usage: [--set-github-secrets] | --preflight-only [--set-github-secrets] | --self-test)" ;;
  esac
done
(( set_secrets == 0 )) || [[ "$mode" != selftest ]] || die "--set-github-secrets does not go with --self-test"

work="" stage=""
on_exit() {
  local rc=$?
  [[ -z "$work" ]] || rm -rf "$work"
  # Owner mode stopped after it began writing: say what is left and how to go on.
  if (( rc != 0 )) && [[ -n "$stage" ]]; then
    {
      echo
      echo "INTERRUPTED (stage: $stage). State left behind:"
      echo "  - $outdir/ exists$( [[ -s "$outdir/breathbar-updater.key" ]] && echo " and holds a key" || echo " (no usable key)")"
      if [[ -n "$(conf_pubkey 2>/dev/null || true)" ]]; then
        echo "  - src-tauri/tauri.conf.json HAS the new pubkey"
      else
        echo "  - src-tauri/tauri.conf.json is unchanged"
      fi
      if [[ "$stage" == github ]]; then
        echo "Key and pubkey are done; finish GitHub by hand (skip the POST if 'v*' is"
        echo "already listed by: gh api '$env_api/deployment-branch-policies'):"
        gh_commands
        echo "Then back up the key and delete the folder (docs/process/releasing.md §6)."
      else
        echo "To start again: git checkout src-tauri/tauri.conf.json, delete $outdir/,"
        echo "fix the error above, then re-run (docs/process/releasing.md §6)."
      fi
    } >&2
  fi
}
trap on_exit EXIT

# make_key <dir>: <dir>/breathbar-updater.key(.pub) and <dir>/password.txt.
# The password is on tauri's argv for the moment of the call (SPEC-0021 §3.5-2).
make_key() {
  local dir="$1"
  "$openssl_bin" rand -base64 24 >"$dir/password.txt"
  (cd "$release_root" && bun tauri signer generate --ci -w "$dir/breathbar-updater.key" -p "$(cat "$dir/password.txt")") \
    >"$dir/generate.log" 2>&1 || { cat "$dir/generate.log" >&2; die "tauri signer generate failed"; }
  rm -f "$dir/generate.log"
  [[ -s "$dir/breathbar-updater.key" && -s "$dir/breathbar-updater.key.pub" ]] || die "tauri signer generate wrote no key"
}

# self_check <dir>: signs a temp file and compares key numbers with the .pub.
self_check() {
  local dir="$1" probe want got
  probe="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-updater-probe.XXXXXX")"
  echo "Breathbar updater key self-check" >"$probe/probe.txt"
  (cd "$release_root" && env -u TAURI_SIGNING_PRIVATE_KEY -u TAURI_SIGNING_PRIVATE_KEY_PASSWORD \
    bun tauri signer sign -f "$dir/breathbar-updater.key" -p "$(cat "$dir/password.txt")" --app-version 0.0.0 "$probe/probe.txt") \
    >"$probe/sign.log" 2>&1 || { cat "$probe/sign.log" >&2; rm -rf "$probe"; die "tauri signer sign failed"; }
  want="$(pubkey_keynum "$(cat "$dir/breathbar-updater.key.pub")")" || { rm -rf "$probe"; die "the .pub does not decode"; }
  got="$(sig_keynum "$probe/probe.txt.sig")" || { rm -rf "$probe"; die "the test signature does not decode"; }
  rm -rf "$probe"
  [[ "$got" == "$want" ]] || die "key numbers differ: signature $(keynum_id "$got"), public key $(keynum_id "$want")"
  info "self-check: signature key number = public key number = $(keynum_id "$want")"
  keynum="$(keynum_id "$want")"
}

self_test() {
  work="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-updater-selftest.XXXXXX")"
  info "self-test in $work (random password; deleted at the end)"
  make_key "$work"
  self_check "$work"
  rm -rf "$work"
  [[ ! -e "$work" ]] || die "could not delete $work"
  work=""
  echo "SELF-TEST PASSED"
}

# Owner mode.
outdir="$HOME/Breathbar-updater-$(date +%Y%m%d)"
env_api='repos/{owner}/{repo}/environments/signing'
ruleset_file="$release_root/.github/rulesets/release-tags.json"
# The parts of a ruleset that matter, in a stable form (file and API alike).
ruleset_norm='{target, enforcement, include: (.conditions.ref_name.include | sort), exclude: (.conditions.ref_name.exclude // [] | sort),
  rules: ([.rules[].type] | sort), bypass: ([.bypass_actors[] | {actor_id, actor_type, bypass_mode}] | sort_by(.actor_type, .actor_id))}'

github_preflight() {
  local admin id live want
  gh auth status >/dev/null 2>&1 || { echo "gh is not logged in (gh auth login)" >&2; return 1; }
  admin="$(gh api 'repos/{owner}/{repo}' --jq .permissions.admin 2>/dev/null || true)"
  [[ "$admin" == true ]] || { echo "the active gh account is not a repository admin: switch to the owner account with 'gh auth switch'" >&2; return 1; }
  id="$(gh api 'repos/{owner}/{repo}/rulesets' --jq '.[] | select(.name == "release-tags") | .id' 2>/dev/null | head -1 || true)"
  [[ -n "$id" ]] || { echo "no live ruleset 'release-tags': it must exist before 'signing' allows v* tags (SPEC-0021 §3.10)" >&2; return 1; }
  live="$(gh api "repos/{owner}/{repo}/rulesets/$id" 2>/dev/null | jq -cS "$ruleset_norm" 2>/dev/null || true)"
  want="$(jq -cS "$ruleset_norm" "$ruleset_file")"
  [[ -n "$live" && "$live" == "$want" ]] || { echo "the live 'release-tags' ruleset ($id) does not match .github/rulesets/release-tags.json" >&2; return 1; }
  echo "GitHub: admin account, live 'release-tags' ruleset $id matches the file."
}

preflight() {
  local ok=1 root_p home_p
  if ! command -v bun >/dev/null; then echo "missing: bun" >&2; ok=0
  elif ! (cd "$release_root" && bun tauri --version) >/dev/null 2>&1; then
    echo "'bun tauri' does not run: run 'bun install' first" >&2; ok=0
  fi
  command -v jq >/dev/null || { echo "missing: jq" >&2; ok=0; }
  root_p="$(cd "$release_root" && pwd -P)"
  if [[ "$(git -C "$release_root" rev-parse --show-toplevel 2>/dev/null)" != "$release_root" ]] \
     || [[ "$(jq -r .identifier "$release_conf")" != io.github.guilhermeeng99.breathbar ]]; then
    echo "not run from the Breathbar repository" >&2; ok=0
  fi
  [[ -z "$(conf_pubkey)" ]] || { echo "tauri.conf.json already has plugins.updater.pubkey: a key exists (runbook: rotation is SPEC-0022's)" >&2; ok=0; }
  home_p="$(cd "$HOME" && pwd -P)"
  case "$home_p/" in "$root_p/"*) echo "the output folder $outdir would be inside the repository" >&2; ok=0 ;; esac
  [[ ! -e "$outdir" ]] || { echo "$outdir already exists" >&2; ok=0; }
  if (( set_secrets )); then github_preflight || ok=0; fi
  (( ok )) || { echo "Preflight failed. Nothing was written." >&2; return 1; }
  echo "Preflight passed."
}

gh_commands() {
  cat <<EOF
gh api -X POST '$env_api/deployment-branch-policies' -f name='v*' -f type=tag
gh secret set TAURI_SIGNING_PRIVATE_KEY --env signing < '$outdir/breathbar-updater.key'
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --env signing < '$outdir/password.txt'
EOF
}

set_github_secrets() {
  if ! gh api "$env_api/deployment-branch-policies" --jq '.branch_policies[] | select(.type == "tag") | .name' | grep -qx 'v\*'; then
    gh api -X POST "$env_api/deployment-branch-policies" -f name='v*' -f type=tag >/dev/null
  fi
  gh secret set TAURI_SIGNING_PRIVATE_KEY --env signing <"$outdir/breathbar-updater.key"
  gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --env signing <"$outdir/password.txt"
  info "'signing' now allows tag v* and holds the two updater secrets"
}

owner_mode() {
  local answer="" before key
  preflight || exit 1
  cat <<EOF
This will:
  - create the updater key with a random password in $outdir/;
  - write its public key to plugins.updater.pubkey in src-tauri/tauri.conf.json;
  - GitHub: $( (( set_secrets )) && echo "add tag rule v* to 'signing' and upload the two updater secrets" || echo "nothing (the gh commands are printed)").
EOF
  if [[ "$mode" == preflight || "${BREATHBAR_RELEASE_DRY_RUN:-}" == 1 ]]; then
    echo "Stopping before any change (--preflight-only or BREATHBAR_RELEASE_DRY_RUN=1)."
    exit 0
  fi
  [[ -t 0 ]] || die "stdin is not a terminal: refusing to read an answer; nothing changed"
  read -r -p "Continue? [y/N] " answer || answer=""
  [[ "$answer" == y || "$answer" == Y || "$answer" == yes ]] || { echo "Nothing changed."; exit 1; }

  stage=key
  mkdir -m 700 "$outdir"
  make_key "$outdir"
  self_check "$outdir"
  # 4. The public key into tauri.conf.json; nothing else may change.
  before="$(jq -cS . "$release_conf")"
  key="$(cat "$outdir/breathbar-updater.key.pub")"
  jq --indent 2 --arg k "$key" '.plugins.updater.pubkey = $k' "$release_conf" >"$outdir/tauri.conf.json.new"
  [[ "$(jq -cS 'del(.plugins.updater.pubkey) | if .plugins.updater == {} then del(.plugins.updater) else . end
       | if .plugins == {} then del(.plugins) else . end' "$outdir/tauri.conf.json.new")" == "$before" ]] \
    || die "writing the pubkey would change more than plugins.updater.pubkey; tauri.conf.json left untouched"
  cat "$outdir/tauri.conf.json.new" >"$release_conf"
  rm -f "$outdir/tauri.conf.json.new"
  cat >"$outdir/README.txt" <<EOF
Breathbar updater key, created $(date +%Y-%m-%d), key number $keynum.
- breathbar-updater.key      private key (encrypted with the password)
- breathbar-updater.key.pub  public key (also in src-tauri/tauri.conf.json)
- password.txt               the key's password
Make one password-manager entry "Breathbar updater key": attach the key and
put the password in it. Then DELETE THIS FOLDER. Losing the key or the password
means no installed copy can auto-update again. See docs/process/releasing.md.
EOF
  if (( set_secrets )); then stage=github; set_github_secrets; else echo "GitHub not touched. When ready (after the release-tags ruleset exists), run:"; gh_commands; fi
  cat <<EOF

Done.
  Key number: $keynum
  Folder:     $outdir/
To do now:
  1. Store breathbar-updater.key and password.txt in your password manager.
  2. If not done above: add the v* tag rule to 'signing' and upload the two secrets.
  3. Delete $outdir/ after the backup.
Leave src-tauri/tauri.conf.json as it is and tell the agent; it commits the pubkey.
EOF
  stage=""
}

if [[ "$mode" == selftest ]]; then self_test; else owner_mode; fi
