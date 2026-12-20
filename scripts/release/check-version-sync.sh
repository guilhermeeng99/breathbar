#!/usr/bin/env bash
# SPEC-0021 §3.3: the app version is the same in package.json, tauri.conf.json,
# Cargo.toml and Cargo.lock, has the form X.Y.Z or X.Y.Z-rc.N, and, with
# --tag, the tag is exactly v<version> and CHANGELOG.md has its section.
# Usage: scripts/release/check-version-sync.sh [--tag vX.Y.Z] [--root DIR]
# Runs in ci.yml (Frontend) and in release.yml (verify).
set -euo pipefail
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

tag="" root="$release_root"
while (( $# > 0 )); do
  case "$1" in
    --tag) [[ $# -ge 2 ]] || die "--tag needs a value"; tag="$2"; shift 2 ;;
    --root) [[ $# -ge 2 ]] || die "--root needs a value"; root="$2"; shift 2 ;;
    *) die "usage: scripts/release/check-version-sync.sh [--tag vX.Y.Z] [--root DIR]" ;;
  esac
done

pkg="$(jq -r '.version // ""' "$root/package.json")"
conf="$(jq -r '.version // ""' "$root/src-tauri/tauri.conf.json")"
toml="$(awk '/^\[/{sec=$0} sec=="[package]" && /^version *=/{gsub(/^version *= *"|"$/,""); print; exit}' "$root/src-tauri/Cargo.toml")"
lock="$(awk '$0=="[[package]]"{n=0} $0=="name = \"breathbar\""{n=1; next} n && /^version = /{gsub(/^version = "|"$/,""); print; exit}' "$root/src-tauri/Cargo.lock")"

failures=0
fail() { echo "FAIL  $*"; failures=$((failures + 1)); }
files=(package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock)
values=("$pkg" "$conf" "$toml" "$lock")
# The most common value is the reference, so the odd file out is the one named.
ref="" best=0
for v in "${values[@]}"; do
  n=0; for w in "${values[@]}"; do [[ "$w" != "$v" ]] || n=$((n + 1)); done
  (( n <= best )) || { best=$n; ref="$v"; }
done
for i in 0 1 2 3; do
  f="${files[$i]}" v="${values[$i]}"
  printf '      %-26s %s\n' "$f" "${v:-<missing>}"
  [[ "$v" =~ $release_version_re ]] || fail "$f: '$v' is not X.Y.Z or X.Y.Z-rc.N"
  [[ "$v" == "$ref" ]] || fail "$f: '$v' differs from the other files ('$ref')"
done

if [[ -n "$tag" ]]; then
  printf '      %-26s %s\n' tag "$tag"
  [[ "$tag" == "v$ref" ]] || fail "tag '$tag' is not 'v$ref'"
  grep -Eq "^## \[$(printf '%s' "$ref" | sed 's/[.]/\\./g')\] - [0-9]{4}-[0-9]{2}-[0-9]{2}\$" "$root/CHANGELOG.md" \
    || fail "CHANGELOG.md: no '## [$ref] - YYYY-MM-DD' section"
fi

if (( failures > 0 )); then
  echo "version sync: $failures problem(s)"
  exit 1
fi
echo "PASS  version sync: $ref${tag:+ (tag $tag)}"
