#!/usr/bin/env bash
# SPEC-0035 §3.6: installs and starts the Linux packages in a clean container, which has
# only `xvfb xauth dbus binutils file`: a library missing from the .deb must fail here.
# Only for CI: it installs Breathbar for real.
# Usage: scripts/preview/smoke-linux.sh <folder with the packages>
set -euo pipefail
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

[ "${GITHUB_ACTIONS:-}" = true ] || die "only for CI: it installs Breathbar on this computer"
dir="$(cd "${1:?folder with the packages}" && pwd)"
version="$(preview_version "$preview_root/package.json" "${GITHUB_RUN_NUMBER:-}")"
deb="$dir/Breathbar_${version}_amd64.deb"
image="$dir/Breathbar_${version}_amd64.AppImage"
newest_glibc=2.35 # Ubuntu 22.04

# The process group of the program that runs now, so that nothing of it stays.
group=""
stop() {
  [ -n "$group" ] || return 0
  kill -TERM -- "-$group" 2>/dev/null || true
  sleep 2
  kill -KILL -- "-$group" 2>/dev/null || true
  group=""
}
trap stop EXIT

# start <kind> <program> [args…]: starts it with an empty home folder and no panel, waits
# up to 30 s for its first log lines, and looks again 5 s later.
start() {
  local kind="$1" home log out seen=0
  shift
  home="$(mktemp -d)"
  out="$home/output"
  log="$home/.local/share/io.github.guilhermeeng99.breathbar/logs/Breathbar.log"
  info "starting the $kind package"
  env -u XDG_CONFIG_HOME -u XDG_DATA_HOME -u XDG_CACHE_HOME -u XDG_STATE_HOME \
    HOME="$home" RUST_BACKTRACE=1 \
    setsid xvfb-run -a dbus-run-session -- "$@" --login >"$out" 2>&1 &
  group=$!
  for _ in $(seq 30); do
    sleep 1
    if grep -qF "Breathbar $version started" "$log" 2>/dev/null \
      && grep -qF "login item: package $kind, available" "$log"; then seen=1; break; fi
    kill -0 "$group" 2>/dev/null || break
  done
  sleep 5
  local alive=1
  kill -0 "$group" 2>/dev/null || alive=0
  echo "--- the log"
  cat "$log" 2>/dev/null || echo "(none)"
  echo "--- the output"
  cat "$out"
  echo "---"
  [ "$seen" = 1 ] || die "the $kind package did not write its first log lines in 30 s"
  [ "$alive" = 1 ] || die "the $kind package closed by itself"
  ! grep -q "panicked at" "$log" "$out" || die "the $kind package panicked"
  stop
  info "ok: the $kind package starts"
}

info "the .deb"
[ -f "$deb" ] && [ -f "$image" ] || die "a package is missing in $dir"
dpkg-deb -f "$deb" Package Version Section Depends Homepage
[ "$(dpkg-deb -f "$deb" Version)" = "$version" ] || die "the .deb has another version"
export DEBIAN_FRONTEND=noninteractive
apt-get install --yes --no-install-recommends "$deb"

program=/usr/bin/breathbar
libraries="$(ldd "$program")"
! grep "not found" <<<"$libraries" || die "a library is missing"
symbols="$(objdump -T "$program" | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/^GLIBC_//')"
highest="$(sort -V <<<"$symbols" | tail -n 1)"
info "highest glibc symbol: $highest"
[ "$(printf '%s\n' "$highest" "$newest_glibc" | sort -V | tail -n 1)" = "$newest_glibc" ] \
  || die "the program needs glibc $highest, newer than $newest_glibc"
start Deb "$program"

info "the AppImage"
file "$image"
chmod +x "$image"
# A container has no FUSE.
start AppImage "$image" --appimage-extract-and-run
