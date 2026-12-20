# 2026-12-20 — SPEC-0005: process snapshot

**Context:** M1, second implementation spec. Branch `spec/0005-process-snapshot`,
cut from `spec/0004-sampler-and-collectors` (SPEC-0004 implemented, not yet merged).

## Steps
1. Read the sysinfo 0.40.5 sources (`System::new() -> Result`, `start_time`,
   `accumulated_cpu_time`, `MINIMUM_CPU_UPDATE_INTERVAL`), libc 0.2.192
   (`proc_pid_rusage`, `proc_pidpath`, `PROC_PIDPATHINFO_MAXSIZE`) and
   objc2-foundation 0.3.2 (`NSBundle`, `Retained::downcast`).
2. Wrote the pure parts first with their tests: `paths.rs` (main-bundle rule,
   outermost `.app`, component-wise `is_inside`), `hosts.rs`, then `group.rs` with
   the table-driven fixtures in `tests.rs` / `host_tests.rs`.
3. Wrote `ffi.rs`, `bundle.rs` and `mod.rs` (`ProcessSampler`, the 200 ms guard,
   Breathbar's own CPU deltas per `(pid, start_time)`).
4. Plugged it into SPEC-0004: `ProcessRunner::refresh` now returns
   `Option<ProcessSnapshot>`, the worker stores it in `AppState.processes` under the
   same lock as the sample, and `worker::run` creates the sampler with
   `processes::start()` before reading `now`. `NoProcesses` is gone.
5. Ran the agent checks of §4 (numbers in the spec's §7): footprints against `top`,
   the grouping check script, `yes` started from Terminal, the CPU test with
   `SIGSTOP`, the cost test, the system bucket under `memory_pressure -l warn`, and
   the debug bundle's log.

## Problems and solutions

| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| `cargo` warned "unused dependency `sysinfo`" right after adding it | The crate was added before any code used it (only to update `Cargo.lock`) | Gone once `processes/` used it |
| `Cargo.lock` gained `ntapi` besides `sysinfo` and `objc2-io-kit` | sysinfo's Windows-only dependency is recorded in the lock for every target | Not compiled on macOS (`cargo tree -i ntapi` on aarch64-apple-darwin prints nothing); noted in §9 |
| Clippy `collapsible_if` on the nested XPC rule | Three nested `if let` | One let-chain (edition 2024) |
| `tests.rs` reached 481 lines after `cargo fmt` | One file for all 20 AC-3 cases | Dev-host cases moved to `host_tests.rs`; AC-4 tests moved into `mod.rs` as the spec says |
| The 200 ms guard needed a way to tell "first sight" from "seen" without a sentinel time | A fresh `PidMeta` and the current refresh share the same `Instant` | A `seen` flag in `PidMeta` |
| AC-13 could not force the 5 s cadence | `BREATHBAR_FORCE_LEVEL` belongs to SPEC-0006, not implemented yet; `LogPublisher` never elevates | Ran AC-13 at the 30 s cadence; the 5 s run moves to SPEC-0006's verification |

## Next
- SPEC-0006 reads `state.processes` for the tooltip reason and re-runs AC-13 with
  `BREATHBAR_FORCE_LEVEL=strained`.
- Owner check AC-8 (Activity Monitor comparison), in the owner checklist.
