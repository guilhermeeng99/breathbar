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
