#!/usr/bin/env bash
# Starts a built Breathbar on a CI computer and fails when it does not stay open
# (SPEC-0030 §3.7). A panic in `setup` passes every test and every build.
#
#   scripts/check-start.sh <program> [seconds] [picture.png]
#
# With a picture, it also saves what is on the screen, so that somebody without
# such a computer can look at it. Only for CI: it starts the app for real.
set -euo pipefail

program="$1"
seconds="${2:-20}"
picture="${3:-}"
log="$(mktemp)"

RUST_BACKTRACE=1 "$program" >"$log" 2>&1 &
app=$!
stop() { kill "$app" 2>/dev/null || true; }
trap stop EXIT

alive=1
for _ in $(seq "$seconds"); do
  sleep 1
  kill -0 "$app" 2>/dev/null || { alive=0; break; }
done

if [ "$alive" = 1 ] && [ -n "$picture" ]; then
  mkdir -p "$(dirname "$picture")"
  case "$(uname -s)" in
    Linux) import -window root "$picture" || echo "no picture" ;;
    MINGW*|MSYS*)
      powershell -NoProfile -Command "
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        \$area = [System.Windows.Forms.SystemInformation]::VirtualScreen
        \$image = New-Object System.Drawing.Bitmap \$area.Width, \$area.Height
        [System.Drawing.Graphics]::FromImage(\$image).CopyFromScreen(\$area.Location, [System.Drawing.Point]::Empty, \$area.Size)
        \$image.Save('$(cygpath -w "$PWD/$picture")')" || echo "no picture" ;;
  esac
fi

echo "--- the app's log"
cat "$log"
echo "---"
if [ "$alive" = 0 ]; then
  wait "$app" && code=0 || code=$?
  echo "FAIL: the app closed by itself (exit code $code)"
  exit 1
fi
if grep -q "panicked at" "$log"; then
  echo "FAIL: a thread of the app panicked"
  exit 1
fi
echo "ok: the app still runs after $seconds s"
