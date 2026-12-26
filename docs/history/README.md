# Historical documentation

These records describe accepted or superseded work at the time it occurred.
They are retained for audit, evidence and reproducibility, not current task
instructions. Historical absolute paths, old review statuses, frozen output
paths and commands are preserved as recorded. Use [current status](../STATUS.md),
[task queue](../CODEX_WORK_QUEUE.md) and the [subsystem guide](../current/SUBSYSTEMS.md)
for new work.

## Relocated records

Original locations below are relative to the repository root at accepted baseline
`cdded7f94383b42d3b21ffcd5f35b23ee202cf59`. Frozen task records can cite those
historical locations; use the destination for present inspection, or
`git show cdded7f:<original-path>` for the exact prior tree. Historical file
inventories in task records are not amended merely because a file was moved.
The original relative Markdown link in CX-031's closeout is redirected to the
same relocated report; its displayed historical path and contract text remain
unchanged.

| Original path | Current archival location |
|---|---|
| `CX-030-interaction-brief.md` | [CX-030-interaction-brief.md](milestones/CX-030-interaction-brief.md) |
| `docs/CX030_INTERACTION.md` | [CX030_INTERACTION.md](milestones/CX030_INTERACTION.md) |
| `docs/CX031_REFERENCE_LAYOUT.md` | [CX031_REFERENCE_LAYOUT.md](milestones/CX031_REFERENCE_LAYOUT.md) |
| `docs/CX032_HOME_CASTLE.md` | [CX032_HOME_CASTLE.md](milestones/CX032_HOME_CASTLE.md) |
| `docs/CX033_CONTESTED_CAMPAIGN.md` | [CX033_CONTESTED_CAMPAIGN.md](milestones/CX033_CONTESTED_CAMPAIGN.md) |
| `docs/CX034_PLAYTHROUGH.md` | [CX034_PLAYTHROUGH.md](milestones/CX034_PLAYTHROUGH.md) |
| `docs/CX034_PROVINCE_CAMPAIGN.md` | [CX034_PROVINCE_CAMPAIGN.md](milestones/CX034_PROVINCE_CAMPAIGN.md) |
| `docs/RELEASE_0_2.md` | [RELEASE_0_2.md](releases/RELEASE_0_2.md) |

The relocated records are byte-identical to their CX-034 originals. Links among
the milestone reports remain sibling-relative. Historical shell commands and
path inventories refer to their original environment; see the current guide for
current checkout paths. Active task contracts (including CX-005–007) are
kept under [docs/codex/tasks](../codex/README.md). Completed contracts were
collapsed from the working tree after acceptance and are Git-only at the
pre-pruning tree listed below. Deliberation proceedings remain under
[docs/deliberations](../deliberations/README.md) alongside the canonical decisions.

## Git-only historical records

Use `git show REV:path` or `git worktree add --detach PATH REV` for historical
inspection or reproduction, not live instructions. The pre-pruning tree is
`748a189ef49f33b120260cd5f34ea77291905dae`.

- CX-001–004 and CX-008–040 completed task contracts:
  `git show 748a189ef49f33b120260cd5f34ea77291905dae:docs/codex/tasks/CX-NNN.md`.
  The live queue retains their rows; CX-005–007 remain in the working tree.
- CX-034 status and queue: `git show cdded7f:docs/STATUS.md` and
  `git show cdded7f:docs/CODEX_WORK_QUEUE.md`.
- CX-034 document-disposition inventory: pre-pruning tree,
  `docs/history/CX-034-document-disposition.tsv`.
- CX-035 infrastructure handoff and frozen gate: `0d0e771`,
  `docs/CX035_CONTENT_INFRASTRUCTURE.md` and `tools/cx035_gate.py`.
- CX-037 prototype, benchmark and harness evaluation: `b29945a`,
  `experiments/cx037/`, `tools/cx037_*`,
  `docs/CX037_ARCHITECTURE_EVALUATION.md` and
  `docs/codex/CX037_HARNESS_EVALUATION.md`.
- CX-038 modernization handoff: `0791ddd:docs/CX038_GODOT_MODERNIZATION.md`.
- Heterogeneous harness pilot, report and tests: `b409df8`,
  `tools/harness_pilot.py`, `tools/test_harness_pilot.py` and
  `docs/codex/HARNESS_PILOT.md`.
- Retired historical capture scripts and empty test stubs: pre-pruning tree.
  Historical reports retain their original commands and filenames.
- CX-039/CX-040 frozen-control differentials and benchmarks:
  `748a189ef49f33b120260cd5f34ea77291905dae`, paths
  `tools/cx039_differential.py`, `tools/cx039_benchmark.py`,
  `tools/cx040_differential.py`, `tools/cx040_diff_driver.gd`,
  `tools/cx040_corrections.gd`, `tools/cx040_benchmark.py`,
  `tools/cx040_bench.gd`. The current failure gate remains separate.
- Python binding and roster retirement: `c9691e0bbd587da33a3d31fca3b6d61c6c48b9d9`
  contains `oracle/bind_blockers.py`, `oracle/roster.py`,
  `oracle/test_roster.py`, the prior pack adapter and roster generator.
  `tests/fixtures/roster_fixture.json` remains byte-identical to that revision;
  SHA-256 `a460529afdd9dc4c480e2d31ed41ebf090afe1aaf1266fcb6f4b2200173ea0e1`.
  Reproduce the frozen artifact in an isolated historical checkout, not from
  current production. The other thirteen JSON fixtures remain live-generated.

- CX-042 temporary migration probe:
  `88a2388014e7b59e20bb0c5e9c2610f488ebb366:tools/cx042_probe.gd`.
  Retired following exact differential validation and owner acceptance.
  The native and consumer regression tests remain active.
