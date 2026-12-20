#!/usr/bin/env bash
# SPEC-0021 §3.9: the whole release path on this Mac with no secret: ad-hoc
# signature, unsigned DMG, throwaway updater key. Touches no keychain, no TCC
# (no Finder automation: the DMG is made with hdiutil), no GitHub.
# Builds into src-tauri/target/release-dry-run, so the signed bundle that
# scripts/sign-local.sh leaves in src-tauri/target/release/ is never replaced.
# Usage: scripts/release/dry-run-local.sh      (prints the output folder)
set -euo pipefail
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

[[ "$(uname -s)" == Darwin ]] || die "macOS only"
for v in TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD TAURI_SIGNING_PRIVATE_KEY_PATH; do
  [[ -z "${!v:-}" ]] || die "$v is set: the dry run never uses a real key; unset it"
done
if env | grep -q '^MACOS_CERTIFICATE'; then die "a MACOS_CERTIFICATE* variable is set: unset it"; fi

export CARGO_TARGET_DIR="$release_root/src-tauri/target/release-dry-run"
real_target="$(cd "$release_root/src-tauri" && mkdir -p target && cd target && pwd -P)"
mkdir -p "$CARGO_TARGET_DIR"
[[ "$(cd "$CARGO_TARGET_DIR" && pwd -P)" != "$real_target" ]] \
  || die "CARGO_TARGET_DIR resolves to src-tauri/target: refusing (it would replace the signed bundle)"
export CI=true

cd "$release_root"
"$release_root/scripts/release/check-version-sync.sh"
version="$(jq -r .version package.json)"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-dry-run.XXXXXX")"
info "dry run of $version; output under $tmp"

info "1/5 bun install --frozen-lockfile"
bun install --frozen-lockfile
info "2/5 bun tauri build --no-bundle -- --locked (target: $CARGO_TARGET_DIR)"
bun tauri build --no-bundle -- --locked
info "3/5 bundle (unsigned)"
"$release_root/scripts/release/bundle.sh" --out "$tmp/unsigned/$release_product-unsigned.zip"
info "4/5 package (ad-hoc) and updater signature (throwaway key)"
"$release_root/scripts/release/package.sh" adhoc --zip "$tmp/unsigned/$release_product-unsigned.zip" \
  --version "$version" --out "$tmp/packaged"
"$release_root/scripts/release/updater-sign.sh" dry-run --version "$version" --dir "$tmp/packaged" \
  --pubkey-out "$tmp/dry-updater.pub"
info "5/5 assemble --dry-run"
"$release_root/scripts/release/assemble.sh" --version "$version" --dry-run --pubkey "$tmp/dry-updater.pub" \
  --in "$tmp/packaged" --out "$tmp/release"

echo
echo "Dry run output: $tmp/release"
ls -l "$tmp/release"
