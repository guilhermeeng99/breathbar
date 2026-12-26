#!/usr/bin/env bash
# SPEC-0035 §3.6: the version of a preview, X.Y.Z-preview.N, with N the number of the
# run. Writes preview.conf.json (not tracked) for `bun tauri build --config` and prints
# the version. No tracked file changes.
# Usage: GITHUB_RUN_NUMBER=<N> scripts/preview/version.sh
set -euo pipefail
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

version="$(preview_version "$preview_root/package.json" "${GITHUB_RUN_NUMBER:-}")"
printf '{"version": "%s"}\n' "$version" >"$preview_root/preview.conf.json"
printf '%s\n' "$version"
