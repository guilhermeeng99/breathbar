#!/bin/bash
# Breathbar installer (SPEC-0023 §3.4, NFR-9). Short on purpose: read it first.
#   curl -fsSLO https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh
#   less install.sh && bash install.sh
# What it does: downloads the latest release, checks its SHA-256 and its code
# signature against the project certificate, copies Breathbar.app to
# /Applications (or --dir) and removes the quarantine attribute. It asks for no
# password, never closes a running app and never deletes anything of yours.
set -euo pipefail
umask 022

REPO=guilhermeeng99/breathbar
BUNDLE_ID=io.github.guilhermeeng99.breathbar
# SHA-1 of packaging/macos/breathbar-codesign.cer (check-install-script.sh keeps
# it equal; UNSET would refuse to run).
CERT_SHA1=837aebe81bc46485be5924fcbf434da4593345fa
PROCESS_NAME=breathbar
RELEASES_URL="https://github.com/$REPO/releases"
PROTO='=https'
APP=Breathbar.app
VERSION_RE='^[0-9]+\.[0-9]+\.[0-9]+(-rc\.[0-9]+)?$'
LATEST_TAG_RE='^v[0-9]+\.[0-9]+\.[0-9]+$'

usage() {
  cat <<'EOF'
usage: install.sh [--version X.Y.Z[-rc.N]] [--dir PATH] [--reinstall] [--no-open] [--help]
  --version   install this version instead of the latest release
  --dir       install into PATH instead of /Applications (e.g. ~/Applications)
  --reinstall install again even if the same version is already there
  --no-open   do not open Breathbar at the end
EOF
}
say() { printf '%s\n' "$*"; }
fail() { printf 'error: %s\n' "$*" >&2; exit 1; }

# Test hooks, honoured only for a file:// base URL (never for a network install).
apply_test_hooks() {
  case "${BREATHBAR_RELEASES_URL:-}" in
    file://*)
      RELEASES_URL="$BREATHBAR_RELEASES_URL"
      PROTO='=https,file'
      CERT_SHA1="${BREATHBAR_CERT_SHA1:-$CERT_SHA1}"
      PROCESS_NAME="${BREATHBAR_PROCESS_NAME:-$PROCESS_NAME}"
      TEST_MODE=1 ;;
    *) TEST_MODE=0 ;;
  esac
}

valid_version() { [[ "$1" =~ $VERSION_RE ]]; }

# tag_from_url <url>: X.Y.Z from ".../releases/tag/vX.Y.Z"; fails for anything
# else (no release: GitHub redirects to ".../releases"; never a prerelease).
tag_from_url() {
  local tag="${1##*/releases/tag/}"
  [ "$tag" != "$1" ] && [[ "$tag" =~ $LATEST_TAG_RE ]] || return 1
  printf '%s\n' "${tag#v}"
}

# version_key <version>: a sortable string; X.Y.Z sorts after X.Y.Z-rc.N.
version_key() {
  local v="$1" rc=99999 a b c
  case "$v" in *-rc.*) rc="${v##*-rc.}"; v="${v%%-rc.*}" ;; esac
  IFS=. read -r a b c <<EOF
$v
EOF
  printf '%05d%05d%05d%05d\n' "$((10#$a))" "$((10#$b))" "$((10#$c))" "$((10#$rc))"
}

plist_value() { plutil -extract "$2" raw -o - "$1/Contents/Info.plist" 2>/dev/null; }

main() {
  local version="" dir=/Applications reinstall=0 open_app=1 explicit=0
  while [ $# -gt 0 ]; do
    case "$1" in
      --version) [ $# -ge 2 ] || fail "--version needs a value"; version="$2"; explicit=1; shift 2 ;;
      --dir) [ $# -ge 2 ] || fail "--dir needs a path"; dir="${2%/}"; shift 2 ;;
      --reinstall) reinstall=1; shift ;;
      --no-open) open_app=0; shift ;;
      -h|--help) usage; exit 0 ;;
      *) usage >&2; fail "unknown argument '$1'" ;;
    esac
  done
  apply_test_hooks
  [ "$CERT_SHA1" != UNSET ] || fail "this copy of the installer is not configured yet (no release certificate)"
  local expected_dr="identifier \"$BUNDLE_ID\" and certificate root = H\"$CERT_SHA1\""

  # 1. Preflight: a Mac with Apple silicon, macOS 14 or later, standard tools.
  [ "$(uname -s)" = Darwin ] || fail "Breathbar runs on macOS only"
  [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ] || fail "Breathbar needs a Mac with Apple silicon (M1 or later)"
  local major; major="$(sw_vers -productVersion)"; major="${major%%.*}"
  [ "$major" -ge 14 ] 2>/dev/null || fail "Breathbar needs macOS 14 Sonoma or later"
  local tool f
  for tool in curl shasum ditto codesign xattr plutil pgrep; do
    command -v "$tool" >/dev/null 2>&1 || fail "the command '$tool' is missing on this Mac"
  done

  # 2. Version: --version, or the tag that /releases/latest redirects to. Here and
  # in step 3 the result is checked too: with --retry, macOS 27's curl exits 0 on a 404.
  if [ -n "$version" ]; then
    valid_version "$version" || fail "--version must look like 1.2.3 or 1.2.3-rc.1"
  else
    [ "$TEST_MODE" = 0 ] || fail "--version is required with BREATHBAR_RELEASES_URL"
    local final; final="$(curl -fsSLI --proto "$PROTO" --tlsv1.2 --retry 3 -o /dev/null -w '%{http_code} %{url_effective}' "$RELEASES_URL/latest")" \
      && [ "${final%% *}" = 200 ] || fail "could not reach GitHub Releases; check your connection"
    version="$(tag_from_url "${final#* }")" || fail "no release published yet"
  fi
  local zip="Breathbar_${version}_aarch64.zip" base="$RELEASES_URL/download/v$version"
  say "Installing Breathbar $version into $dir"

  # 3. Download the checksum list and the zip of the same release into a temp dir.
  tmp="$(mktemp -d "${TMPDIR:-/tmp}/breathbar-install.XXXXXX")"
  trap 'rm -rf "$tmp"' EXIT
  for f in SHA256SUMS.txt "$zip"; do
    curl -fsSL --proto "$PROTO" --tlsv1.2 --retry 3 -o "$tmp/$f" "$base/$f" \
      && [ -s "$tmp/$f" ] || fail "could not download $f of version $version"
  done

  # 4. Checksum: exactly one line names the zip, and its hash matches.
  local lines expected actual
  lines="$(awk -v f="  $zip" 'length($0) > length(f) && substr($0, length($0) - length(f) + 1) == f' "$tmp/SHA256SUMS.txt")"
  [ -n "$lines" ] && [ "$(printf '%s\n' "$lines" | wc -l | tr -d ' ')" = 1 ] \
    || fail "checksum mismatch, nothing was installed ($zip is not listed once in SHA256SUMS.txt)"
  expected="$(printf '%s\n' "${lines%%  *}" | tr 'A-F' 'a-f')"
  actual="$(shasum -a 256 "$tmp/$zip" | awk '{print $1}')"
  [[ "$expected" =~ ^[0-9a-f]{64}$ ]] && [ "$expected" = "$actual" ] \
    || fail "checksum mismatch, nothing was installed"
  say "checksum OK"

  # 5. Extract: the zip must hold exactly Breathbar.app.
  mkdir "$tmp/x"
  ditto -x -k "$tmp/$zip" "$tmp/x" || fail "could not extract $zip, nothing was installed"
  [ "$(ls -A "$tmp/x")" = "$APP" ] && [ -d "$tmp/x/$APP" ] \
    || fail "$zip does not contain just $APP, nothing was installed"
  local new="$tmp/x/$APP"

  # 6. Signature: valid, made by the project certificate, right id and version.
  local unsigned="this download is not signed by the Breathbar project certificate, nothing was installed"
  codesign --verify --strict --deep "$new" >/dev/null 2>&1 || fail "$unsigned"
  codesign --verify -R="$expected_dr" "$new" >/dev/null 2>&1 || fail "$unsigned"
  [ "$(plist_value "$new" CFBundleIdentifier)" = "$BUNDLE_ID" ] || fail "$unsigned (wrong bundle id)"
  [ "$(plist_value "$new" CFBundleShortVersionString)" = "$version" ] || fail "$unsigned (wrong version)"
  say "signature OK"

  # 7. Running app: this script never closes it; the user quits it first.
  if pgrep -x -U "$(id -u)" "$PROCESS_NAME" >/dev/null 2>&1; then
    fail "Breathbar is running. Quit it (panel › Quit Breathbar) and run this again."
  fi

  # 8. Existing install: same app only; same version is done; no silent downgrade.
  local dest="$dir/$APP" stage="$dir/.$APP.installing" old="$dir/.$APP.old"
  if [ -e "$old" ] && [ ! -e "$dest" ]; then
    mv "$old" "$dest" || fail "could not restore $old left by an interrupted run"
  fi
  if [ -e "$dest" ]; then
    local old_id old_version
    old_id="$(plist_value "$dest" CFBundleIdentifier || true)"
    [ "$old_id" = "$BUNDLE_ID" ] || fail "$dest is not Breathbar ($old_id); move it away first"
    old_version="$(plist_value "$dest" CFBundleShortVersionString || true)"
    if [ "$old_version" = "$version" ] && [ "$reinstall" = 0 ]; then
      say "Breathbar $version is already installed in $dir (use --reinstall to install it again)."
      exit 0
    fi
    if valid_version "$old_version" && [ "$explicit" = 0 ] \
      && [[ "$(version_key "$old_version")" > "$(version_key "$version")" ]]; then
      fail "a newer Breathbar ($old_version) is installed; use --version $version to go back"
    fi
  fi

  # 9. Copy: stage next to the target, then swap by rename, with rollback.
  if [ ! -d "$dir" ]; then mkdir -p "$dir" 2>/dev/null || fail "cannot create $dir"; fi
  [ -w "$dir" ] || fail "cannot write to $dir: use an admin account, or --dir ~/Applications"
  rm -rf "$stage" "$old" || fail "could not remove a stale $stage or $old"
  ditto "$new" "$stage" || { rm -rf "$stage"; fail "could not copy $APP into $dir"; }
  if [ -e "$dest" ]; then
    mv "$dest" "$old" || { rm -rf "$stage"; fail "could not move the old $APP aside (is it open?)"; }
  fi
  if ! mv "$stage" "$dest"; then
    if [ -e "$old" ]; then mv "$old" "$dest" || true; fi
    rm -rf "$stage"
    fail "could not put the new $APP in place; the previous one was kept"
  fi
  if [ -e "$old" ] && ! rm -rf "$old" 2>/dev/null; then
    say "warning: could not remove the previous version at $old; move it to the Trash yourself"
  fi

  # 10. Quarantine: remove it, then check that none is left.
  xattr -dr com.apple.quarantine "$dest"
  if xattr -lr "$dest" | grep -q com.apple.quarantine; then
    fail "could not remove the quarantine attribute from $dest"
  fi

  # 11. Open it, unless asked not to.
  [ "$open_app" = 0 ] || open "$dest"
  say "Breathbar $version is installed. Look for it in the menu bar."
}

tmp="" TEST_MODE=0
# Runs only if the whole file arrived: a cut-off download through a pipe stops above.
[ "${BREATHBAR_INSTALL_NO_MAIN:-}" = 1 ] || main "$@"
