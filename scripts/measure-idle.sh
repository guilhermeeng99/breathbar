#!/usr/bin/env bash
# SPEC-0004 AC-7/AC-8 (NFR-1, NFR-2): idle CPU and memory of the release bundle,
# panel never opened, 10 minutes. Launches the bundle through LaunchServices
# (`open -n`), checks Breathbar is its own responsible process, adds the WebKit
# processes Breathbar is responsible for, samples them with top and footprint,
# then quits the instance it started.
# Usage: scripts/measure-idle.sh [VAR=value ...]   (passed with open --env)
#        SAMPLES=121 INTERVAL=5 by default (top -l 121 -s 5; sample 1 dropped).
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
bundle="$root/src-tauri/target/release/bundle/macos/Breathbar.app"
exe="$bundle/Contents/MacOS/breathbar"
log_file="$HOME/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log"
samples="${SAMPLES:-121}"
interval="${INTERVAL:-5}"

if [[ ! -x "$exe" ]]; then
  echo "error: no release bundle at $bundle; run \`bun tauri build\` first" >&2
  exit 1
fi
if pgrep -f "Breathbar.app/Contents/MacOS/breathbar" >/dev/null; then
  echo "error: Breathbar is already running; quit it first so the pid is unambiguous" >&2
  exit 1
fi

echo "Building the responsible-pid printer…"
mkdir -p "$root/dist"
(cd "$root/src-tauri" && cargo test --locked --lib --no-run --quiet)
# Prints "BBRESP <pid> <responsible pid>" for each pid given.
responsible() {
  (cd "$root/src-tauri" && BREATHBAR_PIDS="$*" cargo test --locked --lib --quiet \
    sampler::live_tests::print_responsible_pids -- --ignored --exact --nocapture 2>/dev/null) |
    awk '$1 == "BBRESP" {print $2, $3}'
}

env_args=()
for kv in "$@"; do env_args+=(--env "$kv"); done
log_start="$(wc -l <"$log_file" 2>/dev/null || echo 0)"
echo "Launching $bundle ${*:-}"
open -n ${env_args[@]+"${env_args[@]}"} "$bundle"
sleep 10
pid="$(pgrep -n -f "$exe" || true)"
if [[ -z "$pid" ]]; then
  echo "error: Breathbar did not start" >&2
  exit 1
fi
trap 'kill "$pid" 2>/dev/null || true' EXIT

read -r _ self_resp < <(responsible "$pid")
if [[ "${self_resp:-}" != "$pid" ]]; then
  echo "error: responsibility($pid) = ${self_resp:-?}, not Breathbar itself; was it launched from a shell?" >&2
  exit 1
fi
echo "responsibility($pid) == $pid: OK"

pids=("$pid")
webkit="$(pgrep -f "com.apple.WebKit" | tr '\n' ' ' || true)"
if [[ -n "$webkit" ]]; then
  while read -r p r; do
    [[ "$r" == "$pid" ]] && pids+=("$p")
  done < <(responsible $webkit)
fi
echo "pid set: ${pids[*]}"

tmp="$(mktemp -d)"
pid_args=()
for p in "${pids[@]}"; do pid_args+=(-pid "$p"); done
echo "Sampling: top -l $samples -s $interval (about $(((samples - 1) * interval / 60)) min)…"
top -l "$samples" -s "$interval" "${pid_args[@]}" -stats pid,command,cpu,mem,power >"$tmp/top"

echo
echo "Per-pid CPU (mean of samples 2..$samples) and footprint:"
total_cpu=0
total_fp=0
for p in "${pids[@]}"; do
  cpu="$(awk -v p="$p" '
    $1 == "PID" { n++ }
    n > 1 && $1 == p { sum += $3; k++ }
    END { printf "%.3f", (k ? sum / k : 0) }' "$tmp/top")"
  fp="$(footprint -p "$p" -f bytes 2>/dev/null | sed -n 's/.*Footprint: \([0-9]*\) B.*/\1/p' | head -1)"
  fp="${fp:-0}"
  cmd="$(ps -o comm= -p "$p" | awk -F/ '{print $NF}')"
  printf '  %-7s %-40s cpu=%6s%%  footprint=%6.1f MB\n' "$p" "$cmd" "$cpu" "$(awk -v b="$fp" 'BEGIN {print b / 1048576}')"
  total_cpu="$(awk -v a="$total_cpu" -v b="$cpu" 'BEGIN {print a + b}')"
  total_fp=$((total_fp + fp))
done
total_mb="$(awk -v b="$total_fp" 'BEGIN {printf "%.1f", b / 1048576}')"
echo
cpu_ok="$(awk -v c="$total_cpu" 'BEGIN {print (c < 1) ? "PASS" : "FAIL"}')"
mem_ok="$(awk -v m="$total_mb" 'BEGIN {print (m < 150) ? "PASS" : "FAIL"}')"
echo "$cpu_ok  CPU sum ${total_cpu}% (< 1%)"
echo "$mem_ok  footprint sum ${total_mb} MB (< 150 MB)"
echo
echo "Drift (AC-8), from this run's log:"
tail -n +"$((log_start + 1))" "$log_file" 2>/dev/null | grep "sampler: drift" || echo "  (no drift line yet)"
echo
echo "Raw top output: $tmp/top"
