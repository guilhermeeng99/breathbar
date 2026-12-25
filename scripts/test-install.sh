#!/bin/bash
# SPEC-0023 §3.4 (AC-5, AC-6, AC-8, AC-18): tests scripts/install.sh against fake
# releases in a temp dir, served through file://. Never touches the network,
# /Applications or the login keychain; off GitHub Actions, not the keychain
# search list either (on Actions it is restored before the final check).
# A throwaway identity in a throwaway keychain file signs tiny bundles
# (SPEC-0024 --self-test technique). macOS, bash 3.2.
set -euo pipefail
umask 077
# shellcheck source=lib/signing.sh
source "$(dirname "$0")/lib/signing.sh"
[ "$(uname -s)" = Darwin ] || die "macOS only"
script="$signing_root/scripts/install.sh"
ossl=/usr/bin/openssl
id=io.github.guilhermeeng99.breathbar
kc_state() { security list-keychains -d user; security list-keychains; security default-keychain -d user; }
kc_before="$(kc_state)"
work="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-test-install.XXXXXX")"
kc="$work/test.keychain-db" bg_pid="" saved_list=""
# CI only: hosted runners' codesign finds no identity in a keychain off the
# search list, so there the test keychain is listed and the list restored after.
restore_list() {
  [ -n "$saved_list" ] && [ -f "$saved_list" ] || return 0
  local list=() line
  while IFS= read -r line; do [ -z "$line" ] || list+=("$line"); done <"$saved_list"
  security list-keychains -d user -s ${list[@]+"${list[@]}"}; rm -f "$saved_list"
}
cleanup() {
  restore_list
  [ -z "$bg_pid" ] || kill "$bg_pid" 2>/dev/null || true
  [ ! -e "$kc" ] || security delete-keychain "$kc" 2>/dev/null || true
  chmod -R u+w "$work" 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT
passed=0 failed=0
ok() { echo "PASS  $*"; passed=$((passed + 1)); }
bad() { echo "FAIL  $*"; failed=$((failed + 1)); }
check() { local name="$1"; shift; if "$@"; then ok "$name"; else bad "$name"; fi; }

# Throwaway identity, imported only into a keychain file that is never listed.
info "throwaway identity and keychain in $work"
cat >"$work/openssl.cnf" <<'EOF'
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = Breathbar test-install
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
EOF
"$ossl" req -x509 -newkey rsa:2048 -sha256 -days 2 -nodes -config "$work/openssl.cnf" \
  -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
"$ossl" x509 -in "$work/cert.pem" -outform der -out "$work/cert.cer"
"$ossl" rand -hex 16 >"$work/p12pw"
"$ossl" pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" -out "$work/id.p12" -passout "file:$work/p12pw"
kcpw="$("$ossl" rand -hex 16)"
security create-keychain -p "$kcpw" "$kc"
[ "$(kc_state)" = "$kc_before" ] || die "create-keychain changed the keychain search list"
security unlock-keychain -p "$kcpw" "$kc"
security import "$work/id.p12" -k "$kc" -f pkcs12 -P "$(cat "$work/p12pw")" -T /usr/bin/codesign >/dev/null
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$kcpw" "$kc" >/dev/null
sha1="$(identity_sha1 "$work/cert.cer")"
if [ "${GITHUB_ACTIONS:-}" = true ]; then
  saved_list="$work/saved-list"
  security list-keychains -d user | sed -e 's/^ *"//' -e 's/" *$//' >"$saved_list"
  kc_list=(); while IFS= read -r line; do [ -z "$line" ] || kc_list+=("$line"); done <"$saved_list"
  security list-keychains -d user -s "$kc" ${kc_list[@]+"${kc_list[@]}"}
fi

# make_release <name> <version> [adhoc|wrongid|quarantine]: a fake release folder
# <work>/<name>/download/v<version>/ with the zip and SHA256SUMS.txt.
clang -o "$work/breathbar" -x c - <<'EOF'
int main(void) { return 0; }
EOF
make_release() {
  local name="$1" v="$2" kind="${3:-}" bid="$id" app dl
  [ "$kind" != wrongid ] || bid="$id.other"
  app="$work/build-$name/Breathbar.app"; dl="$work/$name/download/v$v"
  mkdir -p "$app/Contents/MacOS" "$dl"
  cp "$work/breathbar" "$app/Contents/MacOS/breathbar"
  plutil -create xml1 "$app/Contents/Info.plist"
  plutil -insert CFBundleExecutable -string breathbar "$app/Contents/Info.plist"
  plutil -insert CFBundleIdentifier -string "$bid" "$app/Contents/Info.plist"
  plutil -insert CFBundleShortVersionString -string "$v" "$app/Contents/Info.plist"
  plutil -insert CFBundlePackageType -string APPL "$app/Contents/Info.plist"
  if [ "$kind" = adhoc ]; then
    codesign --force -s - "$app" 2>/dev/null
  else
    run_with_watchdog 60 codesign --force --keychain "$kc" -s "$sha1" --options runtime "$app" 2>"$work/codesign.err" \
      || { cat "$work/codesign.err" >&2; security find-identity -p codesigning "$kc" >&2 || true
           die "codesign failed or blocked on a prompt"; }
  fi
  [ "$kind" != quarantine ] || xattr -w com.apple.quarantine "0083;00000000;Safari;" "$app"
  ditto -c -k --sequesterRsrc --keepParent "$app" "$dl/Breathbar_${v}_aarch64.zip"
  (cd "$dl" && shasum -a 256 "Breathbar_${v}_aarch64.zip" >SHA256SUMS.txt \
    && printf '%064d  Breathbar_%s_aarch64.dmg\n' 0 "$v" >>SHA256SUMS.txt)
}
info "fake releases"
make_release good 1.0.0
make_release older 0.9.0
make_release rc 1.0.0-rc.1
make_release adhoc 1.0.0 adhoc
make_release wrongid 1.0.0 wrongid
make_release quarantine 1.0.0 quarantine
make_release corrupt 1.0.0
printf 'x' | dd of="$work/corrupt/download/v1.0.0/Breathbar_1.0.0_aarch64.zip" bs=1 seek=100 conv=notrunc 2>/dev/null
make_release noline 1.0.0
sed -i '' '/_aarch64.zip$/d' "$work/noline/download/v1.0.0/SHA256SUMS.txt"

pname="bbt$$"   # unique process name: a real Breathbar running does not matter
out="" st=0
# run <release> <dir> [args…]: install.sh with the test hooks; sets $out and $st.
run() {
  local rel="$1" dir="$2"; shift 2; st=0
  out="$(BREATHBAR_RELEASES_URL="file://$work/$rel" BREATHBAR_CERT_SHA1="$sha1" \
    BREATHBAR_PROCESS_NAME="$pname" /bin/bash "$script" --dir "$dir" --no-open "$@" 2>&1)" || st=$?
}
has() { case "$out" in *"$1"*) return 0 ;; *) return 1 ;; esac; }
version_in() { plutil -extract CFBundleShortVersionString raw -o - "$1/Breathbar.app/Contents/Info.plist" 2>/dev/null; }
# snapshot <dir>: names, modification and change times of everything in it (AC-6).
snapshot() { find "$1" -exec stat -f '%N %m %c %p' {} + | sort; }
leftovers() { [ ! -e "$1/.Breathbar.app.installing" ] && [ ! -e "$1/.Breathbar.app.old" ]; }
unchanged_after() { # <release> <dir> <message> [args…]
  local rel="$1" dir="$2" msg="$3" before; shift 3
  before="$(snapshot "$dir")"; run "$rel" "$dir" "$@"
  [ "$st" -ne 0 ] && has "$msg" && [ "$(snapshot "$dir")" = "$before" ]
}
newdir() { mkdir -p "$work/dirs/$1"; echo "$work/dirs/$1"; }

info "cases"
d="$(newdir good)"; run good "$d" --version 1.0.0
check "good install" eval '[ "$st" = 0 ] && has "checksum OK" && has "is installed" && [ "$(version_in "$d")" = 1.0.0 ] && leftovers "$d"'
check "installed bundle verifies" codesign --verify --strict --deep "$d/Breathbar.app"
run good "$d" --version 1.0.0
check "same version again: exit 0, already installed" eval '[ "$st" = 0 ] && has "already installed"'
run good "$d" --version 1.0.0 --reinstall
check "--reinstall installs again" eval '[ "$st" = 0 ] && has "is installed" && leftovers "$d"'

d="$(newdir corrupt)"; run older "$d" --version 0.9.0
check "checksum failure leaves --dir unchanged" unchanged_after corrupt "$d" "checksum mismatch" --version 1.0.0
check "missing zip line fails, --dir unchanged" unchanged_after noline "$d" "checksum mismatch" --version 1.0.0
check "ad-hoc signature refused, --dir unchanged" unchanged_after adhoc "$d" "not signed by the Breathbar project certificate" --version 1.0.0
check "wrong bundle id refused, --dir unchanged" unchanged_after wrongid "$d" "not signed by the Breathbar project certificate" --version 1.0.0
check "missing release fails" unchanged_after good "$d" "could not download" --version 2.0.0

# The latest-release lookup with a stub curl: like the real one with --retry on
# macOS 27, it exits 0 whatever the HTTP status is.
latest() { # <http code> <final url>
  BREATHBAR_INSTALL_NO_MAIN=1 /bin/bash -c '
    source "$1"; code="$2" url="$3"
    curl() { printf "%s %s" "$code" "$url"; }
    main --dir "$4" --no-open' _ "$script" "$1" "$2" "$d" 2>&1 || true
}
rel=https://github.com/o/r/releases
out="$(latest 404 "$rel/latest")"
check "latest lookup: an HTTP error is not 'no release'" has "could not reach GitHub Releases"
out="$(latest 200 "$rel")"
check "latest lookup: no release published yet" has "no release published yet"

# A sleeper under the case's own name (a copy of /bin/sleep is killed at launch).
printf '#include <unistd.h>\nint main(void) { sleep(60); return 0; }\n' | clang -o "$work/$pname" -x c -
"$work/$pname" & bg_pid=$!
sleep 0.3
d="$(newdir running)"
check "refused while this user's Breathbar runs" unchanged_after good "$d" "Breathbar is running" --version 1.0.0
kill "$bg_pid" 2>/dev/null || true; wait "$bg_pid" 2>/dev/null || true; bg_pid=""
run good "$d" --version 1.0.0
check "no such process: install passes" eval '[ "$st" = 0 ]'

d="$(newdir readonly)"; chmod 555 "$d"
check "read-only --dir refused, unchanged" unchanged_after good "$d" "cannot write to" --version 1.0.0
chmod 755 "$d"

d="$(newdir upgrade)"; run older "$d" --version 0.9.0
run good "$d" --version 1.0.0
check "upgrade over 0.9.0: 1.0.0 in place, nothing left over" eval '[ "$st" = 0 ] && [ "$(version_in "$d")" = 1.0.0 ] && leftovers "$d"'

d="$(newdir stale)"; mkdir -p "$d/.Breathbar.app.installing/junk"
run good "$d" --version 1.0.0
check "stale .installing removed, install succeeds" eval '[ "$st" = 0 ] && [ "$(version_in "$d")" = 1.0.0 ] && leftovers "$d"'

d="$(newdir interrupted)"; run older "$d" --version 0.9.0; mv "$d/Breathbar.app" "$d/.Breathbar.app.old"
run good "$d" --version 1.0.0
check "interrupted swap (.old only) recovered, then upgraded" eval '[ "$st" = 0 ] && [ "$(version_in "$d")" = 1.0.0 ] && leftovers "$d"'

d="$(newdir rollback)"; run older "$d" --version 0.9.0; st=0
out="$(BREATHBAR_INSTALL_NO_MAIN=1 BREATHBAR_RELEASES_URL="file://$work/good" BREATHBAR_CERT_SHA1="$sha1" \
  BREATHBAR_PROCESS_NAME="$pname" /bin/bash -c '
    source "$1"; shift
    mv() { case "$1" in *.installing) return 1 ;; esac; command mv "$@"; }
    main "$@"' _ "$script" --dir "$d" --no-open --version 1.0.0 2>&1)" || st=$?
check "failed final mv restores the old app" eval '[ "$st" != 0 ] && has "previous one was kept" && [ "$(version_in "$d")" = 0.9.0 ] && leftovers "$d"'

d="$(newdir quarantine)"; run quarantine "$d" --version 1.0.0
check "quarantined fixture: none left after install" eval '[ "$st" = 0 ] && ! xattr -lr "$d/Breathbar.app" | grep -q com.apple.quarantine'

d="$(newdir rc)"; run rc "$d" --version 1.0.0-rc.1
check "-rc.1 release installs with --version 1.0.0-rc.1" eval '[ "$st" = 0 ] && [ "$(version_in "$d")" = 1.0.0-rc.1 ]'

d="$(newdir noversion)"; run good "$d"
check "file:// without --version refused" eval '[ "$st" != 0 ] && has "--version is required"'

sed 's/^CERT_SHA1=.*/CERT_SHA1=UNSET/' "$script" >"$work/unset.sh"
d="$(newdir unset)"; st=0
out="$(BREATHBAR_RELEASES_URL="file://$work/good" /bin/bash "$work/unset.sh" --dir "$d" --no-open --version 1.0.0 2>&1)" || st=$?
check "CERT_SHA1=UNSET refused" eval '[ "$st" != 0 ] && has "not configured yet" && [ -z "$(ls -A "$d")" ]'

hooks="$(BREATHBAR_INSTALL_NO_MAIN=1 BREATHBAR_RELEASES_URL=https://example.invalid/releases \
  BREATHBAR_CERT_SHA1=0000 BREATHBAR_PROCESS_NAME=other /bin/bash -c '
    source "$1"; apply_test_hooks; echo "$RELEASES_URL|$CERT_SHA1|$PROCESS_NAME|$PROTO|$TEST_MODE"' _ "$script")"
expected_hooks="https://github.com/guilhermeeng99/breathbar/releases|$(sed -n 's/^CERT_SHA1=//p' "$script")|breathbar|=https|0"
check "hooks ignored with an https:// base URL" [ "$hooks" = "$expected_hooks" ]

d="$(newdir truncated)"; size="$(wc -c <"$script" | tr -d ' ')"; trunc_ok=1
for pct in 10 25 50 75 90 99; do
  head -c $((size * pct / 100)) "$script" | BREATHBAR_RELEASES_URL="file://$work/good" BREATHBAR_CERT_SHA1="$sha1" \
    BREATHBAR_PROCESS_NAME="$pname" /bin/bash -s -- --dir "$d" --no-open --version 1.0.0 >/dev/null 2>&1 || true
  [ -z "$(ls -A "$d")" ] || trunc_ok=0
done
check "truncated script (10..99%) piped to bash does nothing" [ "$trunc_ok" = 1 ]

parse="$(BREATHBAR_INSTALL_NO_MAIN=1 /bin/bash -c '
  source "$1"
  for u in https://github.com/o/r/releases/tag/v1.0.0 https://github.com/o/r/releases https://github.com/o/r/releases/tag/v1.0.0-rc.1; do
    printf "%s;" "$(tag_from_url "$u" || echo REJECT)"; done
  for v in 1.0.0 1.0.0-rc.1 1.0.0-rc1 v1.0.0 1.0; do
    if valid_version "$v"; then printf "ok;"; else printf "no;"; fi; done
  [[ "$(version_key 1.0.0)" > "$(version_key 1.0.0-rc.2)" && "$(version_key 1.10.0)" > "$(version_key 1.9.9)" ]] && printf order' _ "$script")"
check "tag, --version and order parsing" [ "$parse" = "1.0.0;REJECT;REJECT;ok;ok;no;no;no;order" ]

restore_list
[ "$(kc_state)" = "$kc_before" ] || bad "keychain search list or default keychain changed"
echo "$passed passed, $failed failed"
[ "$failed" = 0 ]
