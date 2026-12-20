#!/usr/bin/env bash
# SPEC-0023 §3.7 (Q4): prints the Homebrew cask for a release, from
# packaging/homebrew/breathbar.rb.in and the release's SHA256SUMS.txt.
# Usage: scripts/render-cask.sh <X.Y.Z> <path to SHA256SUMS.txt>
# Only prints; pushing it to the tap repository is the owner's step (O-8).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
[ $# -eq 2 ] || { echo "usage: scripts/render-cask.sh <X.Y.Z> <SHA256SUMS.txt>" >&2; exit 2; }
version="$1" sums="$2"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "error: version must be X.Y.Z (a cask never points at an rc)" >&2; exit 1; }
[ -f "$sums" ] || { echo "error: no file $sums" >&2; exit 1; }
dmg="Breathbar_${version}_aarch64.dmg"
lines="$(awk -v f="$dmg" '$2 == f' "$sums")"
[ -n "$lines" ] && [ "$(printf '%s\n' "$lines" | wc -l | tr -d ' ')" = 1 ] \
  || { echo "error: $dmg is not listed exactly once in $sums" >&2; exit 1; }
sha="$(printf '%s\n' "$lines" | awk '{print tolower($1)}')"
[[ "$sha" =~ ^[0-9a-f]{64}$ ]] || { echo "error: bad SHA-256 for $dmg" >&2; exit 1; }
sed -e "s/@VERSION@/$version/" -e "s/@SHA256@/$sha/" "$root/packaging/homebrew/breathbar.rb.in"
