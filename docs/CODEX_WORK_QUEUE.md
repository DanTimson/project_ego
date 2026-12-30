# Codex work queue

Status: active
Policy: `WORK_ALLOCATION.md`

Codex is a bounded executor. Queue order indicates readiness, not semantic
priority. See [work allocation](WORK_ALLOCATION.md#3-task-classes) for historical class labels.
Keep IN_PROGRESS while independent work continues; log blocked dependencies
locally. Use BLOCKED when a shared invariant or missing dependency stops all work.

## States

- `DRAFT` — contract incomplete;
- `READY` — may be assigned;
- `ASSIGNED` — executor has the frozen contract;
- `IN_PROGRESS` — implementation underway;
- `REVIEW` — patch returned to the named reviewer;
- `BLOCKED` — dependency or decision missing;
- `DONE` — reviewer accepted and validation passed;
- `CANCELLED` — task intentionally withdrawn.

## Queue

| ID | class | title | owner/reviewer | state | dependencies |
|---|---|---|---|---|---|
| CX-001 | `NON_SEMANTIC_TOOLING` | validate public-lineage registries | binary/governance | `DONE` | none |
| CX-002 | `NON_SEMANTIC_TOOLING` | inventory unclassified tests and fixtures | binary/governance | `DONE` | none |
| CX-003 | `NON_SEMANTIC_TOOLING` | scan transfer candidates for research-only tokens | binary/governance | `DONE` | none |
| CX-004 | `NON_SEMANTIC_TOOLING` | guard populated generated bindings | binary/governance | `DONE` | none |
| CX-005 | `NON_SEMANTIC_TOOLING` | aggregate public-lineage preflight report | binary/governance | `BLOCKED` | CX-001, CX-003, CX-004 |
| CX-006 | `NON_SEMANTIC_TOOLING` | dry-run public-lineage exporter | binary/governance | `BLOCKED` | CX-001, CX-002, CX-003, CX-005 and explicit manifest |
| CX-007 | `NON_SEMANTIC_TOOLING` | repository-governance CI integration | binary/governance | `BLOCKED` | CX-001 through CX-005 accepted |
| CX-008 | `SPEC_IMPLEMENTATION` | tactical numeric mechanics closure (R3/R6/R8/R9/R10/R11) | engine | `DONE` | accepted R3, R6, R8, R9, R10 and R11 specifications |
| CX-009 | `SPEC_IMPLEMENTATION` | tactical action terminality | engine | `DONE` | CX-008; human-confirmed action-terminal rule |
| CX-010 | `SPEC_IMPLEMENTATION` | runtime status container and stable status semantics | engine | `DONE` | CX-009; stable status architecture; R13 lifecycle excluded |
| CX-011 | `SPEC_IMPLEMENTATION` | tactical death lifecycle and control transfer | engine | `DONE` | CX-010; mandatory tactical tranche implemented; strategy/corpse/reward/kill-credit/R17 boundaries excluded |
| CX-012 | `SPEC_IMPLEMENTATION` | ranged damage branch parity closure | engine | `DONE` | CX-011; DAMAGE-RANGED-001 plus one-shot channel integration accepted; two-shot producer and DAMAGE-MORALE deferred |
| CX-013 | `SPEC_IMPLEMENTATION` | typed unit-action execution-plan foundation | engine | `DONE` | CX-012; engine-native plan layer + Crushing Blow/Shield Bash accepted; final substantial pre-0.2 tranche |
| CX-014 | `SPEC_IMPLEMENTATION` | declarative data-defined action plans v1 | engine | `DONE` | CX-013; DELIB-0004 decided; A-F pass in Python/GDScript; recorded DONE |
| CX-015 | `SPEC_IMPLEMENTATION` | typed tactical capability restrictions | engine | `DONE` | CX-014; DELIB-0006 accepted; AD-2 architecture resolved; legacy restriction-id binding excluded |
| CX-016 | `SPEC_IMPLEMENTATION` | profile-qualified Genesis death replacement | engine | `DONE` | CX-015; DELIB-0007 accepted; AD-4 architecture resolved; RS-1/NH replacement and custom tier maps excluded |
| CX-017 | `ARCHITECTURE_IMPLEMENTATION` | semantic modifier binding boundary v1 | engine/content | `DONE` | accepted legacy-boundary inventory/review; migrates only 0x12/0x26/0x13 query authority |
| CX-018 | `CORRECTNESS_HARDENING` | Scenario/fatal-event failure containment | engine/rules | `DONE` | APA-005A/B confirmed by architecture audit and independent review |
| CX-019 | `GOVERNANCE_HARDENING` | Python oracle O1-O4 inventory and scope guard | governance/tooling | `DONE` | DELIB-0008 operational follow-up |
| CX-020 | `SPEC_IMPLEMENTATION` | playable granted action in the fallback tactical UI | engine | `DONE` | DELIB-0004; acceptance recorded in task |
| CX-021 | `SPEC_IMPLEMENTATION` | battle-owned combat context | engine | `DONE` | APA-002; acceptance recorded in task |
| CX-022 | `SPEC_IMPLEMENTATION` | effective speed from unit and runtime providers | engine | `DONE` | partial DELIB-0005; commander/squad held |
| CX-023 | `SPEC_IMPLEMENTATION` | native opening-phase restriction | engine | `DONE` | DELIB-0006; legacy R13 timing remains open |
| CX-024 | `SPEC_IMPLEMENTATION` | automated Crimson phases in the demo | engine | `DONE` | deterministic native demo policy; hot-seat scene preserved |
| CX-025 | `CORRECTNESS_HARDENING` | stateful battle checks and occupied move refusal | engine | `DONE` | native demo seeds and replay invariants |
| CX-026 | `SPEC_IMPLEMENTATION` | roster life across two native encounters | engine | `DONE` | detached roster and apply-once outcome |
| CX-027 | `SPEC_IMPLEMENTATION` | playable Ford and Watchpost campaign demo | engine | `DONE` | menu entry, survivor handoff, and encounter retry |
| CX-028 | `SPEC_IMPLEMENTATION` | playable six-province strategic campaign | engine | `DONE` | province capture, roster services, and map checkpoint |
| CX-029 | `SPEC_IMPLEMENTATION` | campaign-wide visual presentation | engine | `DONE` | local artwork, public fallback and WSL visual review |
| CX-030 | `SPEC_IMPLEMENTATION` | audiovisual interaction and battle playback | Daniel Timson | `DONE` | WSL clean gate, live matrix review, and local audiovisual recording |
| CX-031 | `SPEC_IMPLEMENTATION` | reference layout and visible feature gaps | Daniel Timson | `DONE` | clean Godot run and rendered WSL review |
| CX-032 | `SPEC_IMPLEMENTATION` | Home castle construction, economy and recruitment | Daniel Timson | `DONE` | clean Godot gate and WSL Archer playthrough |
| CX-033 | `SPEC_IMPLEMENTATION` | strategic factions, armies and garrisons | Daniel Timson | `DONE` | clean Godot gate and WSL defensive playthrough |
| CX-034 | `SPEC_IMPLEMENTATION` | province economy, settlements and hero-led armies | Daniel Timson | `DONE` | clean WSL Godot gate and manual playthrough |
| CX-035 | `NON_SEMANTIC_TOOLING` | content infrastructure and execution modernization | Daniel Timson | `DONE` | CX-034, documentation consolidation |
| CX-036 | `SPEC_IMPLEMENTATION` | evidence-grounded progression and configurable decisions (owner amendment 1) | Daniel Timson | `DONE` | CX-035 and execution maintenance; independent combined-tree gates |
| CX-037 | `SPEC_IMPLEMENTATION` | Architecture modernization and Rust evaluation | Daniel Timson | `DONE` | CX-036; harness pilot; independent baseline and prototype gates |
| CX-038 | `SPEC_IMPLEMENTATION` | Godot modernization and compatibility cutover | Daniel Timson | `DONE` | CX-037; independent 4.8 gates, package pair and owner smoke |
| CX-039 | `SPEC_IMPLEMENTATION` | Production Rust simulation foundation and first migrations | Daniel Timson | `DONE` | CX-037; CX-038; DELIB-0009; independent gates and owner smoke |
| CX-040 | `SPEC_IMPLEMENTATION` | Native tactical state, activation and command authority | Daniel Timson | `DONE` | CX-039; DELIB-0009; independent corrective gates and owner review |
| CX-041 | `GOVERNANCE_HARDENING` | Selective oracle retirement and execution consolidation | Daniel Timson | `DONE` | CX-040; DELIB-0008 §7 and §9; owner validation |
| CX-042 | `SPEC_IMPLEMENTATION` | Native tactical simulation ownership | Daniel Timson | `DONE` | CX-040, CX-041, DELIB-0009 |
| CX-043 | `SPEC_IMPLEMENTATION` | Native campaign and progression simulation ownership | Daniel Timson | `DONE` | CX-042, DELIB-0009; independent corrective review, standing gates, package pair and owner smoke |
| CX-044 | `NON_SEMANTIC_TOOLING` | Test quality and verification robustness | Daniel Timson | `DONE` | CX-043; empirical test strengthening, controlled consolidation, independent acceptance and retained testing methodology |

Active task contracts (including CX-005–007) live in `docs/codex/tasks/`. Completed
contracts (CX-001–004 and CX-008–040) are Git-only and retrievable at
`748a189ef49f33b120260cd5f34ea77291905dae:docs/codex/tasks/CX-NNN.md`;
see [historical record index](history/README.md).

## Current assignment policy

The table is the live task-state index. Task-local contracts and their closeouts
record the frozen specification and review result; archived contracts are
retrieved from their pinned historical trees (see [history/README.md](history/README.md)).
Executor-era language in a historical handoff is not a new assignment or a
current state override.

CX-001–004 and CX-008–043 are DONE. CX-005–007 remain BLOCKED: CX-005 requires
explicit task-local activation even though its declared implementation
dependencies are accepted; CX-006 and CX-007 retain their own dependencies and
requirements. No task is implicitly authorized by this queue.

New engine/governance work requires a frozen contract and named owner/reviewer
under [work allocation](WORK_ALLOCATION.md). The current audit disposition is
tracked in `AUDIT_LEDGER.csv`; see [decision register](decisions/README.md) and
[open questions](OPEN_QUESTIONS.md) for accepted decisions and still-held
semantic boundaries. In particular, DELIB-0005 resolves effective-speed ownership
and CX-022 implements a bounded portion; commander/squad and legacy composition
remain incomplete. PV-1 and RS-1 remain held/deferred. A DONE task does not imply
that all related compatibility questions are closed.

For superseded queue prose, use `git show cdded7f:docs/CODEX_WORK_QUEUE.md`.
