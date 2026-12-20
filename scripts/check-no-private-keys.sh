#!/usr/bin/env bash
# SPEC-0024 §3.8: CI guard (Frontend job). Fails if a tracked file (as staged
# in the index) looks like a private key, a keychain or the signing backup:
#   1. by name: a key or keychain extension (any case), p12-password.txt, or a
#      path under a Breathbar-signing-* backup folder;
#   2. by bytes: a DER PKCS#12 header (SEQUENCE, then INTEGER 3), whatever the
#      name, binary files included;
#   3. by text: a PEM private-key armor line at the start of a line, or the
#      base64 form of a PKCS#12 file (what `base64 -i <p12>` prints).
# The only certificate allowed is packaging/macos/breathbar-codesign.cer, and it
# must parse as a DER X.509 certificate. The text patterns need a character
# class neither docs nor scripts write literally, so mentioning them is fine.
# Usage: scripts/check-no-private-keys.sh   (from anywhere inside the repo)
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
status=0
allowed_cer="packaging/macos/breathbar-codesign.cer"

report() { # report <title> <newline-separated paths>
  [[ -n "$2" ]] || return 0
  echo "$1:"
  echo "$2" | sed 's/^/  /'
  status=1
}

files="$(git ls-files)"

report "Tracked files with a private-key, keychain or certificate-bundle extension" \
  "$(echo "$files" | grep -iE '\.(p12|pfx|pem|key|p8|keychain|keychain-db)$' || true)"
report "Tracked files from the signing backup (p12-password.txt, Breathbar-signing-*/)" \
  "$(echo "$files" | grep -E '(^|/)p12-password\.txt$|(^|/)Breathbar-signing-[^/]*/' || true)"
report "Tracked .cer/.crt/.der files other than $allowed_cer" \
  "$(echo "$files" | grep -iE '\.(cer|crt|der)$' | grep -vxF "$allowed_cer" || true)"

# DER PKCS#12 (PFX): 30 <length: 80 | 81 xx | 82 xx xx | 83 xx xx xx> 02 01 03.
# Read from the index blobs, so a renamed p12 with any extension is caught.
p12_der=""
while IFS=$'\t' read -r meta path; do
  blob="$(echo "$meta" | awk '{print $2}')"
  head_hex="$(set +o pipefail; git cat-file blob "$blob" | head -c 8 | od -An -tx1 | tr -d ' \n')"
  if [[ "$head_hex" =~ ^30(80|81..|82....|83......)020103 ]]; then
    p12_der+="$path"$'\n'
  fi
done < <(git ls-files -s)
report "Tracked files that are DER PKCS#12 (p12) files" "${p12_der%$'\n'}"

if [[ -n "$(echo "$files" | grep -xF "$allowed_cer" || true)" ]]; then
  if ! git cat-file blob ":$allowed_cer" | /usr/bin/openssl x509 -inform der -noout 2>/dev/null; then
    report "The committed certificate is not a DER X.509 certificate" "$allowed_cer"
  fi
fi

armor='^-----BEGIN ([A-Z0-9]+ )*PRIVATE KEY-----'
report "Tracked files with a PEM private-key armor line" "$(git grep -I -l -E "$armor" || true)"

# base64 of 30 82 LL LL 02 01 03 30: "MII" + 3 chars + "IBAz".
p12_b64='MII[A-Za-z0-9+/]{3}IBAz'
report "Tracked files with base64 PKCS#12 data" "$(git grep -I -l -E "$p12_b64" || true)"

if (( status == 0 )); then
  echo "No private keys or keychains are tracked."
else
  echo "Remove them from git (and rotate the key if it was ever pushed): docs/process/code-signing.md"
fi
exit "$status"
