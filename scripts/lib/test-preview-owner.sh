# The part of scripts/test-preview.sh that runs scripts/preview/prerelease.sh, with a
# fake `gh` and a fake `curl` first in PATH. Sourced; uses `check`, `$work`, `$good`, …

state="$work/state"
calls="$state/calls"
bin="$work/bin"
mkdir -p "$bin"

cat >"$bin/gh" <<'E2'
#!/usr/bin/env bash
# Answers from $STATE, notes every call, and refuses what it does not know.
set -euo pipefail
echo "$GH_REPO: $*" >>"$STATE/calls"
case "$1 $2" in
  "api repos/guilhermeeng99/breathbar/actions/runs/4242") cat "$STATE/run.json" ;;
  "api repos/guilhermeeng99/breathbar/git/matching-refs/tags/"*) cat "$STATE/tags" ;;
  "run download") cp -R "$STATE/artifact" "$7" ;;
  "release view")
    if [ -f "$STATE/release.json" ]; then cat "$STATE/release.json"; else
      cat "$STATE/view-error" >&2
      exit 1
    fi ;;
  "release create") cp "$STATE/created.json" "$STATE/release.json"
    [ ! -f "$STATE/create-error" ] || exit 1 ;;
  "release edit") [ ! -f "$STATE/edit-error" ] || exit 1
    [ ! -f "$STATE/latest-after" ] || cp "$STATE/latest-after" "$STATE/latest" ;;
  "release delete") rm "$STATE/release.json" ;;
  *) echo "fake gh: unknown call: $*" >&2; exit 99 ;;
esac
E2
cat >"$bin/curl" <<'E2'
#!/usr/bin/env bash
# GitHub's two addresses of "latest", as a Mac sees them.
set -euo pipefail
out=""
for address in "$@"; do [ "${previous:-}" != -o ] || out="$address"; previous="$address"; done
base=https://github.com/guilhermeeng99/breathbar/releases
case "$address" in
  "$base/latest") printf '%s/tag/%s' "$base" "$(cat "$STATE/latest")" ;;
  "$base/latest/download/latest.json") cp "$STATE/latest.json" "$out" ;;
  "$base/tag/preview-7" | "$base/download/preview-7/"*)
    [ ! -f "$STATE/offline" ] || exit 6
    if grep -qxF "${address##*/}" "$STATE/public"; then printf 200; else printf 404; fi ;;
  *) echo "fake curl: $address" >&2; exit 99 ;;
esac
E2
chmod +x "$bin/gh" "$bin/curl"
cat >"$work/terminal.py" <<'E2'
"""terminal.py <typed> <command…>: runs the command in a terminal where somebody types."""
import os, pty, sys

pid, terminal = pty.fork()
if pid == 0:
    os.execvp(sys.argv[2], sys.argv[2:])
os.write(terminal, (sys.argv[1] + "\n").encode())
seen = b""
while True:
    try:
        part = os.read(terminal, 4096)
    except OSError:  # Linux: the other side closed
        break
    if not part:
        break
    seen += part
_, status = os.waitpid(pid, 0)
sys.stdout.write(seen.decode(errors="replace").replace("\r\n", "\n"))
sys.exit(os.WEXITSTATUS(status) if os.WIFEXITED(status) else 98)
E2

# A repository with v1.0.1 as the latest release, a green run 7 and no preview yet.
fresh() {
  rm -rf "$state"
  mkdir -p "$state"
  cp -R "$good" "$state/artifact"
  printf '%s' "$good_run" >"$state/run.json"
  printf '%s' "$release" >"$state/created.json"
  echo "release not found" >"$state/view-error"
  echo v1.0.1 >"$state/latest"
  cp "$latest" "$state/latest.json"
  echo refs/tags/preview-70 >"$state/tags"
  : >"$calls"
}
script="$work/repo/scripts/preview/prerelease.sh"
owner() { # <typed> <args…>: in a terminal; sets $out and $st
  st=0
  out="$(PATH="$bin:$PATH" STATE="$state" python3 "$work/terminal.py" "$1" "$script" "${@:2}" 2>&1)" || st=$?
}
agent() { # <args…>: without a terminal
  st=0
  out="$(PATH="$bin:$PATH" STATE="$state" "$script" "$@" 2>&1 </dev/null)" || st=$?
}
works() { [ "$st" = 0 ] || { echo "status $st: $out"; return 1; }; }
says() { [[ "$out" == *"$1"* ]] || { echo "status $st: $out"; return 1; }; }
stops() { [ "$st" = 1 ] && says "$1"; }
called() { grep -qxF "guilhermeeng99/breathbar: $1" "$calls" || { cat "$calls"; return 1; }; }
# No call that changes anything on GitHub.
changed_nothing() { ! grep -E ': release (create|edit|delete)' "$calls"; }

echo "--- prerelease.sh without a terminal"
for args in "draft 4242" "publish preview-7" "delete preview-7"; do
  fresh
  printf '%s' "$release" >"$state/release.json"
  # shellcheck disable=SC2086
  agent $args
  check "$args" stops "needs a terminal"
  check "... calls nothing" [ ! -s "$calls" ]
done
fresh; agent check
check "check" works
check "... needs no account" [ ! -s "$calls" ]
echo preview-7 >"$state/latest"; agent check
check "check with a preview as the latest" stops "gh release edit preview-7 --draft"
for args in "" "check now" "draft" "publish" "delete" "repair preview-7" "publish preview-7 --yes"; do
  fresh
  # shellcheck disable=SC2086
  agent $args
  check "wrong words: '$args'" stops "usage:"
done

echo "--- prerelease.sh draft"
fresh; owner "" draft 4242
check "makes a draft" works
create="$(grep ': release create' "$calls" || true)"
check "... a pre-release of the commit, never the latest" \
  grep -qF "release create preview-7 --draft --prerelease --latest=false --target $sha " <<<"$create"
check "... with five files" [ "$(grep -o 'files/[^ ]*' <<<"$create" | wc -l | tr -d ' ')" = 5 ]
check "... and says how to go on" says "prerelease.sh publish preview-7"
check "... and does not publish" [ -z "$(grep ': release edit' "$calls" || true)" ]
refused_draft() { # <name> <words>
  owner "" draft 4242
  check "$1" stops "$2"
  check "... makes nothing" changed_nothing
}
fresh; printf '%s' "$release" >"$state/release.json"; refused_draft "the release exists" "the release preview-7 exists"
fresh; echo refs/tags/preview-7 >>"$state/tags"; refused_draft "the tag exists" "the tag preview-7 exists"
fresh; echo "HTTP 502" >"$state/view-error"; refused_draft "GitHub does not answer" "HTTP 502"
fresh; run_with '.conclusion = "failure"' >"$state/run.json"; refused_draft "a failed run" "not a green Preview run"
fresh; printf 'x' >>"$state/artifact/Breathbar_${v}_amd64.deb"; refused_draft "a changed file" "does not match"
fresh; touch "$state/artifact/latest.json"; refused_draft "a latest.json" "must be exactly"
fresh; owner "" draft preview-7
check "a tag in place of a run" stops "usage:"
# The AppImage, the largest file, did not come through; gh keeps the draft.
half() { release_with '(.assets[] | select(.name | endswith(".AppImage"))) |= (.state = "starter" | .size = 0)'; }
fresh; half >"$state/created.json"; touch "$state/create-error"; owner "" draft 4242
check "an upload that failed" stops "prerelease.sh delete preview-7"
check "... does not say how to publish" [ "$(grep -c "prerelease.sh publish" <<<"$out")" = 0 ]
fresh; half >"$state/created.json"; owner "" draft 4242
check "a file with no content, and no error" stops "prerelease.sh delete preview-7"
check "... says what is there" says "not every file was uploaded"

echo "--- prerelease.sh publish"
ready() { fresh; printf '%s' "$release" >"$state/release.json"; }
ready; owner preview-7 publish preview-7
check "publishes" works
check "... as a pre-release, never the latest" called "release edit preview-7 --draft=false --prerelease --latest=false"
refused_publish() { # <name> <words> <typed> <tag>
  owner "$3" publish "$4"
  check "$1" stops "$2"
  check "... changes nothing" changed_nothing
}
for typed in "" y yes preview-8 "preview-7 "x; do
  ready; refused_publish "typed '$typed'" "nothing was changed" "$typed" preview-7
done
ready; refused_publish "a v tag" "not a preview tag" v1.0.1 v1.0.1
ready; release_with '.isDraft = false' >"$state/release.json"
refused_publish "published already" "not a draft and a pre-release" preview-7 preview-7
ready; release_with '.assets += [{name: "latest.json"}]' >"$state/release.json"
refused_publish "a latest.json" "must be exactly" preview-7 preview-7
ready; half >"$state/release.json"
refused_publish "a file that was not uploaded" "not every file was uploaded" preview-7 preview-7
ready; echo preview-6 >"$state/latest"
refused_publish "Macs read a preview already" "gh release edit preview-6 --draft" preview-7 preview-7
ready; echo preview-7 >"$state/latest-after"; owner preview-7 publish preview-7
check "Macs read the preview afterwards" stops "gh release edit preview-7 --draft"
ready; touch "$state/edit-error"; owner preview-7 publish preview-7
check "GitHub gives an error" stops "prerelease.sh check"

echo "--- prerelease.sh delete"
published() { fresh; release_with '.isDraft = false' >"$state/release.json"; echo refs/tags/preview-7 >>"$state/tags"; }
published; owner preview-7 delete preview-7
check "deletes a preview and its tag" works
check "... only that one" called "release delete preview-7 --yes --cleanup-tag"
ready; owner preview-7 delete preview-7
check "deletes a draft" works
check "... which has no tag" called "release delete preview-7 --yes"
ready; half >"$state/release.json"; owner preview-7 delete preview-7
check "deletes a draft that is not complete" works
refused_delete() { # <name> <words> <typed> <tag>
  owner "$3" delete "$4"
  check "$1" stops "$2"
  check "... deletes nothing" changed_nothing
}
published; refused_delete "v1.0.1" "not a preview tag" v1.0.1 v1.0.1
published; release_with '.isDraft = false | .isPrerelease = false' >"$state/release.json"
refused_delete "a full release" "neither a draft" preview-7 preview-7
published; refused_delete "another word" "nothing was changed" yes preview-7
fresh; refused_delete "no such preview" "neither a draft" preview-7 preview-7
published; echo v1.0.1-rc.1 >"$state/latest"
refused_delete "Macs read something else" "not vX.Y.Z" preview-7 preview-7
