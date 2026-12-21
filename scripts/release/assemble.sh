#!/usr/bin/env bash
# SPEC-0021 §3.7: assembles and checks the release assets. The only generator
# of release-notes.md (SPEC-0023 supplies packaging/release-notes-install.md).
# Runs with no secret in its environment, after the identity is cleaned up.
# Usage:
#   scripts/release/assemble.sh --version V [--dry-run --pubkey FILE] --in DIR --out DIR
#   scripts/release/assemble.sh --version V [--dry-run --pubkey FILE] --check DIR
#     --in:    DIR holds the four app assets (package.sh, updater-sign.sh);
#              writes the six assets plus release-notes.md to --out, then checks.
#     --check: re-runs only the checks on an assembled folder (before upload,
#              and on doctored copies for SPEC-0021 AC-8).
#     --dry-run: ad-hoc app, unsigned DMG, throwaway updater key (--pubkey).
set -euo pipefail
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=../lib/signing.sh
source "$release_root/scripts/lib/signing.sh"

usage() { die "usage: scripts/release/assemble.sh --version V [--dry-run --pubkey FILE] (--in DIR --out DIR | --check DIR)"; }
version="" dry=0 pubfile="" in="" out="" check=""
while (( $# > 0 )); do
  case "$1" in
    --version) [[ $# -ge 2 ]] || usage; version="$2"; shift 2 ;;
    --dry-run) dry=1; shift ;;
    --pubkey) [[ $# -ge 2 ]] || usage; pubfile="$2"; shift 2 ;;
    --in) [[ $# -ge 2 ]] || usage; in="$2"; shift 2 ;;
    --out) [[ $# -ge 2 ]] || usage; out="$2"; shift 2 ;;
    --check) [[ $# -ge 2 ]] || usage; check="$2"; shift 2 ;;
    *) usage ;;
  esac
done
[[ "$version" =~ $release_version_re ]] || die "bad or missing --version '$version'"
[[ -n "$check" || ( -n "$in" && -n "$out" ) ]] || usage
[[ "$(uname -s)" == Darwin ]] || die "macOS only (codesign, hdiutil)"
for v in TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD MACOS_CERTIFICATE_P12 MACOS_CERTIFICATE_PASSWORD; do
  [[ -z "${!v:-}" ]] || die "$v is set: assemble.sh runs with no secret"
done
if (( dry )); then
  [[ -f "$pubfile" ]] || die "--dry-run needs --pubkey <throwaway public key file>"
  pubkey="$(cat "$pubfile")"
else
  [[ -z "$pubfile" ]] || die "--pubkey only goes with --dry-run (signed mode uses tauri.conf.json)"
  pubkey="$(conf_pubkey)"
fi
need_cert() { (( dry )) || [[ -f "$signing_cert" ]] || die "no packaging/macos/breathbar-codesign.cer"; }
repo="$(repo_url)"
[[ "$repo" == https://github.com/*/* ]] || die "Cargo.toml repository '$repo' is not a GitHub URL"
base="$repo/releases/download/v$version"
bid="$(jq -r .identifier "$release_conf")"
dmg="$(asset_name "$version" dmg)" zip="$(asset_name "$version" zip)" tgz="$(asset_name "$version" app.tar.gz)"
sig="$tgz.sig"
work="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-assemble.XXXXXX")"
trap 'hdiutil detach -quiet "$work/mnt" 2>/dev/null || true; rm -rf "$work"' EXIT

assemble() {
  local f notes src install cert_line
  for f in "$dmg" "$zip" "$tgz" "$sig"; do [[ -f "$in/$f" ]] || die "missing $in/$f"; done
  # Notes source (§3.7).
  notes="$(changelog_section "$version")"
  if [[ -n "$notes" ]]; then src="CHANGELOG.md [$version]"
  elif (( ! dry )); then die "CHANGELOG.md has no non-empty '## [$version]' section"
  else
    notes="$(changelog_section Unreleased)"; src="CHANGELOG.md [Unreleased]"
    [[ -n "$notes" ]] || { notes="Dry run: no release notes."; src="fixed placeholder"; }
  fi
  echo "NOTE  release notes from $src"
  need_cert
  mkdir -p "$out"
  for f in "$dmg" "$zip" "$tgz" "$sig"; do cp "$in/$f" "$out/$f"; done
  jq -n --arg v "$version" --arg n "$notes" --arg d "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    --arg s "$(cat "$out/$sig")" --arg u "$base/$tgz" \
    '{version: $v, notes: $n, pub_date: $d, platforms: {
       "darwin-aarch64-app": {signature: $s, url: $u},
       "darwin-aarch64": {signature: $s, url: $u}}}' >"$out/latest.json"
  (cd "$out" && shasum -a 256 "$dmg" "$zip" "$tgz" "$sig" latest.json >SHA256SUMS.txt)
  if [[ -f "$release_root/packaging/release-notes-install.md" ]]; then
    install="$(cat "$release_root/packaging/release-notes-install.md")"
    echo "NOTE  install part: packaging/release-notes-install.md"
  else
    install="Install: run the one-line installer from the [README]($repo#install) (macOS 27 trashes a browser-downloaded copy of this un-notarized app).
Requires macOS 14 or later on Apple silicon."
    echo "NOTE  install part: minimal fallback (no packaging/release-notes-install.md)"
  fi
  if (( dry )); then cert_line="Dry run: ad-hoc signature, no certificate."
  else cert_line="Not notarized; signed with the project's self-signed certificate (SHA-1 \`$(identity_sha1 "$signing_cert")\`)."; fi
  {
    printf '%s\n\n%s\n\n%s\n\n' "$notes" "$install" "$cert_line"
    printf '```\n%s\n```\n' "$(cat "$out/SHA256SUMS.txt")"
  } >"$out/release-notes.md"
}

failures=0
pass() { echo "PASS  $*"; }
fail() { echo "FAIL  $*"; failures=$((failures + 1)); }
field() { { codesign -dvvv "$2" 2>&1 || true; } | sed -n "s/^$1=//p" | head -1; }
flags() { { codesign -dvvv "$1" 2>&1 || true; } | sed -n 's/^CodeDirectory .*flags=\([^ ]*\).*/\1/p' | head -1; }

check_app() { # check_app <label> <app>
  local label="$1" app="$2" fl
  if (( dry )); then
    fl="$(flags "$app")"
    if codesign --verify --strict "$app" 2>/dev/null && [[ "$fl" == *runtime* && "$fl" == *adhoc* ]]; then
      pass "$label: codesign --verify --strict, flags=$fl"
    else fail "$label: ad-hoc runtime signature (flags=${fl:-none})"; fi
  elif "$release_root/scripts/check-signature.sh" "$app" >"$work/check.log" 2>&1; then
    pass "$label: check-signature.sh"
  else cat "$work/check.log"; fail "$label: check-signature.sh"; fi
}

run_checks() {
  local d="$1" f a b c cd_a cd_b cd_c plist want got comment entries
  need_cert
  for f in "$dmg" "$zip" "$tgz" "$sig" latest.json SHA256SUMS.txt; do
    [[ -f "$d/$f" ]] || { fail "missing asset $f"; }
  done
  (( failures == 0 )) || return 0
  # 1. Same CDHash in the zip, the tar.gz and the DMG; signature per mode.
  mkdir -p "$work/z" "$work/t" "$work/mnt"
  ditto -x -k "$d/$zip" "$work/z"; a="$work/z/$release_product.app"
  tar -xzf "$d/$tgz" -C "$work/t"; b="$work/t/$release_product.app"
  entries="$(tar -tzf "$d/$tgz" | awk -F/ '{print $1}' | sort -u | paste -sd ' ' -)"
  if [[ "$entries" == "$release_product.app" ]] && ! tar -tzf "$d/$tgz" | grep -q '/\._'; then
    pass "tar.gz: one top-level $release_product.app, no AppleDouble files"
  else fail "tar.gz top-level entries: '$entries' (or AppleDouble files)"; fi
  if hdiutil attach -quiet -readonly -nobrowse -noautoopen -mountpoint "$work/mnt" "$d/$dmg"; then
    c="$work/mnt/$release_product.app"
  else fail "hdiutil attach $dmg"; c="$work/none"; fi
  cd_a="$(field CDHash "$a")"; cd_b="$(field CDHash "$b")"; cd_c="$(field CDHash "$c")"
  if [[ -n "$cd_a" && "$cd_a" == "$cd_b" && "$cd_a" == "$cd_c" ]]; then
    pass "same CDHash in zip, tar.gz and DMG: $cd_a"
  else fail "CDHash differs: zip=${cd_a:-none} tar.gz=${cd_b:-none} dmg=${cd_c:-none}"; fi
  check_app zip "$a"; check_app tar.gz "$b"; [[ ! -d "$c" ]] || check_app dmg "$c"
  # 2. The DMG itself.
  if [[ -L "$work/mnt/Applications" && "$(readlink "$work/mnt/Applications")" == /Applications && -d "$c" ]]; then
    pass "DMG holds $release_product.app and an Applications link"
  else fail "DMG layout ($release_product.app + Applications -> /Applications)"; fi
  hdiutil detach -quiet "$work/mnt" || true
  if (( dry )); then
    if codesign -dv "$d/$dmg" >/dev/null 2>&1; then fail "DMG is signed in a dry run"; else pass "DMG unsigned (dry run)"; fi
  elif codesign --verify --strict "$d/$dmg" 2>/dev/null \
       && [[ "$(codesign -dvvv "$d/$dmg" 2>&1 | sed -n 's/^Authority=//p')" == "$signing_cn" ]]; then
    pass "DMG signed, Authority=$signing_cn"
  else fail "DMG signature (codesign --verify --strict, Authority=$signing_cn)"; fi
  # 3. Version, bundle id, architecture.
  plist="$a/Contents/Info.plist"
  got="$(plutil -extract CFBundleShortVersionString raw -o - "$plist" 2>/dev/null || true)"
  [[ "$got" == "$version" ]] && pass "CFBundleShortVersionString=$got" || fail "CFBundleShortVersionString=$got, expected $version"
  got="$(plutil -extract CFBundleIdentifier raw -o - "$plist" 2>/dev/null || true)"
  [[ "$got" == "$bid" ]] && pass "CFBundleIdentifier=$got" || fail "CFBundleIdentifier=$got, expected $bid"
  got="$(lipo -archs "$a/Contents/MacOS/$(plutil -extract CFBundleExecutable raw -o - "$plist")" 2>/dev/null || true)"
  [[ "$got" == arm64 ]] && pass "lipo -archs: arm64" || fail "lipo -archs: '$got', expected arm64"
  # 4. Updater signature: key number and signed version.
  want="$(pubkey_keynum "$pubkey" 2>/dev/null || true)"; got="$(sig_keynum "$d/$sig" 2>/dev/null || true)"
  if [[ -n "$want" && "$got" == "$want" ]]; then pass ".sig key number = public key ($(keynum_id "$got"))"
  else fail ".sig key number '$(keynum_id "$got")' vs public key '$(keynum_id "$want")'"; fi
  comment="$(sig_trusted_comment "$d/$sig" 2>/dev/null || true)"
  [[ "$comment" == *$'\t'"version:$version" ]] && pass "trusted comment has version:$version" \
    || fail "trusted comment '$comment' lacks version:$version"
  # 5. latest.json.
  if jq -e --arg v "$version" --arg s "$(cat "$d/$sig")" --arg u "$base/$tgz" '
      .version == $v and (.pub_date | type) == "string" and (.notes | type) == "string"
      and .platforms["darwin-aarch64-app"].signature == $s and .platforms["darwin-aarch64"].signature == $s
      and .platforms["darwin-aarch64-app"].url == $u and .platforms["darwin-aarch64"].url == $u' \
      "$d/latest.json" >/dev/null 2>&1; then
    pass "latest.json: version $version, both platforms = .sig and $base/$tgz"
  else fail "latest.json does not match (version, signatures, URLs)"; fi
  # 6. Checksums.
  if (cd "$d" && shasum -a 256 -c SHA256SUMS.txt >"$work/sums.log" 2>&1); then
    pass "shasum -a 256 -c SHA256SUMS.txt"
  else sed 's/^/      /' "$work/sums.log"; fail "shasum -a 256 -c SHA256SUMS.txt"; fi
}

if [[ -n "$check" ]]; then run_checks "$check"; else assemble; run_checks "$out"; fi
if (( failures > 0 )); then echo "$failures check(s) failed"; exit 1; fi
echo "all release checks passed ($( (( dry )) && echo dry run || echo signed )) in ${check:-$out}"
