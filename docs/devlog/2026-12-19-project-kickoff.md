# 2026-12-19 — Project kickoff

**Context:** Before any code. Goal: decide name, research, write the full product
and architecture documentation and the roadmap, and publish the repository.

## Steps

1. **Problem statement.** The owner's Mac gets slow and laggy without a clear cause,
   and the disk fills up by surprise. Activity Monitor is too dense. Wanted: a menu
   bar tool that answers "why" in plain words, with hover summary and click for
   details.
2. **Name.** Candidates: Breathbar, Fôlego, Vitalbar, Glancebar. Checked GitHub for
   name collisions. Chose **Breathbar** (no repository with that exact name).
3. **Research** (parallel investigations, summarized in [`docs/research/`](../research/)):
   - Pacebar/OpenUsage architecture — reference stack and patterns.
   - macOS metric APIs from Rust without root.
   - Competitor UX (Activity Monitor, Stats, iStat Menus, eul, MenuMeters,
     CleanMyMac, Sensei, Windows Task Manager).
   - A skeptical review that corrected several initial assumptions (below).
4. **Documentation** written: vision, requirements, health model, UX spec,
   architecture, metrics collection, storage scanning, 10 ADRs, roadmap, process.
5. **Independent review.** Three reviewers (consistency, technical soundness,
   product fit) plus an adversarial verifier checked the docs. 15 findings were
   fixed, e.g.: notification rules that contradicted each other, root-owned system
   processes (Spotlight, Time Machine) that cannot be measured per process,
   swap rules that were not computable per sample, `Instant` not advancing during
   sleep (cooldowns now use wall-clock time), and terminal-launched programs that
   would have been grouped under — and quit with — the terminal. Three larger
   choices became open questions Q5–Q8 in the roadmap.
6. **Repository** created as public, MIT licensed.

## Problems and solutions

| Problem | Cause | Solution |
| --- | --- | --- |
| Per-app memory from `sysinfo` would not match Activity Monitor | `sysinfo` reports RSS; Activity Monitor shows `phys_footprint` | Read `ri_phys_footprint` via `proc_pid_rusage` ([ADR-0004](../architecture/decisions/0004-memory-pressure-and-footprint.md)) |
| Copying Pacebar's keep-alive (App Nap off, WebKit scheduling, `backgroundThrottling`) would make Breathbar an energy hog | Pacebar polls from JS | Sample in Rust; WebView only while visible ([ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md)) |
| `tauri-plugin-notification` can't do action buttons or proper authorization on macOS | It uses the deprecated `NSUserNotification` API via `mac-notification-sys` | Plain notifications in v1; `UNUserNotificationCenter` bridge later (FR-52) |
| Autostart plugin uses a LaunchAgent plist with an absolute path | Plugin design | `SMAppService` ([ADR-0009](../architecture/decisions/0009-launch-at-login-smappservice.md)) |
| `kernel_task`/`WindowServer` can't be measured per process | Root-owned → `EPERM` without privileges | "macOS (system)" bucket = used − readable apps; thermal state for throttling |
| Which "free space" to warn on? | APFS purgeable space | Finder's "available" for thresholds, `statfs` as a hard floor ([ADR-0006](../architecture/decisions/0006-storage-thresholds.md)) |
| Unsigned builds are hard to open on macOS 15+ and lose Full Disk Access on update | Gatekeeper changes; TCC grants tied to signature | Developer ID + notarization before v1.0 ([ADR-0002](../architecture/decisions/0002-distribution-outside-app-store.md)) |

## Next

- Answer open questions Q1–Q4 in the [roadmap](../roadmap.md#open-questions).
- Start M0: write SPEC-0001…0003.
