#!/usr/bin/env bash
# Renders the pictures made from the demo (SPEC-0028 §3.6): link previews and
# the no-JavaScript panel (site/public), and the README pictures
# (docs/images/readme). Needs Google Chrome and `bun run site:dev` running.
set -euo pipefail
cd "$(dirname "$0")/../.."
base="http://localhost:1430/breathbar"
chrome="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
curl -fsS -o /dev/null "$base/" || { echo "start it first: bun run site:dev" >&2; exit 1; }
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# shot <output> <url> <width,height> <light|dark> <scale>
shot() {
  local scheme=1 name
  [ "$4" = dark ] && scheme=0
  name="$(basename "$1")"
  "$chrome" --headless=new --user-data-dir="$tmp/$name" --hide-scrollbars --no-first-run \
    --force-device-scale-factor="$5" --window-size="$3" --default-background-color=00000000 \
    --blink-settings="preferredColorScheme=$scheme" --virtual-time-budget=6000 \
    --screenshot="$PWD/$1" "$2" 2>/dev/null
  echo "$1 $(wc -c <"$1" | tr -d ' ') bytes"
}

mkdir -p docs/images/readme
for lang in en pt-BR; do
  shot "site/public/og-$lang.png" "$base/shots/index.html?lang=$lang" 1200,630 light 1 &
  shot "site/public/panel-$lang.png" "$base/demo/index.html?lang=$lang&scene=strained" 392,889 light 2 &
  for scheme in light dark; do
    shot "docs/images/readme/hero-$scheme-$lang.png" "$base/shots/index.html?lang=$lang" 1200,630 "$scheme" 1.5 &
  done
  wait
done
