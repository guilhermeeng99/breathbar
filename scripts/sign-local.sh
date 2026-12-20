#!/usr/bin/env bash
# SPEC-0024 §3.5 (NFR-9): builds the app signed with the project identity, then
# checks the signature. Never falls back to an ad-hoc (unsigned) build.
# Usage: scripts/sign-local.sh [--debug] [-- <extra tauri build args>]
# Needs the identity in your login keychain: docs/process/code-signing.md
set -euo pipefail
# shellcheck source=lib/signing.sh
source "$(dirname "$0")/lib/signing.sh"

profile=release
extra=()
while (( $# > 0 )); do
  case "$1" in
    --debug) profile=debug; shift ;;
    --) shift; extra=("$@"); break ;;
    *) die "unknown argument '$1' (usage: scripts/sign-local.sh [--debug] [-- <extra tauri build args>])" ;;
  esac
done

# 1. The committed public certificate is the source of the identity hash.
[[ -f "$signing_cert" ]] || die "no packaging/macos/breathbar-codesign.cer: run scripts/create-signing-identity.sh (first time), see $signing_runbook"
sha1="$(identity_sha1 "$signing_cert")"

# 2. The identity must be on the default keychain search list.
if ! security find-identity -p codesigning | grep -qi "$sha1"; then
  die "identity not in your keychain: run scripts/create-signing-identity.sh (first time) or restore it ($signing_runbook)"
fi

# 2a. Keychain probe before any build: a pending access prompt blocks codesign.
info "keychain probe (codesign on a copy of /usr/bin/true, 60 s watchdog)"
signing_probe "$sha1" 60 || exit 1

# 3. Only APPLE_SIGNING_IDENTITY; never the APPLE_CERTIFICATE or notarization variables.
signing_unset_apple_vars
export APPLE_SIGNING_IDENTITY="$sha1"

# 4. Build the .app bundle; tauri signs it with --options runtime.
cd "$signing_root"
args=(build --bundles app)
[[ "$profile" == release ]] || args+=(--debug)
info "bun tauri ${args[*]} ${extra[*]+"${extra[*]}"} -- --locked"
bun tauri "${args[@]}" ${extra[@]+"${extra[@]}"} -- --locked

# 5. Check it against the committed certificate.
app="$signing_root/src-tauri/target/$profile/bundle/macos/Breathbar.app"
"$signing_root/scripts/check-signature.sh" "$app"

# 6. Summary.
echo
echo "Bundle:  $app"
echo "DR:      $(codesign -d -r- "$app" 2>&1 | sed -n 's/^.*designated => //p' | head -1)"
echo "CDHash:  $(codesign -dvvv "$app" 2>&1 | sed -n 's/^CDHash=//p' | head -1)"
