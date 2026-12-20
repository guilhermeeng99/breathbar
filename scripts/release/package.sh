#!/usr/bin/env bash
# SPEC-0021 §3.7 (as amended in §9): signs the unsigned Breathbar.app and makes
# the three app assets from it: the DMG, the zip and the updater .app.tar.gz.
# Runs ONLY Apple tools and repository scripts (codesign, hdiutil, ditto, tar,
# plutil, lipo), so it may run on the runner that holds the signing identity
# (SPEC-0024 §3.10): no bun, no cargo, no third-party code.
# Usage: scripts/release/package.sh signed|adhoc --zip <unsigned zip> --version V --out DIR
#   signed: APPLE_SIGNING_IDENTITY must be the committed certificate's SHA-1;
#           the app is checked with check-signature.sh, the DMG is signed too.
#   adhoc:  the dry run; `codesign -s -` with the hardened runtime, DMG unsigned.
set -euo pipefail
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=../lib/signing.sh
source "$release_root/scripts/lib/signing.sh"

usage() { die "usage: scripts/release/package.sh signed|adhoc --zip <unsigned zip> --version V --out DIR"; }
mode="${1:-}"; shift || true
[[ "$mode" == signed || "$mode" == adhoc ]] || usage
zip="" version="" out=""
while (( $# > 0 )); do
  case "$1" in
    --zip) [[ $# -ge 2 ]] || usage; zip="$2"; shift 2 ;;
    --version) [[ $# -ge 2 ]] || usage; version="$2"; shift 2 ;;
    --out) [[ $# -ge 2 ]] || usage; out="$2"; shift 2 ;;
    *) usage ;;
  esac
done
[[ -f "$zip" && -n "$out" ]] || usage
[[ "$version" =~ $release_version_re ]] || die "bad version '$version'"
[[ "$(uname -s)" == Darwin ]] || die "macOS only"
signing_unset_apple_vars

if [[ "$mode" == signed ]]; then
  [[ -f "$signing_cert" ]] || die "no packaging/macos/breathbar-codesign.cer"
  sha1="$(identity_sha1 "$signing_cert")"
  [[ "${APPLE_SIGNING_IDENTITY:-}" == "$sha1" ]] \
    || die "APPLE_SIGNING_IDENTITY must be $sha1 (the committed certificate); run ci-import-signing-identity.sh import first"
  identity="$sha1"
else
  [[ -z "${MACOS_CERTIFICATE_P12:-}${TAURI_SIGNING_PRIVATE_KEY:-}" ]] || die "adhoc mode runs with no secret in its environment"
  identity="-"
fi

work="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-package.XXXXXX")"
trap 'hdiutil detach -quiet "$work/mnt" 2>/dev/null || true; rm -rf "$work"' EXIT
mkdir -p "$out"

ditto -x -k "$zip" "$work/app"
app="$work/app/$release_product.app"
[[ -d "$app" ]] || die "$zip does not hold $release_product.app"
plist="$app/Contents/Info.plist"
[[ "$(plutil -extract CFBundleShortVersionString raw -o - "$plist")" == "$version" ]] \
  || die "Info.plist version is not $version"

# 1. Sign the bundle: the same call tauri and signing-check.yml make (SPEC-0024 §3.1-1).
info "codesign --force --options runtime -s ${identity:0:8}… $release_product.app"
codesign --force --options runtime -s "$identity" "$app"
if [[ "$mode" == signed ]]; then
  "$release_root/scripts/check-signature.sh" "$app"
else
  codesign --verify --strict "$app"
fi

# 2. DMG: the app and an /Applications link (no Finder layout, SPEC-0021 §6).
dmg="$out/$(asset_name "$version" dmg)"
mkdir -p "$work/stage"
ditto "$app" "$work/stage/$release_product.app"
ln -s /Applications "$work/stage/Applications"
rm -f "$dmg"
tries=0
# hdiutil on hosted runners sometimes fails with "Resource busy"; retry.
until hdiutil create -quiet -volname "$release_product" -srcfolder "$work/stage" -fs HFS+ -format UDZO -ov "$dmg"; do
  tries=$((tries + 1)); (( tries < 3 )) || die "hdiutil create failed 3 times"
  sleep 5
done
if [[ "$mode" == signed ]]; then
  codesign --force -s "$identity" "$dmg"
  codesign --verify --strict "$dmg"
fi

# 3. Zip: ditto keeps the signature, modes and symlinks.
ditto -c -k --sequesterRsrc --keepParent "$app" "$out/$(asset_name "$version" zip)"

# 4. Updater archive: one top-level Breathbar.app directory (the updater skips
#    the first path component, SPEC-0022 §3.1-5), no AppleDouble files or xattrs.
COPYFILE_DISABLE=1 tar -czf "$out/$(asset_name "$version" app.tar.gz)" \
  --no-xattrs --no-mac-metadata --no-acls --no-fflags \
  --uid 0 --gid 0 --uname root --gname wheel -C "$work/app" "$release_product.app"

info "packaged ($mode): $(cd "$out" && ls | tr '\n' ' ')"
