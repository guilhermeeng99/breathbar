#!/usr/bin/env bash
# SPEC-0024 §3.8 (NFR-9): imports the signing identity from the `signing`
# environment's secrets on a CI runner, and removes it again.
# Usage: scripts/ci-import-signing-identity.sh import|cleanup
#   import  needs MACOS_CERTIFICATE_P12 (base64 of the p12) and
#           MACOS_CERTIFICATE_PASSWORD; writes APPLE_SIGNING_IDENTITY to $GITHUB_ENV.
#   cleanup deletes the keychain and restores the search list (run it with
#           `if: always()`).
# Runs only on a CI runner (CI=true and RUNNER_TEMP set), so it never edits a
# developer's keychain search list.
# Run it only in a job with no install or build step (SPEC-0024 §3.10): the p12
# password is on `security import`'s argv (it has no stdin option), so the job
# must hold no process but ours.
set -euo pipefail
umask 077
# shellcheck source=lib/signing.sh
source "$(dirname "$0")/lib/signing.sh"

[[ "${CI:-}" == true && -n "${RUNNER_TEMP:-}" ]] \
  || die "refusing to run outside CI (needs CI=true and RUNNER_TEMP); locally use scripts/sign-local.sh"
[[ "$(uname -s)" == Darwin ]] || die "macOS runners only"

kc="$RUNNER_TEMP/breathbar-signing.keychain-db"
saved_list="$RUNNER_TEMP/breathbar-signing.search-list"

# Prints the user search list, one path per line, without quotes.
search_list() { security list-keychains -d user | sed -e 's/^ *"//' -e 's/" *$//'; }

import() {
  local p12="${MACOS_CERTIFICATE_P12:-}" pw="${MACOS_CERTIFICATE_PASSWORD:-}" kcpw sha1 tmp
  [[ -n "$p12" && -n "$pw" ]] \
    || die "MACOS_CERTIFICATE_P12 and MACOS_CERTIFICATE_PASSWORD are not set (job without 'environment: signing', or a ref the environment does not allow?)"
  [[ -f "$signing_cert" ]] || die "no packaging/macos/breathbar-codesign.cer in the checkout"
  echo "::add-mask::$p12"
  echo "::add-mask::$pw"
  kcpw="$(/usr/bin/openssl rand -hex 24)"
  echo "::add-mask::$kcpw"
  sha1="$(identity_sha1 "$signing_cert")"

  security create-keychain -p "$kcpw" "$kc"
  security unlock-keychain -p "$kcpw" "$kc"
  security set-keychain-settings -lut 21600 "$kc"

  # A mode-0700 directory of its own (umask 077), removed right after.
  tmp="$(mktemp -d "$RUNNER_TEMP/breathbar-signing-p12.XXXXXX")"
  printf '%s' "$p12" | base64 -d >"$tmp/identity.p12"
  security import "$tmp/identity.p12" -k "$kc" -f pkcs12 -P "$pw" -T /usr/bin/codesign >/dev/null \
    || { rm -rf "$tmp"; die "security import failed (wrong secret or password?)"; }
  rm -rf "$tmp"
  # No UI on a runner: allow Apple tools and codesign to use the key without a prompt.
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$kcpw" "$kc" >/dev/null

  # Prepend ours, keep the existing entries; saved for cleanup.
  search_list >"$saved_list"
  local list=()
  while IFS= read -r line; do [[ -z "$line" ]] || list+=("$line"); done <"$saved_list"
  security list-keychains -d user -s "$kc" ${list[@]+"${list[@]}"}

  # A wrong secret fails here, not later inside codesign.
  security find-identity -p codesigning "$kc" | grep -qi "$sha1" \
    || die "the imported identity is not $sha1 (packaging/macos/breathbar-codesign.cer): wrong MACOS_CERTIFICATE_P12?"
  [[ -n "${GITHUB_ENV:-}" ]] || die "GITHUB_ENV is not set"
  echo "APPLE_SIGNING_IDENTITY=$sha1" >>"$GITHUB_ENV"
  info "identity $sha1 imported into $kc"
}

cleanup() {
  if [[ -e "$kc" ]]; then security delete-keychain "$kc"; fi
  if [[ -f "$saved_list" ]]; then
    local list=()
    while IFS= read -r line; do [[ -z "$line" ]] || list+=("$line"); done <"$saved_list"
    security list-keychains -d user -s ${list[@]+"${list[@]}"}
    rm -f "$saved_list"
  fi
  rm -rf "$RUNNER_TEMP"/breathbar-signing-p12.*
  info "signing keychain removed, search list restored"
}

case "${1:-}" in
  import) import ;;
  cleanup) cleanup ;;
  *) die "usage: scripts/ci-import-signing-identity.sh import|cleanup" ;;
esac
