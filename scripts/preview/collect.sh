#!/usr/bin/env bash
# SPEC-0035 §3.6: puts the three packages of one run together. Demands exactly the
# expected files, looks at their first bytes, and writes BUILD.txt and SHA256SUMS.txt.
# Usage: scripts/preview/collect.sh <folder with the packages>
set -euo pipefail
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

dir="${1:-}"
[ -d "$dir" ] || die "usage: scripts/preview/collect.sh <folder with the packages>"
version="$(preview_version "$preview_root/package.json" "${GITHUB_RUN_NUMBER:-}")"
commit="${GITHUB_SHA:?}"
run="${GITHUB_SERVER_URL:?}/${GITHUB_REPOSITORY:?}/actions/runs/${GITHUB_RUN_ID:?}"

want="$(package_names "$version" | LC_ALL=C sort)"
got="$(ls -A "$dir" | LC_ALL=C sort)"
[ "$got" = "$want" ] || die "expected exactly
$want
but got
${got:-nothing}"

# hex <file> <offset> <count>
hex() { od -An -v -tx1 -j "$2" -N "$3" "$1" | tr -d ' \n'; }
exe="$dir/Breathbar_${version}_x64-setup.exe"
image="$dir/Breathbar_${version}_amd64.AppImage"
deb="$dir/Breathbar_${version}_amd64.deb"
[ "$(hex "$exe" 0 2)" = 4d5a ] || die "the Windows installer is not a program (MZ)"
[ "$(hex "$image" 0 4)" = 7f454c46 ] || die "the AppImage is not a program (ELF)"
[ "$(hex "$image" 8 3)" = 414902 ] || die "the AppImage is not of type 2"
[ "$(hex "$deb" 0 7)" = 213c617263683e ] || die "the .deb is not a package (!<arch>)"

printf 'version: %s\ncommit: %s\nrun: %s\n' "$version" "$commit" "$run" >"$dir/BUILD.txt"
sums="$(cd "$dir" && sha256 BUILD.txt Breathbar_*)"
printf '%s\n' "$sums" >"$dir/SHA256SUMS.txt"
check_sums "$dir" "$version"
cat "$dir/BUILD.txt" "$dir/SHA256SUMS.txt"
