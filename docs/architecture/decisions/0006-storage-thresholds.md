# ADR-0006: Storage thresholds on Finder's "available", in absolute GB

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

APFS has two notions of free space: `statfs` free (real, right now) and
"available for important usage" (includes purgeable space such as caches and local
snapshots that macOS frees on demand). Finder and System Settings show the latter.
Warning based on `statfs` would contradict what users see in Finder.

## Decision

- Thresholds use **available for important usage**: `Low < 25 GB`, `Critical < 10 GB`.
- `statfs` real free is a hard floor: `< 5 GB` is `Critical` regardless.
- Absolute GB rather than percentages, because macOS needs a fixed amount of room
  for swap, updates and snapshots regardless of disk size.

## Consequences

Numbers match Finder. Thresholds may need tuning for very small disks; they are
constants in `health::thresholds` (and may become settings later).

## Alternatives considered

- Percentages (10% / 5%): too aggressive on 2 TB disks, too lax on 256 GB disks.
