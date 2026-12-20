#!/usr/bin/env bash
# SPEC-0024 §3.8: CI guard (Frontend job). Fails if a tracked file looks like a
# private key or a keychain: by extension, or by a real PEM private-key armor
# line. The pattern is anchored at the start of the line and needs the five
# dashes on both sides, so docs and scripts that mention it do not match.
# Usage: scripts/check-no-private-keys.sh   (from anywhere inside the repo)
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
status=0

by_name="$(git ls-files | grep -E '\.(p12|pfx|pem|key|keychain|keychain-db)$' || true)"
if [[ -n "$by_name" ]]; then
  echo "Tracked files with a private-key or keychain extension:"
  echo "$by_name" | sed 's/^/  /'
  status=1
fi

armor='^-----BEGIN ([A-Z0-9]+ )*PRIVATE KEY-----'
by_content="$(git grep -I -l -E "$armor" || true)"
if [[ -n "$by_content" ]]; then
  echo "Tracked files with a PEM private-key armor line:"
  echo "$by_content" | sed 's/^/  /'
  status=1
fi

if (( status == 0 )); then
  echo "No private keys or keychains are tracked."
else
  echo "Remove them from git (and rotate the key if it was ever pushed): docs/process/code-signing.md"
fi
exit "$status"
