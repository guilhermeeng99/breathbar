#!/usr/bin/env bash
# SPEC-0021 §3.7 (as amended in §9): bundles the already compiled release
# binary into an UNSIGNED Breathbar.app and zips it with ditto for the job that
# signs it. Runs where the build ran, never where a secret is (SPEC-0024 §3.10):
# it refuses if any signing or updater secret is in its environment.
# Usage: scripts/release/bundle.sh --out <zip>
#   needs `bun tauri build --no-bundle -- --locked` first (same CARGO_TARGET_DIR).
set -euo pipefail
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=../lib/signing.sh
source "$release_root/scripts/lib/signing.sh"

out=""
while (( $# > 0 )); do
  case "$1" in
    --out) [[ $# -ge 2 ]] || die "--out needs a value"; out="$2"; shift 2 ;;
    *) die "usage: scripts/release/bundle.sh --out <zip>" ;;
  esac
done
[[ -n "$out" ]] || die "usage: scripts/release/bundle.sh --out <zip>"
[[ "$(uname -s)" == Darwin ]] || die "macOS only"

# No secret may reach the process that runs tauri-cli.
for v in TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD TAURI_SIGNING_PRIVATE_KEY_PATH \
         MACOS_CERTIFICATE_P12 MACOS_CERTIFICATE_PASSWORD; do
  [[ -z "${!v:-}" ]] || die "$v is set: bundle.sh runs where no secret is (SPEC-0024 §3.10)"
done
# Never the APPLE_CERTIFICATE or notarization variables (SPEC-0024 §3.1-2), and
# no APPLE_SIGNING_IDENTITY either: tauri must not sign here.
signing_unset_apple_vars
unset APPLE_SIGNING_IDENTITY
# tauri's DMG script drives Finder unless CI=true (SPEC-0021 §3.1-7); we make
# no DMG here, but keep tauri non-interactive anyway.
export CI=true

bundle="$(bundle_dir)"
bin="$(dirname "$bundle")/breathbar"
[[ -x "$bin" ]] || die "no compiled binary at $bin: run 'bun tauri build --no-bundle -- --locked' first"
archs="$(lipo -archs "$bin")"
[[ "$archs" == arm64 ]] || die "binary architectures are '$archs', expected arm64"

app="$bundle/macos/$release_product.app"
rm -rf "$app"
cd "$release_root"
info "bun tauri bundle --bundles app (unsigned; binary is $archs)"
bun tauri bundle --bundles app
[[ -d "$app" ]] || die "tauri did not produce $app"

mkdir -p "$(dirname "$out")"
rm -f "$out"
ditto -c -k --sequesterRsrc --keepParent "$app" "$out"
info "unsigned bundle: $app"
info "zip for signing: $out"
