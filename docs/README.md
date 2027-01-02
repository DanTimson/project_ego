# Documentation — Project EGO

Start here to find the smallest sufficient context for the task. This index
routes to existing authorities; it does not replace them. Use the root
[AGENTS.md](../AGENTS.md) and the frozen task contract before delegated work.
The task's allowed inputs and the provenance policy still govern access.

- Current implementation claims: `STATUS.md` and the relevant maintained specification.
- Binding decisions: the applicable `deliberations/*/decision.md` and status record.
- Recovered facts: evidence ledger, source, specification and observation record;
  PROVEN is not automatically VERIFIED.
- Current task state: queue and task-local closeout, not historical handoff prose.

Stable research, registry and contract paths are intentional. Many are embedded
in source comments, fixtures, validators, evidence and frozen contracts. Closed
review handoffs have been relocated; do not blanket-move the evidence corpus.

## Current implementation and orientation

| Document | Responsibility |
|---|---|
| [STATUS.md](STATUS.md) | Live implementation/compatibility coverage |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Runtime architecture and invariants |
| [LAYOUT.md](LAYOUT.md) | Repository and layer ownership |
| [current/SUBSYSTEMS.md](current/SUBSYSTEMS.md) | Targeted entry points, current campaign/presentation and validation navigation |
| [LOCAL_CONTENT.md](LOCAL_CONTENT.md) | Private snapshot preparation, discovery, runtime selection and checks |
| [CX036_PROGRESSION.md](CX036_PROGRESSION.md) | Bounded progression, reference inputs and independent review closeout |
| [CX039_RUST_FOUNDATION.md](CX039_RUST_FOUNDATION.md) | Production native foundation, weighted search and RNG ownership |
| [CX040_TACTICAL_STATE.md](CX040_TACTICAL_STATE.md) | Native tactical state, activation, scheduling, command authority and corrective closeout |
| [CX042_TACTICAL_SIMULATION.md](CX042_TACTICAL_SIMULATION.md) | Accepted native tactical simulation ownership |
| [CONTENT_REFERENCE_MODEL.md](CONTENT_REFERENCE_MODEL.md) | Source namespaces, normalization and identity |
| [PLAYABLE_TACTICAL_SLICE.md](PLAYABLE_TACTICAL_SLICE.md) | Tactical integration, visual boundary and local assets |
| [CAMPAIGN_PRESENTATION.md](CAMPAIGN_PRESENTATION.md) | Campaign resource mapping workflow and CX-029 record |
| [DEMO_RELEASE.md](DEMO_RELEASE.md) | Packaging procedures and historical release/test routes |

## Research and specification

| Document | Responsibility |
|---|---|
| [Gameplay design research](design/README.md) | Slices 01–05, owner discussions through Q131, evidence gaps and comparisons; not an implementation specification |
| [Progression policy](reference/PROGRESSION_POLICY.md) | Owner-approved evidence and interaction policy |
| [FORMULAS.md](FORMULAS.md) | Quantitative mechanics and ordering; scope matters |
| [LEGACY_RNG.md](LEGACY_RNG.md) | Recovered RNG specification and vectors |
| [REVERSE_ENGINEERING.md](REVERSE_ENGINEERING.md) | Consolidated binary checkpoint |
| [BINARY_TARGET.md](BINARY_TARGET.md) | Inspected build, identity and evidence anchor |
| [BINARY_REQUESTS.md](BINARY_REQUESTS.md) | Closed and open focused research requests |
| [OPEN_QUESTIONS.md](OPEN_QUESTIONS.md) | Unresolved and closed compatibility questions |
| [GHIDRA_WORKFLOW.md](GHIDRA_WORKFLOW.md) | Research packet protocol |
| [ACTION_SEMANTICS_AUDIT.md](ACTION_SEMANTICS_AUDIT.md) | Action/effect and melee-secondary evidence reduction |
| [LEVEL_UP_EDGE_AUDIT.md](LEVEL_UP_EDGE_AUDIT.md) | Exhausted/all-zero option-pool necessity audit |
| [FIDELITY_AND_MODDABILITY_BINARY_VIEW.md](FIDELITY_AND_MODDABILITY_BINARY_VIEW.md) | Standing binary-side position; not a binding decision |
| [POSITION_ENGINE.md](POSITION_ENGINE.md) | Standing engine-side position; not a binding decision |

## Evidence and coverage registries

| Document | Responsibility |
|---|---|
| [EVIDENCE_LEDGER.csv](EVIDENCE_LEDGER.csv) | Confidence, observation confirmation, binding scope and obligation |
| [EVIDENCE_SOURCES.csv](EVIDENCE_SOURCES.csv) | Source identities and hashes |
| [FUNCTION_MAP.csv](FUNCTION_MAP.csv) | Address-indexed function map |
| [MODIFIER_IDS.csv](MODIFIER_IDS.csv) | Modifier identity evidence |
| [ACTION_EFFECT_IDS.csv](ACTION_EFFECT_IDS.csv) | Action-effect identities |
| [UNIT_ACTION_COVERAGE.csv](UNIT_ACTION_COVERAGE.csv) | Explicit unit-action coverage |
| [BATTLE_ACTION_FAMILY_COVERAGE.csv](BATTLE_ACTION_FAMILY_COVERAGE.csv) | Generic effect-family coverage |
| [MELEE_SECONDARY_COVERAGE.csv](MELEE_SECONDARY_COVERAGE.csv) | Secondary trigger/order cases |
| [COMPATIBILITY_TEST_MATRIX.md](COMPATIBILITY_TEST_MATRIX.md) | Compatibility rule/test coverage |
| [observations/README.md](observations/README.md) | Preregistered protocols and result sheets |

## Governance and development

| Document | Responsibility |
|---|---|
| [AGENTS.md](AGENTS.md) | Documentation-specific working rules |
| [WORK_ALLOCATION.md](WORK_ALLOCATION.md) | Semantic ownership, execution and review policy |
| [CODEX_WORK_QUEUE.md](CODEX_WORK_QUEUE.md) | Live task states |
| [codex/README.md](codex/README.md) | Active task contracts, completed-contract retrieval and handoff protocol |
| [codex/TASK_TEMPLATE.md](codex/TASK_TEMPLATE.md) | Task template |
| [ORACLE_SCOPE.csv](ORACLE_SCOPE.csv) | Selective oracle module and task-scope policy |
| [PROVENANCE_AND_DATA_POLICY.md](PROVENANCE_AND_DATA_POLICY.md) | Data/evidence restrictions and holds |
| [PUBLIC_LINEAGE_GATE.md](PUBLIC_LINEAGE_GATE.md) | Future public-lineage boundary |
| [PUBLIC_LINEAGE_AUDIT.md](PUBLIC_LINEAGE_AUDIT.md) | Transfer and necessity audit |
| [PUBLIC_LINEAGE_TRANSFER.csv](PUBLIC_LINEAGE_TRANSFER.csv) | Implementation transfer registry |
| [PUBLIC_TEST_TRANSFER.csv](PUBLIC_TEST_TRANSFER.csv) | Test/fixture transfer registry |
| [AUDIT_LEDGER.csv](AUDIT_LEDGER.csv) | Audit disposition register |

## Binding decisions and historical records

| Document | Responsibility |
|---|---|
| [decisions/README.md](decisions/README.md) | Decision register; links to canonical decision.md records |
| [deliberations/README.md](deliberations/README.md) | Deliberation protocol and original proceedings |
| [history/README.md](history/README.md) | Completed handoffs, archived status and path locators |

## Maintenance

Transfer classifications and evidence confidence are distinct from task completion.
The transfer register retains earlier `implemented_awaiting_review` annotations
for CX-016/017; the live queue records their engine task acceptance. Do not treat
that acceptance as public-transfer approval or silently reclassify those rows.
The transfer registry reconciliation belongs to a provenance/governance review.

Update current coverage in place; do not append another live status report for
each task. Keep task-local acceptance facts in the contract or historical
review record; completed contracts are Git-only at the pinned pre-pruning
revision. Preserve accepted decisions and evidence as records; supersede rather
than rewrite substantive decisions. Keep local proprietary inputs/derived
resources outside Git. Superseded records need not be duplicated in the working tree; see the
[historical record index](history/README.md) for Git retrieval.
