#!/usr/bin/env bash
# SPEC-0021 §3.4: version bump and release tag (owner or agent, §3.2).
# Usage: scripts/release.sh X.Y.Z[-rc.N]         bump on a branch (agent or owner)
#        scripts/release.sh --tag X.Y.Z[-rc.N]   create and push tag vX.Y.Z (admin account)
# Bump rewrites package.json, tauri.conf.json, Cargo.toml, Cargo.lock and
# CHANGELOG.md; it never commits. --tag stops after the preflight when
# BREATHBAR_RELEASE_DRY_RUN=1 and never reads a missing or non-tty stdin as "y";
# without a terminal (an agent) it pushes only with BREATHBAR_RELEASE_CONFIRM=vX.Y.Z
# naming the same tag.
# Runbook: docs/process/releasing.md
set -euo pipefail
# shellcheck source=release/lib.sh
source "$(dirname "$0")/release/lib.sh"

usage() { die "usage: scripts/release.sh X.Y.Z[-rc.N] | --tag X.Y.Z[-rc.N]"; }
mode=bump
if [[ "${1:-}" == --tag ]]; then mode=tag; shift; fi
[[ $# -eq 1 ]] || usage
new="$1"
[[ "$new" =~ $release_version_re ]] || die "'$new' is not X.Y.Z or X.Y.Z-rc.N"
cd "$release_root"

# ver_key <v>: sortable key; X.Y.Z sorts after every X.Y.Z-rc.N.
ver_key() {
  local core="${1%%-rc.*}" rc=999999999
  [[ "$1" != *-rc.* ]] || rc="${1##*-rc.}"
  IFS=. read -r a b c <<<"$core"
  printf '%010d%010d%010d%010d' "$((10#$a))" "$((10#$b))" "$((10#$c))" "$((10#$rc))"
}
clean_tree() { [[ -z "$(git status --porcelain)" ]] || die "the working tree is not clean (commit or stash first)"; }

bump() {
  local cur branch today ccase base
  clean_tree
  cur="$(jq -r .version package.json)"
  "$release_root/scripts/release/check-version-sync.sh" >/dev/null || die "versions are out of sync before the bump (run scripts/release/check-version-sync.sh)"
  [[ "$(ver_key "$new")" > "$(ver_key "$cur")" ]] || die "$new is not greater than the current version $cur"
  today="$(date -u +%Y-%m-%d)"
  # Which CHANGELOG case (§3.4)?
  # An rc line left for another version (0.1.0-rc.1 → 1.0.0-rc.1, or → 1.0.0)
  # was never published, so its sections fold into the new one too.
  ccase=move base=""
  if [[ "$cur" == *-rc.* ]]; then
    base="${cur%%-rc.*}"
    if [[ "$new" == "$base"-rc.* ]]; then ccase=nochange; else ccase=fold; fi
  fi
  if [[ "$ccase" == move ]] && perl "$release_root/scripts/release/changelog.pl" CHANGELOG.md - - unreleased-empty; then
    die "CHANGELOG.md: '## [Unreleased]' is empty; add the release's entries first"
  fi
  # The new CHANGELOG is computed before anything changes (a fold may fail).
  newlog="$(mktemp "${TMPDIR:-/tmp}/breathbar-changelog.XXXXXX")"
  trap 'rm -f "$newlog"' EXIT
  cp CHANGELOG.md "$newlog"
  if [[ "$ccase" == nochange ]]; then
    perl "$release_root/scripts/release/changelog.pl" "$newlog" "$new" "$today" nochange "$cur" || die "CHANGELOG.md not changed"
  else
    perl "$release_root/scripts/release/changelog.pl" "$newlog" "$new" "$today" "$ccase" ${base:+"$base"} || die "CHANGELOG.md not changed"
  fi

  branch="$(git symbolic-ref --quiet --short HEAD || true)"
  [[ -n "$branch" ]] || die "detached HEAD: switch to a branch"
  if [[ "$branch" == main ]]; then
    git switch -c "release/v$new"
    branch="release/v$new"
  fi
  info "bump $cur → $new on $branch"
  # First top-level match only, so formatting is untouched.
  for f in package.json src-tauri/tauri.conf.json; do
    perl -pi -e 'if (!$d && s/^(  "version": ")[^"]+(",?)$/${1}'"$new"'${2}/) { $d = 1 }' "$f"
  done
  perl -pi -e '$s = $1 if /^\[([^\]]+)\]/; if (!$d && $s eq "package" && s/^(version = ")[^"]+(")$/${1}'"$new"'${2}/) { $d = 1 }' src-tauri/Cargo.toml
  (cd src-tauri && cargo update --workspace --offline --quiet)
  cat "$newlog" >CHANGELOG.md

  "$release_root/scripts/release/check-version-sync.sh"
  local numstat expected
  numstat="$(git diff --numstat | awk '{print $3 " " $1 " " $2}' | sort)"
  expected="$(printf '%s\n' CHANGELOG.md package.json src-tauri/Cargo.lock src-tauri/Cargo.toml src-tauri/tauri.conf.json)"
  [[ "$(echo "$numstat" | awk '{print $1}')" == "$expected" ]] \
    || die "the bump changed other files than the five expected:"$'\n'"$numstat"
  echo "$numstat" | grep -qx 'src-tauri/Cargo.lock 1 1' || die "Cargo.lock changed by more than one line: $(echo "$numstat" | grep Cargo.lock)"
  for f in package.json src-tauri/Cargo.toml src-tauri/tauri.conf.json; do
    echo "$numstat" | grep -qx "$f 1 1" || die "$f changed by more than one line"
  done
  echo
  info "CHANGELOG case: $ccase. Review with 'git diff', then:"
  cat <<EOF
  git add package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock CHANGELOG.md
  git commit -m "Release $new"
  git push -u origin $branch
  gh pr create --title "Release $new" --body "Version bump (scripts/release.sh $new)."
After the merge (admin account): scripts/release.sh --tag $new
EOF
}

dry_run_guard() {
  [[ "${BREATHBAR_RELEASE_DRY_RUN:-}" != 1 ]] || { echo "BREATHBAR_RELEASE_DRY_RUN=1: stopping after the preflight; no tag created, nothing pushed."; exit 0; }
}

tag() {
  local t="v$new" ok=1 branch answer=""
  branch="$(git symbolic-ref --quiet --short HEAD || true)"
  [[ "$branch" == main ]] || { echo "not on main (on '${branch:-detached}')" >&2; ok=0; }
  [[ -z "$(git status --porcelain)" ]] || { echo "the working tree is not clean" >&2; ok=0; }
  git fetch --quiet origin main --tags || { echo "git fetch origin failed" >&2; ok=0; }
  [[ "$(git rev-parse HEAD)" == "$(git rev-parse origin/main 2>/dev/null || true)" ]] \
    || { echo "HEAD is not origin/main (pull or reset first)" >&2; ok=0; }
  "$release_root/scripts/release/check-version-sync.sh" --tag "$t" || ok=0
  ! git rev-parse -q --verify "refs/tags/$t" >/dev/null \
    || { echo "tag $t already exists locally (left by a deleted remote tag? 'git tag -d $t')" >&2; ok=0; }
  [[ -z "$(git ls-remote --tags origin "refs/tags/$t")" ]] || { echo "tag $t already exists on origin" >&2; ok=0; }
  if gh auth status >/dev/null 2>&1; then
    # Only admins may create or delete v* tags (release-tags ruleset, §3.10).
    [[ "$(gh api 'repos/{owner}/{repo}' --jq .permissions.admin 2>/dev/null || true)" == true ]] \
      || { echo "the active gh account is not a repository admin: switch to the owner account with 'gh auth switch'" >&2; ok=0; }
  else
    echo "gh is not logged in (gh auth login)" >&2; ok=0
  fi
  (( ok )) || die "preflight failed; nothing done"
  echo "Preflight passed."
  cat <<EOF
This pushes tag $t at $(git rev-parse --short HEAD) (origin/main).
CI then builds and signs Breathbar $new and attaches it to a DRAFT release.
Nothing is published: you check the draft and publish it yourself (v1.0.0 and
later), or delete/keep it (before v1.0.0). A pushed tag is public.
EOF
  dry_run_guard
  if [[ "${BREATHBAR_RELEASE_CONFIRM:-}" == "$t" ]]; then
    # An agent has no terminal; naming the exact tag is its "y" (§3.2).
    echo "Confirmed by BREATHBAR_RELEASE_CONFIRM=$t."
  else
    [[ -z "${BREATHBAR_RELEASE_CONFIRM:-}" ]] || die "BREATHBAR_RELEASE_CONFIRM names another tag than $t; nothing done"
    [[ -t 0 ]] || die "stdin is not a terminal: refusing to read an answer (an agent sets BREATHBAR_RELEASE_CONFIRM=$t); nothing done"
    read -r -p "Push tag $t? [y/N] " answer || answer=""
    [[ "$answer" == y || "$answer" == Y || "$answer" == yes ]] || { echo "Nothing done."; exit 1; }
  fi
  dry_run_guard
  git tag -a "$t" -m "$release_product $new"
  git push origin "$t"
  info "pushed $t; watch the run: gh run list --workflow release.yml"
}

if [[ "$mode" == tag ]]; then tag; else bump; fi
