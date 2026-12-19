# Spec-driven development

Breathbar is built **spec first**: we write down what we will build and how we will
know it works *before* writing code, and we write down what actually happened
*after*. Decided in [ADR-0010](../architecture/decisions/0010-spec-driven-development.md).

## The documents

| Kind | Where | Answers |
| --- | --- | --- |
| Product docs | `docs/product/` | *What* and *why* for the whole product (vision, requirements, health model, UX) |
| Architecture | `docs/architecture/` | *How* the system is shaped |
| ADRs | `docs/architecture/decisions/` | *Why* a significant technical choice was made |
| Specs | `docs/specs/` | *Exactly what* one unit of work delivers, and how it is verified |
| Roadmap | `docs/roadmap.md` | *When* — milestones, specs per milestone, exit criteria |
| Devlog | `docs/devlog/` | *What happened* — steps taken, problems, solutions |
| Changelog | `CHANGELOG.md` | *What changed* for users, per release |

## The loop

```mermaid
flowchart LR
    A[1. Write spec<br/>status: Draft] --> B[2. Review<br/>status: Approved]
    B --> C[3. Implement<br/>status: In progress]
    C --> D[4. Verify<br/>acceptance criteria]
    D --> E[5. Close<br/>status: Done<br/>+ devlog entry]
    D -- fails --> C
    C -- spec was wrong --> A
```

1. **Write the spec.** Copy [`docs/specs/_template.md`](../specs/_template.md) to
   `docs/specs/SPEC-NNNN-short-name.md`. Fill in requirements covered, design,
   acceptance criteria and test plan. Open a PR with only the spec (or include it as
   the first commit of the feature PR for small specs).
2. **Review.** The spec is approved when the owner agrees with scope and acceptance
   criteria. Status → `Approved`.
3. **Implement.** One branch per spec: `spec/NNNN-short-name`. Commits reference the
   spec (`SPEC-0004: add memory pressure collector`). If the design must change,
   **update the spec in the same PR** and note why in its *Changes* section.
4. **Verify.** Every acceptance criterion is checked (automated test or written
   manual check). Results go in the spec's *Verification* section.
5. **Close.** Status → `Done`, fill the *Implementation log* (what was done, problems,
   solutions, follow-ups), add a devlog entry, update the roadmap checkboxes and
   `CHANGELOG.md` (if user-visible).

## Rules

- **No feature code without a spec.** Exempt: typo fixes, dependency bumps, CI
  tweaks, refactors with no behaviour change — these still need a clear PR
  description.
- **Docs change with code.** A PR that changes behaviour defined in a product doc,
  threshold, ADR or spec updates that doc in the same PR.
- **Decisions get ADRs.** If you catch yourself writing "we chose X because…" in a
  spec and it affects more than that spec, write an ADR.
- **Problems are documented, not just fixed.** Anything that took more than ~30 min
  to figure out goes into the devlog with symptoms, cause and solution, so the next
  person (or AI agent) finds it.
- **Requirements are referenced by ID** (`FR-14`, `NFR-3`) in specs, PRs and tests.

## Statuses

`Draft` → `Approved` → `In progress` → `Done` (or `Superseded by SPEC-NNNN` /
`Dropped` with a reason).

## Working with AI coding agents

`AGENTS.md` at the repo root tells agents to read this process first, work on one
spec at a time, keep specs and devlog updated, and never skip verification. The
same rules apply to humans.
