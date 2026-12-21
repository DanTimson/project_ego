# Work allocation and delegated execution

Authority: DELIB-0002 and human approval on 2026-08-06
Status: active for the current mixed research/prototype lineage

Owner amendment (2026-12-16): gameplay-first bounded design authority, §3a and §5.
Applies to new contracts and explicitly amended active contracts only.
DELIB-0001–0008, public-lineage restrictions and accepted compatibility guarantees
remain binding; this changes implementation priorities and delegated authority,
not evidence confidence or historical decisions.

## 1. Purpose

Project EGO has three reasoning authorities and may use additional implementation
executors. This policy allocates work according to the decision being made, not
according to the extension of the file being edited or the name of the tool
performing the edit.

A governance task may legitimately modify Python, GDScript, shell, or CI files
when it does not decide gameplay semantics. Conversely, a one-line expected-value
change is semantic work even when it occurs in a test or documentation example.

## 2. Roles

| role | authority | normal work | may not decide |
|---|---|---|---|
| human decision owner | final project policy and contested behaviour | accept deliberations, resolve `T4`, approve exceptions and release gates | nothing, but decisions must be recorded |
| binary/governance side | evidence, necessity, provenance and neutral specification | binary research, public-source comparison, transfer classification, repository policy tooling, address-free specifications and fixtures | engine architecture or unresolved gameplay semantics |
| engine side | runtime semantics and architecture | profile API, gameplay behaviour, implementation design, semantic tests and approval of runtime patches | provenance conclusions unsupported by the evidence record |
| implementation executor | implementation of a bounded frozen contract, including explicitly delegated design under §3a | sustained repository inspection/edit/test loops, tooling, mechanical changes, test scaffolding, approved specification and bounded gameplay implementation | protected decisions outside the approved design envelope, provenance/evidence authority, acceptance |

Prime Agent, Codex, or another coding agent may occupy the implementation-executor
role. The role is defined by authority, not by product name.

The implementation executor is not a fourth deliberation participant. Its output
is reviewed by the authority that owns the task.

## 3. Task classes

| class | runtime change allowed | semantic authority | required reviewer |
|---|---|---|---|
| `NON_SEMANTIC_TOOLING` | tooling execution only; engine behaviour unchanged | none | binary/governance |
| `COMMENT_OR_METADATA_ONLY` | no executable-token change | none | binary/governance |
| `MECHANICAL_REFACTOR` | yes, but observable behaviour and public API fixed | frozen by existing tests/spec | engine |
| `TEST_SCAFFOLDING` | test structure only; expected outcomes supplied | task owner | specification owner |
| `SPEC_IMPLEMENTATION` | yes, within an accepted address-free specification or owner-approved bounded design envelope (§3a) | approved requirements and interfaces; delegated local decisions only when explicitly granted | engine |
| `SEMANTIC_DECISION_REQUIRED` | prohibited as an executor task | unresolved | human or deliberation |

Use only the first five classes above for new executor contracts.
`SEMANTIC_DECISION_REQUIRED` is an escalation result, not an executable queue
item. Historical labels `ARCHITECTURE_IMPLEMENTATION` (CX-017),
`CORRECTNESS_HARDENING` (CX-018, CX-025) and `GOVERNANCE_HARDENING` (CX-019)
remain as recorded. They neither grant permissions nor change past contracts.

## 3a. Gameplay-first design envelope (mixed lineage)

The current development priority is complete, coherent and maintainable Eador
systems with inexpensive subsequent compatibility refinement. Ground mechanics
in accepted behavior, published documentation, original content and observations.
Where these are insufficient for the new gameplay slice, a human/engine-approved
`SPEC_IMPLEMENTATION` contract may explicitly delegate bounded mechanical and
interaction design, including new task-local API and state design, parameter
defaults, algorithms, fallback behavior and tests of those decisions. This is
not a new task class or independent semantic authority. Contracts without such
a grant retain the existing specification-only boundary. New general gameplay
milestones should normally grant this envelope; fidelity-specific and other
protected work should retain the narrower authority appropriate to the task.

- Prefer accepted behavior, then attributed documentation, then reasonable
  interpretation, then coherent authored design. Distinguish documented,
  recovered, verified and authored/provisional policies in code, configuration,
  tests and claims; an interpretation is not new evidence. Where exactness is
  uncertain, implement a usable general mechanism rather than wait for research.
- Record each material provisional decision, rationale, source or gap, affected
  scope, default, alternatives/seam and test. Do not require owner approval for
  every decision within the grant. Maintain a follow-up list of compatibility
  questions, not a blocking dependency on each answer. Prefer inexpensive
  observation or documentation to binary work where adequate.
- Preserve accepted executable behavior, named tactical profiles and their
  binding scope, established fixtures, provenance and release gates. Do not
  reclassify evidence, change historical expected values, silently weaken strict
  loading, infer unknown bindings from names alone, or present provisional
  behavior as original parity. Existing accepted decisions are not superseded.
  The grant is for a new explicitly scoped behavior, not a license to rewrite
  legacy paths, edit evidence records, or expand the task into unrelated design.
- Keep content identities, rules/policies, persistent state and presentation
  separable. Use concrete uncertainty/variation points to justify narrow
  parameters and policies (DELIB-0001); require replacement/refinement without
  broad UI, save or command rewrites where practical. Do not build a speculative
  general mod API or replace the named tactical profiles (DELIB-0003).
- A *compatibility blocker* prevents a specific fidelity claim or exact mode,
  not ordinary gameplay implementation in the approved envelope. A *development
  blocker* prevents coherent implementation, risks shared/protected invariants,
  exceeds scope, or needs a consequential irreversible architecture decision.
  Localize unsupported capabilities and continue work; escalate development
  blockers, not ordinary bounded design decisions. Acceptance still requires
  functioning integrated features and the unchanged required regression gates.
- This grant does not change public-lineage executor authority (§8), oracle
  scope, transfer classification, source immutability or independent review.
  Future public transfer of authored work still requires the existing gate.

## 4. Mandatory task contract

Every delegated task must name:

- task ID and class;
- exact base revision when the task depends on a frozen repository state;
- semantic owner, executor, and reviewer;
- goal and non-goals;
- authoritative inputs;
- allowed and prohibited inputs;
- allowed output paths;
- whether executable behaviour may change;
- acceptance commands and expected properties;
- dependencies between workstreams and escalation/stop conditions;
- if bounded design is delegated under §3a, its precise envelope, protected
  behavior, decision-record requirements and integration/refinement tests;
- required handoff summary;
- exactly one CX-019+ `PYTHON_ORACLE:` declaration following DELIB-0008 and
  `docs/ORACLE_SCOPE.csv`.

The reusable template is `docs/codex/TASK_TEMPLATE.md`. The `docs/codex/`
namespace is retained for continuity even when Prime Agent or another executor
runs the task.

## 5. Execution rules

1. The semantic owner/reviewer freezes the contract before execution.
2. Work against the named base within scope. Start with the contract, governance
   and documentation index, then the relevant subsystem, then only targeted
   evidence permitted by the contract.
3. For substantial implementation, prefer an isolated worktree so the canonical
   checkout remains available for review and unrelated work. Substantial
   multi-workstream contracts must specify an ignored persistent execution ledger
   recording dependencies, completed and pending work, changed paths, validation
   results, blockers and next actions. Update after each workstream and before
   stopping or handing off; on resumption reconcile it with the actual worktree.
   The ledger is not authority to expand scope or replace acceptance evidence.
4. Existing tests may be repaired only when the contract defines the expected
   outcome; otherwise the task escalates.
5. Executors may choose ordinary implementation details within the frozen spec.
   If the contract expressly grants §3a authority, make and record bounded
   design decisions without waiting for exact compatibility evidence; use
   appropriate provisional policy, test and integration. Otherwise new API,
   semantic, profile, architectural and expected-value decisions remain owner
   decisions. In either case escalate protected/out-of-scope decisions and
   genuine development blockers, stop only affected work and dependents, and
   continue authorized independent work. Record compatibility gaps without
   stopping general mechanism implementation. Stop the whole task only if a
   shared invariant is at risk or no authorized work remains. Respect stricter
   contract stops and explicit owner amendments.
6. The executor reports every file changed, relevant validation result, and any
   intentional unresolved boundary.
7. The reviewer checks the complete diff against the contract—not only whether
   tests pass.
8. A task may be split or reclassified, but its class may not be silently raised.
9. Generated reports do not edit binding registries unless the contract
   explicitly authorizes that write.
10. The executor normally leaves a completed implementation at `REVIEW`; `DONE`
    requires independent reviewer acceptance.
11. VCS integration is human/reviewer owned by default. Executors should not
    commit, stage, reset, rebase, push, or create/remove worktrees unless the
    contract explicitly authorizes it.
12. A task is complete only when the queue and task contract record the review
    result. Completed contracts collapsed from the working tree remain
    retrievable from the pinned pre-pruning revision (`docs/history/README.md`).

## 6. Validation and inherited debt

Acceptance commands belong in the task contract before implementation.

The common portable validation set is:

```bash
python3 tools/run_godot_tests.py
python3 -m pytest -q
python3 tools/check_oracle_scope.py
python3 tools/check_deliberations.py
git diff --check
```

Full pytest collects the fixture-currency and index-hygiene checks.
Their standalone entrypoints remain available for focused diagnostics; do not
run them twice in the common gate set.

Task-specific tests and non-headless smoke checks may be added where relevant.

Bounded work must not expand into unrelated style cleanup merely because a
touched file has inherited lint debt. When whole-file gdlint already fails at the
frozen base, compare the same touched-file set against that base and require no
new findings unless the task explicitly owns lint cleanup.

Green gates are necessary but not sufficient for semantic acceptance.

## 7. Current mixed-lineage access

In the current repository, an implementation task may inspect research material
only when the contract lists it as an allowed input. This does not create or
imply a clean room; the repository is explicitly the mixed research/prototype
lineage.

Even here, task prompts should prefer the smallest sufficient input set. Raw
Ghidra exports and source-derived material are unnecessary for repository
tooling, mechanical refactors, and public-source fixture work.

The preferred division for broad evidence-backed implementation is:

- binary/governance side: establish evidence, provenance, and address-free rule;
- engine side: freeze semantic/architectural interpretation or bounded design
  envelope (§3a) and acceptance criteria;
- implementation executor: carry out the bounded repository edit/test loop;
- engine/human reviewer: inspect and accept before landing.

## 8. Future public-lineage access

At the community-release gate, any implementation executor may receive only:

- the fresh public repository;
- neutral behavioural specifications;
- public/spec tests;
- synthetic fixtures;
- address-free golden vectors;
- public sources permitted by the gate.

It must not receive:

- this mixed repository or its implementation history;
- Ghidra exports, addresses, or function maps;
- private evidence ledgers;
- source-derived material without an explicit licence;
- patches copied from the current prototype.

The public-lineage executor still has no authority to invent semantics.

## 9. Review routing

Use binary/governance review for:

- validators, scanners, and export tooling;
- provenance metadata;
- comments and source-label sanitation;
- task and fixture inventories;
- CI wiring that only runs existing checks.

Use engine review for:

- runtime code;
- public APIs;
- serializers used by engine state;
- refactors of executable paths;
- implementation of accepted gameplay specifications;
- any test whose expected result changes.

Use human review for:

- `T4` choices;
- task-scope exceptions;
- whether a disputed change is truly non-semantic;
- contested architecture or profile policy;
- entry into the public-lineage gate.

## Oracle-scope validator review boundary

`tools/check_oracle_scope.py` is a mechanical path/scope guard. A passing result does
not prove that an `EXISTING_HARNESS_ONLY` change remains semantically inside the
existing O2 capability envelope, nor that `REQUIRED` work satisfies its claimed
independence/retention criterion. Review remains authoritative for those judgments
under DELIB-0008.

Under `EXISTING_HARNESS_ONLY`, the oracle inventory is frozen relative to the task's
frozen base; reclassification requires `REQUIRED` or a dedicated
governance/reclassification task.
