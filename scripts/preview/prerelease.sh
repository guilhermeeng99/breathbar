#!/usr/bin/env bash
# SPEC-0035 §3.7: puts a preview for Windows and Linux on GitHub as a PRE-RELEASE, and
# keeps it away from the Macs, which read "latest". Only the owner runs it, by hand, in
# a terminal, with the admin account; agents never do. The rules are in lib.sh.
#
#   scripts/preview/prerelease.sh draft <run-id>        the files of a run, as a draft
#   scripts/preview/prerelease.sh publish preview-<N>   shows that draft to everybody
#   scripts/preview/prerelease.sh check                 what a Mac reads now
#   scripts/preview/prerelease.sh delete preview-<N>    removes a preview and its tag
set -euo pipefail
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

usage() { die "usage: scripts/preview/prerelease.sh draft <run-id> | publish preview-<N> | check | delete preview-<N>"; }
[ $# -ge 1 ] || usage
command="$1"
target="${2:-}"
case "$command" in
  draft|publish|delete) [ $# = 2 ] || usage ;;
  check) [ $# = 1 ] || usage ;;
  *) usage ;;
esac

repo="$(sed -n 's|^repository = "https://github.com/\([^"]*\)"$|\1|p' "$preview_root/src-tauri/Cargo.toml")"
[[ "$repo" =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]] || die "no repository in Cargo.toml"
export GH_REPO="$repo"
work="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-preview.XXXXXX")"
trap 'rm -rf "$work"' EXIT

# The admin account can be on a computer where agents work, so a person must be there.
# No variable skips this.
need_terminal() {
  [ -t 0 ] && [ -t 1 ] || die "'$command' needs a terminal: only the owner runs it, by hand"
}

need_typed_tag() {
  local typed
  read -r -p "This $1. Type $target to go on: " typed
  [ "$typed" = "$target" ] || die "'$typed' is not $target; nothing was changed"
}

# The release JSON of a tag, also of a draft; "" when there is none.
release_json() {
  local out
  if out="$(gh release view "$1" --json tagName,isDraft,isPrerelease,assets 2>&1)"; then
    printf '%s' "$out"
  elif [[ "$out" != *"release not found"* ]]; then
    die "gh release view $1: $out"
  fi
}

# "yes" when the git tag exists. The API gives every tag that starts with these letters.
tag_exists() {
  local refs
  refs="$(gh api "repos/$repo/git/matching-refs/tags/$1" --jq '.[].ref')" || die "could not read the tags"
  if grep -qxF "refs/tags/$1" <<<"$refs"; then echo yes; else echo no; fi
}

# What a Mac reads: the same two addresses, without an account.
check_macs() {
  local url tag
  url="$(curl -fsSL --proto '=https' --proto-redir '=https' --max-time 60 -o /dev/null -w '%{url_effective}' \
    "https://github.com/$repo/releases/latest")" || die "could not reach GitHub Releases; run 'scripts/preview/prerelease.sh check' later"
  tag="${url#"https://github.com/$repo/releases/tag/"}"
  [ "$tag" != "$url" ] || tag=""
  rm -f "$work/latest.json"
  curl -fsSL --proto '=https' --proto-redir '=https' --max-time 60 -o "$work/latest.json" \
    "https://github.com/$repo/releases/latest/download/latest.json" || true
  check_latest "$tag" "$work/latest.json"
  info "ok: Macs read $tag"
}

# An error does not say that nothing happened.
unsure() {
  die "GitHub gave an error. Look at $target there, and run 'scripts/preview/prerelease.sh check'"
}

# gh keeps the draft when an upload fails, with the files that came through.
incomplete() {
  die "the draft $1 is not complete. If GitHub shows it, delete it, then make it again:
  scripts/preview/prerelease.sh delete $1"
}

draft() {
  local run tag exists version sha release
  [[ "$target" =~ ^[0-9]+$ ]] || usage
  run="$(gh api "repos/$repo/actions/runs/$target")" || die "could not read run $target"
  check_run "$run"
  tag="preview-$(jq -r .run_number <<<"$run")"
  sha="$(jq -r .head_sha <<<"$run")"
  check_tag "$tag"
  release="$(release_json "$tag")"
  [ -z "$release" ] || die "the release $tag exists; a preview is never edited"
  exists="$(tag_exists "$tag")"
  [ "$exists" = no ] || die "the tag $tag exists; a preview is never edited"
  gh run download "$target" --name breathbar-preview --dir "$work/files"
  version="$(check_folder "$work/files" "$run")"
  {
    cat "$preview_root/packaging/preview-notes.md"
    printf '\nVersion %s, built from commit %s.\n' "$version" "$sha"
  } >"$work/notes.md"
  gh release create "$tag" --draft --prerelease --latest=false --target "$sha" \
    --title "Breathbar $version for Windows and Linux" --notes-file "$work/notes.md" "$work/files"/* \
    || incomplete "$tag"
  release="$(release_json "$tag")"
  (check_draft "$tag" "$release") || incomplete "$tag"
  info "$tag is a draft: nobody else sees it. Read it on GitHub, then:"
  echo "    scripts/preview/prerelease.sh publish $tag"
}

publish() {
  local release
  check_tag "$target"
  check_macs
  release="$(release_json "$target")"
  check_draft "$target" "$release"
  need_typed_tag "shows $target to everybody"
  gh release edit "$target" --draft=false --prerelease --latest=false || unsure
  check_macs
  info "published: https://github.com/$repo/releases/tag/$target"
}

delete() {
  local release exists options=(--yes)
  check_tag "$target"
  check_macs
  release="$(release_json "$target")"
  check_deletable "$target" "$release"
  need_typed_tag "deletes $target and its files for good"
  # A draft that was never published has no tag yet.
  exists="$(tag_exists "$target")"
  if [ "$exists" = yes ]; then options+=(--cleanup-tag); fi
  gh release delete "$target" "${options[@]}" || unsure
  check_macs
  info "$target is deleted"
}

if [ "$command" = check ]; then
  check_macs
else
  need_terminal
  "$command"
fi
