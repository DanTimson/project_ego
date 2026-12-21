# Open questions — Project EGO

Only unresolved facts, contradictions and implementation choices belong here.
A plausible interpretation is not a closure condition. Move an item to the
closed ledger only after assembly/data evidence, a controlled observation, or a
regression test settles it.

Confidence and evidence terminology is defined in `AGENTS.md`.

## Blocking compatibility questions

| ID | Question | Current evidence | How to close |
|---|---|---|---|
| 2 | **Large-unit battlefield footprint.** | Public NH data identifies `/66 Гигант` as a level-zero giant-class test subject. The logical footprint remains unknown; sprite size is not occupancy evidence. | Run `docs/observations/OBS-R14-LARGE-UNIT-PREFLIGHT.md` and submit `OBS-R14-LARGE-UNIT.csv`; use binary evidence only if UI, pathing and occupancy contradict one another. |

## Determinism

| ID | Question | Current evidence | How to close |
|---|---|---|---|
| 4c | **Residual RNG persistence and conditional reseed boundaries.** | `srand` has a conditional XREF from the battle-outcome path, but the supplied packet does not contain enough of that local expression to freeze it safely. No evidence yet establishes whether save files serialize live CRT `_holdrand` state. | Reduce the battle-outcome call site and inspect save/load code only when a fixture requires continuation inside one reseed epoch. |

## Deferred until an executable consumer exists

| ID | Question | Why deferred | Reactivation trigger |
|---|---|---|---|
| 6 | **Exhausted level-up pools.** | Ordinary candidate collection is recovered, but the historical option stub did not exercise an underfull caller; the CX-036 bounded progression policy does not establish exact compatibility. Choosing a fallback now would create an unsupported gameplay rule. | Implement the option consumer and synthetic empty/one/fewer-than-requested fixtures; state the target profile; attempt public/black-box evidence before binary work. |
| 6b | **All-zero weighted roller behaviour.** | The normal path assumes a positive total and `LegacyRng` deliberately raises. The primitive may be unreachable if the future caller guards positive totals. | Demonstrate a reachable all-zero caller after filtering, or prove the caller guard; then ask only for the remaining observable branch. |

See `LEVEL_UP_EDGE_AUDIT.md`.

## Current-model versus binary conflicts

| ID | Question | Conflict | How to close |
|---|---|---|---|
| 11 | **Start-of-turn effects: round or activation.** | Public NH data provides a level-zero Wind Seeker with `Прилив сил +1` ×2 and a level-zero Warlord whose second-turn spell directly restores +2 stamina. The preregistered matrix distinguishes side-phase, repeatable selection and granted-turn triggers without binary access. | Run `docs/observations/OBS-R12-R13-PREFLIGHT.md` and submit `OBS-R13-START-EFFECT.csv`; request binary evidence only for an unreachable remaining boundary. |
| 13 | **`Удар и возврат` anchor.** | Public NH data provides a level-zero Harpy with the ability and a level-zero Warlord for a granted second turn. The decisive split case distinguishes an earlier phase/turn anchor from the current attack-command movement start. | Run `docs/observations/OBS-R12-R13-PREFLIGHT.md` and submit `OBS-R12-HIT-RETURN.csv`; request binary evidence only if the decisive case is not reachable. |

## Data dictionaries

| ID | Question | Needed result |
|---|---|---|
| D1 | **Modifier-ID dictionary.** | Numeric ID, providers, consumers, stacking/override rule, data/localized name, confidence. |
| D2 | **Battle-action effect-type dictionary.** | Map only implemented/reachable content opcodes to the public effect families, fields, resistance rule and observable result. The original eight-clause dispatcher structure is not a requirement. |
| D3 | **Action-definition flag at `+0x58`.** | Exact distinction between merge/update and always-create runtime effects. |
| D4 | **Game-facing meanings of damage channels 1 and 2.** | Channel 1 is ordinary ranged; modifier `0x1C` selects channel 2. Their localized/mechanical categories remain unnamed. |
| D5 | **Death/runtime effects `0x49`, `0x4A`, `0x5A`, `0x5B`.** | Mechanics are recovered; names and source content need `.var`/localization confirmation. |
| D6 | **Side-wide max-life multiplier source.** | `get_effective_battle_max_life_candidate` reads a per-side percentage; battle-setup source is unknown. |

### Action-dictionary narrowing

`ACTION_SEMANTICS_AUDIT.md` and the three coverage CSVs now separate:

- fourteen explicit unit actions;
- observable generic battle-action effect families;
- melee secondary trigger/order cells.

Data-dictionary item D2 is no longer a request to reproduce the original
eight-clause dispatcher. It is narrowed to the opcode-to-family mapping and
special field meanings needed by content records that the engine actually
implements. R17 is similarly narrowed to the observation cells in
`MELEE_SECONDARY_COVERAGE.csv`.

## Held architecture and profile boundaries

`AUDIT_LEDGER.csv` is canonical for audit disposition. The current held semantic
boundaries are:

| ID | Held question | Closure owner/condition |
|---|---|---|
| AD-1 | Full modifier-7 parity: commander/squad eligibility, radius and stacking plus legacy provider binding/composition remain held. | DELIB-0005 resolves ownership; CX-022 partially implements live personal/unit and runtime/status normalized speed deltas. Tactical auras contribute zero; the future commander contract excludes battle-owned/nonpersistent tactical units. |

AD-3 is no longer architecture-unresolved: DELIB-0004 and CX-014 establish
profile/pack-qualified injected production composition for the accepted subset.
The other reference actions, generic battle effects and wider executable
coverage remain unsupported; the Python reference catalogue is not production truth.

AD-4 is no longer architecture-unresolved. DELIB-0007 selected a dedicated
profile/content-qualified resolver, and CX-016 implements its strict/default and
permissive validation paths without granting authority to pack-id equality.

AD-2 is no longer held. DELIB-0006 selected independent movement, ordinary
melee, ordinary ranged, casting and activated-action restrictions, and CX-015
implements that project architecture at the current tactical query/command
surfaces. Exact legacy restriction-ID/content binding remains evidence-bounded;
this closure does not infer mappings from names.

New Horizons modifier-`0x5B` replacement research (RS-1) is deferred until NH
compatibility is scheduled. NH profile/content plumbing is not executable rules
compatibility; Scenario construction deliberately rejects the incomplete profile.

## Incomplete systems

- **Automatic status lifecycle integration.** `core/model/status.gd` contains the
  stable first-class status model and query/manipulation machinery. The open
  R13-family boundary is automatic duration ticking, expiry, periodic effects,
  `UNTIL_NEXT_TURN` and their exact lifecycle ordering. The recovered binary
  runtime node remains a separate layout/evidence concern.
- **Aura resolution.** Personal hero and commander-aura channels are distinct,
  but radius, adjacency and stacking coverage is incomplete.
- **Battlefield generation.** Tile storage/pathfinding exists; generation from
  `terrain.var` and `bf_object.var` is not complete.
- **`.var` schemas.** Lexical primitives are recovered and authoring tools
  exist, but startup-loader record schemas have not been extracted
  systematically.
- **Strategic economy compatibility.** CX-033/034 add native faction orchestration,
  armies/garrisons, exploration, province economy, settlements and heroes under
  authored policy; this does not resolve original strategy, upkeep, AI or
  original-save compatibility.
  Upkeep, recruitment and province-income functions are
  understood in fragments but lack normalized compatibility pseudocode and
  golden vectors.
- **Tactical AI.** Large scoring functions are collected but not consolidated.
  This remains downstream of mechanics parity.

## Closed ledger

| former ID | Result | Evidence |
|---|---|---|
| 16 / R7 | Tactical combat uses whole-side phases. `g_current_battle_side` remains fixed across ordinary unit selection and command paths. `004E6530` toggles it only when called with a nonzero first argument from explicit side pass or automatic current-side exhaustion. Pass is side-level; unit-by-unit side alternation is rejected. | `EXP-R7-001`; `004EC4C0` inspection path `004F13C8..004F1453` through `004DA6B0`; ordinary selection `004E0280`; phase calls `004F2070..004F214D`; `004E6530` toggle `004E66EE..004E670F`. |
| R6 | The final minimum-one clamp is reachable for zero attack and counterattack values when modifier `0x26` is absent. Ranged attack differs: a zero sum of definition base, instance modifiers and intrinsic modifiers returns zero at `004D14D4..004D14D9` before later providers and the final clamp. Tactical command availability for ranged-only units remains a separate reachability question. | `EXP-R5-001`; attack `004D1895..004D19ED`, counterattack `004D1667..004D187B`, ranged attack `004D14D0..004D1657`. |
| 9 / R9 | Ordinary and ranged defence aggregate all applicable providers, halve only when current stamina is exactly zero using signed truncation toward zero, then clamp the final value to a minimum of zero. Their final reduction order is identical; their modifier IDs and tactical provider sets differ. | `EXP-R9-001`; `004D0820` tail `004D0958..004D097C`; `004D06B0` tail `004D07F8..004D081C`. |
| 7 / R10 | `Сокрушение зла` modifier `0x3D` is added to the already finalized effective attack or counterattack value. Wound, stamina, morale and the selected ordinary-attack 1.5× branch do not scale it. The combined value then enters attack randomisation and defence/resistance resolution, so it is not flat post-resolution damage. | `EXP-R9-001`; `004D2E6D`, `004D2E88`, `004D2E93..004D2EA5`, `004D2EA9..004D2EE7`, `004D2F68..004D2F6D`; `DOC-EADOROPEDIA-NH-26.0620-F01` morale carve-out. |
| 8 / R11 | Effective modifier `0x12` exempts a unit from every recovered tactical stamina mutation. The implementation uses distributed local checks, not a central setter. Related AI, aggregate, path and selection-interface consumers also treat stamina mechanics as inapplicable. Effective-stat functions do not query `0x12`; live stamina still determines penalties. | `EXP-R11-001`, `EXP-R11B-001`; consumer sites `004D0AC3`, `004D1A12`, `004D1B9A`, `004D26F1`, `004D795D`, `004D79B9`, `004D998E`, `004DD851`, `004DD8AE`, `004DD93B`, `004E305D`, `004E6A1B`, `004EF3DE`, `004F5FAE`; selection-interface supplement `004E1973`. |
| 17 | Negative morale adjustment uses signed division truncating toward zero after the pre-morale stat has already been truncated to an integer. The final result is `max(1, pre + trunc0(percent*pre/100))`; at morale 0, pre 19 returns 8 and pre 7 returns 3. | `EXP-R5-001`; identical reciprocal-multiply, arithmetic-shift and sign-correction sequences in `004D1890`, `004D1660`, and `004D14A0`. |
| 4 | Genesis uses the statically linked Microsoft CRT generator. `00404B0B` writes the seed to thread-local `_ptiddata._holdrand`; ordinary random consumers use the paired CRT `_rand`. Principal reseed epochs are startup time modulo 10000, map/setup seed, map generation seed, and `map_seed + strategic_turn`. | `EXP-R4A-001`, `EXP-R4B-001`, `EXP-STRATEGIC-TICK-001`; see `LEGACY_RNG.md`. |
| 4b | Ordinary gameplay randomness on one thread consumes one shared CRT sequence. `00454DC0`, `00454F80`, and `00455050` are non-CRT contextual selector paths, not independently advancing PRNG streams. Named subsystem streams are non-legacy. | `EXP-R4A-001`, `EXP-R4B-001`; direct call topology. |
| 10 | Genesis modifier `0x25` reads the attacker's and target's current coordinates before the current command's movement, then calls the movement helper with the requested destination. The bonus is command-entry separation, not cumulative movement or destination displacement. | `EXP-CI11`, `004DCD90` at `004DCDCB..004DCE18`. |
| 14 | Back-and-forth accumulation is not Genesis compatibility behaviour. A cumulative-path implementation must be explicitly classified as a Project EGO-native alternative rather than a legacy-preservation mode. | Consequence of the closed item 10 call ordering. |
| R2 | `item.var`, `medal.var`, and `spell.var` `Effects` store direct effect/modifier opcodes in the namespace described by `ability_num.Number`; they do not store `unit_upg` record indexes. `unit.var Abilityes` remains the contrasting index-based path. | `EXP-R2-001`, `DATA-VAR-FULL-20260804`; consumers `004A1F90`, `00432950`, and the battle-action dispatcher. |
| 1 | Genesis uses triangularly widening high-morale offensive bands beginning at 16, 18, 21, 25, 30, 36, 43 and 51, with +5 percentage points per band. Attack, counterattack and ranged attack use the same integer branch. Fixed 5-point and fixed 2-point bands are rejected. | `EXP-R1-001`: `004D1890`, `004D1660`, `004D14A0`; independently agrees with `DOC-NH-MORALE`. Implementation fixture remains owned by the engine side. |
| 2, partial | Tactical field is an 8×8 odd-row offset hex grid; each side has 37 unit slots; six-neighbour adjacency is recovered. | `004CE9E0`, formation/deployment consumers, `eador_runtime.h`. |
| 3 | Army-level initiative: higher leader value starts; ties go to attacker. | data/documentation and current tests. |
| 3b | Within-side unit selection is free and re-entrant. | observation and AI/UI consumers. |
| 18 | **Provider classes are coarser in the engine than in the binary.** | R6 establishes that ranged attack returns zero after summing only the definition base, persistent-instance modifiers and intrinsic modifiers — before runtime-node modifiers, commander aura, wound/stamina, morale and the clamp. This engine does not separate those provider classes, so the early-zero guard is placed after additive bonuses and before the STAT_PASSIVE chain, which is the closest available boundary. The two models diverge only if a runtime-node or aura provider raises a ranged attack from zero. | Determine whether any runtime-node or aura provider can contribute ranged attack to a unit whose definition base and instance modifiers sum to zero. If none can, the approximation is exact and this closes; if some can, the engine needs the provider split. |
| 5 | Level-up candidate collection, prerequisite filtering, weighting and selected-value removal order are recovered. | `00432B60`, `00454E80`. |
| C1 | Exact attack randomisation and negative-damage chip curve. | `004CEC40` and published tables. |
| C2 | Primary melee ordering, first strike and retaliation. | `004DCD90`, `004D9800`, `004D61E0`. |
| C3 | Ordinary ranged execution and damage channels. | `004D7050`, `004D61E0`. |
| C4 | Runtime modifier-node layout and head insertion. | `004CEC00`, `eador_runtime.h`. |
| C5 | Unit level cap and 30 selected-upgrade slots. | `00432660`, `00433130`, `eador_runtime.h`. |

Architectural obligations for these items — whether a recovered fact must be reproduced, imported, or merely recorded — are tracked by binding scope. The engine side's standing position is in `POSITION_ENGINE.md`.

## Post-0.2 movement-exhaustion regression boundary

Current Project EGO behavior is correct: movement reaching zero does not itself
set `action_spent`. A living unit with zero movement, an unspent action and an
adjacent living enemy can still make its melee attack. No gameplay fix or new
per-unit end-turn mechanic is required.

IR-4 is `REGRESSION_ACCEPTED` in `AUDIT_LEDGER.csv`: the manual Scenario
command regression confirms zero movement alone does not spend the action.
This closes that test-coverage finding, not a new original-game observation.

## CX-018 residual command-result contract

CX-018 deliberately uses a narrow `runtime_error` / `errored` command diagnostic
after an accepted command reaches a fatal-lifecycle failure. The battle is left
coherent and halted, but `accepted`/`ok` still describe entry through the existing
command gate rather than successful completion of every downstream lifecycle.
Whether APA-001/APA-006 should replace that distinction with a structured
prepare/commit result, event/error sum type, or another battle-owned result
contract remains OPEN and requires its own deliberation. CX-018 supplies no
general transaction or rollback policy and no expected value for that later work.
