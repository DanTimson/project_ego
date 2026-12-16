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
current checkout paths. The original task contracts remain under
[docs/codex/tasks](../codex/README.md); deliberation proceedings remain under
[docs/deliberations](../deliberations/README.md) alongside the canonical decisions.

## Archived current-state snapshots

- [CX-034 STATUS](status/CX-034-STATUS.md) — complete prior coverage and accumulated
  implementation notes, including stale review-era statements.
- [CX-034 CODEX_WORK_QUEUE](status/CX-034-CODEX_WORK_QUEUE.md) — original queue
  and historical assignment/audit prose, including superseded review states.

These snapshots are byte-identical to the prior live files. They are not
additional current status surfaces. Original versions of other changed live
files remain available at the same baseline commit.

## Consolidation inventory

[CX-034-document-disposition.tsv](CX-034-document-disposition.tsv) records the
original path, primary destination, classification, action and original SHA-256
for each document at the baseline (including root README/AGENTS and the CX-030
brief). It is a historical migration record, not a second live documentation index.
