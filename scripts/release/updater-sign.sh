#!/usr/bin/env bash
# SPEC-0021 §3.7 (as amended in §9): writes the minisign signature of the
# updater archive, bound to the version (`--app-version`, SPEC-0022 §3.1-4).
# Usage: scripts/release/updater-sign.sh signed|dry-run --version V --dir DIR [--pubkey-out FILE]
#   signed:  TAURI_SIGNING_PRIVATE_KEY and …_PASSWORD from the environment (the
#            `signing` environment's secrets, in this step only); the key must
#            match plugins.updater.pubkey (tauri only warns, SPEC-0021 §3.1-3).
#   dry-run: a throwaway key in a temp dir; its public key goes to --pubkey-out.
# Runs `bun tauri signer`, so never on the runner that holds the code-signing
# identity (SPEC-0024 §3.10). The job that runs it installs with --ignore-scripts.
set -euo pipefail
umask 077
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

usage() { die "usage: scripts/release/updater-sign.sh signed|dry-run --version V --dir DIR [--pubkey-out FILE]"; }
mode="${1:-}"; shift || true
[[ "$mode" == signed || "$mode" == dry-run ]] || usage
version="" dir="" pubout=""
while (( $# > 0 )); do
  case "$1" in
    --version) [[ $# -ge 2 ]] || usage; version="$2"; shift 2 ;;
    --dir) [[ $# -ge 2 ]] || usage; dir="$2"; shift 2 ;;
    --pubkey-out) [[ $# -ge 2 ]] || usage; pubout="$2"; shift 2 ;;
    *) usage ;;
  esac
done
[[ "$version" =~ $release_version_re && -n "$dir" ]] || usage
tgz="$dir/$(asset_name "$version" app.tar.gz)"
[[ -f "$tgz" ]] || die "no $tgz"
unset TAURI_SIGNING_PRIVATE_KEY_PATH

tmp="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-updater-sign.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT

if [[ "$mode" == dry-run ]]; then
  [[ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ]] || die "dry-run refuses to run with TAURI_SIGNING_PRIVATE_KEY set"
  [[ -n "$pubout" ]] || usage
  (cd "$release_root" && bun tauri signer generate --ci -w "$tmp/dry.key" -p "") >"$tmp/gen.log" 2>&1 \
    || { cat "$tmp/gen.log" >&2; die "tauri signer generate failed"; }
  pubkey="$(cat "$tmp/dry.key.pub")"
  printf '%s' "$pubkey" >"$pubout"
  export TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD=""
  TAURI_SIGNING_PRIVATE_KEY="$(cat "$tmp/dry.key")"
  info "throwaway updater key $(keynum_id "$(pubkey_keynum "$pubkey")") (dry run)"
else
  [[ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]] || die "TAURI_SIGNING_PRIVATE_KEY is not set (job without 'environment: signing'?)"
  pubkey="$(conf_pubkey)"
  [[ -n "$pubkey" ]] || die "plugins.updater.pubkey is not in tauri.conf.json"
  export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"
fi
want="$(pubkey_keynum "$pubkey")" || die "the public key does not decode"

rm -f "$tgz.sig"
(cd "$release_root" && bun tauri signer sign --app-version "$version" "$tgz") >"$tmp/sign.log" 2>&1 \
  || { cat "$tmp/sign.log" >&2; die "tauri signer sign failed"; }
unset TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD
[[ -f "$tgz.sig" ]] || die "no $tgz.sig after signing"

got="$(sig_keynum "$tgz.sig")" || die "the signature does not decode"
if [[ "$got" != "$want" ]]; then
  rm -f "$tgz.sig"
  die "the private key ($(keynum_id "$got")) does not match plugins.updater.pubkey ($(keynum_id "$want"))"
fi
chmod 644 "$tgz.sig" # public: it goes into latest.json
comment="$(sig_trusted_comment "$tgz.sig")"
[[ "$comment" == *$'\t'"version:$version" ]] || { rm -f "$tgz.sig"; die "trusted comment lacks version:$version ($comment)"; }
info "signed $(basename "$tgz") with key $(keynum_id "$got"); trusted comment: $comment"
