# Heterogeneous execution pilot (owner-operated, experimental)

## Purpose and authority

The owner has verified direct Prime Agent 0.10.8 execution with DeepSeek Flash
and Pro, and native Codex-to-Flash delegation. The native catalogue requires
`deepseek/deepseek-v4-flash` and allows `high`/`xhigh` reasoning; the API accepts
`deepseek-flash`. The successful native probe recorded a settled child and a
correct independently computed SHA-256, despite blank terminal output. These
are observed host facts, not promises about other versions or model revisions.

This pilot evaluates mechanics of heterogeneous execution, not gameplay. It
creates original synthetic Python task capsules. It does not delegate any EGO
repository changes, revise task authority, mark CX-036 accepted, or amend an
existing frozen task. Production delegation still requires the repository task
contract and authority rules in `../WORK_ALLOCATION.md` and `../AGENTS.md`.
There is no Python gameplay oracle change.

## Architectural direction (provisional)

- Preserve the existing CX task contracts as the semantic authority. A machine
  task record is a scheduling projection, not a second specification.
- Keep provider/model selectors, reasoning modes and usage records explicit.
- Use dependency-gated scheduling for already decomposed, independent work.
- Reserve Codex allocation, semantic escalations and review for decisions that
  require judgment. Prefer batched dispatch and reporting over per-event calls.
- Preserve native RLM as an optional dynamic execution arrangement. Avoid
  compulsory peer debate, agent recursion or model-based scheduling.
- Integrate only reviewed artifacts; passing tests mean `REVIEW_READY`, not
  acceptance. The human still owns canonical VCS changes.

The first benchmark is deliberately small: `normalize` and `allocate` are
independent and `report` depends on both. All four modes get the same task
specification and owner verification. The inputs and expected results are
original synthetic data. The test corpus is not a measurement of gameplay
quality or Rust migration productivity. Each task exposes a frozen interface;
external workers get independent directories and copies of gate-passing
prerequisites. Native workers share one capsule and must obey assigned paths.

| Mode | Execution organization | Model configuration |
| --- | --- | --- |
| `codex` | One agent implements all three tasks | Astra, low |
| `flash` | One agent implements all three tasks | Flash alias, high |
| `external` | Owner code schedules ready tasks, two parallel slots by default | Flash alias, high per task |
| `native` | Astra decomposes and delegates inside Prime Agent | Astra low, three Flash high children |

These are policy comparisons, not model-controlled science: they vary call
counts, context duplication, and allocation of models. Native child enrollment
is model-directed and must be reviewed from logs. Do not equate reported
nominal Codex cost with subscription quota or actual charges. Report timing,
provider input/output/cache use, nominal cost, correctness and human review
separately. Record failed trials as well as successful ones. Run more than one
fresh repetition and counterbalance the order before making performance claims.
The model aliases can resolve to evolving service versions; record run dates.

## Run (WSL Linux, Python standard library, Prime Agent installed)

The owner's `.env` must contain one `DEEPSEEK_API_KEY=...` line, be ignored by
Git and have mode 0600. The CLI will not create or print the key. No credentials
or real content are copied to the capsule. No live call occurs without
`--execute`. Preview the fixed plan and test the driver offline:

```bash
python3 -m unittest -v tools.test_harness_pilot
python3 tools/harness_pilot.py --mode external
```

Start with a single external trial. The named run directory must not exist;
retain failures instead of rerunning over the evidence. Run modes serially at
the top level, and inspect results before starting another paid trial.

```bash
python3 tools/harness_pilot.py --mode external --execute \
    --run-dir .local/harness-pilot/external-01
```

If the first trial is sound, evaluate the other modes individually:

```bash
python3 tools/harness_pilot.py --mode flash --execute \
    --run-dir .local/harness-pilot/flash-01
python3 tools/harness_pilot.py --mode codex --execute \
    --run-dir .local/harness-pilot/codex-01
python3 tools/harness_pilot.py --mode native --execute \
    --run-dir .local/harness-pilot/native-01
```

`--timeout` (default 300 seconds per local agent invocation) and `--workers`
(1 or 2) are owner controls. A process-group timeout is not a provider-token
budget or a guarantee that daemon-owned children are stopped. Inspect
`prime-agent sessions` after timeouts. Billing limits, hard sandboxing and
cross-provider failover are **not implemented**. No autonomous continuation,
model fallback or automatic retry is authorized by the driver. Model behavior
can still violate instructions; inspect native children and record violations.
Set provider spending limits separately if available. The program does not
alter global Prime configuration, kill existing sessions, stage, commit, or
push. It should not be used for expensive/unbounded tasks in its current form.

## Evidence and boundaries

Each run stores a plan with the task contracts, owner gate hashes and driver
hash, persistent ledger, task capsule(s), local session records, usage summary,
execution details, logs, and candidate outputs if gates pass. `summary.json`
contains the run outcome. A zero exit or nonempty stdout alone cannot pass.
The runner checks exact allowed filenames, additions and dependency hashes,
rejects extra paths, directories, symlinks, hardlinks and oversized files.
The sole derived-artifact exception is a bounded, regular CPython `__pycache__`
containing only bytecode names for declared source files. It is quarantined
outside the work directory before any gate, never imported or included in the
candidate. Workers are also asked to use `python -B` and receive
`PYTHONDONTWRITEBYTECODE=1`. The runner then runs owner-authored checks in a separate Python process, then checks the combined
candidate again. Gate source is kept outside the agent prompt. This is a
functional scope check, not an adversarial security mechanism. A failed gate
blocks dependent tasks while independent tasks can finish. No real EGO files
are copied or edited.

On native mode, the logger searches the saved root sessions and local Prime
child artifact directories. Telemetry format may change; warnings indicate
missing or unparsable telemetry, **not zero usage**. Review child records to
confirm the requested model, disjoint ownership and no unapproved delegation.
A parent could implement files despite the native prompt; test results alone
cannot distinguish that. Treat a missing or misrouted child as a noncomparable
native trial, even if its output passes gates. Review code and raw logs locally;
share only sanitized summaries. A session can contain a valid answer followed
by a blank answer; all recorded assistant usage is retained.

Process-level permissions remain those of the invoking user. Capsules are not
sandboxes; an agent or generated Python can access other same-user paths,
including credential files or configuration. The reduced environment is not
a security boundary, and native Codex receives the DeepSeek credential in its
process environment. Do not run agents on this basis against private sources,
production infrastructure, or untrusted inputs. A future real-task adapter
must enforce approved-input selection, worktree ownership, content policy,
immutable gates, proper credential isolation, scoped artifact transfer and
independent review. Native session handling must also be tested for failures
and interruptions. Do not change the original gameplay or compatibility policy
as part of the pilot.

## Research pointers (motivation, not project-specific proof)

- Kim et al., *Towards a Science of Scaling Agent Systems*, arXiv:2512.08296:
  task topology and coordination burden affect gains from multiple agents.
- Cemri et al., *Why Do Multi-Agent LLM Systems Fail?*, arXiv:2503.13657:
  specification, alignment, verification and termination failure classes.
- Xia et al., *Agentless*, arXiv:2407.01489, and Yang et al., *SWE-agent*,
  arXiv:2405.15793: simple workflows and effective tool interfaces matter.
- Hayes-Roth, *A blackboard architecture for control* (1985), DOI
  10.1016/0004-3702(85)90063-3; Ensor and Gabbe, *Transactional blackboards*
  (1986), DOI 10.1016/0954-1810(86)90051-8: shared state and controller are
  distinct, and concurrent access requires explicit control.
- Anthropic, *Building effective agents* and *Effective harnesses for
  long-running agents*: workflow selection, durable session handoffs.

FinMAS is a local exploratory motivation for testing organizational variants,
not authoritative evidence for EGO design. The next evaluation after smoke
trials should use representative bounded software tasks with immutable inputs
and independently frozen acceptance tests. The pilot itself is not a substitute
for that evaluation, CX-036 review, or a Godot/Rust architectural decision.

## Pilot closeout evidence (2026-12-18)

Owner WSL host, Prime Agent 0.10.8. The initial live batch produced one complete
Codex gate pass and three hygiene failures caused by ordinary Python bytecode
caches. In the first external trial `normalize` passed, `allocate` was
rejected before its semantic gate, and `report` was correctly blocked. The
cache quarantine correction passed nine offline harness tests on the owner
host. Rechecking copies of the original source outputs without importing their
caches passed the same frozen gates for both independent external tasks and
all three whole-capsule modes. The original failed runs were retained.
A fresh corrected external run passed all three task gates and the combined
candidate gate. Review did not modify any candidate code.

| Run | Seconds | Nominal USD | Outcome |
| --- | ---: | ---: | --- |
| `external-01` | 11.663 | 0.002840838 | Hygiene failure; two independent modules subsequently rechecked, report not executed |
| `flash-01` | 11.214 | 0.001744650 | Hygiene failure; full offline recheck passed |
| `codex-01` | 12.533 | 0.143462000 | REVIEW_READY; full offline recheck passed |
| `native-01` | 52.435 | 0.411773088 | Hygiene failure; full offline recheck passed |
| `external-02` | 19.539 | 0.003471048 | REVIEW_READY |

Evidence paths under ignored `.local/harness-pilot/`: each named run's
`summary.json`, plus `offline-recheck-01/summary.json`. Native usage reported
three distinct Flash child sessions, one Astra root session, and no telemetry
warnings; detailed per-child task ownership was not independently audited.
Reported native cost includes $0.408012000 for the Astra parent and
$0.003761088 for Flash children. These are nominal runtime cost estimates, not
actual Codex subscription charges. Total external expenditure including the
initial failed attempt was $0.006311886. The time column is the original run's
wall clock, not the subsequent offline review duration.

Independent review of the owner-supplied source listings for `flash-01`,
`codex-01`, `native-01` and `external-02`: PASS within the synthetic contracts.
All four normalize names, preserve zero counts, reject blank names/negative
counts and aggregate in name order. All allocate in list order, preserve list
length and do not mutate inputs; a negative count is rejected even after the
limit is exhausted. All report implementations import and actually call both
specified dependencies. Native and external report code redundantly re-sort
already-sorted normalized rows; Flash and external allocation prevalidate
counts in a separate pass, whereas Codex validates each count in one pass.
These are minor efficiency differences, not contract violations. No change
requested. Review used pasted source listings and owner-reported gate outputs;
no claim of independent access to the owner's host or saved session bytes.

Recommendation: accept the synthetic pilot as a functional experiment, not
as a validated production security boundary or general comparative benchmark.
One sample per complete mode, different session cache histories, corrected
prompt/environment for `external-02`, and offline recovery of earlier runs
prevent strong general performance conclusions. The initial external attempt
is not a complete-workload observation. Keep raw experiments local; do not
commit generated capsule implementations, session logs or credentials.

Provisional routing after the pilot: use a single Flash worker for coherent
frozen-spec tasks, a deterministic dependency-aware worker pool when the work
is large enough to benefit from parallelism, Pro for difficult bounded work
(subject to representative evaluation), and Codex for architecture, uncertain
planning, escalation and integration review. Native RLM is a verified option,
not the default schedule for already-decomposed work. The next step is a
bounded real-repository adapter with explicit input projection, owner-owned
acceptance, and isolation appropriate to the content and credentials. Do not
block CX-036 review on speculative harness sophistication. EGO's existing
governance and architecture decisions remain unchanged by this experiment.
