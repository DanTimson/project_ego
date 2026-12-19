# Status — Project EGO

This is the live implementation/compatibility coverage map, not a release claim.
Baseline: accepted [CX-040](CX040_TACTICAL_STATE.md) on Godot
`4.8.stable.official.6b1d9928d`: native spatial state, activation, scheduling
and command preflight/movement/rest/pass authority, alongside CX-039 weighted
search and both RNG state machines. GDScript retains unmigrated rules and presentation. Retains the accepted CX-036
simulation behavior and CX-037 isolated architecture experiments; update the
relevant coverage cells when new
work is accepted. See [documentation navigation](README.md) for topic ownership
and [the task queue](CODEX_WORK_QUEUE.md) for review states. Detailed historical
status prose remains in [the CX-034 snapshot](history/status/CX-034-STATUS.md).

## Playable native scope

| Mode | Current coverage | Reference |
|---|---|---|
| Standalone tactical | Hot-seat direct scene; menu Play Demo runs deterministic automated Crimson phases. | [Tactical slice](PLAYABLE_TACTICAL_SLICE.md), CX-024/025 |
| Campaign Demo | Ford and Watchpost, persistent surviving roster, retries and apply-once result. | CX-026/027 |
| Native strategic | Six-province authored map, Home services, construction, recruitment and v1/v2 checkpoint handling. | CX-028/032 |
| Contested | Faction rounds, armies/garrisons, transfers, rival commands, defense/concession and v3 checkpoint. | CX-033 |
| Province exploration & heroes | Faction knowledge, exploration, gold/crystals, districts, stability, heroes, equipment, XP, sites, tribute and v4 replay-validated checkpoint. | CX-034 |
| Progression chronicle | Opt-in expedition with persistent battle rewards, unit/hero advancement, medals and configurable pending decisions; bounded Genesis and NH unit routes. | [CX-036](CX036_PROGRESSION.md) |

All strategic values and the current rival policy are authored Project EGO
rules. They do not establish original Genesis/NH strategic compatibility.
[Subsystem guide](current/SUBSYSTEMS.md) identifies entry points, implementation
owners, persistence boundaries and the accepted review routes. The full CX-034
route reached victory in round 12 at 133 gold / 34 crystals. The previous native
and contested routes remain regression gates.

## Compatibility and implementation coverage

| subsystem | evidence | Python oracle | GDScript core | parity status |
|---|---|---|---|---|
| attack randomisation and chip damage | published tables + binary | implemented with native stream model | native + `LegacyRng` vector-tested | exact CRT generator and adapters implemented in isolation; end-to-end legacy call ordering pending |
| stamina and wound multipliers | published tables + binary; R11 complete source-consumer audit | implemented | implemented | low-stamina penalties remain live; CX-017 routes stamina-write suppression through `stamina.mutation_suppressed` across unit/status/environment providers |
| effective ordinary/ranged defence | Genesis binary `004D0820`/`004D06B0` | implemented | implemented | R9 fixture-covered: all providers precede exact-zero-stamina trunc0 halving and final floor-zero clamp; provider sets remain distinct |
| morale attack multiplier | Genesis binary + independent NH table | implemented + binary fixture | implemented | full curve and signed rounding recovered; R6 early-provider cutoff and distinct melee/counter minimum handling are fixture-covered |
| modifier pipeline | docs, data, binary providers | implemented in part | implemented in part | CX-017 tranche 1 adds pack-qualified validated semantic identities and migrates stamina-write, melee-exchange and morale-underflow queries; other raw modifier consumers, target applicability and wider provider coverage remain incomplete |
| activated actions | public/data families + selective binary edges | typed built-in plus bounded declarative pack plans | typed built-in plus bounded declarative pack plans | source ID → canonical `Action` → validated recipe → fresh immutable ordered plan → shared primitive is implemented; pack-namespaced v1 recipes may compose only melee `AttackOp` and drain-only stamina `ResourceDeltaOp`; the other twelve reference actions and generic battle effects remain unsupported |
| runtime statuses | public/project stable policy + unresolved binary lifecycle | stable container, stacking/resistance, explicit manipulation and typed capability restrictions implemented | first-class `Status` model integrated through `Combatant`, later modifier providers, scenarios and capability-owning commands | stable container plus CX-015 typed capability parity coverage implemented; generic action prevention removed; automatic duration tick/expiry and `UNTIL_NEXT_TURN` clock remain open pending R13 |
| tactical capability restrictions | DELIB-0006 project architecture | query-on-demand movement/melee/ranged/casting/activated-action authority; existing command surfaces integrated | matching typed authority; manual query/execution and direct command surfaces integrated | CX-015 review-accepted; casting is query-only because no production casting command exists; no raw legacy restriction IDs are bound |
| level-up selection | data + binary + versioned documentation | reference implementation in part | CX-036 playable ordered cumulative offers, manual/automatic choices and persistent effects in the bounded expedition | explicit provisional weighting and exhaustion policies; exact PROG-002/R15 behavior remains unresolved |
| battle rewards and decisions | versioned documentation + owner-approved provisional policies | no second implementation required | battle facts, XP, supported medals, hero milestones and persistent dependency-aware decisions with strict/enhanced resolution | bounded Genesis and NH ordinary-unit route; exact compatibility and broader effect coverage unresolved |
| battlefield coordinates and adjacency | binary + controlled observation | implemented | implemented | adjacency recovered; R14 large-unit logical-footprint protocol ready |
| pathfinding and occupancy | Project EGO design + observations | implemented | implemented | tie-break tests present |
| round/side control | binary `004EC4C0`/`004E6530`/`004E0280`/`004DE2B0`; owner-confirmed terminality | implemented | implemented | whole-side phases and pre-action capacity-preserving reselection remain; successful consuming commands close only their actor's activation; explicit order fixture still needed |
| melee execution | binary | partial compatibility model | counterattack path plus tactical fatal lifecycle implemented | EXP-CI11 fatal-event sequencing distinguishes first-strike survival from fatal-primary retaliation suppression; R17 secondary ordering remains excluded |
| ranged execution | binary | partial compatibility model | partial | one-shot `cmd_shoot`, exact ranged early-provider zero cutoff, the R8 live-capacity comparator/restoration ordering, CX-009 terminality and central fatal lifecycle routing are implemented; CX-022 adds represented personal/unit and runtime/status speed deltas before stamina reductions at round/extra-turn refresh, rollback clamp and ranged spending; full modifier-7 parity remains partial: commander/squad eligibility and stacking, legacy binding/composition, Extra Shot/two-shot action execution and special modes remain incomplete |
| damage channels and death | binary + DELIB-0007 profile/content architecture | implemented tactical lifecycle + dedicated Genesis replacement resolver | implemented tactical lifecycle + dedicated Genesis replacement resolver | CX-016 qualifies the recovered tier 1..4 source records 21/37/56/65 by Genesis rules and an explicit/inherited Genesis-compatible content contract, validates canonical targets strictly by default, and supports diagnostic permissive loading; generic lifecycle owns no raw Genesis IDs or universal `0x5B` meaning; large-hit morale delta/`0x19`, hero-wide cohort, original-game strategy writeback, corpses, rewards, NH replacement and R17 remain outside this tranche |
| battle actions and target legality | public/data descriptions + selective binary evidence | adjacent enemy legality, exclusions and mutation-free refusal implemented for two unit actions | matching implementation | canonical typed unit-action command is covered; R16 stays retired and generic battle-action effects remain separate/unimplemented |
| battlefield generation from terrain data | `.var` documentation | partial | model supports tiles | generator not complete |
| scenario format and traces | Project EGO design | inline and canonical-definition units implemented | inline and canonical-definition units implemented | portable synthetic parity fixture covers provenance, merge and identity |
| content packs and bindings | data analysis | implemented; `ContentDb` is a scenario provider | implemented; `ContentDb` is a scenario provider | canonical content ID, battle-instance ID and display name remain separate; actual content requires a verified local pack snapshot; New Horizons identity/plumbing exists but its rules profile is deliberately rejected as incomplete |
| `.var` lexical parser | binary | tools exist | n/a | record schemas incomplete |
| original unit upkeep/recruitment | binary | not normalized | original compatibility not implemented | native recruitment exists; original rules remain unresolved |
| original province income/economy | binary | not normalized | original compatibility not implemented | CX-028/032/033/034 implement authored native economy, not recovered economy |
| original tactical AI scoring | decompilation corpus | not consolidated | original scoring deferred | deterministic native Crimson policy implemented; no original AI parity claim |
| presentation | authored native design + direct local visual inspection | n/a | standalone and campaign UI, local assets, fallback visuals, audiovisual interaction and playback | CX-029–034 accepted host reviews; CX-036 diagnostic UI functionally tested, production visual review deferred; not original parity |

## Outstanding compatibility boundaries

- Exact shared legacy RNG end-to-end ordering, conditional reseeding and original
  persistence remain incomplete despite recovered and vector-tested primitives.
- R12 return-anchor lifetime, R13 status duration/start-effect timing, R14 large
  unit footprint and the remaining R17 secondary-effect ordering are bounded
  evidence questions. Consult [open questions](OPEN_QUESTIONS.md),
  [binary requests](BINARY_REQUESTS.md) and [observation protocols](observations/README.md).
- Original strategic economy, broad action/effect classification, terrain
  generation and original AI scoring are incomplete. Native versions do not
  close those compatibility questions.
- `genesis` and `native` are executable rules profiles within their implemented
  capability boundaries. `new_horizons` identity/routing exists but Scenario
  rejects its incomplete rules profile; a native rules/content pairing is not
  NH rules compatibility. See [DELIB-0003](deliberations/0003-ruleset-profiles/decision.md).
- Canonical scenarios resolve only a declared compatible content snapshot.
  Content fingerprints identify snapshots, not legal transferability or rules
  compatibility. Portable fixtures remain independent of original content.
- Python is a selective permanent oracle, not a second production runtime by
  default. See [DELIB-0008](deliberations/0008-python-oracle-scope/decision.md)
  and `ORACLE_SCOPE.csv` for the O1–O4 scope policy.

## Validation and release boundary

CX-034 is DONE after independent review and the host playthrough. The accepted
baseline reports 356 pytest passes and 52 passing Godot scripts with one expected
missing-pack skip. These are historical acceptance results, not a new test run.
Use [validation and release navigation](current/SUBSYSTEMS.md#validation-and-release)
for current commands and [the CX-034 handoff](history/milestones/CX034_PROVINCE_CAMPAIGN.md)
for the exact review record. CX-035 is DONE after independent implementation
review and corrected host gates: independent portable pytest 389 passes / nine
skips; native Godot portable 52 passes / one expected skip, content 53 passes /
zero skips. It adds local content discovery, snapshot preparation and execution
workflow infrastructure, without changing gameplay semantics or runtime pack
bytes. See [CX-035 handoff](CX035_CONTENT_INFRASTRUCTURE.md) and
[local content guide](LOCAL_CONTENT.md). Historical source inputs remain
required; the CX-035 NH bundle is DAT-only. CX-036 additionally indexes an
identified NH distribution and its documentation without claiming a complete
NH rules profile. CX-036 is DONE after independent review and combined-tree
gates (portable Python 417/9, Godot 63/1; content Python 424/2, Godot 64/0,
passes/skips). See [CX-036 closeout](CX036_PROGRESSION.md#independent-review-and-integration-closeout).
CX-037 is DONE as an isolated architecture evaluation: the owner reproduced
the Godot 4.3 standing gates and benchmark correctness checks. At that checkpoint both newer
Godot candidates had four failing production test scripts; experimental
Rust extension and CLI results did not authorize a runtime change. See
[CX-037 closeout](CX037_ARCHITECTURE_EVALUATION.md#independent-review-and-closeout).
CX-038 is DONE: Godot 4.8 is the accepted production runtime. The four
regressions were resolved, clean imports stabilized, the public/private
Windows pair passed actual executable smokes, and the owner reported that
in-game presentation was satisfactory. Independent portable Godot: 63
passes / one missing-pack skip. No production Rust or rules migration. See
[CX-038 closeout](CX038_GODOT_MODERNIZATION.md#independent-review-and-acceptance).
CX-039 is DONE after independent source review, the fatal-refusal correction,
repeat native and standing gates (portable Python 430/9, Godot 64/1; content
Python 437/2, Godot 65/0), Windows package pair and satisfactory interactive
owner review. Rust ownership is limited to this migration boundary; no new
compatibility or release claim. See
[CX-039 closeout](CX039_RUST_FOUNDATION.md#independent-review-and-acceptance).
CX-040 is DONE after independent source review, R1–R4 corrections, repeat
native/standing gates, 12,804 original and 48 corrective exact comparisons,
matched benchmark signatures, Windows package pair and owner interactive
review. See [CX-040 closeout](CX040_TACTICAL_STATE.md#independent-review-and-acceptance)
for performance regressions and retained edge-case limitations.
Milestone 0.2 is a separate historical released
prototype (`aa0de561f53889d2465fd75c80a3a3f40c986f0d`); acceptance of later native
milestones is not a new packaged release or a declaration of full compatibility.

The repository remains the mixed research/prototype lineage. The public-lineage
entry gate and provenance holds are unchanged. See [provenance policy](PROVENANCE_AND_DATA_POLICY.md),
[public-lineage gate](PUBLIC_LINEAGE_GATE.md) and `AUDIT_LEDGER.csv`.
