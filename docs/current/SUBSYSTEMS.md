# Current subsystem guide

[Accepted CX-043](../CX043_STRATEGIC_PROGRESSION.md): build `native/rust` before import.
`ego_core::Battle` owns tactical state, combat rules, RNG, scheduling,
commands, lifecycle, facts and tactical AI through `ego_gdext` adapters.
GDScript retains content composition, presentation
and native-backed facades. Existing selective Python oracle coverage is retained.

Navigation for the accepted baseline, not a new rules specification.
Run from the canonical checkout (or the task's isolated worktree), not from a
retired CX checkout named in a historical handoff. Current coverage belongs in
[STATUS](../STATUS.md); detailed invariants belong in [ARCHITECTURE](../ARCHITECTURE.md)
and the relevant [binding decision](../decisions/README.md).

## Tactical engine

- Tactical rules and orchestration live in `native/rust/ego_core/src/`.
  The GDScript `core/` surface composes content and exposes native-backed
  facades; `game/tactical/` owns presentation and input.
- `game/tactical/tactical_main.tscn` is the direct hot-seat path;
  `game/tactical/tactical_vs_crimson.tscn` supplies the menu's automated opponent.
  The short campaign scene is `game/demo/campaign_demo.tscn`.
- Quantitative rules: [FORMULAS](../FORMULAS.md), [LEGACY_RNG](../LEGACY_RNG.md),
  [compatibility matrix](../COMPATIBILITY_TEST_MATRIX.md).
- Typed action composition, fresh effective speed, typed restrictions and
  profile-qualified death replacement are governed by DELIB-0004–0007. The
  bounded typed action subset is not general spell/effect support.
- [Tactical slice](../PLAYABLE_TACTICAL_SLICE.md) documents the visual boundary,
  controls and fallback/local rendering. Historical task contracts CX-008–027
  contain exact accepted tranches and test targets.

## Strategic campaigns

Simulation authority lives in `native/rust/ego_core/src/campaign/`.
The GDScript modules below are consumer-facing facades and adapters,
not independent campaign engines.

All modes below use authored native strategic rules. Do not treat their values
as recovered legacy constants. They reuse the tactical encounter and persistent
roster boundary; individual save formats stay distinct.

| Mode | Direct scene | Authority and persistence |
|---|---|---|
| Native strategic/Home | `game/campaign/strategic_main.tscn` | `core/campaign/strategic_campaign.gd`, authored `native_campaign.gd`; `user://strategic_campaign.json` v2, matching v1 accepted |
| Contested | `game/campaign/contested_main.tscn` | `contested_campaign.gd`, `contested_validation.gd`, `strategic_policy.gd`; `user://contested_campaign.json` v3 |
| Province exploration & heroes | `game/campaign/province_main.tscn` | `province_campaign.gd`, `province_validation.gd`, `province_checkpoint.gd`; `user://province_campaign.json` v4 |

Model definitions are in `content/campaign/`; strategic views and the atomic
checkpoint store are in `game/campaign/`. `CampaignEncounter` and `CampaignRoster`
mediate persistent tactical results; the presentation layer does not define
combat or economy. Earlier modes keep their accepted behavior and save slots.
The province extension adds redacted faction views, exploration, local resources,
settlements, stability, hero/equipment/XP, persistent sites and tribute. Its
checkpoint reconstructs coupled state through a bounded accepted-command and
completed-battle journal. See [architecture](../ARCHITECTURE.md) for ownership
and [the CX-034 handoff](../history/milestones/CX034_PROVINCE_CAMPAIGN.md) for
exact authored values, state order, bounds and review facts.

Launch current province mode:

```bash
"$GODOT_BIN" --path . game/campaign/province_main.tscn
```

Or use the menu: Strategic Campaign → Campaign → Province exploration & heroes.
Regression/playthrough references:

- [CX-034 playthrough](../history/milestones/CX034_PLAYTHROUGH.md) — full route,
  negotiation and minimum-size regression; victory in round 12 at 133g/34c.
- [CX-033 handoff](../history/milestones/CX033_CONTESTED_CAMPAIGN.md) — defenses,
  concession/save/resume and alternate graph.
- [CX-032 handoff](../history/milestones/CX032_HOME_CASTLE.md) — Home services,
  construction, Archer/recruitment routes.
- [CX-028 route](../DEMO_RELEASE.md#native-strategic-campaign-review-cx-028)
  — earlier native route and historical v1 behavior.

The historical host commands use the original worktree names; replace those
`cd` paths with the actual current checkout when re-running a route. Do not
reuse historical expected results if a later accepted contract supersedes them.

## Progression and pending decisions

- Entry point: menu Progression, or `game/progression/chronicle.tscn`.
  This is a diagnostic functional surface, not a production UI.
- Rust battle facts supply opt-in tactical accounting.
  `native/rust/ego_core/src/progression/` owns documented/provisional reward policies,
  persistent expedition advancement and dependency-aware decisions.
  Presentation is separate.
- Genesis uses the supported documented route; the identified NH unit/1
  route uses explicit native tactical pairing. See [CX-036](../CX036_PROGRESSION.md)
  for capability boundaries, provisioning, play and verification.
- Existing native campaign routes and checkpoint formats remain distinct.

## Content, identity and evidence

- `core/content/` owns normalized definitions and injected providers; `packs/`
  holds EGO metadata and local ignored generated data. The
  [content reference model](../CONTENT_REFERENCE_MODEL.md) defines identity
  and normalization. `tools/var/` and `tools/extract/` perform offline import.
- Keep ruleset, source record, content snapshot, battle instance and display name
  distinct. `genesis` and `native` are implemented within bounded coverage;
  `new_horizons` rules remain incomplete. See DELIB-0001/0003/0004/0007.
- Use [provenance policy](../PROVENANCE_AND_DATA_POLICY.md),
  [open questions](../OPEN_QUESTIONS.md) and the relevant evidence registry
  before making a compatibility claim. Source names and data do not establish
  executable behavior by themselves.
- Original assets, bulk data and generated private packs stay local. Current
  source/asset preparation uses sealed private snapshots; see [local content](../LOCAL_CONTENT.md)
  and the CX-036 reference procedures. Do not infer availability or completeness
  from a portable test run.

## Presentation and local assets

`game/` owns presentation. The tactical asset resolver and campaign mapping tools
support explicit ignored local assets, with project-authored fallback behavior.
`EGO_ASSET_ROOT`, `EGO_ASSET_INDEX` and `EGO_ASSET_MAPPING` are existing lookup
configuration; an index alone does not supply semantic mappings or converted audio.
See [tactical slice](../PLAYABLE_TACTICAL_SLICE.md),
[campaign presentation](../CAMPAIGN_PRESENTATION.md), and the historical
[CX-030](../history/milestones/CX030_INTERACTION.md)/
[CX-031](../history/milestones/CX031_REFERENCE_LAYOUT.md) handoffs for the
accepted audiovisual/layout review. Local mapping choices are not rules evidence.
Do not treat machine-specific paths in old review commands as live defaults.

## Validation and release

From repository root, use the task's frozen acceptance commands. The common
portable gates are:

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

The `requires_pack` Python tier checks local pack discovery/provenance;
`tests/test_scenario_requires_pack.gd` additionally checks production pack-to-unit
construction. Both need local generated pack data; a portable skip is not a
content validation pass.
The selective Python oracle is governed by DELIB-0008 and `docs/ORACLE_SCOPE.csv`;
new native features do not automatically require a full Python mirror. Rendering,
input and local audio checks require the host when the executor cannot render.
[Milestone 0.2 packaging](../DEMO_RELEASE.md) and the
[archived release record](../history/releases/RELEASE_0_2.md) describe the
accepted release boundary. A green development suite does not establish release
readiness, original compatibility, or independent reviewer acceptance.
