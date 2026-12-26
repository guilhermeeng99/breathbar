#!/bin/bash
# Type-checks and lints the Windows and Linux code on a Mac (SPEC-0030 §3.7).
#
#   scripts/check-other-systems.sh [windows|linux] [extra clippy arguments]
#
# The Rust crates are the real ones. Clippy never links, so C compilers, system
# libraries and the Windows resource compiler are replaced by stand-ins that write
# empty files. Nothing it leaves behind can run: only CI builds the real programs.
#
# Needs the two Rust targets once:
#   rustup target add x86_64-pc-windows-msvc x86_64-unknown-linux-gnu
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
base="${CROSS_CHECK_DIR:-$root/src-tauri/target/other-systems}"
bin="$base/bin"
case "${1:-}" in
  windows|linux) systems="$1"; shift ;;
  *) systems="windows linux" ;;
esac

triple() {
  case "$1" in
    windows) echo x86_64-pc-windows-msvc ;;
    linux) echo x86_64-unknown-linux-gnu ;;
  esac
}

cd "$root/src-tauri"
for os in $systems; do
  if [ ! -d "$(rustc --print sysroot)/lib/rustlib/$(triple "$os")" ]; then
    echo "The Rust target for $os is missing. Run: rustup target add $(triple "$os")" >&2
    exit 2
  fi
done

mkdir -p "$bin" "$root/dist"

# A C compiler that preprocesses for real (build scripts ask it who it is) and
# "compiles" to an empty object. Not called `cc`: rustc links build scripts with that.
cat > "$bin/cross-cc" <<'SH'
#!/bin/bash
out=; prev=; pre=; last=
for a in "$@"; do
  [ "$a" = -E ] && pre=1
  [ "$prev" = -o ] && out=$a
  case $a in -o?*) out=${a#-o} ;; -Fo*|/Fo*) out=${a#?Fo} ;; esac
  prev=$a; last=$a
done
if [ -n "$pre" ]; then
  case "$last" in *.rc) exec cat "$last" ;; esac
  case " $* " in *" -nologo "*) exec /usr/bin/clang --target=x86_64-pc-windows-msvc -E "$last" ;; esac
  exec /usr/bin/clang "$@"
fi
case " $* " in *" --version "*|*" -v "*) exec /usr/bin/clang --version ;; esac
[ -n "$out" ] && : > "$out"
exit 0
SH

# ar / lib.exe: an empty archive.
cat > "$bin/cross-ar" <<'SH'
#!/bin/bash
for a in "$@"; do
  case $a in
    -out:*|-OUT:*|/out:*|/OUT:*) printf '!<arch>\n' > "${a#?????}"; exit 0 ;;
    *.a|*.lib) printf '!<arch>\n' > "$a"; exit 0 ;;
  esac
done
exit 0
SH

# pkg-config: every library exists.
cat > "$bin/pkg-config" <<'SH'
#!/bin/bash
for a in "$@"; do
  case $a in
    --version) echo 2.3.0; exit 0 ;;
    --modversion) echo 99.0.0; exit 0 ;;
    --variable=*) echo /usr/lib; exit 0 ;;
  esac
done
exit 0
SH

# The Windows resource compiler: an empty resource.
cat > "$bin/llvm-rc" <<'SH'
#!/bin/bash
out=; prev=
for a in "$@"; do
  case $a in "/?"|-V) echo "OVERVIEW: LLVM Resource Converter"; echo "  /no-preprocess"; exit 0 ;; esac
  [ "$prev" = /fo ] && out=$a
  prev=$a
done
[ -n "$out" ] && : > "$out"
exit 0
SH
chmod +x "$bin"/*

check() {
  local os="$1"; shift
  local target; target="$(triple "$os")"
  local env_name="${target//-/_}"
  env PATH="$bin:$PATH" \
    "CC_$env_name=$bin/cross-cc" "AR_$env_name=$bin/cross-ar" \
    PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG="$bin/pkg-config" \
    CARGO_TARGET_DIR="$base/$os" \
    cargo clippy --target "$target" --all-targets --locked "$@" -- -D warnings
}

# Side by side: each has its own target folder.
pids=""
for os in $systems; do
  check "$os" "$@" > "$base/$os.log" 2>&1 &
  pids="$pids $os:$!"
done
failed=0
for entry in $pids; do
  os="${entry%%:*}"
  if wait "${entry##*:}"; then
    echo "$os: ok"
  else
    failed=1
    echo "$os: FAILED ($base/$os.log)"
    grep -E '^error' -A 8 "$base/$os.log" | head -60 || true
  fi
done
exit $failed
