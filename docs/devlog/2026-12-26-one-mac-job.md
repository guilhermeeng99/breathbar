# 2026-12-26 — One macOS job in CI

**Context:** checks and the 1.0.2 release kept failing with no step run
([SPEC-0003](../specs/SPEC-0003-continuous-integration.md) §3.2). The owner asked why, and
whether we use too many Macs.

## Steps
1. Read every job of the 231 runs since 2026-12-20, and counted our Macs that were running
   while another job waited for one.
2. Joined **Rust** and **App build** into one job, **macOS**, with the same commands in the
   same order, and changed the required checks to match.

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| "The job was not acquired by Runner of type hosted even after multiple attempts", 15 minutes after the job was created | GitHub has too few arm64 Macs ([runner-images#15291](https://github.com/actions/runner-images/issues/15291)). It is not our limit of 5: none of the 106 cancelled jobs met 5 Macs of ours, and 33 met none | One job asks for one Mac instead of two. A cancelled job is run again |
| The first count said that we had 8 Macs at once, above the limit | A re-run copies the jobs that had passed into the new attempt, with their old times | Left out the 40 copies, which start before they are created |

| Day (UTC) | Requests for a Mac | Cancelled with none |
| --- | --- | --- |
| 2026-12-20 | 208 | 0 |
| 2026-12-21 | 45 | 5 |
| 2026-12-22 to 26 | 207 | 101 |

## Next
- GitHub plans more Macs for January and February 2027. The release workflow still needs two
  jobs with a Mac, because the signing job must not run after build scripts
  ([code-signing.md](../process/code-signing.md)).
