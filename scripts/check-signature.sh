#!/usr/bin/env bash
# SPEC-0024 §3.7 (NFR-9): verifies an app bundle against the committed
# self-signed certificate. One PASS/FAIL line per check; exits non-zero on any
# FAIL. Used locally (sign-local.sh), by signing-check.yml and by SPEC-0021.
# Usage: scripts/check-signature.sh <app> [--bundle-id <id>] [--cert <der>]
#        (defaults: the identifier in src-tauri/tauri.conf.json, the committed .cer)
set -euo pipefail
# shellcheck source=lib/signing.sh
source "$(dirname "$0")/lib/signing.sh"

usage() { echo "usage: scripts/check-signature.sh <app> [--bundle-id <id>] [--cert <der>]" >&2; exit 2; }

app="" id="" cert="$signing_cert"
while (( $# > 0 )); do
  case "$1" in
    --bundle-id) [[ $# -ge 2 ]] || usage; id="$2"; shift 2 ;;
    --cert) [[ $# -ge 2 ]] || usage; cert="$2"; shift 2 ;;
    -h|--help) usage ;;
    -*) usage ;;
    *) [[ -z "$app" ]] || usage; app="$1"; shift ;;
  esac
done
[[ -n "$app" ]] || usage
[[ -d "$app" ]] || die "no app bundle at $app"
[[ -f "$cert" ]] || die "no certificate at $cert (run scripts/create-signing-identity.sh first, see $signing_runbook)"
[[ -n "$id" ]] || id="$(bundle_id)"

sha1="$(identity_sha1 "$cert")"
cn="$(cert_cn "$cert")"
dr="$(expected_dr "$id" "$sha1")"
failures=0
pass() { echo "PASS  $*"; }
fail() { echo "FAIL  $*"; failures=$((failures + 1)); }
note() { echo "INFO  $*"; }

# 1. Signature valid on disk, strict, nested code included.
if out="$(codesign --verify --strict --deep --verbose=2 "$app" 2>&1)"; then
  pass "codesign --verify --strict --deep"
else
  fail "codesign --verify --strict --deep: $(echo "$out" | tail -1)"
fi

# 2. Designated requirement, byte for byte, and as a tested requirement.
actual_dr="$(codesign -d -r- "$app" 2>&1 | sed -n 's/^.*designated => //p' | head -1)"
if [[ "$actual_dr" == "$dr" ]]; then
  pass "designated requirement: $actual_dr"
else
  fail "designated requirement: got '${actual_dr:-none}', expected '$dr'"
fi
if codesign --verify -R="$dr" "$app" >/dev/null 2>&1; then
  pass "codesign --verify -R=<expected requirement>"
else
  fail "codesign --verify -R=<expected requirement>"
fi

# 3. Hardened runtime, our certificate as the only authority, no team, not ad-hoc.
details="$(codesign -dvvv "$app" 2>&1 || true)"
flags="$(echo "$details" | sed -n 's/^CodeDirectory .*flags=\([^ ]*\).*/\1/p' | head -1)"
if [[ "$flags" == *runtime* ]]; then pass "hardened runtime: flags=$flags"; else fail "hardened runtime: flags=${flags:-none}"; fi
if [[ "$flags" == *adhoc* ]]; then fail "ad-hoc signature"; else pass "not ad-hoc"; fi
authorities="$(echo "$details" | sed -n 's/^Authority=//p')"
if [[ "$authorities" == "$cn" ]]; then
  pass "authority: $cn (only)"
else
  fail "authority: got '$(echo "$authorities" | paste -sd '|' -)', expected only '$cn'"
fi
team="$(echo "$details" | sed -n 's/^TeamIdentifier=//p' | head -1)"
if [[ "$team" == "not set" ]]; then pass "TeamIdentifier=not set"; else fail "TeamIdentifier=${team:-missing}"; fi

# 4. No entitlements (SPEC-0024 §3.6 says which spec may change this).
ents="$(codesign -d --entitlements - --xml "$app" 2>/dev/null || true)"
if echo "$ents" | grep -q '<key>'; then fail "entitlements present"; else pass "no entitlements"; fi

# 5. Information only, never a failure.
cdhash="$(echo "$details" | sed -n 's/^CDHash=//p' | head -1)"
note "CDHash=${cdhash:-unknown}"
note "spctl --assess: $(spctl --assess --type execute "$app" 2>&1 | tail -1 || true) (expected: rejected, not notarized)"

if (( failures > 0 )); then
  echo "$failures check(s) failed for $app"
  exit 1
fi
echo "all checks passed for $app"
