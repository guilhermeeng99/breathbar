#!/usr/bin/env bash
# SPEC-0022 §3.8: end-to-end update between two signed debug bundles, served
# from 127.0.0.1 with a throwaway minisign key (never the project key).
#   scripts/updater-e2e.sh           agent mode (AC-13 run without auto-apply,
#                                    then AC-12 with it): user-owned temp install
#                                    dir, NO_ESCALATION, 90 s watchdog; answers
#                                    no system prompt.
#   scripts/updater-e2e.sh --owner   owner pre-release mode (AC-15): installs
#                                    0.0.0 into /Applications like the terminal
#                                    installer (ditto, no quarantine), Full Disk
#                                    Access, update, PASS/FAIL lines. Runs on real
#                                    data: the owner starts it, or an agent does
#                                    only when the owner is present and asks; the
#                                    owner does every TCC click and authentication.
#   BREATHBAR_E2E_AUTOCONTINUE_FILE=<path>: owner prompts wait for that file
#   (first line = reply, written atomically via <path>.tmp + mv) instead of
#   stdin; see owner_reply.
# Needs the signing identity (SPEC-0024, scripts/sign-local.sh) and Bun.
set -euo pipefail
# shellcheck source=lib/signing.sh
source "$(dirname "$0")/lib/signing.sh"
# shellcheck source=lib/updater-e2e-checks.sh
source "$(dirname "$0")/lib/updater-e2e-checks.sh"
# shellcheck source=release/lib.sh
source "$(dirname "$0")/release/lib.sh" # asset_name, updater_tgz, key numbers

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

# Canonical path: TMPDIR ends with "/" on macOS (so "T//…"), and /var is a
# link to /private/var; pgrep -f matches the running binary by this path.
tmp="$(cd "$(mktemp -d "${TMPDIR:-/tmp}/breathbar-updater-e2e.XXXXXX")" && pwd -P)"
srv="$tmp/srv" install="$tmp/install" data="$tmp/data"
mkdir -p "$tmp/key" "$srv" "$install" "$data/home"
server_pid=""
cleanup() {
  [[ -n "$server_pid" ]] && kill "$server_pid" 2>/dev/null || true
  # Only processes this script started: bundles under its own temp folder.
  pkill -f "^$tmp/install/Breathbar.app/Contents/MacOS/" 2>/dev/null || true
  rm -rf "$tmp/key"
  [[ "$mode" == agent ]] && rm -rf "$tmp"
  return 0
}
trap cleanup EXIT

# 1. Throwaway key. No tauri updater artifacts: like a release (SPEC-0021
# §3.13), the archive is made with `tar` and signed with `tauri signer sign`.
unset TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD TAURI_SIGNING_PRIVATE_KEY_PATH
info "throwaway minisign key"
(cd "$root" && bun tauri signer generate --ci -p "" -w "$tmp/key/updater.key" >/dev/null)
PUB="$(tr -d '\n' <"$tmp/key/updater.key.pub")"
out="$root/src-tauri/target/debug/bundle/macos"

build() { # build <version> <log>: signed debug bundle with the throwaway pubkey
  local version="$1" log="$2"
  "$root/scripts/sign-local.sh" --debug -- \
    --config "{\"version\":\"$version\",\"plugins\":{\"updater\":{\"pubkey\":\"$PUB\"}}}" 2>&1 | tee "$log"
}

# 2. Old bundle (0.0.0, no updater artifacts), copied aside.
info "old bundle 0.0.0"
build 0.0.0 "$tmp/build-old.log"
ditto "$out/Breathbar.app" "$tmp/old/Breathbar.app"

# 3. New bundle (0.0.1), archived and signed as SPEC-0021's package.sh and
# updater-sign.sh do: same tar recipe, same asset name, --app-version.
info "new bundle 0.0.1"
build 0.0.1 "$tmp/build-new.log"
asset="$(asset_name 0.0.1 app.tar.gz)"
updater_tgz "$out" "$srv/$asset"
(cd "$root" && bun tauri signer sign -f "$tmp/key/updater.key" -p "" --app-version 0.0.1 "$srv/$asset" >/dev/null)
rm -rf "$tmp/key" # signed; nothing else needs the private key
[[ "$(sig_keynum "$srv/$asset.sig")" == "$(pubkey_keynum "$PUB")" ]] \
  || die "updater signature key does not match the throwaway pubkey"
[[ "$(sig_trusted_comment "$srv/$asset.sig")" == *$'\t'"version:0.0.1" ]] \
  || die "updater signature lacks version:0.0.1 (requireSignedVersion)"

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
  # AC-15 (§3.8 owner mode). The script installs as scripts/install.sh does
  # (ditto, no quarantine); the owner does every click and authentication.
  apps=/Applications/Breathbar.app
  # A reply file left by an earlier or aborted run would skip the first prompt.
  if [[ -n "${BREATHBAR_E2E_AUTOCONTINUE_FILE:-}" ]]; then rm -f "$BREATHBAR_E2E_AUTOCONTINUE_FILE"; fi
  if [[ -e "$apps" ]]; then die "$apps appeared during the build: move it away and run again"; fi
  # Anchored: an unanchored -f also matches any shell whose command line merely
  # mentions this path (seen 2026-12-20: a monitoring command kept it "running").
  running() { pgrep -f "^$apps/Contents/MacOS/" >/dev/null; }
  quit_seen() { ! running; }
  dr_of() { codesign -d -r- "$1" 2>&1 | sed -n 's/^.*designated => //p'; }
  info "installing 0.0.0 into $apps (ditto, no quarantine, as the terminal installer)"
  ditto "$tmp/old/Breathbar.app" "$apps"
  # `grep >/dev/null`, not `grep -q`: no SIGPIPE upstream for pipefail to hide.
  has_quarantine() { xattr -lr "$apps" | grep com.apple.quarantine >/dev/null; }
  no_quarantine() { ! has_quarantine; }
  if has_quarantine; then die "$apps carries com.apple.quarantine"; fi
  "$root/scripts/check-signature.sh" "$apps"
  dr_before="$(dr_of "$apps")"
  open "$apps"
  cat <<TXT

1. Breathbar 0.0.0 is open from /Applications with your real data. In System
   Settings › Privacy & Security › Full Disk Access, turn Breathbar on (you
   authenticate). In the panel, check the storage section shows no hidden
   places. Then quit Breathbar (panel › Sair).
TXT
  owner_reply "Press Enter when Full Disk Access is granted and Breathbar is quit… " >/dev/null
  wait_until 30 "Breathbar 0.0.0 is still running: quit it, move $apps away, run again" quit_seen
  mark="$(log_mark "$log_file")" && log_inode="${mark% *}" log_offset="${mark#* }"
  open -n --env "BREATHBAR_UPDATER_ENDPOINT=$endpoint" --env "BREATHBAR_UPDATER_PUBKEY=$PUB" "$apps"
  cat <<TXT

2. Within about a minute the panel footer shows "Reiniciar para atualizar":
   click it. Note any App Management or password prompt during the swap.
3. When 0.0.1 is running, quit it and reopen it from Finder (Applications):
   note whether any Gatekeeper prompt appears.
TXT
  owner_reply "Press Enter when 0.0.1 has been reopened from Finder… " >/dev/null
  gk="$(owner_reply "No Gatekeeper prompt at any point? (y/n) ")"
  fda=""
  for _ in $(seq 30); do
    fda="$(log_since "$log_file" "$log_inode" "$log_offset" | log_fda_after_update)" && break
    sleep 1
  done
  failed=0
  check() { # check <label> <command…>: one PASS/FAIL line, never stops the run
    local label="$1"
    shift
    if "$@"; then echo "PASS: $label"; else echo "FAIL: $label"; failed=1; fi
  }
  version="$(plutil -extract CFBundleShortVersionString raw -o - "$apps/Contents/Info.plist" 2>/dev/null || echo none)"
  signature_ok() { "$root/scripts/check-signature.sh" "$apps" >"$tmp/check-signature.out" 2>&1; }
  echo
  check "installed 0.0.1 in $apps (found $version)" test "$version" = 0.0.1
  check "no com.apple.quarantine" no_quarantine
  check "check-signature.sh (output: $tmp/check-signature.out)" signature_ok
  check "designated requirement unchanged" test "$(dr_of "$apps")" = "$dr_before"
  check "Full Disk Access kept (log after relaunch: fda=${fda:-none})" test "$fda" = Granted
  check "no Gatekeeper prompt (owner: ${gk:-no answer})" yes_reply "$gk"
  cat <<TXT

Record any App Management or password prompt in SPEC-0022 §7.
Cleanup (yours, not done here): quit Breathbar, move $apps to the Trash and
remove its Full Disk Access entry in System Settings. Temp files: $tmp
TXT
  exit "$failed"
fi

# 5. Agent mode: a user-owned install dir (never /Applications).
ditto "$tmp/old/Breathbar.app" "$install/Breathbar.app"
dr_before="$(codesign -d -r- "$install/Breathbar.app" 2>&1 | sed -n 's/^.*designated => //p')"
echo '{"version":1,"onboarded":true}' >"$data/settings.json"
pkg_kb=$(($(stat -f %z "$srv/$asset") / 1024))

launch() { # launch <stdout file> [extra open args]: every data override in the temp folder
  local out="$1"
  shift
  open -n --stdout "$out" --stderr "$out" \
    --env "BREATHBAR_UPDATER_ENDPOINT=$endpoint" --env "BREATHBAR_UPDATER_PUBKEY=$PUB" \
    --env BREATHBAR_UPDATER_NO_ESCALATION=1 "$@" \
    --env "BREATHBAR_SETTINGS=$data/settings.json" --env "BREATHBAR_SCAN_HOME=$data/home" \
    --env "BREATHBAR_SCAN_CACHE=$data/scan.json" --env BREATHBAR_SCAN_DELAY_SECS=3600 \
    --env "BREATHBAR_DISK_HISTORY=$data/history.json" --env "BREATHBAR_NOTIFY_STATE=$data/notify.json" \
    --env BREATHBAR_LOGIN_ITEM=off "$install/Breathbar.app"
}
app_pid() { pgrep -f "^$install/Breathbar.app/Contents/MacOS/" | head -1 || true; }
rss_kb() {
  local pid
  pid="$(app_pid)"
  [[ -n "$pid" ]] || die "Breathbar from $install is not running"
  ps -o rss= -p "$pid" | tr -d ' '
}
stopped() { [[ -z "$(app_pid)" ]]; }
watchdog="update did not complete: possible App Management/TCC prompt, owner check AC-15"

# 6. AC-13 in its own run, without APPLY_WHEN_READY: with the hook, Ready
# lasts one channel round trip and no 1 s sample could land in it. Idle is
# sampled before the check at 60 s (STARTUP_DELAY), Ready once it is logged.
info "AC-13: launching 0.0.0 (no auto-apply) from $install"
launch "$tmp/ready.out"
sleep 55
idle_kb="$(rss_kb)"
ready_logged() { grep "update: ready 0.0.1" "$tmp/ready.out" >/dev/null 2>&1; }
wait_until $((5 + 90)) "$watchdog (log: $tmp/ready.out)" ready_logged
sleep 2 # let the staged package settle
ready_kb="$(rss_kb)"
if grep -q "update: installed" "$tmp/ready.out"; then die "AC-13: 0.0.0 installed with no apply"; fi
echo "RSS idle ${idle_kb} KB, ready ${ready_kb} KB, package ${pkg_kb} KB"
((ready_kb - idle_kb <= pkg_kb + 5 * 1024)) || die "AC-13: Ready grew by more than package + 5 MB"
pkill -f "^$install/Breathbar.app/Contents/MacOS/" || true
wait_until 10 "0.0.0 did not quit" stopped

# 7. AC-12: relaunch with the auto-apply hook; the watchdog covers the check
# at 60 s plus 90 s.
mark="$(log_mark "$log_file")" && log_inode="${mark% *}" log_offset="${mark#* }"
new_log() { log_since "$log_file" "$log_inode" "$log_offset"; }
relaunched() { new_log | log_relaunched; }
# Only ticks of the relaunched 0.0.1, within AC-12's 30 s of its start.
sampled() { new_log | log_sampled_after_start; }
info "AC-12: launching 0.0.0 (auto-apply) from $install"
launch "$tmp/old.out" --env BREATHBAR_UPDATER_APPLY_WHEN_READY=1
wait_until $((60 + 90)) "$watchdog (log: $tmp/old.out)" relaunched
wait_until 30 "AC-12: 0.0.1 took no sampler tick within 30 s of its start" sampled
# The relaunch goes through LaunchServices without our --env overrides: stop
# it before its scanner (120 s launch delay) or anything else touches real data.
pkill -f "^$install/Breathbar.app/Contents/MacOS/" || true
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
echo "PASS: AC-12/AC-13 (agent mode)"
