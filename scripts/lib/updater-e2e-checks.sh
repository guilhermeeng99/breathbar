# Log checks and the wait loop of scripts/updater-e2e.sh (SPEC-0022 §3.8),
# kept apart so src/test/updater-e2e-checks.test.ts can run them on canned
# logs. Source it from bash after a `die`; it defines functions only.

# stdin: the log written since the AC-12 launch. True once 0.0.1 has started.
log_relaunched() { grep "Breathbar 0.0.1 started" >/dev/null; }

# stdin: the same log. True once 0.0.1 has logged a sampler tick after its
# start line; 0.0.0's own debug samples, earlier in the log, do not count.
# (`grep >/dev/null`, not `grep -q`: reading to the end avoids a SIGPIPE
# upstream, which pipefail would turn into a miss.)
log_sampled_after_start() {
  sed -n '/Breathbar 0\.0\.1 started/,$p' | grep "sampler: sample" >/dev/null
}

# Runs <command…> once a second until it succeeds; `die <message>` once
# <secs> have passed.
wait_until() { # wait_until <secs> <message> <command…>
  local limit=$((SECONDS + $1)) msg="$2"
  shift 2
  until "$@"; do
    ((SECONDS < limit)) || die "$msg"
    sleep 1
  done
}

# stdin: the log written since the owner-mode relaunch (AC-15). Prints the
# first `privacy: fda=<State>` value logged after "Breathbar 0.0.1 started"
# (SPEC-0019's launch probe: Granted, Denied or Unknown); prints nothing and
# fails when 0.0.1 has not logged one yet.
log_fda_after_update() {
  local state
  state="$(sed -n '/Breathbar 0\.0\.1 started/,$p' \
    | sed -n 's/.*privacy: fda=\([A-Za-z]*\).*/\1/p' | head -1)" || true
  [[ -n "$state" ]] || return 1
  printf '%s\n' "$state"
}

# Owner-mode prompts (AC-15). Prints <prompt> on stderr and the owner's reply
# on stdout: one line from stdin by default; with
# BREATHBAR_E2E_AUTOCONTINUE_FILE=<path>, waits (1 s polls, <secs>, default
# 900) until that file exists, prints its first line and deletes it, so an agent
# the owner asked to drive the run can pass on the owner's answers (§3.8).
# Write the reply atomically (`printf 'y\n' >"$f.tmp" && mv "$f.tmp" "$f"`):
# the file counts as soon as it exists, so a plain `echo y >"$f"` can be read
# while still empty. updater-e2e.sh removes a stale file before it installs.
owner_reply() { # owner_reply <prompt> [secs]
  local prompt="$1" secs="${2:-900}" file="${BREATHBAR_E2E_AUTOCONTINUE_FILE:-}" reply=""
  if [[ -z "$file" ]]; then
    printf '%s' "$prompt" >&2
    IFS= read -r reply || [[ -n "$reply" ]] || die "no reply on stdin (closed)"
  else
    printf '%s(waiting for %s)\n' "$prompt" "$file" >&2
    wait_until "$secs" "no $file within $secs s" test -e "$file"
    IFS= read -r reply <"$file" || true
    rm -f "$file"
  fi
  printf '%s\n' "$reply"
}

# yes_reply <reply>: true for y/yes/s/sim (any case), false otherwise.
yes_reply() {
  case "$(printf '%s' "$1" | tr '[:upper:]' '[:lower:]' | tr -d '[:space:]')" in
    y | yes | s | sim) return 0 ;;
    *) return 1 ;;
  esac
}

# Log position, rotation-safe (the app log rotates at 5 MB by renaming the file
# to <name>_<date>.log, which keeps its inode). log_mark <file> prints
# "<inode> <size>" (0 0 when missing); log_since <file> <inode> <size> prints
# what was written after the mark: the rest of the marked file, found by inode
# among its rotated siblings if it moved, then the whole current file.
file_inode() { ls -di "$1" 2>/dev/null | awk '{print $1}'; }
log_mark() { # log_mark <file>
  if [[ -e "$1" ]]; then printf '%s %s\n' "$(file_inode "$1")" "$(wc -c <"$1" | tr -d ' ')"; else echo "0 0"; fi
}
log_since() { # log_since <file> <inode> <size>
  local file="$1" inode="$2" size="$3" old=""
  if [[ "$(file_inode "$file")" == "$inode" ]]; then
    tail -c +"$((size + 1))" "$file" 2>/dev/null || true
    return 0
  fi
  for old in "${file%.log}"_*.log; do
    if [[ -e "$old" && "$(file_inode "$old")" == "$inode" ]]; then
      tail -c +"$((size + 1))" "$old" 2>/dev/null || true
      break
    fi
  done
  cat "$file" 2>/dev/null || true
}
