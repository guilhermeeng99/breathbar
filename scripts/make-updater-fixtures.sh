#!/usr/bin/env bash
# SPEC-0022 §3.8 (AC-11): the minisign fixtures of the updater's mock-server
# test, in src-tauri/tests/fixtures/updater/. Two throwaway keys are made in a
# temp folder and deleted on exit; only public material is written:
#   test.pub                 the `.pub` file as `tauri signer generate` writes it (base64)
#   payload.tar.gz           a dummy Breathbar.app/Contents/Info.plist, archived
#                            with SPEC-0021's recipe (release/lib.sh updater_tgz,
#                            the same call package.sh makes)
#   payload-1.2.3.sig        signed with --app-version 1.2.3
#   payload-unversioned.sig  signed without --app-version
#   payload-otherkey.sig     signed by another throwaway key (--app-version 1.2.3)
# Not the project key: that one is SPEC-0021's (scripts/create-updater-key.sh).
# Usage: scripts/make-updater-fixtures.sh
set -euo pipefail
# shellcheck source=release/lib.sh
source "$(dirname "$0")/release/lib.sh"

root="$release_root"
out="$root/src-tauri/tests/fixtures/updater"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-updater-fixtures.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT

# The repo's pinned Bun (package.json → packageManager) runs the local tauri CLI.
bun_cmd=(bun)
command -v bun >/dev/null 2>&1 || bun_cmd=(npx -y bun@1.4.5)
tauri() { (cd "$root" && "${bun_cmd[@]}" tauri "$@"); }

# No signing secrets from the caller's environment may leak into a fixture.
unset TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PATH TAURI_SIGNING_PRIVATE_KEY_PASSWORD

echo "==> throwaway keys in $tmp"
tauri signer generate --ci -p "" -w "$tmp/test.key" >/dev/null
tauri signer generate --ci -p "" -w "$tmp/other.key" >/dev/null

echo "==> payload"
mkdir -p "$tmp/payload/Breathbar.app/Contents"
cat >"$tmp/payload/Breathbar.app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>io.github.guilhermeeng99.breathbar.fixture</string>
  <key>CFBundleShortVersionString</key>
  <string>1.2.3</string>
</dict>
</plist>
PLIST
# The release archive recipe: one top-level Breathbar.app, no AppleDouble files.
updater_tgz "$tmp/payload" "$tmp/payload.tar.gz"

sign() { # sign <key> <out name> [--app-version V]
  local key="$1" name="$2"
  shift 2
  tauri signer sign -f "$key" -p "" "$@" "$tmp/payload.tar.gz" >/dev/null
  mv "$tmp/payload.tar.gz.sig" "$tmp/$name"
}

echo "==> signatures"
sign "$tmp/test.key" payload-1.2.3.sig --app-version 1.2.3
sign "$tmp/test.key" payload-unversioned.sig
sign "$tmp/other.key" payload-otherkey.sig --app-version 1.2.3

mkdir -p "$out"
cp "$tmp/test.key.pub" "$out/test.pub"
cp "$tmp/payload.tar.gz" "$tmp/payload-1.2.3.sig" "$tmp/payload-unversioned.sig" \
  "$tmp/payload-otherkey.sig" "$out/"

# Only public material left the temp folder.
if grep -rl "secret key" "$out" >/dev/null 2>&1 \
  || base64 -d <"$out/test.pub" | grep -q "secret key"; then
  echo "error: a private key reached $out" >&2
  exit 1
fi
echo "==> wrote $(cd "$out" && ls | tr '\n' ' ')"
