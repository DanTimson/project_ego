# Architecture — Project EGO

## Objective

Project EGO separates three concerns that the original executable combines:

1. **content interpretation** — loading pack data and mapping opaque IDs;
2. **deterministic rules** — computing state transitions without presentation;
3. **presentation** — rendering and input in Godot.

The rules layer must be usable headlessly. This enables differential tests,
scenario replay, AI simulation and future tooling without a live scene tree.

## Dependency direction

```text
local game install
       │
       ▼
tools/ extraction and schema conversion
       │
       ▼
packs/ bindings + locally generated data
       │
       ├──────────────► oracle/ Python reference
       │                         │
       ▼                         ▼
core/ adapters + native/rust/ ◄──── fixtures and differential tests
       │
       ▼
game/ presentation
```

The central invariant is:

> `core/` may never reference `game/`.

The reverse dependency is expected: `game/` may construct and call core objects.

## Layer responsibilities

### `tools/`

Offline authoring and analysis:

- parse and convert `.var` files;
- infer schemas and generate reports;
- build local content packs;
- merge documentation and localization;
- process reverse-engineering evidence.

Tools may depend on ordinary Python libraries. Their output must be deterministic
when committed as a fixture or schema.

### `packs/`

Project-owned metadata:

- pack identity and source fingerprint;
- opcode-to-handler bindings;
- compatibility overrides;
- locally generated data under ignored paths.

Original game data and assets are not repository content.

### `oracle/`

The Python oracle is a permanent **selective** compatibility/reference layer, not a
second complete production runtime. `docs/ORACLE_SCOPE.csv` records current O1–O4
policy metadata for every standing implementation/tool module:

- O1 keeps independently grounded reference kernels;
- O2 keeps a curated, capability-bounded scenario/log integration harness;
- O3 keeps existing mirrors in maintenance-only status without implying deletion;
- O4 keeps vector, specification, research, and provenance utilities without a
  standing parity obligation.

The inventory is not a public API or permanent module entitlement. No class permits
feature expansion by default: a CX-019+ implementation contract must declare its
Python-oracle scope, and reclassification requires deliberate review rather than
silent drift. DELIB-0009 makes pure Rust the default migration target. In the
[accepted CX-039](CX039_RUST_FOUNDATION.md) `ego_core` alone owns weighted
search and both RNG state machines. [CX-040](CX040_TACTICAL_STATE.md) extends
that ownership to persistent spatial state, activation/resources, side/round
scheduling, command preflight and non-strike movement/rest/pass transactions.
[CX-042](CX042_TACTICAL_SIMULATION.md) completes tactical simulation
ownership in `ego_core::Battle`, including combat rules, mutable actor state,
action execution, lifecycle, battle facts, tactical AI and snapshots.
`ego_gdext` translates values and maintains live bridge identities. GDScript
retains content composition, presentation and native
simulation adapters. Python remains an independent reference, not a selectable
backend. The closeout records remaining extension-point limitations and
measured boundary overhead.

### `core/`

GDScript model, rules and required native facades:

- `RefCounted` data and services;
- no Nodes or scene-tree access;
- no presentation assets;
- no autoload dependency;
- deterministic results for a given state, content database and RNG.

`ContentDb` is constructed and passed to consumers. `game/autoload/app.gd` may
hold an active instance for UI convenience, but core rules may not require that
autoload.

### `game/`

Presentation:

- input;
- scenes;
- animation;
- audio;
- UI;
- developer viewers;
- replay of core traces.

Presentation may display or animate a result, but it must not recompute the
mechanic differently.

The playable tactical entry point is `game/tactical/tactical_main.tscn`. Its
controller constructs one `Scenario`, retains that exact model, and drives it
through `ManualBattleSession`. `Scenario.execute_command()` returns the
small structured result (`accepted`, normalized command, refusal reason, new
events, and whether state changed) from the same core path that decides and
applies move, melee, ranged, rest, and pass. `Scenario.query_command()` shares
movement plans, automatic melee approach, and ranged eligibility with that
execution gate. Presentation highlights are advisory UX; a fresh execution
result is authority. The controller never parses battle-log prose for success.

The session remains a neutral `core/` facade: it begins a round without
consuming scripted commands, exposes model queries, and owns no second tactical
state or formula. Independent native Battle instances own their own tactical state,
providers and RNG. Alternating sessions do not share mutable battle context. Scripted `Scenario.run()` remains the
deterministic fixture/replay path.

Unit-command eligibility is model-owned by `ActionPoints.action_spent` and
`ActionPoints.has_resources()`. Partial movement leaves the activation open and
may survive deselection/reselection; after a successful turn-consuming action,
`action_spent` closes only that actor's activation even if capacity remains.
Round start and accepted extra-turn refreshes reopen it. Action definitions
retain `Action.resolved_consumes_action(actor)` as their actor-side policy; every
currently executable CX-013 recipe consumes its actor, while future explicitly
non-consuming recipes must preserve this boundary rather than bypass it in UI
code.

`TacticalCoordinateAdapter` is the sole model/screen coordinate boundary. It
maps offset battlefield cells to pointy-top screen polygons and performs the
inverse hit lookup. Input and drawing code do not duplicate projection
arithmetic.

Optional original presentation assets remain outside both core and rules:

```text
user DAT -> explicit local EGOgrabber -> ignored archive exports
         -> tools/prepare_tactical_assets.py -> ignored namespaced index
         -> explicit categorized local visual mapping
         -> TacticalAssetResolver -> keyed texture or authored fallback
         -> TacticalBattlefieldView / tactical right panel
```

Project EGO never parses DAT. The preparation tool treats EGOgrabber manifests
as untrusted, preserves archive namespace, rejects duplicate/traversing/missing
entries, emits only sorted relative runtime paths, and can print a local BMP
inventory/dimension report. The resolver independently contains every path
below the configured index root.

The Slice-3 visual mapping separates `units`, `shadows`, `portraits`, `terrain`,
`decorations`, and `ui`. Unit-like categories may bind canonical content or an
explicit battle instance; named field/UI categories bind only an explicit
presentation slot. Canonical content has priority within an identity category.
Display name and guessed numeric relationships are never identity. Version-1
Slice-2 mappings remain unit-only compatibility input.

Inspected sprite-like exports use exact RGB magenta as a reserved matte. The
resolver clears only that exact value at runtime; original files and ignored
exports are untouched. This treatment is presentation-only and does not pretend
to recover discarded partial alpha.

`TacticalBattlefieldView` encodes the visual order rather than relying on scene
insertion: terrain, variation, decoration, grid, all shadows, all unit sprites,
bars, then target/selection overlays. Side 0's left deployment retains the
inspected natural rightward sprite facing; side 1 uses a negative horizontal
render scale. The transform is reset before overlays. UI is a separate anchored
320-logical-pixel right-side Control layer. Its textual regions use Containers,
wrapping, and bounded scrolling; the outer panel scroll keeps every action
reachable when vertical space is limited. The 840×720 battlefield presentation
is uniformly scaled and centered inside the remaining clipped region. All input
continues through `TacticalCoordinateAdapter` and the battlefield node transform,
so UI/window scale and facing cannot change a model cell or hit test. No local
file is required: authored terrain, directional tokens, portrait initials,
panels, and buttons form the complete fallback.

### `tests/`

Two kinds of proof are required:

- focused rule tests for formulas, ordering and edge cases;
- deterministic scenarios that compare complete event logs, not only final
  state.

A matching final state can hide a different random call, path tie-break or
status-expiry order. Ordered traces expose the first divergence.

## Campaign and progression ownership (CX-043)

The accepted [CX-043 migration](CX043_STRATEGIC_PROGRESSION.md) transfers
strategic, contested and province campaign authority to
`native/rust/ego_core/src/campaign/`, and expedition, reward, advancement,
medal and decision authority to `native/rust/ego_core/src/progression/`.
GDScript campaign and progression classes are native-backed facades,
content-composition adapters and live-session coordinators. Detached
views are not authoritative simulation inputs. Native publication and
checkpoint replay retain existing lifecycle, identity and RNG semantics.
Presentation, authored definitions, content loading and persistence I/O
remain outside the pure simulation crate.

## Native strategic campaign (CX-028)

`core/campaign/strategic_campaign.gd` exposes the native Rust authority for
the six-province campaign. The composition root injects the trusted project-authored values
from `content/campaign/native_campaign.gd`; core performs no file or scene access.
`query`, `travel`, `build`, `recover`, `recruit`, `finish`, and `abandon` are the shared UI/test
command surface. Returned content, snapshots, and checkpoint values are detached.
Only one exact in-flight `CampaignEncounter` can resolve. `finish` collects its
completed tactical result and applies it through `CampaignRoster` before committing
ownership, position, one turn, and income. Keep victory precedes turn exhaustion.
Abandonment and rejected collection commit no roster, turn, capture, or income.
An attempt serial changes on successful battle opening, including retries, to give
both sides fresh encounter-local IDs; opening itself spends no strategic turn.

Services and checkpoint reconstruction create a roster from persistent definitions,
IDs and current life. They deliberately do not preserve tactical resources or old
roster receipts/revisions. The exact in-flight bridge guard prevents old results
from being replayed across these boundaries. Casualty records remain present and
never deploy or recover. Definitions, deployment, seeds, economy, and the turn
limit are native authored design, with no Genesis strategy compatibility claim.

`game/campaign/strategic_main.tscn` owns input, map/roster presentation and the
temporary tactical child. The tactical child inherits the existing controller and
automated Crimson phase handoff; it can retry from the unchanged map roster or
return safely after a halt. Explicit Apply Result returns a completed encounter to
the model. The main menu keeps standalone tactical and short campaign entries.

`CampaignCheckpointStore` owns one injectable local file path (normally
`user://strategic_campaign.json`). Its version-2 JSON contains content identity and
an observed hash of the full authored campaign, position/ownership, turn/gold,
terminal status, allocation counters, ordered building/turn records, recruit turn
bounds, and roster IDs/actual definitions/life. The model validates
the entire payload into a separate replacement before the UI swaps its current
run. No node, tactical session, tactical RNG, receipt, or mid-battle state is saved.
The store writes, flushes, closes and verifies a same-directory temporary file,
then renames it over the slot without deleting the prior slot first. A failed
write/publication leaves the prior slot intact. New Campaign never writes a save;
only the explicit map Save action replaces the checkpoint. CX-032 accepts matching,
fully validated version-1 native checkpoints through the shared frozen baseline
constructor. Resume does not rewrite the slot; explicit Save upgrades it to v2.
Version 1 supplies zero buildings and earliest conservative turn bounds for its
always-available Home Guards. Other versions or content mismatches fail closed.

The injected native building catalogue owns prices, prerequisites and closed
income/recovery/recruit effects. The model rejects missing/cyclic prerequisites
and invalid effect/unlock references. `catalogue`, `query`, `province_income` and
`recovery_life` provide detached previews/effective values to presentation.
Construction spends before income, commits one turn using prior benefits, then
activates the facility. Recruitment uses the selected definition and the existing
roster/cap/deployment path, with Home Guard as the default for existing callers.
The Home construction view and optional settlement layers define no mechanics.
Native checkpoints validate action-turn uniqueness, prerequisite/unlock ordering,
committed-action bounds and bonus eligibility in the conservative gold ceiling.

## Contested strategic campaign (CX-033)

The native model exposed through `ContestedCampaign` owns faction treasuries, province
control/buildings, independently identified armies, living unit containers and
persistent casualties. `contested_validation.gd` validates both authored graphs
and detached checkpoint replacements. `strategic_policy.gd` chooses legal visible
board commands with authored weights and stable ties; it consumes no tactical RNG.
`content/campaign/contested_campaign.gd` authors both six-province and coast graphs.

Contested commands use explicit End Turn. Each army and troop has a per-round
movement constraint; free transfers, formation and disbanding preserve it. Services
spend before income and are limited to one per faction round at its controlled
Home. Rival phases suspend at player defenses and continue once from their saved
cursor after resolution. Payout follows all rivals once; income facilities built
this round begin contributing next round. Refresh happens only on the next player
round. Last-round objective capture precedes exhaustion.

`CampaignEncounter.open_contest/collect_contest` extends the detached tactical
boundary to both rosters. Azure stays side zero during defense while the actual
attacker flag controls initiative. The existing tactical policy accepts an optional
side for NPC contests; existing callers retain Crimson defaults. Completed results
validate all participants before one strategic publication. Player attacks support
abandon/retry; defense requires a result or explicit concession. Survivor placement,
concession, balance and exact transition order are in [the CX-033 handoff](history/milestones/CX033_CONTESTED_CAMPAIGN.md).

`game/campaign/contested_main.tscn` has graph-independent map, army selection,
individual transfer/formation, services, defense/concession and explicit checkpoint
controls. It reuses the tactical child and presentation theme. Its distinct
`user://contested_campaign.json` slot uses version 3, explicit mode/content hash,
service chronology, formation rounds and spent troop/army budgets, through the
existing atomic store. Pending tactical and rival states cannot save. Original
native entry, slot and v1/v2 reconstruction stay available. These are native
strategic rules, with no expansion of original compatibility or Python scope.

## Province campaign extension (CX-034)

`ContestedCampaign.create` selects the authored province extension. The
native campaign model owns the added knowledge, economy, settlement,
hero and site state. GDScript campaign facades and validation/checkpoint
adapters expose it; `content/campaign/province_campaign.gd` supplies
authored definitions. The same campaign encounter and rival cursor
serve the production command path; faction views redact unknown information
before either UI or rival policy consumes it. Presentation does not supply
mechanical values. Native rules and exact authored values are documented in the
[CX-034 handoff](history/milestones/CX034_PROVINCE_CAMPAIGN.md).

`game/campaign/province_main.tscn` uses its own `user://province_campaign.json`
version-4 checkpoint. A bounded journal of accepted strategic commands and
completed tactical inputs is replayed through production guards into a separate
model before exact state/journal comparison and publication. Saves occur only
on the quiescent map, including a terminal map; unfinished encounters and
pending rival resolution do not serialize. Earlier modes and save slots remain
separate. No original-game economy, hero or save parity follows from this
native implementation.

## Distributable demo boundary

The exported composition root is `game/demo/demo_main.tscn`; it is a small
presentation shell that transitions to the tactical and campaign entry scenes. Release
metadata is external to the PCK and is read from `BUILD.json` beside the
executable, with a development fallback when absent.

The release UI baseline is a 1152×648 logical content area with a 960×540
minimum. Godot high-DPI support remains enabled. `canvas_items` scaling with
`expand` aspect handling scales Controls, fonts, tactical drawing, and optional
textures together; the project does not apply a second font-only or DPI factor.
These settings define logical layout coverage, not proof of a particular Windows
scale setting. Exported Windows DPI acceptance remains a manual release gate.

`TacticalAssetResolver` treats extracted artwork as optional presentation. An
explicit tool/test root wins; exported builds next probe executable-adjacent
`local_assets/`, while editor development probes ignored
`res://.local/eador_assets/`. Failure at every probe leaves the authored fallback
path intact. These paths never define `ContentId` or model identity.

`tools/build_demo.py` remains the authoritative single-mode public/private
packager. It rejects tracked changes, exports a `git archive HEAD` staging tree,
and uses one cached executable/PCK payload per commit and Godot version. Each run
owns only one unique temporary child under either the portable ignored default
or a caller-selected staging parent suitable for Windows-backed WSL export.
Public packaging never consults a local asset root. Private packaging adds only
the strict mapped-image closure after export and regenerates a self-contained
runtime index.

`tools/build_release_pair.py` is a thin official-release orchestrator, not a
second packager. It selects the released commit epoch unless explicit
`SOURCE_DATE_EPOCH` takes precedence, invokes the existing builder for both
modes, and reuses the package scanners, private closure check and EXE/PCK
identity logic before writing an ignored pair manifest. Both staging and final
artifacts are ignored; detailed prerequisites, hygiene gates, fresh-clone
acceptance and recipient workflow are in `docs/DEMO_RELEASE.md`.

## Evidence flow

Reverse-engineering artifacts are evidence, not runtime dependencies.

```text
assembly / call sites / layouts
              │
              ▼
docs/REVERSE_ENGINEERING.md
docs/FUNCTION_MAP.csv
eador_runtime.h
              │
              ▼
compatibility pseudocode and tests
              │
              ▼
oracle/ and core/
```

Recovered executable behaviour is tied to the inspected build. Conflicts with
published documentation or play observation are recorded in
`OPEN_QUESTIONS.md`; they are not silently reconciled.

## IDs and content binding

Ability, upgrade, action and unit identifiers are opaque pack-scoped values.
Vanilla and New Horizons can assign different semantics to the same numeric
opcode.

Core code therefore resolves numeric IDs through pack bindings. Passive modifier
bindings have two independent output dimensions:

```text
source opcode → pack/profile binding ─┬→ stable handler name → numeric hook
                                      └→ validated EGO semantic identities → rule queries
```

`Modifier` retains the source opcode while legacy consumers still require it,
but semantic queries never derive meaning from that number, pack-id equality or
a content fingerprint. The closed `ModifierSemantic.Query` vocabulary is
normalized and serialized in canonical order; unknown semantic names fail the
binding closed. Native and synthetic normalized modifiers may carry semantic
identities with no legacy opcode. Unit, active-status and environment/aura
providers are queried through the same effective semantic boundary.

CX-017 establishes only the first three passive semantic queries (stamina-write,
melee-exchange and morale-underflow suppression). Other raw modifier consumers
remain explicitly transitional. A missing binding or handler must still be
reported; semantic metadata neither invents a handler nor changes unbound-opcode
behavior.

## Scenario profiles and content dependencies

Rules-profile identity and content-pack identity are orthogonal. A scenario
selects exactly one `profile` (`native` or a supported compatibility profile),
while an optional scenario-level `content` declaration selects and verifies a
pack snapshot. A canonical scenario uses:

```json
{"content":{"pack":"genesis","version":"...","fingerprint":"sha256:..."}}
```

`pack` is required, as is at least one of `version`, `build` or `fingerprint`;
every supplied discriminator is checked. Selecting `genesis` rules does not
select Genesis content, and `native` rules may consume any compatible injected
pack.

Inline scenario units remain complete portable snapshots and do not consult
content. A canonical unit instead has the closed envelope:

```json
{"id":"attacker-1","def":"genesis:unit/5","at":[0,0],
 "overrides":{"stamina":4}}
```

`def` is content-definition identity, `id` is battle-instance identity, `at` is
battle placement, and `name` in the resolved definition is presentation. The
composition-root `Scenario` receives a small content provider. It verifies the
scenario's declared pack plus every supplied version, build and/or `sha256:`
fingerprint, resolves definitions before constructing combatants, deep-copies
the definition, applies explicit overrides, and finally applies scenario-owned
identity and placement. `ContentDb` implements this seam through the existing
pack and roster loader; rule code never loads a pack or branches on pack ID.

A fingerprint identifies the exact local metadata/content snapshot used. Each
provider computes it from canonical JSON with SHA-256 when provenance is
requested; a fingerprint declared by pack metadata or supplied to a synthetic
provider is only an assertion, is rejected if stale, and is never returned in
place of the observed digest. The snapshot excludes paths, timestamps,
enumeration order and machine state. It does not establish legal transferability
or semantic compatibility. Portable synthetic scenario fixtures run on a fresh
clone. Actual locally extracted pack checks are isolated in the `requires-pack`
tier and skip clearly when `packs/<id>/data` is absent.

Content compatibility is a separate provider contract with normalized
`genesis`, `new_horizons`, or `unspecified` identity. It is never derived solely
from arbitrary pack-id equality or a snapshot hash. A bindings manifest may
declare it, and `ContentDb.load(..., legacy_profile=...)` /
`ContentDb.load_pack(..., legacy_profile)` lets the existing legacy Genesis/NH
loader make inherited compatibility explicit for stock-derived `.var`/supported
`.dat` data, including differently named data mods. Scenario composition may
explicitly assert `content_compatibility_override: "genesis"`; the normalized
state records the override and its `load_override` source.

Serialized identity has one owner per field: canonical `def` supplies
`Combatant.content_id`, while scenario `id` supplies
`Combatant.instance_id`. Inline units cannot serialize either runtime field;
they remain pack-free, receive an empty `content_id`, and take instance identity
from `id` (or the established display-name fallback when `id` is absent).
The closed canonical definition/override envelope keeps `ammo_base` and `tier`
as static definition inputs, but rejects internal `definition_id` plus lifecycle
instance state (`morale_break_accumulator`, `damage_received`,
`original_definition`, `battle_owned`, `discarded`, and `last_position`). Inline
synthetic scenarios may initialize that battle state for deterministic tests;
this does not widen the authored content schema.

## Resolution pipeline

Modifiers are not actions.

- A **modifier** passively participates at a defined resolution hook.
- An **action** is selected, has legality and costs, and can temporarily alter
  which modifiers participate.
- A **runtime status** is an address-free `Status` model owned by one
  `Combatant`. It keeps project-local identity/grouping separate from display
  text, owns mutable duration/stack state and its `Modifier` instances, and has
  explicit copy/serialization operations.
- An **event** records a resolved transition for trace/replay.

Explicit unit-action execution has a separate engine-native composition
boundary:

```text
source ability ID -> canonical Action definition -> recipe resolver
                  -> immutable ordered ActionExecutionPlan -> shared primitive
```

`Action` remains content/player identity plus execution-neutral metadata; it is
not battle-instance state. A pack-namespaced definition may carry a version-1
declarative recipe that is normalized and validated by content composition.
The safe schema can express only ordered selected-enemy stamina drains and at
most one final melee attack with a literal positive exact rational scale. A
magnitude-sourced drain reads the resolved per-unit `Action.magnitude`; grants
may still override only that existing allowlisted field and receive an isolated
copy of the normalized recipe. Malformed recipes fail strict composition; in
permissive composition they retain durable diagnostics and refuse before
payment. The shared `crushing_blow` and `shield_bash` identities always retain
their engine recipes and reject pack declarative overrides.

The recipe resolver performs only canonical identity to fresh-plan construction.
A typed plan executor owns ordered operation iteration. Scenario owns
command/turn and target validation, one-time payment, battle orchestration and
neutral trace output, delegating operation details to existing melee and
tactical-stamina primitives rather than per-action combat algorithms. Plans
still contain only `AttackOp` and drain-only `ResourceDeltaOp` values. The
attack context carries an integer rational scale only for the initiating
primary; the stamina operation accepts no positive restoration path. Nothing
dispatches on display text, source IDs, binary offsets or raw legacy opcodes.
The explicit-unit-action resolver remains separate from generic
spell/battle-effect content and from any future R17 event vocabulary.

Modifier providers remain layered. Unit-owned/intrinsic modifiers are the R6
ranged early-provider set. Status/runtime modifiers and environment/aura
modifiers enter only through the later-provider path; a status cannot resurrect
an early ranged sum of zero. `Statuses` owns the stable apply/stack/reject,
explicit removal and explicit shortening policy, while `Status` owns instance
state. `Status.restrictions` stores a normalized, independently copyable set of
typed tactical capabilities (`movement`, `melee`, `ranged`, `casting`, and
`activated_action`). `Statuses.can_perform()` is the query-on-demand authority:
restrictions union naturally across active status instances, and each owning
command checks only its own capability. Ordinary movement, melee and ranged
commands consume their matching restriction; activated actions consume only
`activated_action` before payment and plan execution, regardless of any
`AttackOp` in the resolved plan. There is no production casting command yet, so
casting currently has the typed query boundary only. The removed generic
`prevents_action`/`can_act` surface has no replacement universal boolean.
No round, side, selection, activation or extra-turn hook owns automatic
status ageing until the R13 lifecycle boundary is observed and accepted. The
pre-existing explicit `tick_round` reference helper remains isolated for
regression disclosure; it is not called by battle flow and does not define that
boundary.

Synthetic scenarios may declare `statuses` on a unit. Each declaration constructs
fresh status and modifier objects, and active status state is included in trace
and final-state output. Status-free scenarios retain their established output
shape.

The tactical received-damage sink owns channel accounting, explicit
remove-on-damage status removal and life subtraction. On a fatal event it calls
one battle-contextual `DeathLifecycle` resolver immediately. Generic
`DeathLifecycle` preflights the injected replacement decision before adjacent
death morale, runtime-marker rollback or status clearing, then owns those
successful-path mutations, revival/replacement/final living-occupancy removal
and side transfer. An exercised unresolved/error decision fails visibly and
coherently dead/nonoccupying while preserving the preflight-protected morale,
definition and status state. The sink propagates that narrow runtime failure
through exchange and Scenario command results and halts later commands. It
contains no Genesis source records, profile/content qualification, or universal
`0x5B` assertion. The sink returns `fatal_event` separately from the resolver's
final alive state; neither field is kill credit, reward, permanent-death policy
or an R17 trigger.

The dedicated Genesis death-replacement resolver is constructed at the Scenario
composition root. Only Genesis rules plus Genesis-compatible content make its
Genesis marker applicable. It owns the fixed tier-to-source-record edge,
qualified provider source lookup, canonical definition conversion, and upfront
validation of all four targets. Strict/default construction fails before battle
state on compatibility mismatch or any unresolved target. Explicit
`death_replacement_load_mode: "permissive"` retains durable diagnostics and
allows unrelated paths, but an applicable unresolved replacement returns an
explicit runtime failure rather than disappearing or falling back to an equal
number in another pack. Revival still precedes an already-injected replacement
decision inside generic lifecycle ordering.

`Combatant.original_definition` is a narrow static definition snapshot for
battle transformation rollback. It excludes current resources, position,
runtime statuses and activation state. Persistent dead records remain in their
side roster but outside living occupancy; battle-owned records are removed from
the active side roster. `last_position` preserves neutral final tactical
identity without defining a corpse category or presentation rule. Replacement
uses the injected content-provider seam where canonical content exists; the
current tactical runtime has no strategy/army writeback object.

Ordering is part of the mechanic. In particular, the recovered melee path
processes secondary effects before committing the primary life loss. Fatal
lifecycle order is replacement-decision preflight, then—only on a completable
decision—death morale, runtime-marker scan with rollback, complete status clear,
revival/replacement/finalization, and optional side transfer. The preflight and
fail-closed error surface are Project EGO failure containment, not a newly
recovered Genesis ordering claim.

CX-018 records APA-005A and APA-005B as confirmed immediate correctness defects:
Scenario construction is now atomic across aura projection, and fatal replacement
errors cannot publish phantom living state. This narrowly extends the existing
IR-1/CX-011 containment boundaries; the other architecture-audit findings remain
separate deliberation/deferred work and do not imply an engine rewrite.

## Determinism policy

Exact replay requires agreement on:

- underlying PRNG and seed lifecycle;
- bounded-random adapter;
- number and order of random calls;
- integer truncation points;
- fixed iteration order;
- pathfinding tie-breaks;
- status insertion/removal order;
- action and reaction ordering.

Named independent streams are currently a Project EGO design. They are useful
for testing, but they are not established as original-game behaviour.

## Compatibility versus modernization

A modernized rule may coexist with a legacy-compatible rule when both are named
and selectable. It may not replace recovered behaviour while continuing to
claim exact compatibility.

Typical acceptable split:

```text
legacy_genesis: preserve modulo bias and integer quirks
ego_default:    corrected or generalized behaviour
```

The legacy path should have golden tests before a divergence is introduced.

## Documentation ownership

- `FORMULAS.md` — quantitative and ordering rules.
- `OPEN_QUESTIONS.md` — unresolved facts and contradictions.
- `STATUS.md` — implementation and evidence coverage.
- `REVERSE_ENGINEERING.md` — binary-derived checkpoint.
- `FUNCTION_MAP.csv` — address-indexed navigation.
- `LAYOUT.md` — physical repository organization.
- `AGENTS.md` — contribution and evidence discipline.
