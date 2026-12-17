# CX-NNN — title

## Contract

- **Class:** `NON_SEMANTIC_TOOLING` (choose a current executable class from `../WORK_ALLOCATION.md` §3)
- **State:** `DRAFT`
- **Semantic owner:** binary/governance or engine
- **Executor:** Codex
- **Reviewer:** named authority
- **Runtime behaviour may change:** no
- **Bounded gameplay design authority (§3a):** none unless explicitly granted;
  if granted, state scope, constraints, protected behavior and decision log

Every CX-019+ implementation task must include exactly one declaration outside code
fences:

- `PYTHON_ORACLE: REQUIRED`, with structured
  `PYTHON_ORACLE_RETENTION_CRITERION:`, `PYTHON_ORACLE_SCOPE:`, and
  `PYTHON_ORACLE_INDEPENDENT_VALUE:` lines;
- `PYTHON_ORACLE: EXISTING_HARNESS_ONLY`, with a
  `PYTHON_ORACLE_HARNESS:` line saying existing O2 coverage stays green/valid and
  that broadening is not authorized; or
- `PYTHON_ORACLE: NOT_REQUIRED`, followed by a short `Reason:` or
  `PYTHON_ORACLE_REASON:` line.

## Goal

One measurable outcome.

## Non-goals

- Explicit exclusions.

## Authoritative inputs

- Files/specifications that define the task.

## Allowed inputs

- Contract, governance and index first; name relevant subsystem files and
  explicitly permitted evidence for targeted lookup.

## Prohibited inputs

- Files or evidence classes the executor must not use.

## Allowed output paths

- Exact files or path prefixes that may change.

## Required behaviour

- Observable properties of the tooling or implementation.

## Acceptance

```bash
# Commands fixed before execution.
```

Expected properties:

- Property one.

## Dependencies and escalation

- Identify independent workstreams, dependencies, shared invariants and any
  stricter stop conditions.
- Ordinary implementation design within the specification is allowed. Where an
  approved §3a envelope exists, make and log bounded mechanical, interaction,
  API and expected-result choices for new behavior. Define integrated acceptance
  and tests of the concrete compatibility/refinement seams before execution.
- Distinguish compatibility gaps from development blockers. Escalate protected
  decisions, out-of-envelope changes and genuine development blockers. Stop only
  affected work and dependents, record the blocker and notify the owner.
  Continue authorized independent work unless a shared invariant is at risk
  or no such work remains; then stop the task. Do not block a permitted general
  implementation solely on missing exact original behavior.

## Persistent execution ledger

For substantial multi-workstream tasks, specify an ignored worktree-local ledger
path (e.g. `.local/cxNNN/state.md`), dependency graph, progress, changed paths,
validation results, blockers and next actions. Checkpoint after each workstream
and before stopping; reconcile against the worktree on resumption. For smaller
tasks, state why a separate ledger is unnecessary.

## Handoff

Report changed files, commands, results, assumptions, ambiguities and whether
runtime behaviour changed.

## Oracle-scope validator review boundary

`tools/check_oracle_scope.py` is a mechanical path/scope guard. A passing result does
not prove that an `EXISTING_HARNESS_ONLY` change remains semantically inside the
existing O2 capability envelope, nor that `REQUIRED` work satisfies its claimed
independence/retention criterion. Review remains authoritative for those judgments
under DELIB-0008.

Under `EXISTING_HARNESS_ONLY`, the oracle inventory is frozen relative to the task's
frozen base; reclassification requires `REQUIRED` or a dedicated
governance/reclassification task.
