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
# 900) until that file exists, prints its first line and deletes it, so another
# process can drive the script while the owner does the clicks.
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
