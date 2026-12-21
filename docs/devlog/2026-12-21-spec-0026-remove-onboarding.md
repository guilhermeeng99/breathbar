# 2026-12-21 — SPEC-0026: remove the first-launch onboarding

**Context:** the owner found the welcome window unnecessary for a menu bar
utility: the icon appearing in the menu bar is enough, and anything to
configure is in Settings. [SPEC-0026](../specs/SPEC-0026-remove-onboarding.md)
removes it; FR-64 is removed and SPEC-0016's onboarding part is superseded.

## Steps
1. Two implementers under one contract: Rust + scripts (window, commands,
   capability, permissions, `onboarded` field, `dock::release` without
   `panel_next`, `updater-e2e.sh` no longer seeds `"onboarded": true`) and
   the frontend (`src/onboarding-window/`, `onboarding.css`, `pickRoot`, the
   settings type and guard, dev preview, unused styles and the `Lock` icon).
2. Review: deleted the `onboarding.*` locale keys (en + pt-BR) once nothing
   read them; made `settings_window::fit` private (only the onboarding
   shared it); updated requirements, UX §5, SPEC-0016 §9, the architecture
   overview, both READMEs' First launch, the owner checklist (future checks
   only), roadmap, requirements sweep and CHANGELOG.
3. All checks pass (SPEC-0026 §7).

## Problems and solutions
| Problem (symptom) | Cause | Solution |
| --- | --- | --- |
| Old settings files contain `"onboarded": true` | Written by 1.0.0-rc.1 and earlier | `from_json` already ignores unknown fields; regression test loads such a file and checks the next save drops the field, still version 1 |
| `sampler::cpu::tests::no_leak` failed once | Ran while the frontend build loaded the machine (known flaky) | Passed alone and on full reruns |

## Next
- Owner: SPEC-0026 AC-6 (first launch shows only the menu bar icon) on the
  next signed build.
