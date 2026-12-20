#!/usr/bin/env bash
# SPEC-0023 §3.5 (AC-1, AC-10, AC-14): guards for README.md and README.pt-BR.md.
# Runs on Linux (CI Frontend) and macOS. Text inside HTML comments is ignored
# (sections and images hidden until they apply, SPEC-0023 §3.6, §3.7).
set -euo pipefail
cd "$(dirname "$0")/.."
readmes="README.md README.pt-BR.md"
images=docs/images/readme fragment=packaging/release-notes-install.md
want="install first-launch updates verify uninstall"
max_bytes=409600
failures=0
pass() { echo "PASS  $*"; }
fail() { echo "FAIL  $*"; failures=$((failures + 1)); }
visible() { perl -0777 -pe 's/<!--.*?-->//gs' "$1"; }
# targets <file>: every Markdown link/image target and <img src>, one per line.
targets() {
  visible "$1" | perl -ne 'while (/\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g) { print "$1\n" } while (/<img[^>]*\ssrc="([^"]+)"/g) { print "$1\n" }'
}
anchors() { visible "$1" | sed -n 's/^<a id="\([a-z-]*\)"><\/a>$/\1/p'; }

for readme in $readmes; do
  # AC-1: fixed, language-neutral anchors in a fixed order.
  got="$(anchors "$readme" | paste -sd ' ' -)"
  if [ "$got" = "$want" ]; then pass "$readme anchors: $got"; else fail "$readme anchors: got '$got', want '$want'"; fi

  # Every relative link and image exists.
  missing=""
  while IFS= read -r t; do
    case "$t" in http://*|https://*|mailto:*|\#*) continue ;; esac
    path="${t%%#*}"
    [ -e "$path" ] || missing="$missing $t"
  done < <(targets "$readme")
  if [ -z "$missing" ]; then pass "$readme relative links exist"; else fail "$readme broken links:$missing"; fi

  # Same-file anchors used by links exist.
  bad=""
  while IFS= read -r t; do
    case "$t" in \#*) anchors "$readme" | grep -qx "${t#\#}" || bad="$bad $t" ;; esac
  done < <(targets "$readme" | grep -E '^#(install|first-launch|updates|verify|uninstall)$' || true)
  if [ -z "$bad" ]; then pass "$readme section links resolve"; else fail "$readme section links missing:$bad"; fi

  # Every image has non-empty alt text.
  noalt="$(visible "$readme" | perl -ne 'print "$1\n" while /!\[\s*\]\(([^)]+)\)/g; print "$1\n" while /<img(?![^>]*\salt="[^"]+")[^>]*\ssrc="([^"]+)"/g')"
  if [ -z "$noalt" ]; then pass "$readme images have alt text"; else fail "$readme images without alt text: $noalt"; fi
done

# Every image in docs/images/readme/ is referenced and at most 400 KB (AC-10).
all_targets="$(for r in $readmes; do targets "$r"; done)"
count=0
for img in "$images"/*.png "$images"/*.jpg "$images"/*.gif; do
  [ -e "$img" ] || continue
  count=$((count + 1))
  if printf '%s\n' "$all_targets" | grep -qxF "$img"; then pass "$img referenced"; else fail "$img is not referenced by a README"; fi
  size="$(wc -c <"$img" | tr -d ' ')"
  if [ "$size" -le "$max_bytes" ]; then pass "$img $size bytes"; else fail "$img is $size bytes (max $max_bytes)"; fi
done
[ "$count" -gt 0 ] || pass "no README images yet (owner shots, SPEC-0023 §3.6)"

# AC-14: the release-notes fragment exists and links only to existing anchors.
if [ -f "$fragment" ]; then
  pass "$fragment exists"
  links="$(grep -oE 'README(\.pt-BR)?\.md#[a-z-]+' "$fragment" | sort -u || true)"
  [ -n "$links" ] || fail "$fragment links to no README anchor"
  for link in $links; do
    if anchors "${link%%#*}" | grep -qx "${link#*#}"; then pass "$fragment → $link"; else fail "$fragment → $link: no such anchor"; fi
  done
else
  fail "$fragment is missing"
fi

if [ "$failures" -gt 0 ]; then echo "$failures check(s) failed"; exit 1; fi
echo "all README checks passed"
