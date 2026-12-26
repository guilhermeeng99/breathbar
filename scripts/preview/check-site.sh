#!/usr/bin/env bash
# SPEC-0036 §3.3: the website offers the preview that site/preview.json names. Its page and
# its three files must be public before the website points at them, so site.yml runs this
# first. No account: it asks as a visitor does. Reads only the headers.
# Usage: scripts/preview/check-site.sh
set -euo pipefail
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

file="$preview_root/site/preview.json"
tag="$(json .tag "$file")"
version="$(json .version "$file")"
check_tag "$tag"
[[ "$version" =~ $preview_version_re && "$version" = *-"${tag/-/.}" ]] || die "$file: '$version' is not the version of $tag"
repo="$(sed -n 's|^repository = "\(https://github.com/[^"]*\)"$|\1|p' "$preview_root/src-tauri/Cargo.toml")"

# The status, not the exit code: curl 8.14 of macOS ends with 0 after a 404 when it may retry.
answers() {
  local status try
  for try in 1 2 3; do
    status="$(curl -sSIL --proto '=https' --proto-redir '=https' --max-time 30 -o /dev/null -w '%{http_code}' "$1")" || status=none
    [ "$status" != 200 ] || { info "ok: $1"; return; }
    [ "$status" != 404 ] || break
    sleep "$((try * ${CHECK_SITE_WAIT:-3}))"
  done
  die "$1 answers $status. Publish $tag first, or change $file"
}
answers "$repo/releases/tag/$tag"
while IFS= read -r name; do
  answers "$repo/releases/download/$tag/$name"
done < <(package_names "$version")
