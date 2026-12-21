# Codex task contracts

This directory contains bounded execution contracts for Codex or another coding
executor.

- `TASK_TEMPLATE.md` defines the required fields.
- `tasks/CX-*.md` contains live frozen assignments (CX-005–007 remain from the first 40).
- `../CODEX_WORK_QUEUE.md` is the live state index; its DONE rows preserve completed work.
- `../WORK_ALLOCATION.md` defines authority and escalation.

Completed contracts (CX-001–004 and CX-008–040) are not duplicated in the
working tree. Retrieve them from the pinned tree:
`748a189ef49f33b120260cd5f34ea77291905dae:docs/codex/tasks/CX-NNN.md`
(see [`../history/README.md`](../history/README.md)). Queue rows remain the live
index for those completed tasks. For subsequent archival batches, record the
accepted revision and exact paths in the historical index before removing
completed files; never archive an unresolved assignment. Historical task scope
declarations remain in the pinned contracts; the standing scope validator
checks the live declarations and module inventory, not archived tasks.

The task contract, not the chat prompt, is the authoritative scope. A prompt may
point Codex to a contract but must not silently broaden it.

## Execution

Start with the contract, governance and `../README.md` index. Read the relevant
subsystem next; consult targeted evidence only as needed and permitted. Use
`../WORK_ALLOCATION.md` §3 for current classes and §5 for implementation
discretion and escalation. For explicitly granted §3a gameplay design envelopes,
prefer complete playable systems and log reasonable provisional choices; keep
exact-compatibility follow-ups separate from actual development blockers. Record
and escalate protected/out-of-scope blockers before continuing independent work;
do not bypass a whole-task stop. An owner may amend an active contract; record
the scope and rationale, preserve prior evidence and the frozen base, and resume
in the existing worktree. A chat prompt alone never expands authority.

## Owner-side preparation, export and integration

- Use `set -Eeuo pipefail` in shell drivers; give each failed prerequisite an
  actionable diagnostic (expected revision, branch, path or executable). An
  `ERR` trap should report the failed command and line. Do not silently exit
  on a bare predicate. Check local driver files separately from tracked changes.
- Disable Git pagination in noninteractive drivers (`GIT_PAGER=cat` or
  `git --no-pager`). Export from a temporary index, check the exact authorized
  path set, and write the final patch only after successful validation. Never
  stage or commit from the executor's actual index.
- For automated WSL validation use a native Linux Godot of the approved version
  (`GODOT_BIN`); a successful process exit does not substitute for completed
  import and class-cache checks. Do not silently switch engine versions.
- After independent acceptance, apply the reviewed patch in canonical `main`
  and run `python3 tools/stage_review_patch.py --base BASE ACCEPTED.patch`.
  The helper compares the working tree against a temporary index constructed
  from the frozen base and patch, rejects unrelated or differing staged work,
  and stages the exact accepted tree. It also recognizes an already-integrated
  exact single-parent commit. It never commits or pushes. Inspect the staged
  inventory and run the applicable hygiene/acceptance checks before committing.
  Only use an independently accepted patch; this helper does not review scope
  or provenance. Run without concurrent Git writers.

## Execution artifact lifecycle

Prepare isolated worktrees from accepted main and verified canonical local
content, not a previous executor checkout. Keep private source inputs,
observations and sealed prepared content. Reuse an owner-provided Cargo cache
where isolation permits; worker builds may require separate targets.
After independent acceptance, verify changed source paths against the accepted
revision, then retire temporary worktrees, capsules, disposable packages and
build products. Preserve unique evidence, not whole execution directories.
Historical contracts and commands are retrieved from their pinned Git revision;
do not run old milestone drivers as current gates.

For coherent independently gated tasks, prefer a direct Flash worker or a bounded
dependency-aware pool. Escalate ambiguous or architecture-critical tasks to Pro
or Codex; use independent owner review. The synthetic pilot demonstrated
functionality, not general comparative performance or a security boundary
(see `b409df8:docs/codex/HARNESS_PILOT.md`).

## Completion handoff

Every returned task must report:

1. files changed;
2. commands run and their results;
3. acceptance criteria satisfied;
4. assumptions made;
5. ambiguities or requested escalations;
6. whether executable behaviour changed;
7. suggested queue-state update.

A reviewer may accept, request revision, split or reclassify the task.
