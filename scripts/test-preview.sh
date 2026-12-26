#!/usr/bin/env bash
# SPEC-0035 AC-9: tests scripts/preview/ with a fake `gh` and a fake `curl`, in a
# temporary folder. No network, no account, nothing is published. Linux (CI) and macOS;
# python3 gives the scripts a terminal.
set -euo pipefail
cd "$(dirname "$0")/.."
root="$PWD"
work="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-test-preview.XXXXXX")"
trap 'rm -rf "$work"' EXIT
passed=0 failed=0
check() { # <name> <command…>
  local name="$1"
  shift
  if "$@"; then echo "PASS  $name"; passed=$((passed + 1)); else echo "FAIL  $name"; failed=$((failed + 1)); fi
}

out="" st=0
# rule <function> <args…>: one function of lib.sh in its own shell; sets $out and $st.
rule() {
  st=0
  out="$(bash -c 'set -euo pipefail; source "$1"; shift; "$@"' _ "$root/scripts/preview/lib.sh" "$@" 2>&1)" || st=$?
}
passes() { rule "$@"; [ "$st" = 0 ] || { echo "$out"; return 1; }; }
# refuses <words of the message> <function> <args…>
refuses() {
  local words="$1"
  shift
  rule "$@"
  [ "$st" = 1 ] && [[ "$out" == *"$words"* ]] || { echo "status $st: $out"; return 1; }
}

sha=0123456789abcdef0123456789abcdef01234567
address=https://github.com/guilhermeeng99/breathbar/actions/runs/4242
good_run="$(jq -n --arg sha "$sha" --arg url "$address" '{path: ".github/workflows/preview.yml",
  head_branch: "main", event: "workflow_dispatch", status: "completed", conclusion: "success",
  run_number: 7, head_sha: $sha, html_url: $url}')"
run_with() { jq -c "$1" <<<"$good_run"; }

echo "--- check_run"
check "a green run of main" passes check_run "$good_run"
check "the path with a ref" passes check_run "$(run_with '.path += "@refs/heads/main"')"
check "another workflow" refuses "not a green Preview run" check_run "$(run_with '.path = ".github/workflows/release.yml"')"
check "another branch" refuses "not a green Preview run" check_run "$(run_with '.head_branch = "port"')"
check "another event" refuses "not a green Preview run" check_run "$(run_with '.event = "pull_request"')"
check "a failed run" refuses "not a green Preview run" check_run "$(run_with '.conclusion = "failure"')"
check "a run that goes on" refuses "not a green Preview run" check_run "$(run_with '.status = "in_progress" | .conclusion = null')"
check "no number" refuses "no number" check_run "$(run_with 'del(.run_number)')"
check "no commit" refuses "no number" check_run "$(run_with '.head_sha = "main"')"
check "not JSON" refuses "not a green Preview run" check_run "404"

v=1.0.1-preview.7
five="$(printf '%s\n' "Breathbar_${v}_x64-setup.exe" "Breathbar_${v}_amd64.AppImage" \
  "Breathbar_${v}_amd64.deb" BUILD.txt SHA256SUMS.txt)"
echo "--- check_assets"
check "the five files, in any order" passes check_assets "$v" "$(sort -r <<<"$five")"
check "a missing file" refuses "must be exactly" check_assets "$v" "$(grep -v deb <<<"$five")"
check "an extra file" refuses "must be exactly" check_assets "$v" "$five"$'\n'"notes.txt"
check "a latest.json" refuses "must be exactly" check_assets "$v" "$five"$'\n'"latest.json"
check "a signature" refuses "must be exactly" check_assets "$v" "$five"$'\n'"Breathbar_${v}_x64-setup.exe.sig"
check "files of another version" refuses "must be exactly" check_assets 1.0.1-preview.8 "$five"
check "no file" refuses "none" check_assets "$v" ""
check "a normal version" refuses "not a preview version" check_assets 1.0.1 "$five"

release="$(jq -Rn --argjson names "$(jq -Rn '[inputs]' <<<"$five")" '{tagName: "preview-7", isDraft: true,
  isPrerelease: true, assets: [$names[] | {name: ., state: "uploaded", size: 8}]}')"
release_with() { jq -c "$1" <<<"$release"; }
echo "--- check_draft"
check "a draft with the five files" passes check_draft preview-7 "$release"
check "a v tag" refuses "not a preview tag" check_draft v1.0.1 "$(release_with '.tagName = "v1.0.1"')"
for tag in preview-0 preview-07 preview- "preview-7 " preview-7-x xpreview-7 "" --yes; do
  check "the tag '$tag'" refuses "not a preview tag" check_draft "$tag" "$release"
done
check "a published one" refuses "not a draft and a pre-release" check_draft preview-7 "$(release_with '.isDraft = false')"
check "a full release" refuses "not a draft and a pre-release" check_draft preview-7 "$(release_with '.isPrerelease = false')"
check "another tag" refuses "not a draft and a pre-release" check_draft preview-8 "$release"
check "files of another preview" refuses "not of preview-8" check_draft preview-8 "$(release_with '.tagName = "preview-8"')"
check "a latest.json in the draft" refuses "must be exactly" check_draft preview-7 "$(release_with '.assets += [{name: "latest.json"}]')"
check "no release" refuses "not a draft and a pre-release" check_draft preview-7 ""
# What a failed upload can leave behind: the name, with no file.
for change in '.state = "starter" | .size = 0' '.state = "starter"' '.size = 0' 'del(.state)' 'del(.size)'; do
  check "a file with '$change'" refuses "not every file was uploaded" check_draft preview-7 "$(release_with ".assets[1] |= ($change)")"
done

echo "--- check_deletable"
check "a published preview" passes check_deletable preview-7 "$(release_with '.isDraft = false')"
check "a draft" passes check_deletable preview-7 "$release"
check "v1.0.1" refuses "not a preview tag" check_deletable v1.0.1 "$(release_with '.tagName = "v1.0.1"')"
check "a full release with a preview tag" refuses "neither a draft" check_deletable preview-7 "$(release_with '.isDraft = false | .isPrerelease = false')"
check "a release that is not there" refuses "neither a draft" check_deletable preview-7 ""

latest="$work/latest.json"
echo '{"version": "1.0.1", "platforms": {"darwin-aarch64": {}, "darwin-aarch64-app": {}}}' >"$latest"
latest_with() { jq -c "$1" "$latest" >"$work/other.json"; }
no_command() { ! grep -qE '\bgh |\bgit |scripts/' <<<"$out"; }
echo "--- check_latest"
check "a normal release" passes check_latest v1.0.1 "$latest"
check "a preview is the latest" refuses "gh release edit preview-7 --draft" check_latest preview-7 "$latest"
latest_with '.platforms["windows-x86_64"] = {}'
check "a third platform" refuses "exactly the two Mac platforms" check_latest v1.0.1 "$work/other.json"
check "... without a command" no_command
latest_with 'del(.platforms["darwin-aarch64-app"])'
check "a missing platform" refuses "exactly the two Mac platforms" check_latest v1.0.1 "$work/other.json"
latest_with '.version = "1.0.0"'
check "another version" refuses "does not name version 1.0.1" check_latest v1.0.1 "$work/other.json"
check "... without a command" no_command
check "no latest.json" refuses "does not download" check_latest v1.0.1 "$work/none.json"
check "... without a command" no_command
echo "Not Found" >"$work/other.json"
check "not JSON" refuses "does not name version" check_latest v1.0.1 "$work/other.json"
for tag in "" v1.0.1-rc.1 1.0.1 nightly preview-x; do
  check "the latest tag '$tag'" refuses "not vX.Y.Z" check_latest "$tag" "$latest"
  check "... without a command" no_command
done

echo "--- version.sh and collect.sh"
printf '{\n  "name": "breathbar",\n  "version": "1.1.0-rc.2",\n  "x": {\n    "version": "9.9.9"\n  }\n}\n' >"$work/package.json"
rule preview_version "$work/package.json" 12
check "X.Y.Z of package.json and the run number" [ "$out" = 1.1.0-preview.12 ]
check "no run number" refuses "no version" preview_version "$work/package.json" ""
mkdir -p "$work/repo/scripts" "$work/repo/src-tauri" "$work/repo/packaging"
cp -R "$root/scripts/preview" "$work/repo/scripts/"
cp "$root/src-tauri/Cargo.toml" "$work/repo/src-tauri/"
cp "$root/packaging/preview-notes.md" "$work/repo/packaging/"
printf '{\n  "version": "1.0.1"\n}\n' >"$work/repo/package.json"
export GITHUB_RUN_NUMBER=7 GITHUB_SHA="$sha" GITHUB_SERVER_URL=https://github.com \
  GITHUB_REPOSITORY=guilhermeeng99/breathbar GITHUB_RUN_ID=4242
check "version.sh prints the version" [ "$("$work/repo/scripts/preview/version.sh")" = "$v" ]
check "version.sh writes the configuration" [ "$(jq -r .version "$work/repo/preview.conf.json")" = "$v" ]

packages() { # <folder>: three small files with the right first bytes
  rm -rf "$1"
  mkdir -p "$1"
  printf 'MZ setup' >"$1/Breathbar_${v}_x64-setup.exe"
  printf '\177ELF\002\001\001\000AI\002 image' >"$1/Breathbar_${v}_amd64.AppImage"
  printf '!<arch>\ndebian' >"$1/Breathbar_${v}_amd64.deb"
}
collect() { st=0; out="$("$work/repo/scripts/preview/collect.sh" "$1" 2>&1)" || st=$?; }
collect_refuses() { collect "$work/in"; [ "$st" = 1 ] && [[ "$out" == *"$1"* ]] || { echo "status $st: $out"; return 1; }; }
good="$work/artifact"
packages "$good"; collect "$good"
check "collect.sh accepts the three" [ "$st" = 0 ]
check "... and leaves the five files" passes check_folder "$good" "$good_run"
packages "$work/in"; rm "$work/in/Breathbar_${v}_amd64.deb"
check "a missing package" collect_refuses "expected exactly"
packages "$work/in"; touch "$work/in/latest.json"
check "an extra file" collect_refuses "expected exactly"
packages "$work/in"; printf 'XX' >"$work/in/Breathbar_${v}_x64-setup.exe"
check "an .exe that is none" collect_refuses "(MZ)"
packages "$work/in"; printf '\177ELF\002\001\001\000AI\001 image' >"$work/in/Breathbar_${v}_amd64.AppImage"
check "an AppImage of type 1" collect_refuses "type 2"
packages "$work/in"; printf 'PK' >"$work/in/Breathbar_${v}_amd64.deb"
check "a .deb that is none" collect_refuses "(!<arch>)"

echo "--- check_folder"
folder() { rm -rf "$work/in"; cp -R "$good" "$work/in"; }
check "another commit" refuses "names commit" check_folder "$good" "$(run_with '.head_sha = "f" * 40')"
check "another number" refuses "not run 8" check_folder "$good" "$(run_with '.run_number = 8')"
check "another run" refuses "another run" check_folder "$good" "$(run_with '.html_url += "1"')"
folder; printf 'x' >>"$work/in/Breathbar_${v}_x64-setup.exe"
check "a changed file" refuses "does not match" check_folder "$work/in" "$good_run"
folder; sed '/deb$/d' "$good/SHA256SUMS.txt" >"$work/in/SHA256SUMS.txt"
check "a file with no checksum" refuses "does not list exactly" check_folder "$work/in" "$good_run"

# shellcheck source=lib/test-preview-owner.sh
source scripts/lib/test-preview-owner.sh

echo "--- check-site.sh (SPEC-0036 AC-4)"
site() { # <tag> <version> [word of the message]: passes, or refuses with that word
  mkdir -p "$work/repo/site"
  jq -n --arg t "$1" --arg v "$2" '{tag: $t, version: $v}' >"$work/repo/site/preview.json"
  st=0
  out="$(PATH="$bin:$PATH" STATE="$state" CHECK_SITE_WAIT=0 "$work/repo/scripts/preview/check-site.sh" 2>&1)" || st=$?
  if [ $# = 2 ]; then [ "$st" = 0 ]; else [ "$st" = 1 ] && [[ "$out" == *"$3"* ]]; fi || { echo "status $st: $out"; return 1; }
}
public() { { echo preview-7; bash -c 'source "$1"; package_names "$2"' _ "$root/scripts/preview/lib.sh" "$v"; } | grep -v -e "${1:-^$}" >"$state/public" || true; }
public
check "a public preview" site preview-7 "$v"
check "... all four addresses" [ "$(grep -c '^==> ok: ' <<<"$out")" = 4 ]
for missing in '^preview-7$' 'setup.exe$' 'AppImage$' 'deb$'; do
  public "$missing"
  check "not public: $missing" site preview-7 "$v" "answers 404. Publish preview-7 first"
done
public
touch "$state/offline"
check "GitHub does not answer" site preview-7 "$v" "answers none"
rm "$state/offline"
check "the version of another preview" site preview-7 1.0.1-preview.17 "not the version of preview-7"
check "a release of the Mac" site v1.0.1 1.0.1 "not a preview tag"
check "no version" site preview-7 "" "not the version"

echo "$passed passed, $failed failed"
[ "$failed" = 0 ]
