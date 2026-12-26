# Shared helpers of the preview scripts (SPEC-0035 §3.6, §3.7). Source it from bash
# (3.2 compatible); it defines functions and variables only. The checks take JSON and
# files, so scripts/test-preview.sh needs no network.

preview_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
preview_tag_re='^preview-[1-9][0-9]*$'
preview_version_re='^[0-9]+\.[0-9]+\.[0-9]+-preview\.[1-9][0-9]*$'
release_tag_re='^v[0-9]+\.[0-9]+\.[0-9]+$'

die() { echo "error: $*" >&2; exit 1; }
info() { echo "==> $*"; }

# base_version <package.json>: X.Y.Z, without a pre-release part. No jq: the
# containers do not have it.
base_version() {
  tr -d '\r' <"$1" | sed -n 's/^  "version": "\([0-9]*\.[0-9]*\.[0-9]*\)[-"].*/\1/p'
}

# preview_version <package.json> <run number>: X.Y.Z-preview.N.
preview_version() {
  local version
  version="$(base_version "$1")-preview.$2"
  [[ "$version" =~ $preview_version_re ]] || die "no version from $1 and run number '$2'"
  printf '%s\n' "$version"
}

# package_names <version>: the three packages, one per line.
package_names() {
  printf 'Breathbar_%s_x64-setup.exe\nBreathbar_%s_amd64.AppImage\nBreathbar_%s_amd64.deb\n' "$1" "$1" "$1"
}

# asset_names <version>: the five files of a preview, sorted.
asset_names() {
  { package_names "$1"; printf 'BUILD.txt\nSHA256SUMS.txt\n'; } | LC_ALL=C sort
}

# sha256 [args…]: `sha256sum`, or what macOS has.
sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi
}

# json <filter> [jq args…]: the filter on stdin, or "" when the JSON is not valid.
json() { jq -r "$@" 2>/dev/null || true; }

# build_value <BUILD.txt> <name>: the value of `name: value`.
build_value() { sed -n "s/^$2: //p" "$1"; }

# check_run <run JSON>: a green `Preview` run of main, started by hand. The JSON is that
# of the REST API: `gh run view` does not tell which file a run comes from.
check_run() {
  local want got
  want='.github/workflows/preview.yml main workflow_dispatch completed success'
  got="$(printf '%s' "$1" | json '"\(.path) \(.head_branch) \(.event) \(.status) \(.conclusion)"')"
  # GitHub may add "@<ref>" to the path.
  got="$(printf '%s' "$got" | sed 's/^\([^ @]*\)@[^ ]*/\1/')"
  [ "$got" = "$want" ] || die "not a green Preview run of main started by hand: '${got:-unreadable}'"
  printf '%s' "$1" | jq -e '(.run_number | type == "number" and . > 0)
    and (.head_sha | type == "string" and test("^[0-9a-f]{40}$"))
    and (.html_url | type == "string")' >/dev/null || die "the run has no number, commit or address"
}

# check_assets <version> <names, one per line>: exactly the five files.
check_assets() {
  local want got
  [[ "$1" =~ $preview_version_re ]] || die "'$1' is not a preview version"
  want="$(asset_names "$1")"
  got="$(printf '%s\n' "$2" | LC_ALL=C sort)"
  [ "$got" = "$want" ] || die "the files must be exactly
$want
but they are
${got:-none}"
}

# check_folder <dir> <run JSON>: the downloaded files are those of the run. Prints the version.
check_folder() {
  local dir="$1" version commit number sha url
  number="$(printf '%s' "$2" | json .run_number)"
  sha="$(printf '%s' "$2" | json .head_sha)"
  url="$(printf '%s' "$2" | json .html_url)"
  [ -f "$dir/BUILD.txt" ] && [ -f "$dir/SHA256SUMS.txt" ] || die "BUILD.txt or SHA256SUMS.txt is missing"
  version="$(build_value "$dir/BUILD.txt" version)"
  commit="$(build_value "$dir/BUILD.txt" commit)"
  check_assets "$version" "$(ls -A "$dir")"
  [ "${version##*.}" = "$number" ] || die "BUILD.txt names version $version, not run $number"
  [ "$commit" = "$sha" ] || die "BUILD.txt names commit '$commit', the run has $sha"
  [ "$(build_value "$dir/BUILD.txt" run)" = "$url" ] || die "BUILD.txt names another run"
  check_sums "$dir" "$version"
  printf '%s\n' "$version"
}

# check_sums <dir> <version>: SHA256SUMS.txt lists all four other files, and they match.
check_sums() {
  local listed want
  listed="$(sed -n 's/^[0-9a-f]\{64\}  //p' "$1/SHA256SUMS.txt" | LC_ALL=C sort)"
  want="$(asset_names "$2" | grep -vx SHA256SUMS.txt)"
  [ "$listed" = "$want" ] || die "SHA256SUMS.txt does not list exactly the other four files"
  (cd "$1" && sha256 -c SHA256SUMS.txt) >/dev/null 2>&1 || die "a file does not match SHA256SUMS.txt"
}

# check_tag <tag>: only a preview's.
check_tag() {
  [[ "$1" =~ $preview_tag_re ]] || die "'$1' is not a preview tag (preview-<N>); this script touches nothing else"
}

# check_draft <tag> <release JSON>: a draft and a pre-release with the five files of <tag>,
# all of them there to download: after a failed upload GitHub can keep a name with no file.
check_draft() {
  local state names version whole
  check_tag "$1"
  state="$(printf '%s' "$2" | json '"\(.tagName) \(.isDraft) \(.isPrerelease)"')"
  [ "$state" = "$1 true true" ] || die "$1 is not a draft and a pre-release: '${state:-unreadable}'"
  names="$(printf '%s' "$2" | json '.assets[].name')"
  version="$(printf '%s\n' "$names" | sed -n 's/^Breathbar_\(.*\)_x64-setup\.exe$/\1/p')"
  check_assets "$version" "$names"
  [ "preview-${version##*.}" = "$1" ] || die "the files are of $version, not of $1"
  whole="$(printf '%s' "$2" | json '.assets[] | select(.state == "uploaded" and .size > 0) | .name')"
  [ "$whole" = "$names" ] || die "not every file was uploaded, only
${whole:-none}"
}

# check_deletable <tag> <release JSON>: a draft or a pre-release, never a full release.
check_deletable() {
  local state
  check_tag "$1"
  state="$(printf '%s' "$2" | json '"\(.tagName) \(.isDraft or .isPrerelease)"')"
  [ "$state" = "$1 true" ] || die "$1 is neither a draft nor a pre-release: '${state:-unreadable}'"
}

# check_latest <latest tag> <latest.json file>: what a Mac reads is a normal release.
# It prints a command only for a preview: a `v*` release is never edited or hidden.
check_latest() {
  local tag="$1" file="$2"
  local see="Change nothing on GitHub; see docs/process/releasing.md, section 5."
  if [[ "$tag" =~ $preview_tag_re ]]; then
    die "GitHub calls the preview $tag the latest release, so Macs find no update. Hide it now:
  gh release edit $tag --draft"
  fi
  [[ "$tag" =~ $release_tag_re ]] || die "the latest release is '${tag:-unknown}', not vX.Y.Z. $see"
  [ -s "$file" ] || die "latest.json of $tag does not download. $see"
  [ "$(json .version <"$file")" = "${tag#v}" ] || die "latest.json does not name version ${tag#v}. $see"
  [ "$(json '.platforms | keys | join(" ")' <"$file")" = "darwin-aarch64 darwin-aarch64-app" ] \
    || die "latest.json does not have exactly the two Mac platforms. $see"
}
