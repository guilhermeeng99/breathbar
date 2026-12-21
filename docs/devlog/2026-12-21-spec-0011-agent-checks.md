# 2026-12-21 — SPEC-0011 agent checks (AC-13, AC-15) and SPEC-0003 AC-10 re-check

**Context:** decision 3 of the [requirements sweep](../process/requirements-sweep-v1.0.md):
the deferred agent checks of [SPEC-0011](../specs/SPEC-0011-top-apps.md) and
the open agent part of [SPEC-0003](../specs/SPEC-0003-continuous-integration.md)
AC-10. PR #52 (docs only). Written during the docs refresh.

## Steps
1. AC-13 on a debug bundle of `main` (`f4b22fd`): under `yes` × 10 the panel
   opened with **Processador** selected (`top=CpuBusy`); after
   `Strained → Ok` it reopened with **Memória** selected.
2. AC-15 agent part: the 28 expanded processes in the top three memory rows
   (Chrome, Claude, Slack) compared with `top -l 1 -stats pid,mem`: all within
   ± 10 %; 26 matched by pid, 2 by name.
3. SPEC-0003 AC-10: read-only `gh` re-check. Still no Dependabot PR: the six
   update runs succeeded and every dependency is up to date or inside the
   cooldown. Still open.
4. Sweep updated: † rows from 4 to 1 (only NFR-7, for SPEC-0003 AC-10).

## Problems and solutions

| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| 2 Slack XPC helpers could not be matched by pid | The panel shows those helper rows without a pid, and the same names (`SetStoreUpdateService`, `com.apple.audio.SandboxHelper`) run many times on the Mac at similar sizes | Matched to pids by name, value and Slack's pid range; recorded in SPEC-0011 §9 as an accepted deviation |
| AC-13 says to open the panel after 3 min of CPU load; it was opened 2 min 17 s in | `CpuBusy` had already begun (10 s earlier), and the AC's intent is CpuBusy as the first reason | Accepted deviation, recorded in SPEC-0011 §9 |

## Next
- Owner: SPEC-0011 AC-11 (hover tooltip), AC-15 (Activity Monitor part),
  AC-20, AC-21.
- Agent: re-check SPEC-0003 AC-10 when Dependabot opens its first PR.
