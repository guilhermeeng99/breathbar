# ADR-0004: Memory pressure for health, `phys_footprint` for per-app memory

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

macOS deliberately fills RAM with caches and compressed memory, so "memory used %"
is almost always high and is a misleading health signal. Also, RSS (what `sysinfo`
reports per process) does not match Activity Monitor's "Memory" column, which would
make users distrust our numbers.

## Decision

- Health uses the kernel's **memory pressure level**
  (`kern.memorystatus_vm_pressure_level`) plus swap growth and swap-out rate.
- Per-app memory uses **`ri_phys_footprint`** from `proc_pid_rusage(RUSAGE_INFO_V4)`,
  summed per app — the same metric Activity Monitor shows.
- Processes we cannot read (root/other users) form a "macOS (system)" bucket.

## Consequences

- Our verdict agrees with Activity Monitor's pressure color; our per-app numbers
  match its Memory column (NFR-3).
- One extra syscall per process per refresh (cheap).

## Alternatives considered

- `used / total` RAM — misleading. RSS — doesn't match what users can cross-check.
