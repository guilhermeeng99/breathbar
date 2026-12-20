#!/usr/bin/env bash
# SPEC-0023 §3.5 (AC-4, AC-7, AC-9): static guards for scripts/install.sh.
# Runs on Linux (CI Frontend) and macOS. --release (SPEC-0021 `verify` job)
# also fails while the certificate is not configured (CERT_SHA1=UNSET).
set -euo pipefail
cd "$(dirname "$0")/.."
release=0
case "${1:-}" in
  "") ;;
  --release) release=1 ;;
  *) echo "usage: scripts/check-install-script.sh [--release]" >&2; exit 2 ;;
esac
script=scripts/install.sh cert=packaging/macos/breathbar-codesign.cer
failures=0
pass() { echo "PASS  $*"; }
fail() { echo "FAIL  $*"; failures=$((failures + 1)); }
# Strips HTML comments (README text hidden until it applies).
visible() { perl -0777 -pe 's/<!--.*?-->//gs' "$1"; }

if bash -n "$script"; then pass "bash -n"; else fail "bash -n"; fi
lines="$(wc -l <"$script" | tr -d ' ')"
if [ "$lines" -lt 200 ]; then pass "$lines lines (< 200)"; else fail "$lines lines (must be < 200)"; fi
last="$(tail -n 1 "$script")"
if [ "$last" = '[ "${BREATHBAR_INSTALL_NO_MAIN:-}" = 1 ] || main "$@"' ]; then
  pass "last line calls main (a truncated download runs nothing)"
else
  fail "last line must be the main guard, got: $last"
fi
# Only function definitions, assignments, comments and the guard at top level.
top="$(awk '/^[a-z_]+\(\) \{/ {f=1} f && /^\}/ {f=0; next} !f' "$script" \
  | grep -vE '^(#|$|[A-Za-z_][A-Za-z0-9_]*=([^$`]|\$[^(])*$|set -euo pipefail$|umask 022$|\[ "\$\{BREATHBAR_INSTALL_NO_MAIN)' || true)"
if [ -z "$top" ]; then pass "everything runs inside main()"; else fail "top-level commands outside main(): $top"; fi

# AC-7 and §3.5: commands the installer must never use.
bad="$(grep -nwE 'sudo|eval|kill|pkill|killall|osascript' "$script" || true)"
if [ -z "$bad" ]; then pass "no sudo, eval, kill, pkill, killall, osascript"; else fail "forbidden word: $bad"; fi
bad="$(grep -nE 'rm -rf /|\| *(ba)?sh\b' "$script" || true)"
if [ -z "$bad" ]; then pass "no 'rm -rf /' and no '| sh'"; else fail "forbidden pattern: $bad"; fi
if grep -q 'pgrep -x -U' "$script"; then pass "running check limited to the current user"; else fail "pgrep -x -U missing"; fi
bad="$(grep -nE 'mapfile|readarray|declare -A|\$\{[A-Za-z_]+(,,|\^\^)' "$script" || true)"
if [ -z "$bad" ]; then pass "no bash 4 features"; else fail "bash 4 feature: $bad"; fi

# Constants match the app.
conf_id="$(sed -n 's/^ *"identifier": *"\([^"]*\)".*/\1/p' src-tauri/tauri.conf.json | head -1)"
script_id="$(sed -n 's/^BUNDLE_ID=//p' "$script")"
if [ "$script_id" = "$conf_id" ]; then pass "BUNDLE_ID=$script_id"; else fail "BUNDLE_ID '$script_id' != tauri.conf.json '$conf_id'"; fi

# AC-9: CERT_SHA1 equals the committed certificate, and both READMEs print it.
sha1="$(sed -n 's/^CERT_SHA1=//p' "$script")"
if [ -f "$cert" ]; then
  want="$(shasum -a 1 "$cert" | awk '{print tolower($1)}')"
  if [ "$sha1" = "$want" ]; then pass "CERT_SHA1 = shasum -a 1 $cert"; else fail "CERT_SHA1 '$sha1' != $want ($cert)"; fi
  for readme in README.md README.pt-BR.md; do
    if visible "$readme" | grep -q "certificate root = H\"$want\""; then
      pass "$readme prints the certificate SHA-1"
    else
      fail "$readme must print certificate root = H\"$want\""
    fi
  done
else
  if [ "$sha1" = UNSET ]; then pass "CERT_SHA1=UNSET (no $cert yet)"; else fail "CERT_SHA1 must be UNSET while $cert does not exist"; fi
  for readme in README.md README.pt-BR.md; do
    if visible "$readme" | grep -qE 'certificate root = H"[0-9a-f]{40}"'; then
      fail "$readme shows a certificate SHA-1 but $cert does not exist"
    else
      pass "$readme hides the certificate SHA-1"
    fi
  done
  if [ "$release" = 1 ]; then fail "--release: the installer is not configured (CERT_SHA1=UNSET)"; fi
fi

if [ "$failures" -gt 0 ]; then echo "$failures check(s) failed"; exit 1; fi
echo "all install-script checks passed"
