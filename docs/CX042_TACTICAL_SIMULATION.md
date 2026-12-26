# CX-042 — Native tactical simulation ownership (design)

This is the workstream-P architecture and baseline-probe plan for CX-042. It is a
design document, not an implementation. No production edit happens before owner
approval. Workstreams R (rules and owned actors), B (battle, actions and AI) and
I (integration and cutover) execute the staged plan below; the sealed baseline
probe (`tools/cx042_probe.gd`) is the differential gate that every stage must
keep byte-identical.

DELIB-0009 makes pure Rust the default target for simulation logic. CX-039
transferred grid/search and both RNG state machines; CX-040 transferred
persistent spatial state, activation/resources, side/round scheduling and
command preflight/transactions. This document inventories what remains in
GDScript and proposes the single native owned state that R/B/I will build.

---

## 1. Remaining tactical authority and state writers

CX-040 left the following authority in GDScript. "State" means a value the
battle mutates and must own; "rule" means a pure computation over that state;
"orchestration" means ordering and event emission. The probe captures all of
these through the public Scenario path.

### 1.1 `core/model/`

| Class | Remaining authority | Kind |
|---|---|---|
| `Combatant` | life, morale (+`morale_base`), base stats (attack/counter/ranged/shooting_range, defence/ranged_defence/resist, speed), `attack_bonus`/`defence_bonus`/`conditional_bonus`, `flags`, `subtypes`, `modifiers`, `statuses`, `ammo_base`, `morale_break_accumulator`, `damage_received[4]`, identity (`content_id`, `instance_id`, `name`, `definition_id`, `tier`), transformation (`original_definition`, `battle_owned`, `discarded`, `last_position`), `alive`, `stamina_recovery`, derived queries (`has_flag`, `has_modifier_id`, `has_modifier_semantic`, `all_flags`) | state + derived |
| `Modifier` | immutable carrier (`ability`, `handler`, `hook`, `power`, `params`, `source`, `duration`, `semantics`, `outside_multipliers`) | data |
| `Status` | status instance (`id`, `name`, `source`, `duration`, `power`, `modifiers`, `tick`, `decay_per`, `stacking`, `restrictions`, `hostile`, `remove_on_damage`, `tags`) | state |
| `ModifierSemantic` | closed semantic query vocabulary (3 queries) | data |
| `Battlefield` | `line`/`_round_axial`/offset↔axial conversion, `adjacent_occupants`, Tile proxy metadata | rule/data (thin over native) |
| `Action` | action definition (`cost_stamina`, `cost_ammo`, `attack_surcharge`, `consumes_action`, `free_action_for`, `magnitude`, `damage_scale`, `suppresses`, `scales`, `excluded_targets`, `grants`, declarative recipe), `availability`/`pay` | rule + data |

The `EgoActivation` native handle already owns activation/resources fields
(stamina mutation, movement/action flags, limiter). Life, morale, statuses,
modifiers, flags, subtypes and `damage_received` remain GDScript-owned mutable
state.

### 1.2 `core/rules/`

| Class | Remaining authority | Kind |
|---|---|---|
| `Damage` | the attack pipeline: `current_attack`/`current_defence`/`current_resistance`, `roll_attack`, `negative_damage_hits`, `attack_power_before_randomisation`, `resolve_attack`/`resolve_ranged_attack`, provider collection (`effective_modifiers`, `has_effective_modifier(_semantic)`, `effective_modifier_value`), `adjust_morale`, `apply_received_damage` (received-damage sink) | rule |
| `Pipeline` | hook ordering (`at`), `resolve`/`flag` dispatch through `AbilityRegistry` | rule |
| `Handlers` | 14 named handlers + derived queries (`spells_granted`, `knows_terrain`, `regeneration_rate`, `defence_stat_for`) | rule |
| `Counterattack` | retaliation eligibility (`why_no_counter`), first-strike ordering, `resolve` exchange, `morale_kill_share`, `rider_fires` | rule + orchestration |
| `Stamina` / `Morale` / `Wounds` / `Charge` | numeric modifier curves, speed penalty, morale banding, command-entry charge | rule |
| `Statuses` | apply/stack policy, `remove_on_damage`, `remove`, `reduce_duration`, `can_perform` (restriction gate), `effective_duration`, `active_modifiers`, `serialize`; `tick_round` (provisional, uncalled) | rule |
| `Auras` | collect/reach, stacking resolution, `modifiers_for`, `tick_for`, `apply_tick` | rule |
| `DeathLifecycle` | `resolve` (death/replacement/revival/transfer/rollback ordering), `transfer_to_opposite_side`, `normalize_definition`, aura upkeep, scenario position | rule + orchestration |
| `GenesisDeathReplacementResolver` | tier→source-record mapping (`21/37/56/65`), `0x5B` marker detection, strict/permissive validation | rule |

### 1.3 `core/battle/`

| Class | Remaining authority | Kind |
|---|---|---|
| `Scenario` | composition root: profile/RNG/charge composition, content preparation, command validation (`query_command`), command execution (`cmd_move/attack/shoot/rest/action/extra_turn/end_phase`), exchange (`_strike`), approach, aura upkeep, opening restrictions, `run`/replay, `final_state`, observations | orchestration + state |
| `ScenarioNumericOrdering` | trace plumbing (`TRACE_SOURCES` filter), `genesis_charge`, `resolve_exchange` | orchestration |
| `RoundLoop` | `BattleState`/`Side` wrappers, `living()`, `first_side`, `begin_battle`/`begin_new_round`, `activatable`, `phase_done`, `end_phase`, `auto_end_phase_if_exhausted`, `battle_over` | orchestration (thin over native) |
| `ActionPoints` | facade over `EgoActivation` + stamina-suppression query | orchestration |
| `ActionExecutionPlan` / `ActionRecipeResolver` | typed ops (`AttackOp`, `ResourceDeltaOp`), executor, canonical-id→plan | rule |
| `CombatContext` | battle services (`pipeline`, `environment` Callable, `fatal_resolver` Callable), `stat_contributions`, `speed_contribution` | orchestration |
| `ManualBattleSession` | presentation facade, command history | orchestration |
| `BattleObservation` | detached presentation facts | data |
| `Facts` (`battle_facts.gd`) | opt-in accounting | rule |
| `ai/policy.gd` (`CrimsonPolicy`) | demo AI policy (choose/run phase) | rule |

### 1.4 Content normalization and the consumer boundary

Content normalization stays a **separate GDScript concern** and is not part of
the Rust tactical state:

- `core/content/` (`ContentDb`, `ContentPack`, `Roster`, `AbilityRegistry`,
  `ActionDefinitionComposer`, `DeclarativeActionRecipe`, `ScenarioContentProvider`,
  `ContentId`) turns pack/binding data into normalized definitions (stat dicts,
  `Modifier` records, action definitions with declarative recipes). Rules never
  load or branch on pack identity.
- The consumer boundary is the `Scenario` composition root: it receives an
  injected content provider, resolves definitions, applies overrides, and builds
  combatants. The Rust simulation should receive **already-normalized** inputs
  (resolved definition dicts), not pack data, so `ego_core` keeps no Godot,
  content-loading or provenance dependency.

Classification for the cutover: `Combatant`/`Status`/`Modifier` state and every
`core/rules/` + `core/battle/` rule/orchestration above move into Rust.
`core/content/` normalization and `game/` presentation remain GDScript. The
`AbilityRegistry` handler-name indirection is mirrored in Rust as a closed
handler dispatch (see §4.4); `Handlers` becomes the Rust implementation of the
same closed vocabulary.

---

## 2. Single native owned state

Replace the per-object mirrors (`EgoActivation`/`EgoSpatial`/`EgoSchedule`/
`EgoCommand`) and the GDScript-owned `Combatant` fields with one `Battle`
type in `ego_core` that owns the complete tactical state. GDScript retains no
duplicate mutable authoritative state; it holds only presentation facades and
detached projections.

```text
ego_core::battle::Battle
 ├─ field: Spatial                     (existing)
 ├─ sides: Vec<Side>                   (id, name, initiative, is_attacker, passed)
 ├─ units: Vec<Combatant>              (full owned state)
 │    ├─ identity (instance_id, content_id, name, definition_id, tier)
 │    ├─ stats (life/base, morale/base, attack, …, speed, bonuses, ammo, ammo_base)
 │    ├─ activation (movement_remaining, steps, action_spent, forced_rest, resting, limiter)
 │    ├─ flags, subtypes
 │    ├─ modifiers: Vec<Modifier>
 │    ├─ statuses: Vec<Status>
 │    ├─ damage_received: [i64; 4], morale_break_accumulator
 │    └─ lifecycle (original_definition, battle_owned, discarded, last_position, alive)
 ├─ rng: RngRuntime                    (Named or Legacy; existing state machines)
 ├─ schedule: Schedule                 (round, active_side; existing)
 ├─ events: Vec<Event>                 (ordered structured events, replaces GDScript log)
 └─ facts: Facts                       (optional accounting)
```

`Battle` is constructed once from normalized inputs and owns every mutation.
Commands are typed (`Move`, `Melee`, `Ranged`, `Rest`, `Pass`, `Action`,
`ExtraTurn`) and return a `Reply` carrying refusal code, the ordered `Event`
stream, and (optionally) a snapshot. `Counterattack.resolve`, `Damage`,
`DeathLifecycle`, `Statuses`, `Auras` and `ActionExecutionPlan` become
functions/methods over `&mut Battle`, preserving exact RNG call order and
integer truncation.

Rules that today take bare `Combatant` objects (`Damage.current_attack`, etc.)
remain reachable through read-only projections or a `Battle` reference; the
presentation facades adapt without owning state.

## 3. Identifiers

| Concept | Representation | Owner |
|---|---|---|
| side | `i32` (value, not index) | `Battle` |
| unit (battle-instance) | `String` instance id | `Battle` |
| unit (content-definition) | `String` canonical `pack:kind/number`, `""` for inline | `Battle` |
| tile | axial `(i32, i32)` (`Hex`) | `Spatial` |
| modifier | `ability: i32` + `handler: String` + `semantics: [i32]` (closed vocabulary) | `Combatant` |
| status | `id: String` (project-local, not content id) | `Combatant` |
| RNG stream | `String` name | `RngRuntime` |

Display text (`name`) is never identity. Content-definition identity,
battle-instance identity and display text remain three separate fields
(DELIB-0001 item 6).

## 4. Conversion seams

### 4.1 Input

`ego_gdext` receives normalized scenario data (resolved definition dicts, not
pack tables): sides, units, battlefield tiles, commands, actions, auras, RNG
selection. One typed `Battle::build(inputs) -> Result<Battle>` performs the
same strict validation `Scenario.prepare_content`/`_build_sides` do today and
fails construction atomically on error.

### 4.2 Command / reply

Each command carries `{op, unit, target?, to?, action?}`; the reply carries
`{refusal_code | events | snapshot?}`. The refusal code vocabulary is already
native (`ego_core::command`); it is extended with action/status refusals that
today resolve in GDScript (`_resolve_action_command`).

### 4.3 Trace / presentation

`Battle` emits structured `Event` records (typed facts with numeric ordering);
the GDScript adapter formats them into the current plain-text `log`, `Trace`
steps and `BattleObservation` objects. The exact trace text contract stays
byte-stable through this formatting layer; native owns the numbers, ordering and
RNG calls, the adapter owns presentation text.

### 4.4 Handler and provider seams

Three injected seams exist today and must be preserved for the cutover:

1. **RNG injection** — `Scenario._init(spec, injected_rng, …)`; tests inject
   `Rng`, `LegacyRng`, or fakes (`MaxRollRng` in `test_scenario.gd`). Rust
   takes an `RngRuntime` (enum over `Named`/`Legacy`, plus a test trait for
   fakes) so rules never choose a generator.
2. **Handler dispatch** — `Pipeline` calls `AbilityRegistry.call_handler(name,…)`
   where `name` comes from pack bindings; `Handlers.register_all` supplies the
   closed implementation set. Rust mirrors this as a closed match on handler
   name (14 handlers today); unknown handlers are skipped and recorded exactly
   as `Pipeline.resolve` does.
3. **Environment/fatal callbacks** — `CombatContext.environment` (aura provider)
   and `CombatContext.fatal_resolver` (death replacement) are `Callable`s. These
   are battle-owned in Rust: `environment` is the `Auras` projection; `fatal`
   is the `GenesisDeathReplacementResolver` policy applied over a provided
   replacement table (synthetic or pack-derived), keeping content resolution in
   GDScript.

Test-compatible adaptation: synthetic content providers (`ScenarioContentProvider`)
and fake RNGs remain the test seam; they inject normalized definitions and an
RNG implementation, never pack data or a live scene tree.

## 5. Replay snapshots

`Battle::snapshot() -> CanonicalJson` returns a detached, sorted-key
representation of the full owned state: field topology/occupancy, every unit
(identity, stats, activation, statuses with modifiers, damage channels), RNG
state (`Named` stream states/calls or `Legacy` state/calls/epoch), schedule, and
the event sequence index. `Battle::restore(snapshot)` rebuilds the identical
state. The probe's `final` blocks and RNG captures are a subset of this
snapshot; the sealed baseline must reproduce byte-identically under
snapshot/restore and replay.

## 6. Error semantics

Three tiers, unified in one reply type:

1. **Command refusal** (recoverable) — typed refusal codes for unknown/inactive/
   already-acted/no-resources/restricted/unreachable/out-of-range refusals.
   Returned, never fatal.
2. **Invariant failure** (malformed bridge packet, overflow, impossible schedule)
   — `NativeReply.require` fail-stop. Transitional; the accepted CX-039 contract
   retains it. `ego_battle` (the B executable) reports nonzero and an error line
   instead of terminating the host.
3. **Fatal lifecycle failure** (`runtime_error`) — an applicable death
   replacement that cannot resolve halts the battle; state stays coherent and
   dead/nonoccupying, later commands refuse. Preserved exactly (CX-011/CX-018).

The CX-018 residual (whether `accepted`/`errored` should become a structured
prepare/commit result) remains open and is listed in §8.

## 7. Staged cutover

- **R (rules + owned actors):** move `Combatant`/`Status`/`Modifier` state and
  the numeric rules (`Damage`, `Pipeline`, `Handlers`, `Counterattack`,
  `Stamina`/`Morale`/`Wounds`/`Charge`, `Statuses`, `Auras`, `DeathLifecycle`,
  `GenesisDeathReplacementResolver`) into `ego_core`. Preserve provider timing
  (early/later split, R6), trace facts, live state, rejection atomicity, and
  exact RNG order. Pure-Rust focused tests. GDScript `Scenario` still drives
  commands through transitional private seams.
- **B (battle, actions, AI):** compose the owned `Battle`, action-plan execution,
  upkeep, battle outcome, facts, event ordering, replay, snapshot/restore and
  the tactical AI policy. Add the pure-Rust `ego_battle` executable (normalized
  JSON in/out) and `cx042_battle` integration test covering both profiles, AI,
  competing sides, damage, statuses, invalid commands, terminal state and
  replay, with no Godot dependency in `ego_core`.
- **I (integration, cutover):** translate inputs/results through typed `ego_gdext`,
  keep public Godot facades and test-injection seams, replace production
  GDScript rule/state ownership once, remove dead implementations. UI consumes
  projections and events. Keep every existing Godot test, fixture equality,
  exact trace labels and sequence; adapt only test wiring, and explain every
  touched test.

At each write stage, Rust must format, clippy and test; transient GD integration
is allowed only before I.

## 8. Minimum complete native battle

Not a toy demo. `ego_battle` must run, headlessly and without Godot:

- two sides, multiple units, both profiles (`native` named streams, `genesis`
  `LegacyRng`), seeded;
- movement, melee with counterattack and first strike, ranged (both damage
  branches and channels), rest, pass, typed actions (`crushing_blow`,
  `shield_bash`), extra turn;
- statuses (apply/stack/remove/restrictions), auras (modifiers + tick),
  command refusals (unknown/inactive/already-acted/no-resources/restricted/
  unreachable/adjacent/out-of-range);
- the full damage pipeline (attack/defence/resistance, morale/stamina/wound
  scaling, charge, RNG) and the fatal lifecycle (death, replacement, revival,
  side transfer, rollback);
- round/phase schedule and battle outcome;
- facts/observations, ordered event stream, replay snapshot/restore;
- the Crimson demo AI policy over the same command surface.

The probe enumerates exactly this surface (see §9) and is the acceptance vector.

## 9. Baseline probe

`tools/cx042_probe.gd` is a temporary standalone SceneTree script. It runs the
current public Godot path (`Scenario`, `ManualBattleSession`, `CrimsonPolicy`),
accepts one output filename after `--`, and writes deterministic canonical JSON
(sorted keys, single line, no timestamps or host paths). Fourteen cases cover:

- both profiles (`native`, `genesis`), melee/counter, genesis command-entry
  charge + live-capacity stamina;
- ranged resistance branch (channel 2) and ordinary-defence branch (channel 1);
- status modifier, aura modifier + tick, typed restriction refusal;
- action/resource (AttackOp + ResourceDeltaOp);
- fatal lifecycle (revival, battle-owned final death, genesis replacement);
- battle facts over an ordinary exchange;
- manual command sessions (movement/command refusal, ranged eligibility) with
  per-command query/result and observations;
- an automated Crimson AI phase.

Each case emits ordered traces (`log`), command results, final snapshots
(`final`), and RNG state/calls (`named` stream states + counts, or `legacy`
snapshot + per-roll trace). The script is run twice on the frozen baseline and
must be run twice on the candidate with byte identity; its expected output is
never updated after P.

Coverage notes (not skipped cases, stated gaps):

- automatic status lifecycle (`tick_round`) and `UNTIL_NEXT_TURN` are not
  exercised because no production path calls them (R13 open);
- commander/squad speed providers are not exercised (AD-1 held);
- `new_horizons` profile is rejected by construction (incomplete), so no NH case;
- a full battle snapshot/restore round-trip is not in the probe because the
  owned-state API is the candidate's deliverable, not the baseline's.

## 10. Unresolved decisions for owner/runtime

1. **R13 automatic status lifecycle** — whether the candidate must implement
   duration ticking/expiry/periodic effects, or leave them out of the first
   native cutover (currently uncalled). OPEN_QUESTIONS item 11/13.
2. **Aura/commander provider completeness** — radius/adjacency/stacking coverage
   and commander/squad eligibility remain held (AD-1, OPEN_QUESTIONS 19).
3. **Trace text ownership** — exact log strings formatted in the GDScript
   adapter (recommended) versus emitted verbatim from Rust.
4. **Snapshot scope** — full battle restore (recommended for replay) versus
   final-state-only; checkpoint/rollback formats are unchanged either way.
5. **CX-018 command-result contract** — whether `accepted`/`errored` becomes a
   structured prepare/commit result (OPEN_QUESTIONS "CX-018 residual").
6. **Provider-class granularity** — whether the ranged early/later provider
   split (R6) must be made exact when runtime/aura providers can raise a ranged
   attack from zero (OPEN_QUESTIONS item 18).
7. **Tactical AI ownership** — port the Crimson demo policy into Rust (B) or
   keep it as a GDScript consumer over the Rust command surface.
8. **Handler dispatch shape** — closed Rust match mirroring `Handlers` versus a
   registry; unknown-handler skip/record semantics must be preserved either way.
9. **Content normalization boundary** — normalized-definition JSON into Rust
   (recommended) versus moving composition into Rust; provenance and pack
   loading stay GDScript in both options.

No oracle expansion, fixture change, or new compatibility claim is authorized.
The accepted CX-039/CX-040 boundaries, `LegacyRng`/`Rng` semantics, and the
sealed baseline probe are the invariants R/B/I must preserve.


---

## 11. Final ownership inventory (post-cutover, I3)

After workstreams R/B/I the single native owned state (`ego_core::Battle`)
is authoritative. The remaining GDScript surface is either a detached
projection facade, a content-normalization boundary, or a presentation
adapter. No selectable fallback or authoritative mutable shadow remains.

### 11.1 Native-owned (`ego_core`)

- `Combatant` — all actor state: life, morale, base/effective stats, bonuses,
  flags, subtypes, modifiers, statuses, ammo, morale-break accumulator,
  `damage_received`, identity (`content_id`/`instance_id`/`definition_id`/
  `tier`), transformation fields, `alive`, `stamina_recovery`, and the
  existing `Activation` kernel (stamina/ammo/movement/steps/rest/limiters).
- `Modifier` / `ModifierSemantic` / `Status` / `Definition` — owned value
  types with canonical restrictions, deep clone, `to_dict`/`from_json`.
- `rules/` — Damage, Pipeline, Handlers, Counterattack, Stamina, Morale,
  Wounds, Charge, Statuses, Auras, DeathLifecycle,
  GenesisDeathReplacementResolver.
- `battle/` — `Battle` (single owned state, command surface, schedule, action
  plan, upkeep, outcome, observations, facts, opening restrictions,
  snapshot/restore, Crimson AI), `action`, `plan`, `event`, `ai`.
- `ego_battle` CLI and `cx042_rules`/`cx042_battle`/`cx042_bridge` tests.

### 11.2 Consumer boundary

- Scenario prepares content, translates commands and projects replies. EgoBattle owns the
  Rust Battle. ManualBattleSession handles session guards, presentation and selection by
  native roster; AI policy submits a native phase. Attack previews, live environment,
  movement plans, restrictions, flags and command legality read that battle. The tactical
  controller's Statuses adapter formats effects and forwards the selected unit's query.
  No provider lookup or status installation on a copied unit.
- The initial snapshot supplies terrain, original definitions and aura descriptors.
  Subsequent live projections carry round, sides, roster, positions, bounded named RNG
  state and new events. Legacy trace reads use a separate cursor. This is not a save
  format. Keep exact snapshots and canonical command/replay output separate. Copies
  still cost per unit, modifier and status; Combatant, side, tile and field identities
  persist. A move relocates an existing token where possible; bulk phase reuse of an
  occupied destination may require re-placement. The command-state copy is for playback.
- Battlefield wraps EgoSpatial/Grid for tile access, coordinates and occupancy.
  Combatant retains the definition snapshot for campaign integrity and an activation
  facade for resource display. ActionPoints and RoundLoop expose standalone native
  activation/schedule operations (demo and bridge coverage), not the Scenario loop.
  Rng and LegacyRng are native readers/wrappers. BattleObservation carries playback data.
- ContentDb, pack, Roster, provider and composer normalize bindings, grants, provenance
  and recipes. AbilityRegistry/Handlers list native binding names for load reports, not
  GD tactical executors. GenesisDeathReplacementResolver validates source records and
  diagnostics; native death resolution selects the outcome. Action, Modifier, semantic
  vocabulary, Status and Auras.Aura retain typed data and serialization, not execution.
  Removed the old GD plan compiler/executor, battle facts accumulator, numeric ordering,
  context, combat, lifecycle, pipeline and upkeep rules. Earlier design sections are
  historical planning notes where they differ from this inventory.

## 12. Test disposition

The owner inventory has 72 scripts: retain all outside the review set, retain eight
of seventeen reviewed scripts and retire nine. Exact reasons and replacement tests:
`.local/cx042/retirement-disposition.json`. The eight retained scripts exercise native
grid, activation, scheduling, spatial and RNG forwarding, not retired implementations.
`native/rust/ego_core/tests/cx042_battle.rs::action_catalogue_and_payments` reads
all 14 definitions and 12 availability/payment cases directly, including checks of
attack count, costs, serialized fields, supported inline plans and suppression trace.
Composed grants are tested independently; neither a catalogue nor a fixture grants
new actions. No oracle or fixture change: authority and transport, not new mechanics.

Interleaved battles replace callback reentrancy. Tests use actual moves to change
providers, check detached facts against HP and exchange outcomes, retain halted-session
errors and separate tactical draw from strategic defeat. Opening restrictions use real
phase expiry with native tests for transfer, removal and death. Canonical status fields
remain forbidden: use native setup for that content route. Explicit contributor removal
and duration reduction moved to Rust. Content tests retain semantic vocabulary, copy,
collision, invalid binding and roster checks. No generic projection write-back seam.

## 13. Repeated samples and limits

Linux WSL2 6.6.87.2, cargo 1.100.1 release, Godot 4.8.stable.official.6b1d9928d.
Existing bench_spec.json / bench.gd native melee exchange, seed 20260726,
2v2, 16 commands, 43 log entries, four final units. Three alternating groups;
wall milliseconds per scenario including construction, not per command:

- ego_battle stdin/stdout: one unmeasured process then 100 timed processes per
  group, startup and JSON included. Means 2.196 / 2.491 / 2.391, medians
  2.150 / 2.350 / 2.192.
- Godot headless live Scenario.new + run: engine startup and JSON parsing excluded,
  one warmup then 300 iterations per group including spec duplication. Means
  2.712 / 2.289 / 2.488.

These measure the same scripted workload but not identical overhead. They do not
isolate interactive per-command refresh, rendering, large armies or full campaigns.
No speedup inference. The two candidate probe runs matched the sealed bytes
(SHA-256 7294cbb07fef3a1a0086479d41c7dd73490beb3cbdfc7203daa95e7bf50e309a).
Owner review, portable and packaging gates remain separate. R13 automatic status
lifecycle, future draw policy and commander/squad providers are not added here.


## Final correction review note

The benchmark samples above were collected before the final
CX-042 correction pass. They characterize that earlier native
cutover candidate, not an independently remeasured final
candidate. No final-revision speedup is asserted.

The final read-only review found no additional material runtime
defect. Remaining non-blocking coverage and cleanup observations
are deferred rather than expanding CX-042. The stale lineage
artifact references were corrected by the owner without changing
their provenance classifications.

## Owner acceptance — 2026-12-26

Accepted implementation: `88a2388014e7b59e20bb0c5e9c2610f488ebb366`.

- Independent review: PASS after corrective implementation and lineage repair.
- Provisioned Python: 418 passed.
- Portable Python: 417 passed, 1 skipped.
- Provisioned Godot: 63 passed.
- Portable Godot: 62 passed, 1 skipped.
- Frozen differential output:
  `7294cbb07fef3a1a0086479d41c7dd73490beb3cbdfc7203daa95e7bf50e309a`.
- Native and package gates: PASS.
- Owner interactive review: accepted; no observed gameplay regression.
- Reviewed patch SHA-256:
  `9c7bba544b6d8ae9125c24e2ecd77758aa073fe673aa0e45f25d9732ab194ac6`.

Nine direct-rule GDScript test scripts were intentionally retired.
Surviving native and consumer tests remain standing coverage.

No new original-game compatibility, game balance or full-game
performance claim is established by this ownership migration.

The temporary migration probe is retired from the current tree.
It remains recoverable from the accepted implementation revision.
