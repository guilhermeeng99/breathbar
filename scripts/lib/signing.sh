# Shared helpers for the code-signing scripts (SPEC-0024, NFR-9).
# Source it from bash; it defines functions and variables only.
# The committed public certificate is the single source of truth for the
# identity hash and the expected designated requirement (SPEC-0024 §3.2).

signing_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
signing_cert="$signing_root/packaging/macos/breathbar-codesign.cer"
signing_conf="$signing_root/src-tauri/tauri.conf.json"
signing_cn="Breathbar Self-Signed Code Signing"
signing_runbook="docs/process/code-signing.md"

# Variables that must never be set when we build (SPEC-0024 §3.1-2): the
# APPLE_CERTIFICATE path only resolves Apple-named identities, and the
# notarization variables would make tauri try to notarize.
signing_forbidden_vars=(
  APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_ID APPLE_PASSWORD
  APPLE_TEAM_ID APPLE_API_KEY APPLE_API_ISSUER APPLE_API_KEY_PATH
)

die() { echo "error: $*" >&2; exit 1; }
info() { echo "==> $*"; }

signing_unset_apple_vars() {
  local v
  for v in "${signing_forbidden_vars[@]}"; do unset "$v"; done
}

# identity_sha1 <der>: SHA-1 of the DER certificate, lowercase hex. This is the
# hash `security find-identity` shows and the H"…" of the requirement.
identity_sha1() {
  shasum -a 1 "$1" | awk '{print tolower($1)}'
}

# cert_cn <der>: the certificate's common name.
cert_cn() {
  /usr/bin/openssl x509 -inform der -in "$1" -noout -subject -nameopt RFC2253 \
    | sed -n 's/^subject= *//p' | tr ',' '\n' | sed -n 's/^CN=//p' | head -1
}

# bundle_id [tauri.conf.json]: the app identifier from the Tauri config.
bundle_id() {
  plutil -extract identifier raw -o - "${1:-$signing_conf}"
}

# expected_dr <bundle id> <sha1>: the designated requirement codesign writes
# for a one-certificate self-signed chain (SPEC-0024 §3.1-5).
expected_dr() {
  printf 'identifier "%s" and certificate root = H"%s"' "$1" "$2"
}

# run_with_watchdog <seconds> <cmd…>: runs cmd in the background and kills it
# after <seconds>. Returns cmd's status, or 124 if the watchdog fired. macOS has
# no `timeout`, so this is a background process plus `kill`.
run_with_watchdog() {
  local secs="$1"; shift
  "$@" &
  local pid=$! deadline=$((SECONDS + secs)) status
  while kill -0 "$pid" 2>/dev/null; do
    if (( SECONDS >= deadline )); then
      kill "$pid" 2>/dev/null || true
      sleep 0.2
      kill -9 "$pid" 2>/dev/null || true
      wait "$pid" 2>/dev/null || true
      return 124
    fi
    sleep 0.1
  done
  status=0
  wait "$pid" || status=$?
  return "$status"
}

# signing_probe <sha1> [seconds]: signs a copy of /usr/bin/true with the
# identity before any build (SPEC-0024 §3.5-2a). An access prompt blocks
# codesign instead of failing it, so a watchdog stops it. Exit status:
# 0 ok, 124 prompt pending, 2 keychain locked, 1 other failure.
signing_probe() {
  local sha1="$1" secs="${2:-60}" dir status=0 msg=""
  dir="$(mktemp -d)"
  cp /usr/bin/true "$dir/probe"
  run_with_watchdog "$secs" codesign --force -s "$sha1" "$dir/probe" \
    >"$dir/out" 2>&1 || status=$?
  if (( status == 124 )); then
    msg="keychain prompt pending: the owner must answer Always Allow ($signing_runbook)"
  elif (( status != 0 )); then
    if grep -q errSecInternalComponent "$dir/out"; then
      msg="the login keychain is locked (SSH session or locked screen): unlock it and run again ($signing_runbook)"
      status=2
    else
      cat "$dir/out" >&2
      msg="codesign probe failed (status $status)"
      status=1
    fi
  fi
  rm -rf "$dir"
  [[ -z "$msg" ]] || echo "$msg" >&2
  return "$status"
}
