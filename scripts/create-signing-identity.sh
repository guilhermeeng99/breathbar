#!/usr/bin/env bash
# SPEC-0024 §3.4 (NFR-9): creates Breathbar's self-signed code-signing identity.
# Usage: [--set-github-secrets] (owner, ONCE) | --preflight-only (checks, no change)
#        | --self-test (throwaway keychain file; never the login keychain, the
#        search list, the repo or GitHub)
# Runbook: docs/process/code-signing.md
set -euo pipefail
umask 077
# shellcheck source=lib/signing.sh
source "$(dirname "$0")/lib/signing.sh"
openssl_bin=/usr/bin/openssl
mode=owner set_secrets=0
for arg in "$@"; do
  case "$arg" in
    --set-github-secrets) set_secrets=1 ;;
    --preflight-only) mode=preflight ;;
    --self-test) mode=selftest ;;
    *) die "unknown argument '$arg' (usage: [--set-github-secrets] | --preflight-only | --self-test)" ;;
  esac
done
(( set_secrets == 0 )) || [[ "$mode" == owner ]] || die "--set-github-secrets only goes with owner mode"
[[ "$(uname -s)" == Darwin ]] || die "macOS only"

work="" selftest_kc="" imported=0 finished=0
cleanup() {
  local status=$?
  [[ -z "$selftest_kc" || ! -e "$selftest_kc" ]] || security delete-keychain "$selftest_kc" 2>/dev/null || true
  [[ -z "$work" ]] || rm -rf "$work"
  # Owner mode stopped after the import: the identity exists, so a rerun would
  # fail preflight. Say how to finish instead (runbook: "Interrupted create").
  if (( imported && ! finished )); then
    cat >&2 <<EOF

Stopped (status $status) AFTER the identity was imported. Do not create another one.
  - The identity is in your login keychain; the backup is in $outdir/.
  - packaging/macos/breathbar-codesign.cer is in place (copied right after the import).
  - Run scripts/sign-local.sh: its keychain probe shows any prompt (Always Allow)
    or a locked keychain; it must end with every check PASS.
  - Then the GitHub step, environment first:
$(gh_commands | sed 's/^/      /')
  - Then back up and delete $outdir/ (runbook: "Interrupted create", "Back up").
EOF
  fi
}
trap cleanup EXIT
# make_identity <dir> <cn>: key.pem, cert.pem, breathbar-codesign.{cer,p12},
# p12-password.txt in <dir> (SPEC-0024 §3.2). Passwords never go on argv here.
make_identity() {
  local dir="$1" cn="$2"
  cat >"$dir/openssl.cnf" <<EOF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $cn
O = Breathbar
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
subjectKeyIdentifier = hash
EOF
  "$openssl_bin" req -x509 -newkey rsa:3072 -sha256 -days 3650 -nodes \
    -config "$dir/openssl.cnf" -keyout "$dir/key.pem" -out "$dir/cert.pem" 2>/dev/null
  "$openssl_bin" x509 -in "$dir/cert.pem" -outform der -out "$dir/breathbar-codesign.cer"
  "$openssl_bin" rand -base64 24 >"$dir/p12-password.txt"
  "$openssl_bin" pkcs12 -export -inkey "$dir/key.pem" -in "$dir/cert.pem" -name "$cn" \
    -out "$dir/breathbar-codesign.p12" -passout "file:$dir/p12-password.txt"
}

# tiny_bundle <app> <bundle id> <exit code>: a minimal signed-able app bundle.
tiny_bundle() {
  local app="$1" id="$2" code="$3"
  mkdir -p "$app/Contents/MacOS"
  printf 'int main(void) { return %s; }\n' "$code" >"$app.c"
  clang -o "$app/Contents/MacOS/selftest" "$app.c"
  plutil -create xml1 "$app/Contents/Info.plist"
  plutil -insert CFBundleExecutable -string selftest "$app/Contents/Info.plist"
  plutil -insert CFBundleIdentifier -string "$id" "$app/Contents/Info.plist"
  plutil -insert CFBundlePackageType -string APPL "$app/Contents/Info.plist"
}

field() { codesign -dvvv "$2" 2>&1 | sed -n "s/^$1=//p" | head -1; }
designated() { codesign -d -r- "$1" 2>&1 | sed -n 's/^.*designated => //p' | head -1; }
# The keychain search lists and default keychain; the self-test must not change them.
kc_state() { security list-keychains -d user; security list-keychains; security default-keychain -d user; }

self_test() {
  local kc_before kcpw cn sha1 id a b dr
  kc_before="$(kc_state)"
  work="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-signing.XXXXXX")"
  selftest_kc="$work/selftest.keychain-db"
  kcpw="$("$openssl_bin" rand -hex 16)"
  cn="$signing_cn selftest-$("$openssl_bin" rand -hex 4)"
  id="io.github.guilhermeeng99.breathbar.selftest"
  info "self-test in $work (throwaway keychain, never on the search list)"
  make_identity "$work" "$cn"
  security create-keychain -p "$kcpw" "$selftest_kc"
  if [[ "$(kc_state)" != "$kc_before" ]]; then
    security delete-keychain "$selftest_kc" || true; selftest_kc=""
    die "create-keychain changed the search list on this macOS; removed the test keychain again. SPEC-0024 §3.1-8 no longer holds"
  fi
  security unlock-keychain -p "$kcpw" "$selftest_kc"
  security import "$work/breathbar-codesign.p12" -k "$selftest_kc" -f pkcs12 \
    -P "$(cat "$work/p12-password.txt")" -T /usr/bin/codesign >/dev/null
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$kcpw" "$selftest_kc" >/dev/null
  sha1="$(identity_sha1 "$work/breathbar-codesign.cer")"
  security find-identity -p codesigning "$selftest_kc" | grep -qi "$sha1" \
    || die "the test identity $sha1 is not listed by security find-identity"
  info "identity $sha1 ($cn) imported into the test keychain"
  a="$work/a/SelfTest.app"; b="$work/b/SelfTest.app"
  tiny_bundle "$a" "$id" 0; tiny_bundle "$b" "$id" 1
  for app in "$a" "$b"; do
    run_with_watchdog 60 codesign --force --keychain "$selftest_kc" -s "$sha1" --options runtime "$app" \
      || die "codesign failed or blocked on a prompt (status $?)"
    "$signing_root/scripts/check-signature.sh" "$app" --bundle-id "$id" --cert "$work/breathbar-codesign.cer"
  done
  dr="$(expected_dr "$id" "$sha1")"
  [[ "$(field CDHash "$a")" != "$(field CDHash "$b")" ]] || die "both bundles have the same CDHash"
  [[ "$(designated "$a")" == "$dr" && "$(designated "$b")" == "$dr" ]] || die "designated requirements differ from $dr"
  info "different CDHash ($(field CDHash "$a") vs $(field CDHash "$b")), same DR: $dr"
  security delete-keychain "$selftest_kc"; selftest_kc=""
  [[ "$(kc_state)" == "$kc_before" ]] || die "the keychain search list or default keychain changed"
  info "test keychain deleted; search list and default keychain unchanged"
  echo "SELF-TEST PASSED"
}

# Owner mode.
outdir="$HOME/Breathbar-signing-$(date +%Y%m%d)"
# The login keychain's path; fails (no fallback) if macOS cannot resolve it.
login_keychain() {
  local kc; kc="$(security login-keychain 2>/dev/null | sed -e 's/^ *"//' -e 's/" *$//')"
  [[ -n "$kc" && -f "$kc" ]] && echo "$kc"
}
preflight() {
  local ok=1 tool rc root_p home_p login_kc
  for tool in "$openssl_bin" security codesign clang; do
    command -v "$tool" >/dev/null || { echo "missing: $tool" >&2; ok=0; }
  done
  root_p="$(cd "$signing_root" && pwd -P)"
  if [[ "$(git -C "$signing_root" rev-parse --show-toplevel 2>/dev/null)" != "$signing_root" ]] \
     || [[ "$(bundle_id)" != "io.github.guilhermeeng99.breathbar" ]]; then
    echo "not run from the Breathbar repository" >&2; ok=0
  fi
  rc=0; login_kc="$(login_keychain)" || rc=1
  (( rc != 0 )) || security find-certificate -c "$signing_cn" "$login_kc" >/dev/null 2>&1 || rc=$?
  if (( rc == 0 )); then
    echo "a certificate named '$signing_cn' is already in the login keychain" >&2; ok=0
  elif (( rc != 44 )); then
    echo "could not find or search your login keychain (status $rc)" >&2; ok=0
  fi
  [[ ! -e "$signing_cert" ]] || { echo "packaging/macos/breathbar-codesign.cer already exists" >&2; ok=0; }
  home_p="$(cd "$HOME" && pwd -P)"
  case "$home_p/" in
    "$root_p/"*) echo "the output folder $outdir would be inside the repository" >&2; ok=0 ;;
  esac
  [[ ! -e "$outdir" ]] || { echo "$outdir already exists" >&2; ok=0; }
  if (( ok == 0 )); then
    echo "Preflight failed. If an identity was already made, see 'Interrupted create', 'Restore' and 'Rotate' in $signing_runbook." >&2
    return 1
  fi
  echo "Preflight passed."
}

print_plan() {
  local gh_plan="nothing is uploaded"
  (( set_secrets == 0 )) || gh_plan="creates the environment 'signing' (main only), then uploads its two secrets"
  cat <<EOF
This will:
  - create the key and certificate "$signing_cn" (RSA 3072, 10 years) in your login keychain;
  - write the backup files to $outdir/;
  - copy the public certificate to packaging/macos/breathbar-codesign.cer.
It trusts nothing (no trust settings change). GitHub: $gh_plan.
EOF
}

dry_run_guard() { [[ "${BREATHBAR_SIGNING_DRY_RUN:-}" != 1 ]] || die "BREATHBAR_SIGNING_DRY_RUN=1: refusing to create the identity"; }

env_api='repos/{owner}/{repo}/environments/signing'
gh_commands() {
  cat <<EOF
gh api -X PUT '$env_api' -F 'deployment_branch_policy[protected_branches]=false' -F 'deployment_branch_policy[custom_branch_policies]=true'
gh api -X POST '$env_api/deployment-branch-policies' -f name=main -f type=branch
base64 -i '$outdir/breathbar-codesign.p12' | gh secret set MACOS_CERTIFICATE_P12 --env signing
gh secret set MACOS_CERTIFICATE_PASSWORD --env signing < '$outdir/p12-password.txt'
EOF
}

# Environment and branch policy first, secrets last (SPEC-0024 §3.4-9, §3.8).
set_github_secrets() {
  if ! gh auth status >/dev/null 2>&1; then
    echo "gh is not logged in. Later, run these (environment first):"; gh_commands; return 0
  fi
  gh api -X PUT "$env_api" -F 'deployment_branch_policy[protected_branches]=false' \
    -F 'deployment_branch_policy[custom_branch_policies]=true' >/dev/null
  gh api "$env_api/deployment-branch-policies" --jq '.branch_policies[] | select(.type == "branch") | .name' \
    | grep -qx main || gh api -X POST "$env_api/deployment-branch-policies" -f name=main -f type=branch >/dev/null
  base64 -i "$outdir/breathbar-codesign.p12" | gh secret set MACOS_CERTIFICATE_P12 --env signing
  gh secret set MACOS_CERTIFICATE_PASSWORD --env signing <"$outdir/p12-password.txt"
  info "environment 'signing' (main only) and its two secrets are set"
}

owner_mode() {
  local ok=0 answer="" sha1 app login_kc
  preflight || ok=1
  print_plan
  if [[ "$mode" == preflight ]]; then
    echo "--preflight-only: stopping before any change."
    exit "$ok"
  fi
  (( ok == 0 )) || exit 1
  dry_run_guard
  read -r -p "Continue? [y/N] " answer || answer=""
  [[ "$answer" == y || "$answer" == Y || "$answer" == yes ]] || { echo "Nothing changed."; exit 1; }
  dry_run_guard

  work="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-signing.XXXXXX")"
  make_identity "$work" "$signing_cn"
  mkdir -m 700 "$outdir"
  cp "$work/breathbar-codesign.p12" "$work/p12-password.txt" "$work/breathbar-codesign.cer" "$outdir/"
  cat >"$outdir/README.txt" <<EOF
Breathbar code-signing identity, created $(date +%Y-%m-%d).
- breathbar-codesign.p12   private key + certificate (encrypted)
- p12-password.txt         the p12 password
- breathbar-codesign.cer   public certificate (also committed in the repo)
Make one password-manager entry "Breathbar code signing": attach the p12 and
put the password in it. Then DELETE THIS FOLDER. See docs/process/code-signing.md.
EOF
  login_kc="$(login_keychain)" || die "cannot find your login keychain"
  security import "$outdir/breathbar-codesign.p12" -k "$login_kc" -f pkcs12 \
    -P "$(cat "$outdir/p12-password.txt")" -T /usr/bin/codesign >/dev/null
  sha1="$(identity_sha1 "$outdir/breathbar-codesign.cer")"
  imported=1
  security find-identity -p codesigning | grep -qi "$sha1" \
    || die "the identity $sha1 is not listed by security find-identity after the import"
  # The public certificate goes into the repo right away, so a failure below
  # leaves a state that the runbook's "Interrupted create" finishes.
  rm -f "$work/key.pem"
  mkdir -p "$(dirname "$signing_cert")"
  cp "$outdir/breathbar-codesign.cer" "$signing_cert"
  chmod 644 "$signing_cert"

  info "smoke test (answer Always Allow if the keychain asks; 120 s watchdog)"
  app="$work/smoke/SelfTest.app"
  tiny_bundle "$app" "io.github.guilhermeeng99.breathbar.selftest" 0
  run_with_watchdog 120 codesign --force -s "$sha1" --options runtime "$app" \
    || die "smoke codesign failed or a keychain prompt went unanswered (status $?; 124 = watchdog)"
  "$signing_root/scripts/check-signature.sh" "$app" \
    --bundle-id io.github.guilhermeeng99.breathbar.selftest --cert "$outdir/breathbar-codesign.cer"

  if (( set_secrets )); then set_github_secrets; else echo "GitHub not touched. When ready, run (environment first):"; gh_commands; fi
  cat <<EOF

Done.
  SHA-1:   $sha1
  SHA-256: $(shasum -a 256 "$signing_cert" | awk '{print $1}')
  Expires: $("$openssl_bin" x509 -inform der -in "$signing_cert" -noout -enddate | sed 's/notAfter=//')
  Backup:  $outdir/
To do now:
  1. Store breathbar-codesign.p12 and p12-password.txt in your password manager.
  2. If not done above: create the 'signing' environment and upload the secrets.
  3. Delete $outdir/ after the backup.
Leave packaging/macos/breathbar-codesign.cer in place; it gets committed.
EOF
  finished=1
}

if [[ "$mode" == selftest ]]; then self_test; else owner_mode; fi
