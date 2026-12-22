#!/usr/bin/env bash
# SPEC-0023 §3.5, §3.11 (AC-1, AC-10, AC-14) and SPEC-0028 §3.8: guards for the
# READMEs and the install guides they link to (docs/install.md, .pt-BR.md).
# Runs on Linux (CI Frontend) and macOS. Text inside HTML comments is ignored
# (sections and images hidden until they apply, SPEC-0023 §3.6, §3.7).
set -euo pipefail
cd "$(dirname "$0")/.."
readmes="README.md README.pt-BR.md"
guides="docs/install.md docs/install.pt-BR.md"
images=docs/images/readme fragment=packaging/release-notes-install.md
want="install manual-install first-launch updates verify uninstall"
max_bytes=409600
oneliner="curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash"
verify_cmd="codesign --verify --strict --deep -R='identifier \"io.github.guilhermeeng99.breathbar\" and certificate root = H\"837aebe81bc46485be5924fcbf434da4593345fa\"' /Applications/Breathbar.app && echo 'signature OK'"
failures=0
pass() { echo "PASS  $*"; }
fail() { echo "FAIL  $*"; failures=$((failures + 1)); }
visible() { perl -0777 -pe 's/<!--.*?-->//gs' "$1"; }
# targets <file>: every Markdown link/image target, <img src> and <source srcset>, one per line.
targets() {
  visible "$1" | perl -ne 'while (/\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g) { print "$1\n" } while (/<img[^>]*\ssrc="([^"]+)"/g) { print "$1\n" } while (/<source[^>]*\ssrcset="([^"\s]+)"/g) { print "$1\n" }'
}
anchors() { visible "$1" | sed -n 's/^<a id="\([a-z-]*\)"><\/a>$/\1/p'; }

for readme in $readmes $guides; do
  # AC-1: fixed, language-neutral anchors in a fixed order.
  got="$(anchors "$readme" | paste -sd ' ' -)"
  if [ "$got" = "$want" ]; then pass "$readme anchors: $got"; else fail "$readme anchors: got '$got', want '$want'"; fi

  # §3.11: the terminal one-liner is the first command of Install, and the
  # DMG is not offered there (it belongs to Manual install).
  first="$(visible "$readme" | awk '/^<a id="install"><\/a>$/{f=1} f&&/^```/{getline; print; exit}')"
  if [ "$first" = "$oneliner" ]; then pass "$readme Install starts with the one-liner"; else fail "$readme Install must start with the one-liner, got '$first'"; fi
  if visible "$readme" | awk '/^<a id="install"><\/a>$/{f=1} /^<a id="manual-install"><\/a>$/{f=0} f' | grep -q '\.dmg'; then
    fail "$readme Install mentions a .dmg before Manual install"
  else pass "$readme Install offers no DMG"; fi

  # §3.11: Manual install and Verify check the signature with a real
  # `codesign --verify -R=<pinned DR>` that prints "signature OK", not with
  # `codesign -d -r-` (which only prints the stored requirement).
  # They live in the guides; the READMEs only link there (SPEC-0028 §3.8).
  case "$readme" in docs/*) sections="manual-install verify" ;; *) sections="" ;; esac
  for sec in $sections; do
    if visible "$readme" | awk -v s="$sec" '$0=="<a id=\""s"\"></a>"{f=1; next} /^<a id="[a-z-]*"><\/a>$/{f=0} f' | grep -qF "$verify_cmd"; then
      pass "$readme $sec has the codesign --verify command"
    else fail "$readme $sec must contain: $verify_cmd"; fi
  done

  # Every relative link and image exists, and so does its anchor in a guide.
  missing=""
  dir="$(dirname "$readme")"
  while IFS= read -r t; do
    case "$t" in http://*|https://*|mailto:*|\#*) continue ;; esac
    path="${t%%#*}"
    [ -e "$dir/$path" ] || missing="$missing $t"
    case "$t" in
      *install.md\#*|*install.pt-BR.md\#*) anchors "$dir/$path" | grep -qx "${t#*\#}" || missing="$missing $t" ;;
    esac
  done < <(targets "$readme")
  if [ -z "$missing" ]; then pass "$readme relative links exist"; else fail "$readme broken links:$missing"; fi

  # Same-file anchors used by links exist.
  bad=""
  while IFS= read -r t; do
    case "$t" in \#*) anchors "$readme" | grep -qx "${t#\#}" || bad="$bad $t" ;; esac
  done < <(targets "$readme" | grep -E '^#(install|manual-install|first-launch|updates|verify|uninstall)$' || true)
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
  if grep -qF 'codesign --verify' "$fragment" && ! grep -qF 'codesign -d -r-' "$fragment"; then
    pass "$fragment verifies with codesign --verify"
  else fail "$fragment must verify with codesign --verify, not codesign -d -r-"; fi
  links="$(grep -oE '(README|docs/install)(\.pt-BR)?\.md#[a-z-]+' "$fragment" | sort -u || true)"
  [ -n "$links" ] || fail "$fragment links to no install guide anchor"
  for link in $links; do
    if anchors "${link%%#*}" | grep -qx "${link#*#}"; then pass "$fragment → $link"; else fail "$fragment → $link: no such anchor"; fi
  done
else
  fail "$fragment is missing"
fi

if [ "$failures" -gt 0 ]; then echo "$failures check(s) failed"; exit 1; fi
echo "all README checks passed"
