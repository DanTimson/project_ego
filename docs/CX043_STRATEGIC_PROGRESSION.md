# CX-043 — Strategic and progression simulation ownership (integration audit)

Status: implementation complete on the working tree against base revision
`bd331e5f20256ec3f12ab6af9e74624c3a64e458` (accepted CX-042); independent
integration audit complete; corrective work required before owner acceptance.
This is a source-level audit record, not an owner acceptance or a new
compatibility claim. No production, test, fixture, oracle module, dependency,
content definition or owner gate was changed by the audit.

The accepted tactical simulation remains `ego_core::battle::Battle` under the
Godot `Scenario`/`ManualBattleSession` facade. CX-043 transfers the remaining
campaign, strategic and progression simulation authority to pure Rust
`ego_core`, keeping Godot as the presentation, content-loading, persistence
I/O and thin facade runtime.

## 1. Ownership and module map

### 1.1 Native authority (changed or added)

| Area | Rust authority | GDExtension adapter |
|---|---|---|
| Ordered values / canonical JSON / injected digests | `native/rust/ego_core/src/ordered.rs`, `canonical.rs` | `ego_gdext/src/ordered.rs`; Godot SHA-256 callable adapter |
| Campaign foundations: identity, provenance, design validation, roster, checkpoint bounds | `campaign/{identity.rs,design.rs,roster.rs,checkpoint.rs}` | `EgoCampaignRules`, `EgoCampaignRoster` |
| Strategic campaign state/commands/checkpoint v1-v2 | `campaign/strategic.rs` | `EgoStrategicCampaign` |
| Contested/province state, commands, policy, journal, v3/v4 checkpoints | `campaign/contested.rs` | `EgoContestedCampaign` |
| Encounter preparation, detached collection validation, transcript replay, auto-contest | `campaign/encounter.rs` (uses pure-Rust `Battle` for replay/auto-contest) | `EgoEncounter` |
| Progression profile, thresholds, XP, units, heroes, medals, decisions, queue, documented encounter, expedition | `progression/{profile,thresholds,experience,units,heroes,medals,decisions,queue,encounter,expedition,rng}.rs` | `EgoProfile`, `EgoProgressionRules`, `EgoProgressionEncounter`, `EgoDecisionRegistry`, `EgoAdvancementQueue`, `EgoExpedition` |

Rust adds no dependency and performs no file, scene, autoload, process or Godot
type access. `ego_core` remains compiled and tested headlessly with its existing
`serde`/`serde_json` dependencies only.

### 1.2 GDScript retained responsibilities

| Surface | Retained role |
|---|---|
| `core/campaign/*.gd` | Public facades and result-shape adapters; content/presentation passthrough; detached mirrors for presentation/tests; no independent rule bodies |
| `core/progression/*.gd` | Public facades; local VAR content loading and normalization (`unit_advancement.load_unit/_records/_fields/_definition/_schedule`); documented encounter deployment projection/composition (`_compose/_deployable/_projection/_model`); presentation/status text; legacy mirrors |
| `content/campaign/*` | Authored synthetic campaign definitions |
| `game/campaign/*`, `game/progression/*` | Scene setup, input, maps, checkpoint file I/O (`CampaignCheckpointStore`), presentation and chronicle UI |
| `core/content/*`, `core/battle/*`, `core/model/*` | Content identity/provenance, tactical Scenario composition and native-backed tactical facades (CX-039–CX-042) |

The live tactical state for every campaign/progression encounter remains the
single native-backed `Scenario`/`EgoBattle`; campaign Rust constructs the same
pure-Rust `Battle` only for rival auto-contest and province v4 transcript replay.

## 2. Validation evidence supplied by the owner

The audit did not rerun complete builds or test suites. The owner-supplied
integration logs under `.local/cx043/` record:

| Gate | Result |
|---|---|
| `integration-owner-godot.log` | `SUMMARY compile=PASS pass=63 skip=0 fail=0` |
| `integration-owner-pytest.log` | `418 passed, 1 warning, 4 subtests passed` |
| `integration-owner-rust.log` | all Rust suites passed: 39 unit tests plus CX-042/CX-043 integration suites (17, 7, 15, 12, 5, 6, 9) |
| `integration-owner-probe.json` / `integration-owner-probe.log` | 89,675 bytes; SHA-256 `6892aad16d4f2f494781a30862c6ba8d5717799d21d29335542cbb875c39458f`, identical to `sealed-1.json` and `sealed-2.json` |

The sealed probe remains the differential baseline. Any correction must keep it
byte-identical unless the owner explicitly opens a new baseline.

## 3. Material findings

Each finding identifies a source location, the observed consequence, and a
bounded correction direction. Findings are source-level; they do not claim
original-game compatibility.

### F1 — Encounter opening is not atomic across the native/GDScript seam (high)

Locations:
- `native/rust/ego_core/src/campaign/strategic.rs:567-599` commits
  `battle_serial`, `pending` and `destination` before returning
  `encounter_request`.
- `native/rust/ego_core/src/campaign/contested.rs:2701-2752` (`travel_base`)
  commits `serial`, `pending`, `contest` and a trace note before the request is
  built; `open_site` (`3035-3084`) commits `pending`/`contest` similarly.
- `core/campaign/strategic_campaign.gd:44-54` and
  `core/campaign/contested_campaign.gd:101-118` build the Godot `Scenario`
  through `CampaignEncounter.from_request` after the native transition already
  committed.

Previously the GDScript encounter `open`/`open_contest` constructed the
`Scenario` before mutating campaign state (base revision
`core/campaign/strategic_campaign.gd`, `contested_campaign.gd`). Now a
`Scenario` construction/action-composition/provider failure returns
`{ok:false, reason}` from the facade while native state remains in-battle with a
pending binding and consumed serial. `StrategicCampaign.in_battle()` checks only
`_pending`, so it reports false while native commands and checkpoints refuse;
`ContestedCampaign.in_battle()` reports true (native) but
`pending_encounter()` is null. Neither path can finish or abandon the encounter,
and `_accept_result` may already have ended the previous encounter session before
the replacement request fails.

Correction direction: make encounter opening a two-phase transition: native
returns the request plus a pending token without mutating committed state (or
stages a clone); the facade builds the `Scenario`, then confirms the transition
by token. On construction failure the native pending/serial/contest/trace
changes are rolled back or never committed. Add a test that injects a
`Scenario.construction_error`/failed encounter build and asserts the campaign
snapshot, serial, pending state, trace and command availability are unchanged.

### F2 — Encounter drift observation loses modifier contents (high)

Locations:
- `core/campaign/campaign_encounter.gd:87-108` (`_definition_observation`) emits
  `"modifiers": (snap.modifiers as Array).size()`.
- `native/rust/ego_core/src/campaign/encounter.rs:840-861`
  (`definition_observation`) emits `("modifiers", Int(len))`; the live drift
  comparison is `validate_global` at `626-659`.

The accepted baseline compared the complete `Combatant.definition_snapshot()`
bytes (`var_to_bytes_with_objects`), including each modifier object. The new
check compares only the modifier count (and all other structural fields). A
modifier whose semantic/opcode/values/fields change while the array length stays
the same is accepted as unchanged drift, so a modified combatant definition can
still commit a roster outcome; replay constructs definitions from content and
does not observe the live mutation.

Correction direction: include a canonical projection of each modifier (all
primitive fields that define its effect and identity, or a digest over that
projection) in `_definition_observation` and in Rust
`definition_observation`, and compare the full array exactly. Fail closed if a
modifier contains a non-transferable object field. Add a native/live test that
changes a modifier payload with the same count and expects collection refusal.

### F3 — Hash-provider failures silently become empty identity digests (high)

Locations:
- `native/rust/ego_gdext/src/campaign.rs:27-37` and
  `native/rust/ego_gdext/src/progression.rs:27-37`: `GodotSha256::sha256_hex`
  calls a GDScript `Callable` and uses `unwrap_or_default()`, so a failed call
  or non-string result becomes `""`.
- `native/rust/ego_gdext/src/campaign.rs:166-174` returns `""` if content
  conversion fails; `campaign.rs:125-131` returns `""` (no bounds error) if
  replay-bounds input conversion fails.
- `native/rust/ego_core/src/canonical.rs:15-20`: `Sha256Provider` is infallible
  and `ego_core` has no SHA-256 implementation or default provider.
- Headless tests inject stand-ins rather than computing SHA-256:
  `native/rust/ego_core/tests/cx043_campaign_migration.rs:10-30` (`TestSha`),
  `cx043_progression_foundation.rs:228-238` (`SealedDigest` matches only two
  hard-coded canonical strings), `cx043_progression_migration.rs:49-...`
  (`FixedDigest`), `cx043_campaign_foundation.rs:282-...` (`CaptureDigest`).

Consequences: every identity/fingerprint/stamp/revision path is fail-open when
the callable is invalid, freed or broken. `content_fingerprint` yields
`sha256:` (non-empty, so `ContentProvenance::from_value` accepts it) for every
content; profile identity becomes empty; strategic/contested checkpoint
fingerprints become empty and restore compares the same computed empty value, so
a checkpoint from different authored content sharing the same content id can validate; decision revisions become empty; province
terms stamps become empty and tokens become `attempt:`; `replay_bounds_error`
and `content_fingerprint` conversion failures report success/no-error. In
headless Rust the real SHA-256 text is never exercised except through the Godot
callable and the owner probe; a headless consumer must supply its own provider.

Correction direction: make the provider contract fallible (or return
`Option<String>`), validate a 64-character lowercase hex result in the
GDExtension adapter, and propagate a refusal through `create`, `restore`,
`query`, `execute`, `checkpoint` and progression entry points instead of
constructing partial models. Make `content_fingerprint` and
`replay_bounds_error` reject conversion failure rather than succeeding with
empty values. Either obtain owner approval for a small pure-Rust SHA-256
implementation/dependency for headless use or explicitly document that headless
identity requires an injected provider, and add real-vector provider tests plus
tests for callable failure/invalid digest/cross-content checkpoint rejection.

### F4 — Detached GDScript mirrors are production inputs (medium)

Locations:
- `core/progression/progression_run.gd:134-135` and `187-190` pass
  `String(_state._battle)` from the GDScript queue mirror into
  `stage_finalize` and `resolve`; `native/rust/ego_core/src/progression/expedition.rs:356-370`
  and `386-412` apply it via `Queue::set_battle`; `queue.rs:579-601` uses that
  battle for the duplicate-finalize guard and `queue.rs:230-251,310` use it for
  decision ids, revisions and offer stream seeds. `tests/test_progression_run.gd:94-115`
  relies on mutating this mirror to force a finalize rejection.
- `core/campaign/contested_campaign.gd:13-15,36-50` keep `_state` and `_journal`
  mirrors; `snapshot()` (`49-50`) returns the mirror; `_mirror_stale()`
  (`41-42`) feeds `query`/`execute` decide checks (`85-98`); `checkpoint()`
  (`132-151`) passes mirror state/journal through
  `ProvinceCheckpoint.replay_bounds_error`, invoked on UI refresh paths
  (`game/campaign/contested_main.gd:262`, `province_main.gd:166`).
  `tests/test_province_rules.gd:136-148` and
  `tests/test_province_checkpoint.gd:195-205` tamper these mirrors.

Consequences: a stale or modified detached mirror changes persisted native
state (`resolve` can set a different queue battle than native, altering later
decision ids/streams and causing replay divergence), can force or bypass facade
checkpoint refusals, and makes tests validate mirror-only guards instead of the
native authority. The native queue battle and native journal are already
available, so these copies are avoidable inputs.

Correction direction: remove `battle_override` from `Expedition` production
methods and use `self.queue.battle()`; replace the test-only injection with an
explicit test hook that cannot alter production state. Make
`ContestedCampaign.snapshot()` read `_native.snapshot()` (or clearly mark the
mirror read-only and never use it for decisions); remove `_mirror_stale` and the
`ProvinceCheckpoint.replay_bounds_error` pre-check, letting native
`decision_query`/`checkpoint` own token and bounds validation. Rewrite the
mirror-tamper tests to exercise native token/stamp rejection or native journal
bounds (Rust `checkpoint_helpers_normalize_and_bound_values` already covers
`replay_bounds_error`).

### F5 — Progression queue commands can partially commit on failure (medium)

Locations:
- `native/rust/ego_core/src/progression/queue.rs:496-521`: `choose` resolves the
  decision in `decisions` before `apply_row`; if `apply_row` fails (invalid
  choice, unsupported effect, level mismatch), the decision remains resolved.
- `queue.rs:579-690`: `finalize` mutates `turn`, `battle`, `defeated`, `events`
  and `roster` in place before medals/schedule/submission; later failures
  return `{ok:false}` with partial state. `submit_row` (`269-276`) inserts
  `details` before `decisions.submit`, so a failed submit also leaks detail.
  Missing/invalid outcome fields are defaulted (`584-599`, `612-622`), so a
  malformed outcome can commit a turn with empty awards.
- `core/progression/advancement_queue.gd:82-95` invokes native `choose`/`finalize`
  directly on the active queue handle. `Expedition` clones before staging
  (`expedition.rs:356-412`), so only the expedition path is transactional.

Correction direction: validate the outcome envelope (`battle` non-empty string,
winner in `-1..=1`, participants/xp maps with required types) before mutation;
make `Queue::finalize` and `Queue::choose` clone-and-commit (or stage in the
GDExtension wrapper) so any refusal leaves the queue unchanged; make
`submit_row` atomic. Add native refusal tests asserting unchanged snapshots for
malformed outcomes and failed applies.

### F6 — Documented encounter native validation trusts a partial observation (medium)

Locations: `native/rust/ego_core/src/progression/encounter.rs:72-175`
(`preview`/`collect`), `core/progression/documented_encounter.gd:45-46`
(ignores `_native.configure` return), `136-161` (`_observe`/`_preview`).

`preview` iterates only the `participants` keys present in the observation. It
requires each observed id to exist in configured definitions, but does not
require every configured definition to be present, does not require `side` to
be 0 or 1 (`side != 1` is treated as the player army), does not validate the
winner range, and does not check the spec/content identity natively (the
facade's `session.scenario.spec != _spec` check is adapter-side). An observation
with omitted participants can therefore produce an `{ok:true}` outcome with
missing awards and, through `collect`, permanently close the encounter.

Correction direction: require exact participant-id set equality with configured
definitions, validate every row's required scalar fields and `side in {0,1}`,
validate `winner in {-1,0,1}`, check `configure`'s return in `open_roster`, and
add Rust refusal vectors for omitted/extra participants, invalid side and
invalid winner. Keep the adapter's spec-equality check as defense in depth, not
the sole identity guard.

### F7 — Replay constructs a second Scenario normalization path (medium)

Location: `native/rust/ego_core/src/campaign/encounter.rs:881-995`
(`replay_native_spec`) manually rebuilds a reduced normalized spec (omits the
`content` provenance field, synthesizes `actions`, `action_composition`,
`content_compatibility`, replacement-source defaults, and expands unit
definitions with overrides and `__scenario_resolved_content_id`). Live
encounters use `Scenario.new(prepared.spec, null, provider)` and the provider's
normalization. `prepare_open` also stores an unused `EncounterMember.base_life`
(`encounter.rs:24,244,276`).

Consequence: two maintenance sources for tactical spec normalization and
definition resolution. Current authored probes match, but a future Scenario
normalization/action/death-replacement change could make live battles and
province v4 replay/auto-contest diverge without a native test noticing.

Correction direction: centralize spec normalization/definition resolution in
one primitive used by both live and replay paths (or make the native exact spec
the sole input `Scenario` consumes), and add a parity test comparing the live
Scenario-derived tactical state with `replay_native_spec` for representative
definitions. Remove or use the dead `base_life` field.

### F8 — Content-policy and duplicate tables remain on the GDScript side (low/medium)

Locations:
- `core/progression/unit_advancement.gd:82-127`: supported scalar upgrade
  predicate, NH exclusions (`number == 26`, NH `/18`), `need`/opcode/power
  filtering, schedule/upgrade definition construction and VAR pin checks.
- `core/progression/documented_encounter.gd:51-140`: deployability checks, the
  Genesis/NH projection allow lists and hero-class projection.
- Duplicate tables/constants: `core/progression/medal_progression.gd:6-18`
  `EFFECTS` (unused by game/tests, duplicates `progression/medals.rs:40-80`);
  `documented_profile.gd:7-10` `DEFAULT_WEIGHTS` (used by tests, duplicates
  `progression/profile.rs` identity data); `unit_threshold.gd:4-5`,
  `hero_advancement.gd` constants and `unit_advancement.gd` `STATS/FIELDS`.
- Thin compatibility facades with limited callers: `core/campaign/province_campaign.gd`
  (no production/test caller found; note the same-named `content/campaign/province_campaign.gd`
  is authored content), `province_checkpoint.gd` (internal bounds pre-check),
  `contested_validation.gd` / `province_validation.gd` (tests only).

These are allowed content-normalization boundaries, not a second simulation
engine, but they are policy-bearing: changing supported content or stat
projection requires GDScript edits and duplicate tables can drift from Rust.
Correction direction: document the content-adapter contract explicitly (this
document), add parity tests or native-backed accessors for duplicated
constants, remove genuinely unused duplicates/aliases (`medal_progression.EFFECTS`,
`province_campaign.gd` if the owner agrees), and keep
`unit_advancement.load_unit` + `documented_encounter._compose` as the stated
content-ingestion boundary. Do not silently move content loading into Rust
without owner approval.

## 4. Checkpoint compatibility and replay summary

- Strategic v2 keeps the five-key envelope (`version`, `content`, `fingerprint`,
  `state`, `members`), v1 accepted through `legacy_v1` with zero buildings and
  `recruit_turns = 1..next_recruit`; numeric integral floats normalize as in the
  baseline. `StrategicModel::restore` creates a fresh model and does not mutate
  the caller on failure (`strategic.rs:885-915`).
- Contested v3 normalizes input and validates exact envelope/state rules
  (`contested.rs:3805-3843`); province v4 validates the six-key envelope,
  journal/transcript bounds and replays accepted commands and tactical
  transcripts through the same pure-Rust Battle before comparing state and
  journal (`contested.rs:3845-3973`). `replay_bounds_error` and
  `tactical_shape` match the baseline bounds and shape checks
  (`campaign/checkpoint.rs:29-120`).
- Expedition `expedition/1` validates schema/route/rules/seed/commands, checks
  config/source provenance, replays `fight`/`issue`/`resolve` events and
  compares the full checkpoint (`progression/expedition.rs:93-148,447-474`;
  `progression_run.gd:195-231`). The GDScript facade refuses restore when the
  native handle already has state (`EgoExpedition::restore_validate`,
  `ego_gdext/src/progression.rs:763-779`).
- Known transaction/identity weaknesses affecting checkpoint validity are F1
  (failed encounter build), F3 (empty digest fingerprints), F4 (mirror battle
  and journal inputs), and F5 (partial queue state).

## 5. Consumer paths checked

- `game/campaign/strategic_main.gd`, `contested_main.gd`, `province_main.gd`,
  `strategic_battle.gd`, `castle_settlement.gd`, `checkpoint_store.gd` and the
  map views call the GDScript facades (`query`, `execute`, `travel`, `finish`,
  `abandon`, `concede`, `checkpoint`, `from_checkpoint`, `snapshot`, `content`)
  and do not mutate campaign state directly. UI wound/income text reads snapshot
  and authored definitions for display only.
- `game/progression/chronicle.gd` drives `ProgressionRun` (`start`, `fight`,
  `issue`, `step`, `auto_battle`, `resolve`, `retry_finalize`, `checkpoint`,
  `restore`, `view`, `pending`) and reads views for display only.
- `core/campaign/strategic_policy.gd` delegates policy selection to native
  `choose_faction` and tactical commands to native-backed `CrimsonPolicy`; it
  holds no independent policy.
- Tests that reach into `_mapping`/`_opponent_mapping`/`_spec`/`_native` or
  mutate `_state`/`_journal` are documented under the test-disposition and F4
  sections. `tools/cx043_probe.gd` exercises the public facade path only (plus
  the progression queue facade) and remains the sealed baseline.

## 6. Test disposition proposal (no deletion performed)

The owner has not approved retirement. Proposed disposition:

| Test | Proposed disposition | Replacement / reason |
|---|---|---|
| `tests/test_unit_progression.gd` | Retire after owner approval | Covered by Rust `thresholds_match_sealed_vectors` (Genesis/NH/level/hero tables) |
| `tests/test_hero_progression.gd` | Retire after owner approval | Covered by the same Rust thresholds test |
| `tests/test_medal_progression.gd` | Keep until Rust vector expansion; then retire | Rust `experience_and_medals_match_sealed_values` covers one case; port the 2048/256-case nomination/draw/effect/limit/unsupported vectors first |
| `tests/test_battle_experience.gd` | Keep until Rust vector expansion; then retire | Add Rust boundary/missing-fact/range vectors matching this file, then retire |
| `tests/test_unit_advancement.gd` | Keep (content-adapter integration) | Exercises local VAR pin checks, NH/Genesis record shaping and `load_unit`; Rust covers normalized offer/apply |
| `tests/test_hero_advancement.gd` | Keep until full route loop ported; then retire | Rust covers creation/milestone/promotion/first skill; port the full level 11–30 route and inventory/wound checks before retiring |
| `tests/test_decision_registry.gd` | Keep until rejection matrix ported; then retire | Rust probe-sequence test covers main path/restore/strict; port remaining rejection/replay cases first |
| `tests/test_documented_encounter.gd` | Keep | Deployment/projection/Scenario composition and content-tier integration are not duplicated by synthetic Rust tests; add Rust F6 refusal tests |
| `tests/test_progression_run.gd` | Keep; update transaction test seam | Integration replay/checkpoint/UI-facing run; replace `_state._battle` injection (F4) with an explicit test hook or a real refusal path |
| `tests/test_progression_ui.gd` | Keep | Presentation/UI coverage |
| `tests/test_campaign_roster.gd` | Keep | Facade + native roster receipts/idempotence through public API |
| `tests/test_strategic_campaign.gd`, `test_strategic_checkpoint.gd`, `test_strategic_lifecycle.gd`, `test_castle_campaign.gd`, `test_castle_checkpoint.gd`, `test_campaign_demo.gd` | Keep | Consumer/checkpoint/presentation integration; do not delete |
| `tests/test_castle_presentation.gd`, `test_campaign_presentation.gd` | Keep | Presentation/UI coverage |
| `tests/test_contested_campaign.gd`, `test_contested_rules.gd`, `test_contested_checkpoint.gd` | Keep | Consumer/policy/checkpoint integration |
| `tests/test_contested_presentation.gd` | Keep | Presentation/UI coverage |
| `tests/test_province_campaign.gd` | Keep | Province consumer lifecycle |
| `tests/test_province_rules.gd` | Keep; rewrite stale-terms tamper case | Replace detached `_state` mutation (F4) with a legitimate state change or native stale-token test |
| `tests/test_province_checkpoint.gd` | Keep; move oversized-journal bound test off the `_journal` mirror | Rust `replay_bounds_error` test and native restore already enforce bounds; add native checkpoint/restore bound test and remove mirror injection |
| `tests/test_province_presentation.gd` | Keep | Presentation/UI coverage |
| `tools/cx043_probe.gd` | Keep as differential gate for the correction work | Owner decides retention/retirement after acceptance; sealed outputs must remain byte-identical |

After corrections, the owner gate set should be rerun once (not from this
audit) and the sealed probe must remain byte-identical.

## 7. Assumptions and audit limits

- Base revision is `bd331e5`; the working tree contains the campaign and
  progression migration changes plus new native modules/tests.
- Baseline comparisons used `git show bd331e5:<path>` for the GDScript
  implementations and the owner-provided logs for current gate results.
- No complete build or test suite was rerun. No implementation, test, fixture,
  frozen control, dependency, oracle module or owner validation tool was
  modified. Only `docs/CX043_STRATEGIC_PROGRESSION.md` and
  `.local/cx043/integration-handoff.md` were written by this audit.
