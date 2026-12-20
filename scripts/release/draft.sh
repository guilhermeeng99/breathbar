#!/usr/bin/env bash
# SPEC-0021 §3.8: puts the assembled assets on a DRAFT GitHub Release. Runs only
# in release.yml's `release` job (tag push, GH_TOKEN = github.token). Never
# publishes; never touches a published release.
# Usage: scripts/release/draft.sh --version V --dir DIR
set -euo pipefail
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

version="" dir=""
while (( $# > 0 )); do
  case "$1" in
    --version) [[ $# -ge 2 ]] || die "--version needs a value"; version="$2"; shift 2 ;;
    --dir) [[ $# -ge 2 ]] || die "--dir needs a value"; dir="$2"; shift 2 ;;
    *) die "usage: scripts/release/draft.sh --version V --dir DIR" ;;
  esac
done
[[ "$version" =~ $release_version_re && -d "$dir" ]] || die "usage: scripts/release/draft.sh --version V --dir DIR"
[[ "${GITHUB_ACTIONS:-}" == true && "${GITHUB_REF:-}" == "refs/tags/v$version" ]] \
  || die "runs only in release.yml on the tag v$version (GITHUB_REF='${GITHUB_REF:-}')"
tag="v$version"
assets=(
  "$dir/$(asset_name "$version" dmg)" "$dir/$(asset_name "$version" zip)"
  "$dir/$(asset_name "$version" app.tar.gz)" "$dir/$(asset_name "$version" app.tar.gz.sig)"
  "$dir/latest.json" "$dir/SHA256SUMS.txt"
)
for f in "${assets[@]}" "$dir/release-notes.md"; do [[ -f "$f" ]] || die "missing $f"; done

# Existing release for the tag? gh finds drafts too. "release not found" is the
# only error that means "none"; anything else fails the job.
state=""
if out="$(gh release view "$tag" --json isDraft --jq .isDraft 2>&1)"; then
  state="$out"
elif [[ "$out" == *"release not found"* ]]; then
  state=none
else
  die "gh release view $tag: $out"
fi

case "$state" in
  none)
    args=(release create "$tag" --draft --verify-tag --title "$release_product $version" --notes-file "$dir/release-notes.md")
    [[ "$version" != *-rc.* ]] || args+=(--prerelease)
    gh "${args[@]}" "${assets[@]}"
    info "draft release $tag created with ${#assets[@]} assets; nothing is published"
    ;;
  true)
    gh release upload "$tag" --clobber "${assets[@]}"
    gh release edit "$tag" --notes-file "$dir/release-notes.md"
    info "existing draft $tag updated (re-run); nothing is published"
    ;;
  false)
    die "release $tag is already published: published assets are never replaced (ship a new patch version)"
    ;;
  *) die "unexpected isDraft '$state' for $tag" ;;
esac
gh release view "$tag" --json isDraft,assets --jq '"isDraft=\(.isDraft) assets=\([.assets[].name] | join(","))"'
