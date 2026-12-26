#!/usr/bin/env bash
# Idle CPU and memory of Breathbar on Linux (SPEC-0033 §3.10, NFR-1): started as
# at login, panel closed, 10 minutes. No administrator rights.
#
#   scripts/measure-idle-linux.sh [program] [opened]
#
# Without a program it measures the installed one. With "opened" it first asks you
# to open and close the panel once, because the page then has more in memory.
# SAMPLES=121 INTERVAL=5 by default; the first sample is only the start of the count.
set -euo pipefail

samples="${SAMPLES:-121}"
interval="${INTERVAL:-5}"
settle="${SETTLE:-60}"
program=
opened=
for arg in "$@"; do
  if [ "$arg" = opened ]; then opened=1; else program="$arg"; fi
done
program="${program:-$(command -v breathbar || true)}"
if [ ! -x "$program" ]; then
  echo "error: no program to measure; give its path as the first argument" >&2
  exit 1
fi
if pgrep -x breathbar >/dev/null; then
  echo "error: Breathbar is already open; quit it first" >&2
  exit 1
fi

ticks="$(getconf CLK_TCK)"
work="$(mktemp -d)"
"$program" --login >/dev/null 2>&1 &
root=$!
# Ends only the copy that this script started.
trap '{ kill "$root" && wait "$root"; } 2>/dev/null || true; rm -rf "$work"' EXIT

echo "Waiting $settle s for the start to settle…"
sleep "$settle"
kill -0 "$root" 2>/dev/null || { echo "error: Breathbar closed by itself" >&2; exit 1; }
if [ -n "$opened" ]; then
  read -r -p "Open the panel, close it again, then press Enter. "
  sleep 10
fi

# "pid parent start-time cpu-ticks" of every process. The name can hold spaces
# and brackets, so the fields count from the last bracket.
processes() {
  cat /proc/[0-9]*/stat 2>/dev/null | awk '
    { pid = $1; sub(/^.*\) /, ""); print pid, $2, $20, $12 + $13 }' || true
}

# The lines of Breathbar and everything it started.
family() {
  awk -v root="$1" '
    { parent[$1] = $2; line[$1] = $0 }
    END {
      if (!(root in line)) exit
      for (pid in line) {
        for (up = pid; up in parent && up != root; up = parent[up]) if (++steps > 1e6) exit
        if (up == root) print line[pid]
      }
    }'
}

# The kind of a process: the file name of its program, such as WebKitWebProcess.
kind() {
  local file
  file="$(readlink "/proc/$1/exe" 2>/dev/null || true)"
  file="${file% (deleted)}"
  file="${file##*/}"
  echo "${file// /_}"
}

# "kind all anonymous" for each process, in kB: its share of the memory, and the
# part of it that comes from no file. "unknown" when the kernel does not tell.
memory() {
  local pid name
  for pid in "$@"; do
    name="$(kind "$pid")"
    { cat "/proc/$pid/smaps_rollup" 2>/dev/null || true; } | awk -v name="${name:-unknown}" '
      BEGIN { all = anonymous = "unknown" }
      $1 == "Pss:" { all = $2 }
      $1 == "Pss_Anon:" { anonymous = $2 }
      END { print name, all, anonymous }'
  done
}

echo "Measuring for $(((samples - 1) * interval)) s…"
for n in $(seq "$samples"); do
  [ "$n" = 1 ] || sleep "$interval"
  now="$(date +%s.%N)"
  processes | family "$root" >"$work/now"
  [ -s "$work/now" ] || { echo "error: Breathbar closed by itself" >&2; exit 1; }
  # shellcheck disable=SC2046 # one word for each process
  memory $(awk '{ print $1 }' "$work/now") >"$work/kinds"
  # The sum of all; "unknown" when one is missing.
  kb="$(awk '$2 == "unknown" { missing = 1 } { sum += $2 } END { print missing ? "unknown" : sum }' "$work/kinds")"
  [ "$kb" = unknown ] || awk -v n="$n" '{ print n, $0 }' "$work/kinds" >>"$work/memory"
  # A process that ends between two samples takes its last seconds with it.
  awk -v now="$now" -v kb="$kb" '{ print now, kb, $1 "-" $3, $4 }' "$work/now" >>"$work/all"
done

awk -v ticks="$ticks" '
  function verdict(ok) { return ok ? "PASS" : "FAIL" }
  # One block of lines for each sample.
  $1 != time {
    if (time == "") first = $1
    time = $1; n++
    if ($2 != "unknown") { memory += $2; known++ }
    if (NF < 4) broken = 1
  }
  {
    # New since the last sample: all of its time belongs to this run.
    if (n > 1) used += $4 - (($3 in last) ? last[$3] : 0)
    last[$3] = $4
    count[$3] = 1
  }
  END {
    for (p in count) processes++
    seconds = time - first
    printf "Processes seen: %d\n", processes
    if (broken || seconds <= 0) print "CPU: unknown"
    else {
      cpu = 100 * used / ticks / seconds
      printf "%s  CPU %.3f %% of one core (< 1 %%)\n", verdict(cpu < 1), cpu
    }
    if (!known) print "Memory: unknown"
    else {
      mb = memory / known / 1024
      printf "%s  memory %.1f MB, sum of Pss, %d of %d samples (< 150 MB)\n", verdict(mb < 150), mb, known, n
    }
  }' "$work/all"

# Where the memory is: the average of each kind over the samples of the sum above.
if [ -s "$work/memory" ]; then
  awk '
    $1 != last { last = $1; samples++ }
    {
      all[$2] += $3
      if ($4 == "unknown") hidden[$2] = 1; else anonymous[$2] += $4
    }
    END {
      for (kind in all) {
        part = "unknown"
        if (!(kind in hidden)) part = sprintf("%.1f MB", anonymous[kind] / samples / 1024)
        printf "  %-24s %6.1f MB, anonymous: %s\n", kind, all[kind] / samples / 1024, part
      }
    }' "$work/memory" | sort
fi

# shellcheck disable=SC1091
system="$(. /etc/os-release 2>/dev/null && echo "${PRETTY_NAME:-}" || true)"
webview=
for query in \
  "dpkg-query -W -f \${Version} libwebkit2gtk-4.1-0" \
  "rpm -q --qf %{VERSION} webkit2gtk4.1" \
  "pacman -Q webkit2gtk-4.1"; do
  command -v "${query%% *}" >/dev/null || continue
  webview="$($query 2>/dev/null || true)"
  [ -z "$webview" ] || break
done
echo "System: ${system:-unknown}, kernel $(uname -r), session ${XDG_SESSION_TYPE:-unknown}"
echo "Web view: WebKitGTK ${webview:-unknown}"
