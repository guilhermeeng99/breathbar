# Shared helpers for the release scripts (SPEC-0021, NFR-9, FR-65).
# Source it from bash (3.2 compatible); it defines functions and variables only.
# Works on macOS and on the Linux `verify` runner.

release_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
release_conf="$release_root/src-tauri/tauri.conf.json"
release_product="Breathbar"
release_arch="aarch64"
# X.Y.Z or X.Y.Z-rc.N (SPEC-0021 §3.3); the only prerelease form allowed.
release_version_re='^[0-9]+\.[0-9]+\.[0-9]+(-rc\.[0-9]+)?$'

die() { echo "error: $*" >&2; exit 1; }
info() { echo "==> $*"; }

# asset_name <version> <suffix>: Breathbar_<v>_aarch64.<suffix> (SPEC-0021 §3.7).
asset_name() { printf '%s_%s_%s.%s' "$release_product" "$1" "$release_arch" "$2"; }

# updater_tgz <dir> <out>: the updater archive of <dir>/Breathbar.app, made
# with `tar` (SPEC-0021 §3.7): one top-level Breathbar.app directory (the
# updater skips the first path component, SPEC-0022 §3.1-5), no AppleDouble
# files, xattrs, ACLs or flags, root-owned entries. macOS (bsdtar) only. The
# single recipe shared by package.sh and SPEC-0022's fixture and e2e scripts.
updater_tgz() {
  COPYFILE_DISABLE=1 tar -czf "$2" \
    --no-xattrs --no-mac-metadata --no-acls --no-fflags \
    --uid 0 --gid 0 --uname root --gname wheel -C "$1" "$release_product.app"
}

# bundle_dir: ${CARGO_TARGET_DIR:-src-tauri/target}/release/bundle, absolute;
# a relative CARGO_TARGET_DIR is resolved against src-tauri/, as cargo does.
bundle_dir() {
  local t="${CARGO_TARGET_DIR:-}"
  if [[ -z "$t" ]]; then t="$release_root/src-tauri/target"
  elif [[ "$t" != /* ]]; then t="$release_root/src-tauri/$t"; fi
  printf '%s/release/bundle' "$t"
}

# b64d: base64 decode stdin (GNU and macOS both take -d).
b64d() { base64 -d 2>/dev/null; }

# hex_at <offset> <count>: hex of <count> bytes of stdin starting at <offset>.
hex_at() { od -An -tx1 -j "$1" -N "$2" | tr -d ' \n'; }

# pubkey_keynum <pubkey string>: the 8-byte key number (hex) of a tauri
# updater public key (the `.pub` content: base64 of the minisign key box).
# Fails unless line 1 is an "untrusted comment:" and line 2 decodes to exactly
# 42 bytes starting with "Ed" (SPEC-0021 §3.6, SPEC-0022 AC-1 decoder rules).
pubkey_keynum() {
  local text line2 n
  text="$(printf '%s' "$1" | b64d)" || return 1
  [[ "$(printf '%s\n' "$text" | sed -n 1p)" == "untrusted comment:"* ]] || return 1
  line2="$(printf '%s\n' "$text" | sed -n 2p)"
  [[ -n "$line2" ]] || return 1
  n="$(printf '%s' "$line2" | b64d | wc -c | tr -d ' ')"
  [[ "$n" == 42 ]] || return 1
  [[ "$(printf '%s' "$line2" | b64d | hex_at 0 2)" == 4564 ]] || return 1 # "Ed"
  printf '%s' "$line2" | b64d | hex_at 2 8
}

# keynum_id <hex>: the key number as minisign prints it (little-endian, upper case).
keynum_id() { printf '%s' "$1" | sed 's/../& /g' | awk '{ for (i = NF; i > 0; i--) printf "%s", toupper($i) }'; }

# sig_keynum <sig file>: key number of a tauri `.sig` (base64 of a minisign
# signature; line 2 = algorithm (2 bytes) + key number (8) + signature (64)).
sig_keynum() {
  local line2
  line2="$(b64d <"$1" | sed -n 2p)"
  [[ -n "$line2" ]] || return 1
  printf '%s' "$line2" | b64d | hex_at 2 8
}

# sig_trusted_comment <sig file>: the trusted comment line, without its prefix.
sig_trusted_comment() { b64d <"$1" | sed -n 's/^trusted comment: //p'; }

# conf_pubkey [tauri.conf.json]: plugins.updater.pubkey, empty if absent.
conf_pubkey() { jq -r '.plugins.updater.pubkey // ""' "${1:-$release_conf}"; }

# repo_url: Cargo.toml [package] repository (https://github.com/<owner>/<repo>).
repo_url() {
  awk '/^\[/{sec=$0} sec=="[package]" && /^repository *=/{gsub(/^repository *= *"|"$/,""); print; exit}' \
    "$release_root/src-tauri/Cargo.toml"
}

# changelog_section <version> [file]: body of "## [<version>] - …" (or
# "## [Unreleased]" when version is "Unreleased"), up to the next "## ".
changelog_section() {
  awk -v v="$1" '
    index($0, "## [" v "]") == 1 { on = 1; next }
    on && /^## / { exit }
    on { print }
  ' "${2:-$release_root/CHANGELOG.md}" | awk 'NF { last = NR } { line[NR] = $0 } END { s = 0; for (i = 1; i <= last; i++) { if (!s && line[i] !~ /[^[:space:]]/) continue; s = 1; print line[i] } }'
}
