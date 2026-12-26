//! CX-042 workstream I1: exact typed native boundary tests.
//!
//! Exercises the `ExactValue` boundary directly (not two calls to the same
//! implementation): exact integer preservation above 2^53, malformed input and
//! refusal atomicity, partial snapshot rejection, native legacy RNG trace,
//! named RNG invariants, per-unit action grants/refusals/provenance and
//! strict/permissive composition, and every baseline case category.

use std::collections::BTreeMap;

use ego_core::Snapshot;
use ego_core::battle::Battle;
use ego_core::bridge::{ExactKey, ExactValue, field};
use ego_core::rng::{Legacy, LegacyTraceEntry};
use serde_json::{Value, json};

fn exact(spec: &Value) -> ExactValue {
    ExactValue::from_json(spec).expect("test spec is valid JSON")
}

fn build_error(spec: &Value) -> String {
    match Battle::build_from_exact(&exact(spec)) {
        Ok(_) => panic!("expected malformed input rejection"),
        Err(error) => error,
    }
}

fn build(spec: &Value) -> Battle {
    let battle = Battle::build_from_exact(&exact(spec)).expect("typed build accepts spec");
    assert!(
        battle.construction_error.is_empty(),
        "construction error: {}",
        battle.construction_error
    );
    battle
}

#[test]
fn exact_integers_above_2_pow_53_survive_build_run_snapshot() {
    let big = 9_007_199_254_740_993i64; // 2^53 + 1
    let negative_big = -9_007_199_254_740_995i64;
    let spec = json!({
        "name": "exact identities", "profile": "native", "seed": big,
        "battlefield": {"width": 3, "height": 2},
        "sides": [
            {"id": big, "units": [{
                "id": "actor", "name": "Actor", "at": [0, 0],
                "definition_id": big, "tier": negative_big,
                "original_definition": {"definition_id": big, "tier": negative_big},
                "life": 20, "attack": 5, "counter_attack": 0,
                "defence": 1, "stamina": 10, "morale": 10, "speed": 2,
                "morale_break_accumulator": big,
                "damage_received": [big, negative_big, 0, 2]
            }]},
            {"id": negative_big, "units": [{
                "id": "target", "name": "Target", "at": [1, 0],
                "life": 20, "attack": 0, "counter_attack": 0,
                "defence": 1, "stamina": 10, "morale": 10, "speed": 1
            }]}
        ]
    });
    let battle = build(&spec);
    assert_eq!(battle.seed, big);
    assert_eq!(battle.sides[0].id, big);
    assert_eq!(battle.sides[1].id, negative_big);
    let unit = battle.unit("actor").unwrap();
    assert_eq!(unit.definition_id, big);
    assert_eq!(unit.tier, negative_big);
    assert_eq!(unit.morale_break_accumulator, big);
    assert_eq!(unit.damage_received, [big, negative_big, 0, 2]);

    let snapshot = battle.snapshot_typed().unwrap();
    let map = snapshot.as_object().unwrap();
    assert_eq!(field(map, "seed").unwrap().as_i64(), Some(big));
    let units = field(map, "units").unwrap().as_array().unwrap();
    let actor = units
        .iter()
        .find(|u| {
            field(u.as_object().unwrap(), "instance_id").and_then(ExactValue::as_str)
                == Some("actor")
        })
        .unwrap();
    let actor_map = actor.as_object().unwrap();
    assert_eq!(
        field(actor_map, "definition_id").unwrap().as_i64(),
        Some(big)
    );
    assert_eq!(
        field(actor_map, "tier").unwrap().as_i64(),
        Some(negative_big)
    );
    assert_eq!(
        field(actor_map, "morale_break_accumulator")
            .unwrap()
            .as_i64(),
        Some(big)
    );
    let damage = field(actor_map, "damage_received")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(damage[0].as_i64(), Some(big));
    assert_eq!(damage[1].as_i64(), Some(negative_big));

    let mut restored = Battle::default();
    restored.restore_from_exact(&snapshot).unwrap();
    assert_eq!(restored.seed, big);
    assert_eq!(restored.unit("actor").unwrap().definition_id, big);
    assert_eq!(restored.snapshot_typed().unwrap(), snapshot);

    let final_state = battle.final_state_typed().unwrap();
    let final_map = final_state.as_object().unwrap();
    let actor_final = field(final_map, "actor").unwrap().as_object().unwrap();
    assert_eq!(
        field(actor_final, "damage_received")
            .unwrap()
            .as_array()
            .unwrap()[0]
            .as_i64(),
        Some(big)
    );
}

#[test]
fn invalid_types_and_ranges_are_rejected_before_install() {
    let base = json!({
        "name": "tx", "profile": "native", "seed": 1,
        "battlefield": {"width": 3, "height": 2},
        "sides": [
            {"id": 0, "units": [{
                "id": "actor", "name": "Actor", "at": [0, 0],
                "life": 20, "attack": 5, "counter_attack": 0,
                "defence": 1, "stamina": 10, "morale": 10, "speed": 2
            }]},
            {"id": 1, "units": [{
                "id": "target", "name": "Target", "at": [1, 0],
                "life": 20, "attack": 2, "counter_attack": 0,
                "defence": 1, "stamina": 10, "morale": 10, "speed": 1
            }]}
        ]
    });
    let mut battle = build(&base);
    battle.begin_battle().unwrap();
    let before = battle.snapshot_typed().unwrap();

    // Float where integer is required (2^53 float would round to the same
    // number; it must still be rejected as a wrong type, not cast).
    let mut float_seed = base.clone();
    float_seed["seed"] = json!(9_007_199_254_740_992.0f64);
    let error = build_error(&float_seed);
    assert!(
        error.contains("seed must be an integer, found float"),
        "{error}"
    );

    let mut float_stat = base.clone();
    float_stat["sides"][0]["units"][0]["life"] = json!(20.5);
    let error = build_error(&float_stat);
    assert!(
        error.contains("life must be an integer, found float"),
        "{error}"
    );

    let mut string_stat = base.clone();
    string_stat["sides"][0]["units"][0]["attack"] = json!("5");
    let error = build_error(&string_stat);
    assert!(
        error.contains("attack must be an integer, found string"),
        "{error}"
    );

    // Out-of-range coordinates and field dimensions.
    let mut huge_at = base.clone();
    huge_at["sides"][0]["units"][0]["at"] = json!([9_007_199_254_740_993i64, 0]);
    let error = build_error(&huge_at);
    assert!(error.contains("32-bit coordinate range"), "{error}");

    let mut zero_field = base.clone();
    zero_field["battlefield"]["width"] = json!(0);
    let error = build_error(&zero_field);
    assert!(error.contains("dimensions must be positive"), "{error}");

    // Unknown unit construction field is still refused.
    let mut unknown_field = base.clone();
    unknown_field["sides"][0]["units"][0]["mystery"] = json!(1);
    let unknown_battle = Battle::build_from_exact(&exact(&unknown_field)).unwrap();
    assert!(
        unknown_battle
            .construction_error
            .contains("unknown construction field")
    );

    // Malformed command fails before ANY command in the list executes.
    let commands = ExactValue::Array(vec![
        ExactValue::from_json(&json!({"op": "move", "unit": "actor", "to": [1, 0]})).unwrap(),
        ExactValue::from_json(&json!({"op": "move", "unit": "actor", "to": [1.5, 0]})).unwrap(),
    ]);
    let commands_error = battle.run_typed(&commands).unwrap_err();
    assert!(
        commands_error.contains("commands[1]: command.to[0] must be an integer, found float"),
        "{commands_error}"
    );

    // Transactional restore: malformed snapshots never alter installed state.
    let full = before.as_object().unwrap();
    for missing in ["units", "rng", "field", "action_provenance", "resolver"] {
        let mut partial: BTreeMap<ExactKey, ExactValue> = full.clone();
        partial.remove(&ExactKey::Str(missing.to_string()));
        let error = battle
            .restore_from_exact(&ExactValue::Object(partial))
            .unwrap_err();
        assert!(
            error.contains("missing required field"),
            "{missing}: {error}"
        );
        assert_eq!(battle.snapshot_typed().unwrap(), before);
    }
    let mut wrong_type = full.clone();
    wrong_type.insert(ExactKey::Str("seed".into()), ExactValue::Float(1.0));
    let error = battle
        .restore_from_exact(&ExactValue::Object(wrong_type))
        .unwrap_err();
    assert!(
        error.contains("seed must be an integer, found float"),
        "{error}"
    );
    assert_eq!(battle.snapshot_typed().unwrap(), before);

    // Malformed single command refuses without mutation.
    let bad_command = ExactValue::from_json(&json!({"op": 7, "unit": "actor"})).unwrap();
    let error = battle.execute_command_typed(&bad_command).unwrap_err();
    assert!(error.contains("command.op must be a string"), "{error}");
    assert_eq!(battle.snapshot_typed().unwrap(), before);

    // JSON compatibility builder reports malformed input atomically as a
    // failed construction battle with no playable units.
    let broken = Battle::build(&float_seed);
    assert!(
        broken
            .construction_error
            .contains("seed must be an integer")
    );
    assert!(broken.final_state().as_object().unwrap().is_empty());
}

#[test]
fn legacy_rng_trace_is_recorded_at_consumption_seam() {
    let mut rng = Legacy::new(1);
    rng.roll(7).unwrap();
    assert!(rng.trace().is_empty(), "tracing off by default");
    rng.enable_trace(true);
    // Reset to the sealed probe genesis_charge state and draw.
    let mut rng = Legacy::new(1);
    rng.enable_trace(true);
    assert_eq!(rng.roll(7).unwrap(), 6);
    assert_eq!(
        rng.trace().to_vec(),
        vec![LegacyTraceEntry {
            consumer: "below".to_string(),
            bound: 7,
            state_before: 1,
            state_after: 2_745_024,
            advances: 1,
            value: 6,
            epoch: "unseeded".to_string(),
        }]
    );
    let snap = rng.snapshot();
    assert_eq!(
        (snap.state, snap.calls, snap.epoch.as_str()),
        (2_745_024, 1, "unseeded")
    );

    // Ordering, weighted selection (one entry), zero/one bounds, epochs.
    rng.seed_with(5, "epoch-a").unwrap();
    let weighted = rng.weighted(&[3, 4]).unwrap();
    assert_eq!(weighted.index, 1);
    rng.below(1).unwrap();
    rng.below(0).unwrap();
    rng.roll(0).unwrap();
    let entries = rng.trace().to_vec();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[1].consumer, "below");
    assert_eq!(entries[1].bound, weighted.total);
    assert_eq!(entries[1].value, weighted.rolled);
    assert_eq!(entries[1].epoch, "epoch-a");
    assert_eq!(entries[2].bound, 1);
    assert_eq!(entries[2].advances, 1);
    assert!(entries[2].state_before == weighted_after(&entries[1]));

    // Clone copies tracing and trace independently; restore keeps trace.
    let mut clone = rng.clone();
    assert!(clone.tracing());
    assert_eq!(clone.trace().to_vec(), rng.trace().to_vec());
    clone.roll(9).unwrap();
    assert_eq!(rng.trace().len(), 3);
    assert_eq!(clone.trace().len(), 4);
    assert_eq!(
        clone.trace()[3].state_before,
        rng.trace()[2].state_after,
        "clone records its own contiguous trace"
    );
    let mut silenced_clone = rng.clone();
    silenced_clone.enable_trace(false);
    silenced_clone.roll(9).unwrap();
    assert!(rng.tracing(), "clone tracing flag is independent");
    assert!(!silenced_clone.tracing());
    assert_eq!(silenced_clone.trace().len(), rng.trace().len());
    let before = rng.trace().to_vec();
    rng.restore(snap.clone()).unwrap();
    assert!(rng.tracing(), "public restore preserves the tracing flag");
    assert_eq!(
        rng.trace().to_vec(),
        before,
        "public restore preserves trace"
    );
    let state_before_restored_draw = rng.snapshot().state;
    rng.roll(11).unwrap();
    assert_eq!(
        rng.trace().last().unwrap().state_before,
        state_before_restored_draw,
        "draw after restore records the restored state_before"
    );

    // Disabled tracing stops recording; errors leave trace untouched.
    let mut silent = Legacy::new(9);
    silent.roll(5).unwrap();
    assert!(silent.trace().is_empty());
    silent.enable_trace(true);
    let before_len = silent.trace().len();
    assert!(silent.weighted(&[0, 0]).is_err());
    assert_eq!(silent.trace().len(), before_len);
    silent.enable_trace(false);
    silent.roll(5).unwrap();
    assert_eq!(silent.trace().len(), before_len);

    // restore_capture restores tracing flag and trace transactionally.
    let mut restored = Legacy::new(1);
    restored
        .restore_capture(snap.clone(), true, rng.trace().to_vec())
        .unwrap();
    assert!(restored.tracing());
    assert_eq!(restored.trace().to_vec(), rng.trace().to_vec());
    let restore_before = restored.snapshot();
    let restore_trace = restored.trace().to_vec();
    let invalid = Snapshot {
        state: 1,
        calls: -1,
        epoch: "bad".to_string(),
    };
    assert!(restored.restore_capture(invalid, false, vec![]).is_err());
    assert_eq!(restored.snapshot(), restore_before);
    assert_eq!(restored.trace().to_vec(), restore_trace);
    assert!(restored.tracing());
    assert!(restored.restore_capture(snap, true, vec![]).is_ok());
}

fn weighted_after(entry: &LegacyTraceEntry) -> u32 {
    entry.state_after
}

#[test]
fn genesis_battle_captures_sealed_legacy_trace_and_named_invariants() {
    let genesis = json!({
        "name": "genesis command-entry charge and live-capacity attack stamina",
        "profile": "genesis", "seed": 1, "death_replacement_load_mode": "permissive",
        "battlefield": {"width": 8, "height": 3, "tiles": [{"col": 1, "row": 0, "stam_cost": 2}]},
        "sides": [
            {"id": 0, "is_attacker": true, "leader_initiative": 1, "units": [{
                "name": "attacker", "at": [0, 0], "attack": 10, "counter_attack": 0,
                "defence": 0, "life": 100, "stamina": 10, "stamina_base": 10,
                "morale": 10, "speed": 8, "conditional_bonus": 5,
                "modifiers": [{"ability": 37, "handler": "genesis_charge",
                    "hook": "DAMAGE_VS_TARGET", "source": "charge"}]
            }]},
            {"id": 1, "leader_initiative": 0, "units": [{
                "name": "target", "at": [4, 0], "attack": 0, "counter_attack": 0,
                "defence": 3, "life": 30, "stamina": 0, "morale": 10, "speed": 1,
                "modifiers": [{"ability": 4, "handler": "stat_delta",
                    "hook": "STAT_PASSIVE", "power": 4, "params": {"stat": "defence"}}]
            }]}
        ]
    });
    let mut battle = build(&genesis);
    battle.enable_rng_trace(true);
    let commands = exact(&json!([{"op": "attack", "unit": "attacker", "target": "target"}]));
    let result = battle.run_typed(&commands).unwrap();
    let map = result.as_object().unwrap();
    let rng = field(map, "rng").unwrap().as_object().unwrap();
    assert_eq!(field(rng, "kind").unwrap().as_str(), Some("legacy"));
    let snapshot = field(rng, "state").unwrap().as_i64();
    assert_eq!(snapshot, Some(2_745_024));
    let trace = field(rng, "trace").unwrap().as_array().unwrap();
    assert_eq!(trace.len(), 1);
    let entry = trace[0].as_object().unwrap();
    assert_eq!(field(entry, "bound").unwrap().as_i64(), Some(7));
    assert_eq!(field(entry, "state_before").unwrap().as_i64(), Some(1));
    assert_eq!(
        field(entry, "state_after").unwrap().as_i64(),
        Some(2_745_024)
    );
    assert_eq!(field(entry, "value").unwrap().as_i64(), Some(6));
    assert_eq!(field(entry, "advances").unwrap().as_i64(), Some(1));
    assert_eq!(field(entry, "consumer").unwrap().as_str(), Some("below"));
    assert_eq!(field(entry, "epoch").unwrap().as_str(), Some("unseeded"));
    let genesis_snapshot = battle.snapshot_typed().unwrap();
    let mut restored = Battle::default();
    restored.restore_from_exact(&genesis_snapshot).unwrap();
    assert_eq!(restored.snapshot_typed().unwrap(), genesis_snapshot);

    // Named RNG invariants: stream state/calls exact, snapshot round-trip
    // preserves seed/streams/calls, and enabling legacy trace is a no-op.
    let native = json!({
        "name": "named", "profile": "native", "seed": 12345,
        "battlefield": {"width": 5, "height": 3},
        "sides": [
            {"id": 0, "is_attacker": true, "leader_initiative": 1, "units": [
                {"id": "a", "name": "A", "at": [1, 0], "attack": 8, "counter_attack": 0,
                 "defence": 0, "life": 20, "speed": 2, "stamina": 10, "morale": 10},
                {"id": "b", "name": "B", "at": [0, 0], "attack": 6, "counter_attack": 0,
                 "defence": 0, "life": 20, "speed": 2, "stamina": 10, "morale": 10}
            ]},
            {"id": 1, "leader_initiative": 0, "units": [
                {"id": "c", "name": "C", "at": [2, 0], "attack": 5, "counter_attack": 2,
                 "defence": 1, "life": 30, "speed": 1, "stamina": 10, "morale": 10}
            ]}
        ]
    });
    let mut battle = build(&native);
    battle.enable_rng_trace(true);
    battle.begin_battle().unwrap();
    let reply = battle
        .execute_command_typed(&exact(&json!({"op": "attack", "unit": "a", "target": "c"})))
        .unwrap();
    assert_eq!(
        field(reply.as_object().unwrap(), "accepted")
            .unwrap()
            .as_bool(),
        Some(true)
    );
    let before = battle.snapshot_typed().unwrap();
    let rng = field(before.as_object().unwrap(), "rng")
        .unwrap()
        .as_object()
        .unwrap();
    assert_eq!(field(rng, "kind").unwrap().as_str(), Some("named"));
    assert_eq!(field(rng, "seed").unwrap().as_i64(), Some(12345));
    let streams = field(rng, "streams").unwrap().as_object().unwrap();
    assert!(
        streams
            .keys()
            .any(|key| matches!(key, ExactKey::Str(name) if name == "attack"))
    );
    let calls = field(rng, "calls").unwrap().as_object().unwrap();
    let calls_entry = calls
        .iter()
        .find(|(key, _)| matches!(key, ExactKey::Str(name) if name == "attack"))
        .map(|(_, value)| value.as_i64().unwrap())
        .unwrap();
    assert_eq!(
        calls_entry, 2,
        "melee attack and its counter both draw on the attack stream"
    );
    let mut restored = Battle::default();
    restored.restore_from_exact(&before).unwrap();
    assert_eq!(restored.snapshot_typed().unwrap(), before);
}

#[test]
fn per_unit_actions_grants_refusals_and_provenance() {
    let base = json!({
        "name": "grants", "profile": "native", "seed": 7,
        "battlefield": {"width": 4, "height": 2},
        "actions": [
            {"id": "crushing_blow", "source_id": 59, "name": "Crushing",
             "target": "enemy_melee", "cost_stamina": 0, "cost_ammo": 0,
             "consumes_action": true, "attack_surcharge": true,
             "free_action_for": [], "magnitude": 0, "is_attack": true,
             "damage_scale": 1.5, "suppresses": [], "scales": [],
             "excluded_targets": [], "grants": [], "notes": ""},
            {"id": "shield_bash", "source_id": 388, "name": "Shield Bash",
             "target": "enemy_melee", "cost_stamina": 1, "cost_ammo": 0,
             "consumes_action": true, "attack_surcharge": true,
             "free_action_for": [], "magnitude": 2, "is_attack": true,
             "damage_scale": 0.0, "suppresses": [], "scales": [],
             "excluded_targets": [], "grants": [], "notes": ""},
            {"id": "alpha:action/700", "source_id": 700, "name": "Declared",
             "target": "enemy_melee", "cost_stamina": 0, "cost_ammo": 0,
             "consumes_action": true, "attack_surcharge": false,
             "free_action_for": [], "magnitude": 2, "is_attack": false,
             "damage_scale": 1.0, "suppresses": [], "scales": [],
             "excluded_targets": [], "grants": [], "notes": "",
             "__validated_declarative_recipe": {
                 "version": 1,
                 "operations": [{"kind": "resource_delta",
                     "amount_kind": "negative_action_magnitude"}]
             }}
        ],
        "action_composition": {
            "pack": "alpha", "profile": "native", "mode": "strict", "ok": true,
            "source_map": {"59": "crushing_blow", "388": "shield_bash", "700": "alpha:action/700"},
            "grants": {
                "alpha:unit/1": [
                    {"canonical_id": "crushing_blow", "overrides": {}},
                    {"canonical_id": "alpha:action/700", "overrides": {"magnitude": 5}}
                ],
                "alpha:unit/2": [
                    {"canonical_id": "shield_bash", "overrides": {"magnitude": 4}}
                ]
            },
            "refusals": {
                "alpha:unit/2": {"ghost:action/9": "unresolved required grant"}
            },
            "diagnostics": []
        },
        "sides": [
            {"id": 0, "leader_initiative": 2, "units": [
                {"id": "actor", "name": "Actor", "at": [0, 0],
                 "__scenario_resolved_content_id": "alpha:unit/1",
                 "life": 40, "life_base": 40, "attack": 9, "counter_attack": 0,
                 "defence": 3, "stamina": 10, "stamina_base": 10, "morale": 10, "speed": 3,
                 "__scenario_action_grants": [{"source_id": 388}]},
                {"id": "inline", "name": "Inline", "at": [0, 1],
                 "life": 40, "attack": 9, "counter_attack": 0, "defence": 3,
                 "stamina": 10, "morale": 10, "speed": 3}
            ]},
            {"id": 1, "leader_initiative": 1, "units": [
                {"id": "target", "name": "Target", "at": [1, 0],
                 "__scenario_resolved_content_id": "alpha:unit/2",
                 "life": 40, "life_base": 40, "attack": 0, "counter_attack": 0,
                 "defence": 3, "stamina": 10, "stamina_base": 10, "morale": 10, "speed": 3}
            ]}
        ]
    });
    let mut battle = build(&base);
    // Per-unit grants: actor has crushing_blow (shared), shield_bash (unit
    // source grant), and declarative magnitude 5; target has only shield_bash
    // magnitude 4; inline unit has no application-time grant.
    assert_eq!(battle.unit_actions["actor"]["crushing_blow"].magnitude, 0);
    assert_eq!(battle.unit_actions["actor"]["shield_bash"].magnitude, 2);
    assert_eq!(
        battle.unit_actions["actor"]["alpha:action/700"].magnitude,
        5
    );
    assert_eq!(battle.unit_actions["target"]["shield_bash"].magnitude, 4);
    assert!(battle.unit_actions["inline"].contains_key("crushing_blow"));
    assert_eq!(
        battle.action_refusals["target"]["ghost:action/9"],
        "unresolved required grant"
    );
    let provenance = &battle.action_provenance;
    assert_eq!(provenance.pack, "alpha");
    assert_eq!(provenance.mode, "strict");
    assert_eq!(
        provenance.inline_actions,
        vec![
            "crushing_blow".to_string(),
            "shield_bash".to_string(),
            "alpha:action/700".to_string(),
        ]
    );
    assert_eq!(provenance.units["actor"]["shield_bash"].origin, "grant");
    assert_eq!(
        provenance.units["actor"]["alpha:action/700"]
            .overrides
            .get("magnitude"),
        Some(&5)
    );
    assert_eq!(
        provenance.units["target"]["shield_bash"].origin,
        "composition"
    );
    assert_eq!(
        battle.actions["alpha:action/700"].magnitude, 2,
        "shared catalogue untouched"
    );

    battle.begin_battle().unwrap();
    let inline_attempt = battle
        .execute_command_typed(&exact(&json!({
            "op": "action", "unit": "inline", "action": "crushing_blow", "target": "target"
        })))
        .unwrap();
    let reply_map = inline_attempt.as_object().unwrap();
    assert_eq!(field(reply_map, "reason").unwrap().as_str(), Some(""));

    let declared = battle
        .execute_command_typed(&exact(&json!({
            "op": "action", "unit": "actor", "action": "alpha:action/700", "target": "target"
        })))
        .unwrap();
    assert_eq!(
        field(declared.as_object().unwrap(), "accepted")
            .unwrap()
            .as_bool(),
        Some(true)
    );
    assert_eq!(battle.unit("target").unwrap().stamina(), 5);

    // Snapshot round-trip preserves per-unit actions/refusals/provenance.
    let snapshot = battle.snapshot_typed().unwrap();
    let mut restored = Battle::default();
    restored.restore_from_exact(&snapshot).unwrap();
    assert_eq!(restored.unit_actions["target"]["shield_bash"].magnitude, 4);
    assert_eq!(restored.action_provenance, battle.action_provenance);
    assert_eq!(restored.snapshot_typed().unwrap(), snapshot);
}

#[test]
fn strict_and_permissive_malformed_grants_and_composition() {
    let spec = json!({
        "name": "malformed", "profile": "native", "seed": 3,
        "battlefield": {"width": 3, "height": 2},
        "sides": [
            {"id": 0, "is_attacker": true, "leader_initiative": 5, "units": [{
                "id": "actor", "name": "Actor", "at": [0, 0],
                "__scenario_resolved_content_id": "alpha:unit/1",
                "life": 20, "attack": 6, "counter_attack": 0,
                "defence": 1, "stamina": 10, "morale": 10, "speed": 2,
                "__scenario_action_grants": [
                    {"source_id": 388, "error": "action grant source 388 (shield_bash) requires integer Quantity"},
                    {"source_id": 99}
                ]
            }]},
            {"id": 1, "units": [{
                "id": "target", "name": "Target", "at": [1, 0],
                "life": 20, "attack": 0, "counter_attack": 0,
                "defence": 1, "stamina": 10, "morale": 10, "speed": 1
            }]}
        ],
        "action_composition": {
            "pack": "alpha", "mode": "strict", "ok": true,
            "source_map": {"388": "shield_bash"},
            "diagnostics": []
        }
    });
    let strict = Battle::build_from_exact(&exact(&spec)).unwrap();
    assert!(
        strict
            .construction_error
            .contains("action composition failed: action grant source 388 (shield_bash) requires integer Quantity"),
        "{}",
        strict.construction_error
    );
    assert!(strict.final_state().as_object().unwrap().is_empty());
    assert!(strict.unit_actions.is_empty());

    let mut permissive_spec = spec.clone();
    permissive_spec["action_load_mode"] = json!("permissive");
    let mut battle = build(&permissive_spec);
    assert_eq!(
        battle.action_refusals["actor"]["shield_bash"],
        "action grant source 388 (shield_bash) requires integer Quantity"
    );
    assert!(
        battle
            .action_provenance
            .diagnostics
            .iter()
            .any(|d| { d.get("code").and_then(Value::as_str) == Some("malformed_grant") })
    );
    battle.begin_battle().unwrap();
    let refusal = battle
        .execute_command_typed(&exact(&json!({
            "op": "action", "unit": "actor", "action": "shield_bash", "target": "target"
        })))
        .unwrap();
    let reason = field(refusal.as_object().unwrap(), "reason")
        .unwrap()
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        reason.contains("unresolved action grant"),
        "reason was {reason:?}, reply {refusal:?}"
    );

    // Composition-level diagnostics fail strict with all messages and are
    // retained without failing permissive construction.
    let mut diagnostic_spec = spec.clone();
    diagnostic_spec["sides"][0]["units"][0]
        .as_object_mut()
        .unwrap()
        .remove("__scenario_action_grants");
    diagnostic_spec["action_composition"]["diagnostics"] = json!([
        {"code": "malformed_binding", "message": "action source 1 has a malformed binding"}
    ]);
    let strict = Battle::build_from_exact(&exact(&diagnostic_spec)).unwrap();
    assert_eq!(
        strict.construction_error,
        "action composition failed: action source 1 has a malformed binding"
    );
    let mut permissive_spec = diagnostic_spec.clone();
    permissive_spec["action_load_mode"] = json!("permissive");
    let permissive = build(&permissive_spec);
    assert_eq!(permissive.action_provenance.diagnostics.len(), 1);

    // An unsupported novel action refuses without synthesized semantics.
    let novel = exact(&json!({
        "name": "novel", "profile": "native", "seed": 4,
        "battlefield": {"width": 3, "height": 2},
        "actions": [{"id": "alpha:action/700", "name": "Novel", "target": "enemy_melee"}],
        "action_composition": {"pack": "alpha", "source_map": {"700": "alpha:action/700"}},
        "sides": [
            {"id": 0, "is_attacker": true, "leader_initiative": 5, "units": [{
                "id": "actor", "name": "Actor", "at": [0, 0],
                "life": 20, "attack": 6, "counter_attack": 0,
                "defence": 1, "stamina": 10, "morale": 10, "speed": 2,
                "__scenario_action_grants": [{"source_id": 700}]
            }]},
            {"id": 1, "units": [{
                "id": "target", "name": "Target", "at": [1, 0],
                "life": 20, "attack": 0, "counter_attack": 0,
                "defence": 1, "stamina": 10, "morale": 10, "speed": 1
            }]}
        ]
    }));
    let mut battle = Battle::build_from_exact(&novel).unwrap();
    let result = battle
        .run_typed(&exact(&json!([
            {"op": "action", "unit": "actor", "action": "alpha:action/700", "target": "target"}
        ])))
        .unwrap();
    let result_map = result.as_object().unwrap();
    let log = field(result_map, "log").unwrap().as_array().unwrap();
    assert!(log.iter().any(|line| {
        line.as_str() == Some("Actor(actor): action alpha:action/700 is known but unsupported")
    }));
}

#[test]
fn all_baseline_categories_run_through_typed_boundary() {
    let mut cases: Vec<(&str, Value, usize)> = Vec::new();
    let melee = json!({
        "name": "native melee exchange with counterattack", "profile": "native", "seed": 20260726,
        "battlefield": {"width": 5, "height": 3, "tiles": [
            {"col": 2, "row": 0, "bf_object": 2, "move_cost": 2, "stam_cost": 1},
            {"col": 2, "row": 2, "bf_object": 6, "move_cost": 0}
        ]},
        "sides": [
            {"id": 0, "name": "attackers", "leader_initiative": 3, "is_attacker": true, "units": [
                {"name": "Мечник", "at": [1, 1], "attack": 8, "counter_attack": 8,
                 "defence": 3, "ranged_defence": 5, "life": 17, "speed": 2,
                 "stamina": 10, "morale": 10},
                {"name": "Лучник", "at": [0, 2], "ranged_attack": 6, "attack": 3,
                 "defence": 1, "ranged_defence": 2, "life": 12, "speed": 2,
                 "stamina": 10, "morale": 10, "ammo": 6, "shooting_range": 4}
            ]},
            {"id": 1, "name": "defenders", "leader_initiative": 5, "units": [
                {"name": "Ополченец", "at": [3, 1], "attack": 5, "counter_attack": 4,
                 "defence": 2, "ranged_defence": 3, "life": 12, "speed": 2,
                 "stamina": 10, "morale": 10},
                {"name": "Копейщик", "at": [4, 0], "attack": 6, "counter_attack": 6,
                 "defence": 4, "ranged_defence": 4, "life": 14, "speed": 2,
                 "stamina": 10, "morale": 10}
            ]}
        ]
    });
    let ranged = json!({
        "name": "ranged resistance branch through channel 2", "profile": "native", "seed": 9,
        "battlefield": {"width": 8, "height": 3, "tiles": []},
        "sides": [
            {"id": 0, "is_attacker": true, "leader_initiative": 1, "units": [{
                "name": "shooter", "at": [0, 0], "ranged_attack": 20,
                "shooting_range": 8, "ammo": 2, "counter_attack": 0,
                "life": 30, "stamina": 10, "stamina_base": 10, "morale": 10, "speed": 4,
                "modifiers": [{"ability": 28, "handler": "cx012_numeric_branch",
                    "hook": "DAMAGE_VS_TARGET", "power": 1, "source": "modifier 0x1C"},
                    {"ability": 95, "handler": "cx012_numeric_branch",
                        "hook": "DAMAGE_VS_TARGET", "power": 3, "source": "modifier 0x5F"}]
            }]},
            {"id": 1, "leader_initiative": 0, "units": [{
                "name": "target", "at": [4, 0], "counter_attack": 0,
                "ranged_defence": 2, "resist": 7, "life": 30, "stamina": 10,
                "morale": 10, "speed": 1
            }]}
        ]
    });
    let restriction = json!({
        "name": "typed status restriction gates movement", "profile": "native", "seed": 13,
        "battlefield": {"width": 4, "height": 3, "tiles": []},
        "sides": [
            {"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
                {"id": "bound", "name": "Bound", "at": [0, 0], "attack": 8,
                 "counter_attack": 0, "defence": 1, "life": 20, "speed": 3,
                 "stamina": 10, "morale": 10,
                 "statuses": [{"id": "tangled", "name": "Tangled", "duration": -1,
                     "restrictions": ["movement", "ranged"]}]}
            ]},
            {"id": 1, "leader_initiative": 1, "units": [
                {"id": "victim", "name": "Victim", "at": [3, 0], "attack": 4,
                 "counter_attack": 3, "defence": 1, "life": 30, "speed": 1,
                 "stamina": 10, "morale": 10}
            ]}
        ]
    });
    let fatal = json!({
        "name": "fatal event and battle-owned final death", "profile": "native", "seed": 77,
        "battlefield": {"width": 4, "height": 3, "tiles": []},
        "sides": [
            {"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
                {"id": "slayer", "name": "Slayer", "at": [0, 0], "attack": 50,
                 "counter_attack": 0, "defence": 0, "life": 20, "stamina": 10,
                 "morale": 5, "speed": 3}
            ]},
            {"id": 1, "leader_initiative": 0, "units": [
                {"id": "doomed", "name": "Doomed", "at": [1, 0], "attack": 5,
                 "counter_attack": 5, "defence": 0, "life": 10, "life_base": 10,
                 "stamina": 10, "morale": 10, "speed": 1, "battle_owned": true}
            ]}
        ]
    });
    let ai_case = json!({
        "name": "automated Crimson phase", "profile": "native", "seed": 42,
        "battlefield": {"width": 5, "height": 2, "tiles": []},
        "sides": [
            {"id": 0, "name": "Azure", "is_attacker": true, "leader_initiative": 2, "units": [
                {"id": "azure", "name": "Azure", "at": [0, 0], "life": 50,
                 "stamina": 10, "speed": 2, "attack": 8, "counter_attack": 6,
                 "defence": 2, "morale": 10}
            ]},
            {"id": 1, "name": "Crimson", "leader_initiative": 1, "units": [
                {"id": "crimson", "name": "Crimson", "at": [4, 0], "life": 50,
                 "stamina": 10, "speed": 2, "attack": 7, "counter_attack": 5,
                 "defence": 2, "morale": 10}
            ]}
        ]
    });
    cases.push(("melee", melee, 15));
    cases.push(("ranged", ranged, 15));
    cases.push(("restriction", restriction, 2));
    cases.push(("fatal", fatal, 15));

    for (name, spec, expected_log_len) in cases {
        let mut battle = build(&spec);
        battle.begin_battle().unwrap();
        if name == "melee" {
            let reply = battle
                .execute_command_typed(&exact(&json!(
                    {"op": "attack", "unit": "Ополченец", "target": "Мечник"}
                )))
                .unwrap();
            assert!(
                field(reply.as_object().unwrap(), "accepted")
                    .unwrap()
                    .as_bool()
                    .unwrap(),
                "{reply:?}"
            );
        } else if name == "ranged" {
            let reply = battle
                .execute_command_typed(&exact(&json!(
                    {"op": "shoot", "unit": "shooter", "target": "target"}
                )))
                .unwrap();
            assert!(
                field(reply.as_object().unwrap(), "accepted")
                    .unwrap()
                    .as_bool()
                    .unwrap()
            );
        } else if name == "restriction" {
            let reply = battle
                .execute_command_typed(&exact(&json!(
                    {"op": "move", "unit": "bound", "to": [1, 0]}
                )))
                .unwrap();
            assert_eq!(
                field(reply.as_object().unwrap(), "reason")
                    .unwrap()
                    .as_str(),
                Some("Bound(bound) cannot perform move: movement restricted by Tangled")
            );
        } else {
            let reply = battle
                .execute_command_typed(&exact(&json!(
                    {"op": "attack", "unit": "slayer", "target": "doomed"}
                )))
                .unwrap();
            assert_eq!(
                field(reply.as_object().unwrap(), "battle_over")
                    .unwrap()
                    .as_bool(),
                Some(true)
            );
        }
        assert_eq!(
            battle.log.len(),
            expected_log_len,
            "{name} log: {:?}",
            battle.log
        );
        match name {
            "melee" => {
                assert!(
                    battle
                        .log
                        .iter()
                        .any(|line| line
                            == "Ополченец hits Мечник for 1 (Мечник at 16/17, stamina 8)")
                );
                assert!(
                    battle
                        .log
                        .iter()
                        .any(|line| line == "Мечник counters for 5 (Ополченец at 7/12)")
                );
            }
            "ranged" => assert!(
                battle
                    .log
                    .iter()
                    .any(|line| line == "shooter hits target for 15 (target at 15/30, stamina 9)")
            ),
            "restriction" => assert!(battle.log.iter().all(|line| !line.contains("moves to"))),
            _ => {
                assert!(battle.log.iter().any(|line| line == "Doomed(doomed) falls"));
                assert!(battle.log.iter().any(|line| line == "== battle over =="));
            }
        }
        let snapshot = battle.snapshot_typed().unwrap();
        let mut restored = Battle::default();
        restored.restore_from_exact(&snapshot).unwrap();
        assert_eq!(restored.snapshot_typed().unwrap(), snapshot);
    }

    let mut battle = build(&ai_case);
    battle.begin_battle().unwrap();
    battle
        .execute_command_typed(&exact(&json!({"op": "end_phase"})))
        .unwrap();
    let report = battle.ai_run_phase_typed().unwrap();
    let report_map = report.as_object().unwrap();
    let commands = field(report_map, "commands").unwrap().as_array().unwrap();
    assert_eq!(commands.len(), 2);
    let first = commands[0].as_object().unwrap();
    assert_eq!(field(first, "op").unwrap().as_str(), Some("move"));
    assert_eq!(field(first, "unit").unwrap().as_str(), Some("crimson"));
    assert_eq!(
        field(first, "to").unwrap().as_array().unwrap()[0].as_i64(),
        Some(2)
    );
    assert_eq!(
        field(commands[1].as_object().unwrap(), "op")
            .unwrap()
            .as_str(),
        Some("end_phase")
    );
}
