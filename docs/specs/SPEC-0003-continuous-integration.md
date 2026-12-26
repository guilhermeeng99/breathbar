# SPEC-0003: Continuous integration and branch rules

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending: AC-10 Insights › Dependency graph › Dependabot page; AC-10 also waits for Dependabot's first PR to pass CI, agent re-check) |
| Milestone | M0 |
| Requirements | NFR-6 (locale check), NFR-7 |
| Related ADRs | [ADR-0010](../architecture/decisions/0010-spec-driven-development.md) |
| Depends on | [SPEC-0001](SPEC-0001-project-scaffold.md) (implemented right after it, before SPEC-0002) |
| Branch / PR | `spec/0003-continuous-integration` / #3; results in #10 |
| Created / Done | 2026-12-20 / — (was marked Done on 2026-12-20 with AC-10 open; reopened by the O-7 follow-up) |

## 1. Summary

Every pull request and every push to `main` runs the same checks a contributor runs
locally:
- formatting, lint, tests and type-checking for Rust and TypeScript;
- a check that both languages have the same strings;
- a full production compile of the app.

Dependabot keeps dependencies and actions current, with a 7-day delay. `main` only
changes through pull requests whose checks pass. All of it is free: standard
GitHub-hosted runners cost nothing for public repositories.

## 2. Scope

**In scope**
- `.github/workflows/ci.yml` with its jobs (§3.2).
- `.github/dependabot.yml` (§3.4).
- The locale key-parity test, `src/lib/locales.test.ts` (§3.5).
- A repository ruleset for `main` (§3.6), kept as a file in the repo, plus the repo
  merge settings it needs.
- `CONTRIBUTING.md` and `AGENTS.md` updated with the exact commands each job runs.

**Out of scope**
- Release workflow, signing and `latest.json` (SPEC-0021, M6).
- Coverage reporting and thresholds (added with the health engine in M2 if useful).
- Security scanning beyond Dependabot, e.g. `cargo audit` (§6).

## 3. Design

### 3.1 Triggers and defaults

```yaml
name: CI
on:
  pull_request:
  push:
    branches: [main]
permissions:
  contents: read
concurrency:
  group: ci-${{ github.ref }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}
env:
  CARGO_TERM_COLOR: always
```

- Each job sets `timeout-minutes: 30`.
- Every `actions/checkout` step uses `persist-credentials: false`. The token is not
  kept for later steps such as `bun install` scripts, Vite plugins or crate build
  scripts.
- No secrets are used, so pull requests from forks run safely with the default
  read-only token.

### 3.2 Jobs

**Frontend** and **macOS** are the required checks. The **Windows** and **Linux** jobs
report and do not block a merge ([SPEC-0030](SPEC-0030-windows-and-linux-foundation.md) §3.7).
Until 2026-12-26 the macOS job was two jobs, **Rust** and **App build**; §4, §5 and §7 use
those names, because they record what was run then.

| Job | Runner | Steps |
| --- | --- | --- |
| **Frontend** | `ubuntu-latest` | checkout<br>setup-bun (`bun-version-file: package.json`)<br>setup-node (`node-version-file: .node-version`)<br>`bun install --frozen-lockfile`<br>`bun run typecheck`<br>`bun run test`<br>`bun run build` |
| **macOS** | `macos-26` | checkout<br>setup-bun (`bun-version-file: package.json`)<br>setup-node (`node-version-file: .node-version`)<br>setup-rust-toolchain (inputs below)<br>`mkdir -p dist` at the repo root<br>with `working-directory: src-tauri`: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`<br>`bash scripts/test-install.sh`<br>`bun install --frozen-lockfile`<br>`bun tauri build --debug --no-bundle -- --locked` |

setup-rust-toolchain inputs:

```yaml
with:
  cache-workspaces: "src-tauri -> target"
  cache-save-if: ${{ github.ref == 'refs/heads/main' }}
  cache-on-failure: false
  build-warnings: warn        # the action's default is "deny"; local builds only warn
```

Why the jobs are split this way:

- **Frontend on Linux.** Nothing in it is macOS-specific, and Linux runners start
  faster. Node comes from `setup-node` because Vitest and jsdom need Node ≥ 24.15.
- **One macOS job.** GitHub is short of arm64 Macs: a job that gets none in 15 minutes is
  cancelled before its first step. From 2026-12-22 to 2026-12-26 that was 101 of our 207
  requests, never with 5 Macs of ours running (the limit of a free account). Two jobs need
  two Macs, so one job halves the requests. The price is a longer job, and a failure in the
  tests hides the result of the build until it is fixed.
- **Rust on macOS.** The macOS app needs AppKit (objc2), so it is tested there. The job uses
  `macos-26` rather than `macos-latest`, because `macos-latest` moves during
  GitHub's image migrations. The `macos-26` image already has Xcode and Rust 1.100.1.
- **Why `mkdir -p dist`.** Plain `cargo` builds in dev mode and does not read
  `frontendDist` (`../dist`). The empty folder at the repo root guards against a
  future feature flag changing that.
- **What the app build catches.** It is the only macOS step that compiles with Tauri's
  production (`custom-protocol`) feature and embeds the real frontend bundle. It
  catches:
  - frontend build errors inside `tauri build`;
  - a wrong `frontendDist`;
  - asset and codegen problems.

  Config schema errors (an unknown key where Tauri rejects unknown keys, a wrong
  value type, a capability naming a permission that does not exist) fail
  already in clippy. `build.rs` validates them in every cargo run.
- **Why `-- --locked` on the app build.** `tauri build` runs cargo without `--locked`, so
  the flag is passed through. Every step then compiles the reviewed lockfile.
- **Toolchain action.** It is `actions-rust-lang/setup-rust-toolchain`, because it
  reads `rust-toolchain.toml`, so local and CI use one source of truth.
  `dtolnay/rust-toolchain` ignores that file by design.
- **Warnings.** The action denies all rustc warnings by default. `build-warnings: warn`
  keeps CI equal to local builds. Clippy's `-D warnings` still makes every warning
  fail the job.
- **Caches.** Each job keeps its own cache (the default key). PR runs read the caches
  but do not save, so the 10 GB repository quota holds `main`'s caches.

### 3.3 Action pinning

Actions are pinned to a full commit SHA with the version in a comment. Dependabot
bumps both:

```yaml
- uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
```

| Action | Version at writing | SHA |
| --- | --- | --- |
| `actions/checkout` | v7.0.1 | `3d3c42e5aac5ba805825da76410c181273ba90b1` |
| `oven-sh/setup-bun` | v2.2.0 | `0c5077e51419868618aeaa5fe8019c62421857d6` |
| `actions/setup-node` | v7.2.0 | `8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce` |
| `actions-rust-lang/setup-rust-toolchain` | v2.0.2 | `3f76200202540b8520e0c156f4476e06c333d410` |

- When implementing, re-check each SHA against its tag:
  `gh api repos/<owner>/<repo>/git/ref/tags/<tag>`, and dereference annotated tags.
- GitHub's workflow lockfile (`actions.lock`) is not adopted yet. Revisit once it
  is clearly out of preview.

### 3.4 Dependabot

`.github/dependabot.yml`:

| Ecosystem | Directory | Schedule | Cooldown | Groups |
| --- | --- | --- | --- | --- |
| `bun` | `/` | weekly | `default-days: 8` | minor + patch together |
| `cargo` | `/src-tauri` | weekly | `default-days: 7` | minor + patch together |
| `github-actions` | `/` | weekly | `default-days: 7` | all together |

- **Why 8 days for `bun`.** Dependabot does not read `bunfig.toml` (its Bun support
  fetches `package.json`, `bun.lock` and `.npmrc` only), so the cooldown is the
  real guard for its PRs. The one-day margin over the 7-day `minimumReleaseAge`
  means a local `bun install` accepts the same versions.
- **Untested interaction.** How the two delays interact has not been tested. The
  first real Dependabot PR is recorded in the devlog.
- **No security PRs for npm packages.** Dependabot does not raise security PRs for
  the `bun` ecosystem, so npm security alerts are handled by hand. Cooldowns do not
  delay security updates in the ecosystems that support them.

### 3.5 Locale key parity (NFR-6)

`src/lib/locales.test.ts` runs in the **Frontend** job. It:

1. loads `locales/pt-BR.json` and `locales/en.json`;
2. flattens each to dotted key paths;
3. fails with the list of keys missing on each side;
4. fails if any value is empty, or if a key's `{placeholder}` names differ between
   the two languages.

The comparison logic is a small pure function with its own tests on in-memory
fixtures. It is a Vitest test rather than a separate script, so it runs locally
with the other tests and needs no extra tooling. Rust reads the same files from M1,
and the check stays in one place.

### 3.6 Branch rules for `main`

`main` is protected by a **repository ruleset**. Classic branch protection cannot
have bypass actors on a personal repo, and rulesets are GitHub's current
recommendation. The JSON lives in `.github/rulesets/main.json`, so changes to the
rules are reviewed like code:

```json
{
  "name": "main",
  "target": "branch",
  "enforcement": "active",
  "conditions": { "ref_name": { "include": ["~DEFAULT_BRANCH"], "exclude": [] } },
  "bypass_actors": [],
  "rules": [
    { "type": "deletion" },
    { "type": "non_fast_forward" },
    { "type": "pull_request", "parameters": {
        "required_approving_review_count": 0,
        "dismiss_stale_reviews_on_push": false,
        "require_code_owner_review": false,
        "require_last_push_approval": false,
        "required_review_thread_resolution": false,
        "allowed_merge_methods": ["squash"] } },
    { "type": "required_status_checks", "parameters": {
        "strict_required_status_checks_policy": true,
        "do_not_enforce_on_create": false,
        "required_status_checks": [
          { "context": "Frontend", "integration_id": 15368 },
          { "context": "macOS", "integration_id": 15368 } ] } }
  ]
}
```

- **Creating and updating.** Create the ruleset with
  `gh api --method POST repos/guilhermeeng99/breathbar/rulesets --input .github/rulesets/main.json`,
  and record the returned `id` in §7. Update it with
  `gh api --method PUT repos/guilhermeeng99/breathbar/rulesets/<id> --input .github/rulesets/main.json`.
- **0 required approvals.** The owner works alone and cannot approve their own PR.
  The PR still records what changed and why, and the checks must pass.
- **No bypass actors.** Nobody pushes straight to `main`, owner and AI agents
  included. In an emergency the owner can set the ruleset to "Disabled" in the
  repository settings.
- **Squash merge only**, so `main` gets one commit per PR. Matching repo settings:
  allow squash merging only, default commit message "Pull request title and
  description", delete head branches automatically.
- **`integration_id` 15368** is the GitHub Actions app, so only Actions can satisfy
  the checks.
- **When it is created.** After the first CI run on `main` is green, so the check
  names exist.
- **When a required name changes.** The pull request that renames a job cannot report the old
  name. Update the live ruleset from the file of that pull request after its checks are
  green, and merge right after.

From then on, every change, including docs, goes through a branch and a PR.
`CONTRIBUTING.md` and `AGENTS.md` say so.

### 3.7 Local parity

`AGENTS.md` and `CONTRIBUTING.md` list each job's commands in the same order as
`ci.yml`. Green locally then means green in CI. There is no extra task runner.

### 3.8 Order of work

1. SPEC-0001 lands through its own branch and PR, merged after local checks
   (no CI or ruleset exists yet).
2. This spec's PR adds `ci.yml`, `dependabot.yml`, `locales.test.ts`, the ruleset
   file and the docs, and it must pass its own checks (AC-1).
3. After the merge and a green run on `main`, the ruleset is created (§3.6).
4. This spec's §7 results (run times, throwaway PR links, ruleset id) and its
   status change to Done land in a small follow-up PR, the first one under the
   ruleset.
5. SPEC-0002 is implemented on its own branch, under CI and the ruleset.

The roadmap and the M0 section list the same order.

## 4. Acceptance criteria

- [x] AC-1: This spec's PR runs the three jobs, and all pass on the SPEC-0001
      scaffold.
- [x] AC-2: Throwaway PRs fail the expected job:
      - bad formatting fails **Rust**;
      - a clippy warning fails **Rust**;
      - a TypeScript error fails **Frontend**.
- [x] AC-3: A PR that adds a key only to `locales/en.json` fails **Frontend**, with
      a message naming the key.
- [x] AC-4: A PR that sets `frontendDist` to a missing folder fails **App build**
      while Frontend and Rust pass. This is the kind of mistake only that job
      catches. (A broken frontend bundle fails both Frontend and App build.)
- [x] AC-5: A PR with a capability that names a permission that does not exist
      fails **both** Rust and App build.
- [x] AC-6: With the ruleset active, `git push origin main` is rejected, and a PR
      cannot be merged until all three checks pass.
      `gh api repos/guilhermeeng99/breathbar/rulesets/<id>` matches
      `.github/rulesets/main.json`.
- [x] AC-7: A second push to the same PR cancels the earlier run.
- [x] AC-8: Warm-cache run times are recorded in §7. Target: the whole workflow
      takes under 10 minutes.
- [x] AC-9: Every `uses:` line is pinned to a 40-character SHA with a version
      comment, and every checkout sets `persist-credentials: false`.
- [ ] AC-10: Dependabot shows all three ecosystems under Insights › Dependency
      graph › Dependabot, and its first PRs pass CI.
- [x] AC-11: `AGENTS.md` and `CONTRIBUTING.md` list exactly the commands of each
      CI job, in job order (reviewed against `ci.yml`).
- [x] AC-12: The parity function's unit tests cover a missing key on each side, an
      empty value and a placeholder mismatch.

The failing PRs in AC-2 to AC-5 are throwaway branches, closed without merging. Their
links go in §7.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1, AC-7, AC-8 | watch the runs on this PR and on `main` | no |
| AC-2 … AC-5 | throwaway PRs | no |
| AC-6 | try a direct push; screenshot of the blocked merge; `gh api` diff | no |
| AC-9 | review of `ci.yml` | no |
| AC-10 | repository UI and the first Dependabot PRs | no |
| AC-11 | review | no |
| AC-12 | `locales.test.ts` | yes |

## 6. Risks and open questions

- **macOS runner time** is free for public repos, but those runs are slower than
  Linux. When GitHub has no Mac free, the job is cancelled with no step run and no log
  ("The job was not acquired by Runner of type hosted even after multiple attempts"). That
  says nothing about the change: re-run the failed jobs. GitHub knows of it
  ([runner-images#15291](https://github.com/actions/runner-images/issues/15291)) and plans
  more Macs for January and February 2027.
- **`cargo audit` / RustSec** is not added in M0. Today it would fail on an advisory
  inherited through tauri-nspanel (RUSTSEC-2026-0543, chrono unmaintained).
  Revisit in M6.
- **Bun security alerts.** GitHub shows alerts from the dependency graph only if it
  can parse `bun.lock`. This is checked during implementation and the result goes
  in §7.
- **Bun and Node.** Bun runs the scripts while Vitest runs on Node, so both must be
  installed, locally and in CI. SPEC-0001 pins both.

## 7. Verification

| AC | Result |
| --- | --- |
| AC-1 | ✅ PR #3: Frontend 12 s, App build 1 min 52 s, Rust 2 min 34 s (cold caches), all green. `main` after the merge: Frontend 17 s, App build 2 min 10 s, Rust 3 min 5 s. |
| AC-2 | ✅ #4 (bad formatting) and #5 (clippy `len_zero`) failed **Rust** only. #6 (TypeScript error) failed **Frontend** and also **App build**, because `tauri build` runs `bun run build`, which runs `tsc`; Rust passed. |
| AC-3 | ✅ #7 failed **Frontend** only, with `missing key "panel.onlyInEnglish" in pt-BR`. |
| AC-4 | ✅ #8 failed **App build** only ("Unable to find your web assets … frontendDist is set to ../dist-missing"); Frontend and Rust passed. |
| AC-5 | ✅ #9 (unknown permission in the capability) failed **Rust** and **App build**; Frontend passed. |
| AC-6 | ✅ Ruleset id `30038843`, created from the file after `main` was green. A direct `git push origin main` was rejected with "GH013 … Changes must be made through a pull request. 3 of 3 required status checks are expected." The live ruleset equals the file, after adding the two default fields GitHub fills in (`required_reviewers: []`, `require_extra_approval_for_unattributed_changes: true`). |
| AC-7 | ✅ A second push to #6 cancelled the first run (`50606724564 cancelled`). |
| AC-8 | ✅ Warm cache (PR #10): Rust 31 s, App build 40 s, Frontend 17 s. The whole workflow takes about 1 minute, against a target of 10. |
| AC-9 | ✅ All 11 `uses:` lines are pinned to 40-character SHAs with version comments, checked against the tags with `gh api`. Every checkout sets `persist-credentials: false`. |
| AC-10 | ◐ Dependabot ran for all three ecosystems right after the merge (`bun`, `cargo`, `github_actions`; all successful), and the `dependabot.yml` check passed on #3. It opened no PRs yet (nothing past the cooldown), so "first PRs pass CI" is still pending. The dependency graph API returned 404 for the tokens used, so whether Bun alerts appear was not confirmed. 2026-12-20, O-7 follow-up (read-only `gh`): still **open**. `gh pr list --author app/dependabot --state all` returns no PR (every PR in the repo is the owner's); the Dependabot runs on `main` are the six "Update" runs of 09:25Z and 12:21Z (bun, cargo, github_actions, all success), each opening nothing. With a weekly schedule and a 7/8-day cooldown, the first PR can come at the earliest with the next weekly run. Missing: (a) a Dependabot PR whose Frontend, Rust and App build checks pass — the agent can record it from `gh pr checks` when one exists; (b) the Insights › Dependency graph › Dependabot page showing all three ecosystems — owner, web UI (the API needs the `admin:repo_hook` scope, and `GET …/dependabot/alerts` answers "Dependabot alerts are disabled for this repository", so Bun alerts are also unconfirmed). 2026-12-21 00:52 UTC re-check (read-only `gh`): still **open**, no change. No Dependabot PR in any state; still the same six successful update runs (each job had `existing-pull-requests: []`; logs say "No update needed" or "Filtered out N versions due to cooldown", so nothing is broken: everything is up to date or under the 8-day (bun) / 7-day (cargo, github-actions) cooldown). `dependabot.yml` has 3 weekly entries with no day or time, so GitHub runs them on Mondays: next run 2026-12-21, else 2026-12-28. Alerts are still disabled (403), which does not affect version-update PRs. |
| AC-11 | ✅ `AGENTS.md` lists each job's commands in the same order as `ci.yml`; `CONTRIBUTING.md` points to it. |
| AC-12 | ✅ `locales.test.ts` covers a missing key on each side, an empty value, a non-string value, a placeholder mismatch, and placeholder order and repeats. |

Repo settings applied: squash merge only, commit title from the PR title and
message from the PR body, head branches deleted automatically.

## 8. Implementation log

- **Done:**
  - `ci.yml`, `dependabot.yml`, the locale parity check (`src/lib/locale-parity.ts`
    plus its tests) and the ruleset file;
  - `AGENTS.md` and `CONTRIBUTING.md` updated;
  - repo merge settings and the ruleset applied;
  - six throwaway PRs (#4–#9) proved the failure cases and were closed unmerged.
- **Problems → solutions:**
  - **Reading action tags.** The personal account's token cannot read other
    repositories' git refs (404). Public action tags were read with the default
    `gh` account instead.
  - **zsh does not word-split `set -- $r`.** It made the first SHA check print
    nothing. Ran the loop under `bash -c`.
  - **GitHub adds default fields to a new ruleset.** They were copied into the file
    so it matches the live ruleset.
  - **macOS arm64 queue notice.** GitHub showed "jobs targeting macOS arm64 runners
    may experience longer queue times". In practice the jobs started within
    seconds.
- **Follow-ups:**
  - Confirm the first Dependabot PRs pass CI (AC-10).
  - Confirm Bun alerts in the dependency graph from the web UI.

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | SPEC-0021: the *Frontend* job gains a `scripts/release/check-version-sync.sh` step (job name unchanged, so the `main` ruleset is untouched); a second ruleset file, `.github/rulesets/release-tags.json` (tag ruleset for `refs/tags/v*`, admin bypass), applied by `gh api` after merge as in §3.6; new workflow `release.yml`, actions pinned by SHA as in §3.3 | Release workflow (SPEC-0021 §3.3, §3.10) |
| 2026-12-20 | Ruleset file gained the two default fields GitHub adds; TypeScript errors also fail App build (it runs `bun run build`) | Found during verification |
| 2026-12-20 | Second review: Node pin on App build, Dependabot does not read bunfig, SPEC-0001 lands by PR, follow-up PR for results | Second review |
| 2026-12-20 | Revised after an independent review: owns `ci.yml`, Dependabot and the locale test; order of work; exact cache and warning inputs; `--locked` on the app build; `persist-credentials: false`; realistic App build failure examples; ruleset file path and update command; AC for the docs | Review found these gaps before implementation |
| 2026-12-20 | O-7 follow-up: status set from Done to "In progress (owner checks pending: AC-10 …)". AC-10 re-checked with read-only `gh`: no Dependabot PR has been opened yet, so it cannot pass; the Insights page is an owner check (§7) | Requirements sweep v1.0: a spec with an open AC must not say Done |
| 2026-12-21 | AC-10 re-checked with read-only `gh` (§7): still no Dependabot PR, the six update runs succeeded with nothing past the cooldown; status unchanged | Requirements sweep v1.0 update |
| 2026-12-26 | **Rust** and **App build** become one job, **macOS**; the ruleset requires **Frontend** and **macOS** (§3.2, §3.6, §6). The commands are the same | Half of the requests for a Mac were cancelled with no machine; one job needs one Mac |
