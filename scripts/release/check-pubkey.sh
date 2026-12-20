#!/usr/bin/env bash
# SPEC-0021 §3.6 (verify job): plugins.updater.pubkey in tauri.conf.json is
# present, non-empty and decodes as a minisign public key (SPEC-0022 AC-1
# rules: an "untrusted comment:" line, then a line that decodes to exactly 42
# bytes starting with "Ed"). A release is refused before any build otherwise.
# Usage: scripts/release/check-pubkey.sh [tauri.conf.json]
set -euo pipefail
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

conf="${1:-$release_conf}"
[[ -f "$conf" ]] || die "no $conf"
key="$(conf_pubkey "$conf")" || die "$conf is not valid JSON"
[[ -n "$key" ]] || { echo "FAIL  plugins.updater.pubkey is missing or empty in $conf (owner step: scripts/create-updater-key.sh)"; exit 1; }
if keynum="$(pubkey_keynum "$key")"; then
  echo "PASS  plugins.updater.pubkey decodes (key number $(keynum_id "$keynum"))"
else
  echo "FAIL  plugins.updater.pubkey does not decode as a minisign public key"
  exit 1
fi
