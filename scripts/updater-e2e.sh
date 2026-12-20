#!/usr/bin/env bash
# SPEC-0022 §3.8: end-to-end update between two signed debug bundles, served
# from 127.0.0.1 with a throwaway minisign key (never the project key).
#   scripts/updater-e2e.sh           agent mode (AC-12, AC-13): user-owned temp
#                                    install dir, NO_ESCALATION, auto-apply, 90 s
#                                    watchdog; answers no system prompt.
#   scripts/updater-e2e.sh --owner   owner pre-release mode (AC-15): a DMG
#                                    downloaded in Safari, /Applications, Open
#                                    Anyway, Full Disk Access. Owner only: it
#                                    raises Gatekeeper and TCC prompts on purpose.
# Needs the signing identity (SPEC-0024, scripts/sign-local.sh) and Bun.
set -euo pipefail
# shellcheck source=lib/signing.sh
source "$(dirname "$0")/lib/signing.sh"

mode=agent
case "${1:-}" in
  "") ;;
  --owner) mode=owner ;;
  *) die "usage: scripts/updater-e2e.sh [--owner]" ;;
esac
root="$signing_root"
if [[ "$mode" == owner && -e /Applications/Breathbar.app ]]; then
  die "/Applications/Breathbar.app exists: move your copy away first (this script never overwrites it)"
fi
command -v bun >/dev/null 2>&1 || die "bun not found (package.json → packageManager)"

tmp="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-updater-e2e.XXXXXX")"
srv="$tmp/srv" install="$tmp/install" data="$tmp/data"
mkdir -p "$tmp/key" "$srv" "$install" "$data/home"
server_pid=""
cleanup() {
  [[ -n "$server_pid" ]] && kill "$server_pid" 2>/dev/null || true
  # Only processes this script started: bundles under its own temp folder.
  pkill -f "$tmp/install/Breathbar.app/Contents/MacOS/" 2>/dev/null || true
  rm -rf "$tmp/key"
  [[ "$mode" == agent ]] && rm -rf "$tmp"
  return 0
}
trap cleanup EXIT

# 1. Throwaway key and the temporary overlay (no committed overlay, §3.2).
unset TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD TAURI_SIGNING_PRIVATE_KEY_PATH
info "throwaway minisign key"
(cd "$root" && bun tauri signer generate --ci -p "" -w "$tmp/key/updater.key" >/dev/null)
PUB="$(tr -d '\n' <"$tmp/key/updater.key.pub")"
echo '{"bundle":{"createUpdaterArtifacts":true}}' >"$tmp/updater.conf.json"
out="$root/src-tauri/target/debug/bundle/macos"

build() { # build <version> <log> [extra tauri args before the version overlay]
  local version="$1" log="$2"
  shift 2
  "$root/scripts/sign-local.sh" --debug -- "$@" \
    --config "{\"version\":\"$version\",\"plugins\":{\"updater\":{\"pubkey\":\"$PUB\"}}}" 2>&1 | tee "$log"
  if grep -q -e "does not match the public key" -e "failed to decode pubkey" "$log"; then
    die "updater signing mismatch in $log (§3.1-7)"
  fi
}

# 2. Old bundle (0.0.0, no updater artifacts), copied aside.
info "old bundle 0.0.0"
build 0.0.0 "$tmp/build-old.log"
ditto "$out/Breathbar.app" "$tmp/old/Breathbar.app"

# 3. New bundle (0.0.1) with the .app.tar.gz and its signature.
info "new bundle 0.0.1"
TAURI_SIGNING_PRIVATE_KEY="$(cat "$tmp/key/updater.key")" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" \
  build 0.0.1 "$tmp/build-new.log" --config "$tmp/updater.conf.json"
asset="Breathbar_0.0.1_aarch64.app.tar.gz"
cp "$out/Breathbar.app.tar.gz" "$srv/$asset"
cp "$out/Breathbar.app.tar.gz.sig" "$srv/$asset.sig"
rm -rf "$tmp/key" # the bundles are built; nothing else needs the private key

# 4. Serve; latest.json in SPEC-0021 §3.7's shape.
bun "$root/scripts/lib/serve-static.ts" "$srv" >"$tmp/server.out" 2>"$tmp/server.log" &
server_pid=$!
for _ in $(seq 50); do grep -q '^PORT=' "$tmp/server.out" 2>/dev/null && break; sleep 0.1; done
port="$(sed -n 's/^PORT=//p' "$tmp/server.out")"
[[ -n "$port" ]] || die "the static server did not start"
base="http://127.0.0.1:$port"
sig="$(tr -d '\n' <"$srv/$asset.sig")"
entry="{\"signature\":\"$sig\",\"url\":\"$base/$asset\"}"
cat >"$srv/latest.json" <<JSON
{"version":"0.0.1","notes":"updater-e2e","pub_date":"$(date -u +%Y-%m-%dT%H:%M:%SZ)",
 "platforms":{"darwin-aarch64-app":$entry,"darwin-aarch64":$entry}}
JSON
endpoint="$base/latest.json"
log_file="$HOME/Library/Logs/$(bundle_id)/Breathbar.log"

if [[ "$mode" == owner ]]; then
  # AC-15 (§3.8 owner mode). The owner does every click; this script waits.
  hdiutil create -quiet -volname Breathbar -srcfolder "$tmp/old/Breathbar.app" -ov -format UDZO "$srv/Breathbar-0.0.0.dmg"
  echo "<a href=\"Breathbar-0.0.0.dmg\">Breathbar-0.0.0.dmg</a>" >"$srv/index.html"
  cat <<TXT

1. In Safari, open $base/ and download Breathbar-0.0.0.dmg.
2. Open the DMG, drag Breathbar.app to Applications, open it from Finder and
   approve it once in System Settings › Privacy & Security › Open Anyway.
3. Grant Full Disk Access to /Applications/Breathbar.app, check that the
   storage section reports no hidden places, then quit Breathbar.
TXT
  read -r -p "Press Enter when Breathbar 0.0.0 is installed, approved, granted and quit… "
  open -n --env "BREATHBAR_UPDATER_ENDPOINT=$endpoint" --env "BREATHBAR_UPDATER_PUBKEY=$PUB" /Applications/Breathbar.app
  cat <<TXT

4. Within about a minute the panel footer shows "Reiniciar para atualizar":
   click it. Record any App Management or password prompt.
5. Check 0.0.1 opens with no Gatekeeper prompt (also after quitting and
   reopening it from Finder) and that Full Disk Access is still granted.
TXT
  read -r -p "Press Enter after step 5… "
  echo "--- xattr -l (expect no com.apple.quarantine)"
  xattr -lr /Applications/Breathbar.app | grep -i quarantine || echo "(no quarantine)"
  echo "--- check-signature.sh"
  "$root/scripts/check-signature.sh" /Applications/Breathbar.app || true
  cat <<TXT

Cleanup (yours, not done here): move /Applications/Breathbar.app to the Trash
and remove its Full Disk Access entry in System Settings. Temp files: $tmp
TXT
  exit 0
fi

# 5. Agent mode: a user-owned install dir (never /Applications).
ditto "$tmp/old/Breathbar.app" "$install/Breathbar.app"
dr_before="$(codesign -d -r- "$install/Breathbar.app" 2>&1 | sed -n 's/^.*designated => //p')"
echo '{"version":1,"onboarded":true}' >"$data/settings.json"
log_offset="$(stat -f %z "$log_file" 2>/dev/null || echo 0)"

# 6. Launch with every data override in the temp folder and the debug hooks.
info "launching 0.0.0 from $install"
open -n --stdout "$tmp/old.out" --stderr "$tmp/old.out" \
  --env "BREATHBAR_UPDATER_ENDPOINT=$endpoint" --env "BREATHBAR_UPDATER_PUBKEY=$PUB" \
  --env BREATHBAR_UPDATER_APPLY_WHEN_READY=1 --env BREATHBAR_UPDATER_NO_ESCALATION=1 \
  --env "BREATHBAR_SETTINGS=$data/settings.json" --env "BREATHBAR_SCAN_HOME=$data/home" \
  --env "BREATHBAR_SCAN_CACHE=$data/scan.json" --env BREATHBAR_SCAN_DELAY_SECS=3600 \
  --env "BREATHBAR_DISK_HISTORY=$data/history.json" --env "BREATHBAR_NOTIFY_STATE=$data/notify.json" \
  --env BREATHBAR_LOGIN_ITEM=off "$install/Breathbar.app"

# AC-13: resident memory once a second while 0.0.0 runs (until it installs).
( for _ in $(seq 300); do
    pid="$(pgrep -f "$install/Breathbar.app/Contents/MacOS/" | head -1 || true)"
    [[ -n "$pid" ]] && echo "$(ps -o rss= -p "$pid" 2>/dev/null | tr -d ' ')" >>"$tmp/rss"
    grep -q "update: installed" "$tmp/old.out" 2>/dev/null && break
    sleep 1
  done ) &

# 7. Watchdog: the check runs 60 s after start (STARTUP_DELAY), then 90 s.
new_log() { tail -c +"$((log_offset + 1))" "$log_file" 2>/dev/null; }
deadline=$((SECONDS + 60 + 90))
until new_log | grep -q "Breathbar 0.0.1 started" && new_log | grep -q "sampler: sample"; do
  if ((SECONDS > deadline)); then
    die "update did not complete: possible App Management/TCC prompt, owner check AC-15 (log: $tmp/old.out)"
  fi
  sleep 1
done
# The relaunch goes through LaunchServices without our --env overrides: stop
# it before its scanner (120 s launch delay) or anything else touches real data.
pkill -f "$install/Breathbar.app/Contents/MacOS/" || true
info "0.0.1 relaunched and sampled"

# AC-12 checks.
version="$(defaults read "$install/Breathbar.app/Contents/Info.plist" CFBundleShortVersionString)"
[[ "$version" == 0.0.1 ]] || die "installed bundle is $version, not 0.0.1"
if xattr -r "$install/Breathbar.app" | grep -q com.apple.quarantine; then
  die "the installed bundle carries com.apple.quarantine"
fi
"$root/scripts/check-signature.sh" "$install/Breathbar.app"
dr_after="$(codesign -d -r- "$install/Breathbar.app" 2>&1 | sed -n 's/^.*designated => //p')"
[[ "$dr_before" == "$dr_after" ]] || die "designated requirement changed: $dr_before → $dr_after"
grep -q "update: ready 0.0.1" "$tmp/old.out" || die "no 'update: ready' line in $tmp/old.out"

# AC-13: RSS in Ready (last sample before the install) vs Idle (about 55 s in,
# before the check at 60 s) against the package size.
pkg_kb=$(($(stat -f %z "$srv/$asset") / 1024))
idle_kb="$(awk 'NR <= 55 && $1 != "" {v=$1} END {print v}' "$tmp/rss")"
ready_kb="$(awk '$1 != "" {v=$1} END {print v}' "$tmp/rss")"
echo "RSS idle ${idle_kb} KB, before install ${ready_kb} KB, package ${pkg_kb} KB"
((ready_kb - idle_kb <= pkg_kb + 5 * 1024)) || die "AC-13: Ready grew by more than package + 5 MB"
echo "PASS: AC-12/AC-13 (agent mode)"
