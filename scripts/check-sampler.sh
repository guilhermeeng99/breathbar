#!/usr/bin/env bash
# SPEC-0004 AC-4 (NFR-3, system values): prints one live sample from the
# sampler's collectors and, within the same 2 s, the values of sysctl, vm_stat,
# top, df, diskutil, memory_pressure and pmset, then PASS/FAIL per line.
# Usage: scripts/check-sampler.sh   (from anywhere; macOS only)
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root/src-tauri"
mkdir -p "$root/dist"

test_name="sampler::live_tests::print_sample"
echo "Building the test binary…"
cargo test --locked --lib --no-run --quiet 2>/dev/null || cargo test --locked --lib --no-run

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# The printer takes a CPU baseline, sleeps 2 s, then reads; top covers the same 2 s.
cargo test --locked --lib --quiet "$test_name" -- --ignored --exact --nocapture >"$tmp/sample" 2>&1 &
printer=$!
top -l 2 -s 2 -n 0 >"$tmp/top" &
wait "$printer" || { cat "$tmp/sample"; echo "printer failed"; exit 1; }
wait

# References, read right after the sample.
pressure_level="$(sysctl -n kern.memorystatus_vm_pressure_level)"
free_pct="$(memory_pressure -Q | awk -F': ' '/free percentage/ {gsub("%", "", $2); print $2}')"
memsize="$(sysctl -n hw.memsize)"
vm="$(vm_stat)"
page="$(echo "$vm" | sed -n 's/.*page size of \([0-9]*\) bytes.*/\1/p')"
vmval() { echo "$vm" | awk -F: -v k="$1" '$1 == k {gsub(/[ .]/, "", $2); print $2}'; }
anon="$(vmval "Anonymous pages")"
purgeable="$(vmval "Pages purgeable")"
wired="$(vmval "Pages wired down")"
compressor="$(vmval "Pages occupied by compressor")"
swap="$(sysctl -n vm.swapusage)"
swap_total_m="$(echo "$swap" | sed -n 's/.*total = \([0-9.]*\)M.*/\1/p')"
swap_used_m="$(echo "$swap" | sed -n 's/.*used = \([0-9.]*\)M.*/\1/p')"
cpu_ref="$(grep 'CPU usage' "$tmp/top" | tail -1 | awk '{gsub("%", ""); print $3 + $5}')"
df_avail_k="$(df -k /System/Volumes/Data | awk 'NR == 2 {print $4}')"
capacity_ref="$(diskutil info / | sed -n 's/.*Container Total Space:.*(\([0-9]*\) Bytes).*/\1/p')"
boot="$(sysctl -n kern.boottime | sed -n 's/.*sec = \([0-9]*\),.*/\1/p')"
uptime_ref="$(($(date +%s) - boot))"
low_power_ref="$(pmset -g | awk '/lowpowermode/ {print $2}')"
low_power_ref="${low_power_ref:-0}"

get() { awk -v k="$1" '$1 == "BB" && $2 == k {print $3}' "$tmp/sample"; }

fails=0
# check <label> <ours> <reference> <awk condition using a (ours) and b (ref)>
check() {
  local label="$1" ours="$2" ref="$3" cond="$4" ok
  ok="$(awk -v a="$ours" -v b="$ref" "BEGIN { d = a - b; if (d < 0) d = -d; print (($cond) ? 1 : 0) }")"
  if [[ "$ok" == 1 ]]; then
    printf 'PASS  %-22s ours=%-16s ref=%s\n' "$label" "$ours" "$ref"
  else
    printf 'FAIL  %-22s ours=%-16s ref=%s\n' "$label" "$ours" "$ref"
    fails=$((fails + 1))
  fi
}
mb64=$((64 * 1024 * 1024))
mem_tol="d <= 64*1024*1024 || d <= 0.05 * b"

check "pressure level raw" "$(get pressure_raw)" "$pressure_level" "d == 0"
# The sampler's mapped level must match the reference mapping (1/2/4).
case "$pressure_level" in 1) want=Normal ;; 2) want=Warn ;; 4) want=Critical ;; *) want="?$pressure_level" ;; esac
mapped="$(get pressure)"
if [[ "$mapped" == "$want" ]]; then
  printf 'PASS  %-22s ours=%-16s ref=%s\n' "pressure level mapped" "$mapped" "$want"
else
  printf 'FAIL  %-22s ours=%-16s ref=%s\n' "pressure level mapped" "$mapped" "$want"
  fails=$((fails + 1))
fi
check "pressure %" "$(get pressure_pct)" "$((100 - free_pct))" "d <= 3"
check "total" "$(get total)" "$memsize" "d == 0"
check "app" "$(get app)" "$(((anon - purgeable) * page))" "$mem_tol"
check "wired" "$(get wired)" "$((wired * page))" "$mem_tol"
check "compressed" "$(get compressed)" "$((compressor * page))" "$mem_tol"
check "swap used" "$(get swap_used)" "$(awk -v m="$swap_used_m" 'BEGIN {printf "%.0f", m * 1048576}')" "d <= $mb64"
check "swap total" "$(get swap_total)" "$(awk -v m="$swap_total_m" 'BEGIN {printf "%.0f", m * 1048576}')" "d <= $mb64"
check "cpu total %" "$(get cpu)" "$cpu_ref" "d <= 10"
check "real free" "$(get real_free)" "$((df_avail_k * 1024))" "d <= 0.01 * b"
check "capacity" "$(get capacity)" "$capacity_ref" "d == 0"
check "uptime s" "$(get uptime)" "$uptime_ref" "d <= 2"
check "low power" "$(get low_power)" "$low_power_ref" "d == 0"
thermal="$(get thermal)"
if [[ "$thermal" == "Nominal" ]]; then
  printf 'PASS  %-22s ours=%-16s ref=%s\n' "thermal" "$thermal" "Nominal (idle Mac)"
else
  printf 'FAIL  %-22s ours=%-16s ref=%s\n' "thermal" "$thermal" "Nominal (idle Mac)"
  fails=$((fails + 1))
fi
echo "available (Finder): $(get available) bytes (owner check AC-5 compares it with Get Info)"

if ((fails > 0)); then
  echo "check-sampler: $fails FAIL"
  exit 1
fi
echo "check-sampler: all PASS"
