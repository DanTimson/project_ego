#![recursion_limit = "256"]

//! CX-042 workstream B integration test: pure-Rust headless battles built and
//! run through the production `Battle` API, without Godot.
//!
//! The sealed-probe cases assert byte-identical ordered logs and final state
//! against the frozen Godot baseline (probe_run1.json). Both profiles, AI,
//! competing sides, damage, statuses, invalid commands, terminal state and
//! replay snapshot/restore are covered.

use ego_core::battle::{Battle, Command, RngSnapshot, ai};
use serde_json::{Value, json};

fn commands(spec: &Value) -> Vec<Command> {
    spec.get("commands")
        .and_then(|v| v.as_array())
        .map(|v| v.iter().map(Command::from_json).collect())
        .unwrap_or_default()
}

fn run_spec(spec: &Value) -> (Vec<String>, Value, RngSnapshot) {
    let mut battle = Battle::build(spec);
    assert!(
        battle.construction_error.is_empty(),
        "construction error: {}",
        battle.construction_error
    );
    let result = battle.run(&commands(spec));
    assert!(
        result.runtime_error.is_empty(),
        "runtime error: {}",
        result.runtime_error
    );
    (result.log, result.final_state, result.rng)
}

fn melee_counter_spec() -> Value {
    json!({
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
        ],
        "commands": [
            {"op": "attack", "unit": "Ополченец", "target": "Мечник"},
            {"op": "move", "unit": "Копейщик", "to": [3, 0]},
            {"op": "end_phase"},
            {"op": "attack", "unit": "Мечник", "target": "Ополченец"},
            {"op": "shoot", "unit": "Лучник", "target": "Ополченец"},
            {"op": "end_phase"},
            {"op": "rest", "unit": "Копейщик"},
            {"op": "end_phase"},
            {"op": "attack", "unit": "Мечник", "target": "Ополченец"},
            {"op": "shoot", "unit": "Лучник", "target": "Копейщик"},
            {"op": "end_phase"},
            {"op": "attack", "unit": "Ополченец", "target": "Мечник"},
            {"op": "attack", "unit": "Копейщик", "target": "Мечник"},
            {"op": "end_phase"},
            {"op": "attack", "unit": "Мечник", "target": "Ополченец"},
            {"op": "shoot", "unit": "Лучник", "target": "Ополченец"}
        ]
    })
}

fn genesis_charge_spec() -> Value {
    json!({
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
        ],
        "commands": [{"op": "attack", "unit": "attacker", "target": "target"}]
    })
}

fn status_aura_spec() -> Value {
    json!({
        "name": "status modifier, aura modifier and aura tick", "profile": "native", "seed": 31337,
        "battlefield": {"width": 5, "height": 3},
        "sides": [
            {"id": 0, "name": "company", "leader_initiative": 6, "is_attacker": true, "units": [
                {"name": "Капитан", "at": [1, 1], "attack": 7, "counter_attack": 6,
                 "defence": 4, "life": 20, "speed": 2, "stamina": 10, "morale": 10,
                 "auras": [
                     {"id": "valour", "name": "Аура доблести", "scope": "ADJACENT",
                      "affects": "ALLY", "stacking": "MAXIMUM", "power": 3,
                      "modifiers": [{"ability": 400, "handler": "stat_delta",
                          "hook": "STAT_PASSIVE", "power": 3, "params": {"stat": "attack"}}]},
                     {"id": "vigour", "name": "Аура бодрости", "scope": "ADJACENT",
                      "affects": "ALLY", "power": 2, "tick": {"stamina": 2}}]},
                {"name": "Ветеран", "at": [1, 0], "attack": 6, "counter_attack": 5,
                 "defence": 3, "life": 18, "speed": 2, "stamina": 4, "morale": 10,
                 "statuses": [{"id": "synthetic_attack", "name": "Synthetic attack boon",
                     "source": "CX-010 fixture", "duration": 2, "power": 3,
                     "stacking": "REFRESH", "hostile": false, "tags": ["buff"],
                     "modifiers": [{"ability": 2, "handler": "stat_delta",
                         "hook": "STAT_PASSIVE", "power": 3, "params": {"stat": "attack"},
                         "source": "Synthetic attack boon"}]}]},
                {"name": "Одиночка", "at": [2, 2], "attack": 6, "counter_attack": 5,
                 "defence": 3, "life": 18, "speed": 2, "stamina": 4, "morale": 10}
            ]},
            {"id": 1, "name": "raiders", "leader_initiative": 2, "units": [
                {"name": "Отравитель", "at": [3, 1], "attack": 5, "counter_attack": 4,
                 "defence": 2, "life": 14, "speed": 2, "stamina": 10, "morale": 10,
                 "auras": [{"id": "withering", "name": "Аура увядания", "scope": "ADJACENT",
                     "affects": "ENEMY", "power": 1, "tick": {"stamina": -1}}]},
                {"name": "Налётчик", "at": [3, 0], "attack": 6, "counter_attack": 5,
                 "defence": 2, "life": 15, "speed": 2, "stamina": 10, "morale": 10}
            ]}
        ],
        "commands": [
            {"op": "attack", "unit": "Ветеран", "target": "Налётчик"},
            {"op": "attack", "unit": "Одиночка", "target": "Отравитель"},
            {"op": "end_phase"},
            {"op": "end_phase"},
            {"op": "attack", "unit": "Ветеран", "target": "Налётчик"},
            {"op": "end_phase"},
            {"op": "end_phase"}
        ]
    })
}

fn action_resource_spec() -> Value {
    json!({
        "name": "typed action execution plan", "profile": "native", "seed": 909,
        "battlefield": {"width": 5, "height": 3},
        "actions": [
            {"id": "crushing_blow", "source_id": 59, "name": "Localized crushing action",
             "target": 1, "cost_stamina": 0, "cost_ammo": 0, "consumes_action": true,
             "attack_surcharge": true, "free_action_for": [], "magnitude": 0,
             "is_attack": true, "damage_scale": 1.5, "suppresses": [], "scales": [],
             "excluded_targets": [], "grants": [], "notes": ""},
            {"id": "shield_bash", "source_id": 388, "name": "Localized shield action",
             "target": 1, "cost_stamina": 1, "cost_ammo": 0, "consumes_action": true,
             "attack_surcharge": true, "free_action_for": [], "magnitude": 4,
             "is_attack": true, "damage_scale": 0.0, "suppresses": [], "scales": [],
             "excluded_targets": ["Бестелесный"], "grants": [], "notes": ""}
        ],
        "action_composition": {
            "source_map": {"59": "crushing_blow", "388": "shield_bash"}
        },
        "sides": [
            {"id": 0, "name": "A", "leader_initiative": 5, "is_attacker": true, "units": [
                {"name": "Crusher", "at": [1, 0], "life": 30, "life_base": 30, "attack": 9,
                 "counter_attack": 3, "defence": 2, "speed": 2, "stamina": 10,
                 "stamina_base": 10, "morale": 10, "__scenario_action_grants": [{"source_id": 59}, {"source_id": 388}]},
                {"name": "Basher", "at": [1, 2], "life": 20, "life_base": 20, "attack": 6,
                 "counter_attack": 2, "defence": 2, "speed": 2, "stamina": 10,
                 "stamina_base": 10, "morale": 10, "__scenario_action_grants": [{"source_id": 59}, {"source_id": 388}]}
            ]},
            {"id": 1, "name": "B", "leader_initiative": 2, "units": [
                {"name": "CrusherTarget", "at": [2, 0], "life": 30, "life_base": 30,
                 "attack": 4, "counter_attack": 5, "defence": 4, "speed": 2,
                 "stamina": 10, "stamina_base": 10, "morale": 10, "__scenario_action_grants": [{"source_id": 59}, {"source_id": 388}]},
                {"name": "BashTarget", "at": [2, 2], "life": 25, "life_base": 25,
                 "attack": 8, "counter_attack": 7, "defence": 3, "speed": 2,
                 "stamina": 9, "stamina_base": 9, "morale": 10, "__scenario_action_grants": [{"source_id": 59}, {"source_id": 388}]}
            ]}
        ],
        "commands": [
            {"op": "action", "unit": "Crusher", "action": "crushing_blow", "target": "CrusherTarget"},
            {"op": "action", "unit": "Basher", "action": "shield_bash", "target": "BashTarget"}
        ]
    })
}

#[test]
fn native_melee_counter_matches_sealed_probe() {
    let (log, final_state, rng) = run_spec(&melee_counter_spec());
    let expected = vec![
        "== native melee exchange with counterattack (seed 20260726) ==",
        "-- round 1, side 1 first --",
        "Ополченец closes to 2,1 (1 steps)",
        "  [trace] Ополченец.roll | attack randomisation: 5 -> 4 # uniform [4, 6]",
        "  [trace] Мечник.defence | defence provider total: 3 -> 3 # ordinary providers complete before stamina handling",
        "  [trace] Мечник.defence | final defence clamp: 3 -> 3 # minimum 0",
        "  [trace] damage | defence subtraction: 4 -> 1 # effective defence 3",
        "  [trace] Мечник.roll | attack randomisation: 8 -> 7 # uniform [7, 9]",
        "  [trace] Ополченец.defence | defence provider total: 2 -> 2 # ordinary providers complete before stamina handling",
        "  [trace] Ополченец.defence | final defence clamp: 2 -> 2 # minimum 0",
        "  [trace] damage | defence subtraction: 7 -> 5 # effective defence 2",
        "  [trace] Ополченец.attack_cost | live-capacity stamina discriminator: 1 -> 2 # effective speed 2; strict capacity < speed is true; selected base cost 2",
        "  [trace] Ополченец.attack_cost | attack stamina mutation: 10 -> 8 # selected base cost 2",
        "Ополченец hits Мечник for 1 (Мечник at 16/17, stamina 8)",
        "Мечник counters for 5 (Ополченец at 7/12)",
        "Копейщик moves to 3,0 (1 steps, 1 total this round)",
        "-- side 0 --",
        "  [lifecycle] Ополченец death_started",
        "  [lifecycle] Ополченец death_morale applied=true,delta=-1,morale=9,target=Копейщик",
        "  [lifecycle] Ополченец death_morale applied=true,delta=1,morale=11,target=Мечник",
        "  [lifecycle] Ополченец statuses_cleared count=0",
        "  [lifecycle] Ополченец death_finalized battle_owned=false,discarded=false",
        "  [trace] Мечник.roll | attack randomisation: 8 -> 9 # uniform [7, 9]",
        "  [trace] Ополченец.defence | defence provider total: 2 -> 2 # ordinary providers complete before stamina handling",
        "  [trace] Ополченец.defence | final defence clamp: 2 -> 2 # minimum 0",
        "  [trace] damage | defence subtraction: 9 -> 7 # effective defence 2",
        "  [trace] Мечник.attack_cost | live-capacity stamina discriminator: 2 -> 1 # effective speed 2; strict capacity < speed is false; selected base cost 1",
        "  [trace] Мечник.attack_cost | attack stamina mutation: 10 -> 9 # selected base cost 1",
        "Мечник hits Ополченец for 7 (Ополченец at 0/12, stamina 9)",
        "Ополченец falls",
        "Лучник has no target: Ополченец is down",
        "-- round 2, side 1 first --",
        "Копейщик rests (stamina 10)",
        "-- side 0 takes over (no units left to act) --",
        "-- round 3, side 1 first --",
        "Мечник is not in the active side's phase",
        "Лучник is not in the active side's phase",
        "-- side 0 --",
        "Ополченец is down and cannot act",
        "Копейщик is not in the active side's phase",
        "-- round 4, side 1 first --",
        "Мечник is not in the active side's phase",
        "Лучник is not in the active side's phase",
    ];
    assert_eq!(log, expected);
    // Final state: Ополченец dead (battle-owned false, discarded false).
    assert_eq!(final_state["Ополченец"]["alive"], false);
    assert_eq!(final_state["Ополченец"]["life"], 0);
    assert_eq!(final_state["Мечник"]["life"], 16);
    assert_eq!(final_state["Мечник"]["stamina"], 9);
    // Named RNG: single "attack" stream, 3 calls.
    match &rng {
        RngSnapshot::Named(named) => {
            assert_eq!(named.streams.len(), 1);
            assert_eq!(named.streams[0].name, "attack");
            assert_eq!(named.streams[0].calls, 3);
        }
        other => panic!("expected named rng, got {other:?}"),
    }
}

#[test]
fn genesis_charge_matches_sealed_probe() {
    let (log, final_state, rng) = run_spec(&genesis_charge_spec());
    let expected = vec![
        "== genesis command-entry charge and live-capacity attack stamina (seed 1) ==",
        "-- round 1, side 0 first --",
        "  [trace] command-entry charge | modifier 0x25 applicable true; movement requested true; attacker 0,0; target 4,0; value 2",
        "attacker closes to 3,0 (3 steps)",
        "  [trace] attacker.melee_attack | conditional attack contribution: 10 -> 15 # already-applicable numeric input; after selected branch; before randomisation",
        "  [trace] attacker.roll | attack randomisation: 15 -> 12 # uniform [12, 18]",
        "  [trace] target.defence | defence provider total: 7 -> 7 # ordinary providers complete before stamina handling",
        "  [trace] target.defence | zero-stamina defence halving: 7 -> 3 # signed truncation toward zero",
        "  [trace] target.defence | final defence clamp: 3 -> 3 # minimum 0",
        "  [trace] damage | defence subtraction: 12 -> 9 # effective defence 3",
        "  [trace] primary melee combined damage | command-entry charge consumption: 9 -> 11 # initiating primary melee; flat, unrandomized, undefended",
        "  [trace] attacker.attack_cost | live-capacity stamina discriminator: 5 -> 2 # effective speed 8; strict capacity < speed is true; selected base cost 2",
        "  [trace] attacker.attack_cost | attack stamina mutation: 8 -> 6 # selected base cost 2",
        "attacker hits target for 11 (target at 19/30, stamina 6)",
        "  (target does not counter: no counterattack value)",
        "-- side 1 takes over (no units left to act) --",
    ];
    assert_eq!(log, expected);
    assert_eq!(final_state["attacker"]["stamina"], 6);
    assert_eq!(final_state["target"]["life"], 19);
    match &rng {
        RngSnapshot::Legacy(snapshot) => {
            assert_eq!(snapshot.state, 2745024);
            assert_eq!(snapshot.calls, 1);
        }
        other => panic!("expected legacy rng, got {other:?}"),
    }
}

#[test]
fn status_aura_and_action_match_sealed_probe() {
    let (log, final_state, _) = run_spec(&status_aura_spec());
    assert!(log.iter().any(|l| l == "  Ветеран: auras (stamina +2)"));
    assert!(log.iter().any(|l| l == "  Одиночка: auras (stamina +1)"));
    assert!(log.iter().any(|l| l == "Налётчик falls"));
    assert_eq!(final_state["Налётчик"]["alive"], false);
    assert_eq!(final_state["Ветеран"]["stamina"], 4);
    // The status survives (duration 2, never ticked by production upkeep).
    let statuses = final_state["Ветеран"]["statuses"].as_array().unwrap();
    assert_eq!(statuses.len(), 1);
    assert_eq!(statuses[0]["id"], "synthetic_attack");

    let (log, final_state, _) = run_spec(&action_resource_spec());
    assert!(
        log.iter()
            .any(|l| l == "  [action] shield_bash resolved plan [ResourceDeltaOp]")
    );
    assert_eq!(final_state["BashTarget"]["stamina"], 5);
    assert_eq!(final_state["CrusherTarget"]["life"], 19);
    assert_eq!(final_state["Crusher"]["life"], 26);
}

fn fatal_revival_spec() -> Value {
    json!({
        "name": "fatal event and revival lifecycle", "profile": "native", "seed": 41,
        "battlefield": {"width": 5, "height": 5, "tiles": []},
        "sides": [
            {"id": 0, "name": "attackers", "is_attacker": true, "leader_initiative": 1, "units": [
                {"id": "initiator", "name": "Initiator", "at": [1, 2], "attack": 100,
                 "counter_attack": 0, "defence": 0, "ranged_defence": 0, "life": 20,
                 "stamina": 10, "morale": 5, "speed": 3}
            ]},
            {"id": 1, "name": "defenders", "leader_initiative": 0, "units": [
                {"id": "reviver", "name": "Reviver", "at": [2, 2], "attack": 0,
                 "counter_attack": 30, "defence": 0, "ranged_defence": 0, "life": 1,
                 "life_base": 12, "stamina": 4, "stamina_base": 9, "morale": 7,
                 "morale_base": 11, "ammo": 2, "ammo_base": 5, "speed": 3,
                 "movement_remaining": 2,
                 "statuses": [{"id": "runtime-4a", "name": "Synthetic lifecycle marker",
                     "duration": -1,
                     "modifiers": [{"ability": 74, "handler": "stat_delta",
                         "hook": "STAT_PASSIVE", "power": 0, "params": {"stat": "unused"},
                         "source": "synthetic CX-011 marker"}]}]},
                {"id": "ally", "name": "Adjacent ally", "at": [3, 2], "attack": 0,
                 "counter_attack": 0, "defence": 0, "ranged_defence": 0, "life": 10,
                 "stamina": 10, "morale": 5, "speed": 1}
            ]}
        ],
        "commands": [{"op": "attack", "unit": "initiator", "target": "reviver"}]
    })
}

fn fatal_death_spec() -> Value {
    json!({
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
        ],
        "commands": [{"op": "attack", "unit": "slayer", "target": "doomed"}]
    })
}

fn status_restriction_spec() -> Value {
    json!({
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
        ],
        "commands": [
            {"op": "move", "unit": "bound", "to": [1, 0]},
            {"op": "attack", "unit": "bound", "target": "victim"}
        ]
    })
}

fn genesis_replacement_spec() -> Value {
    json!({
        "name": "genesis death replacement", "profile": "genesis", "seed": 5,
        "content_compatibility": {"identity": "genesis", "source": "explicit"},
        "provider_can_resolve_sources": true,
        "replacement_sources": {
            "21": {"content_id": "genesis:unit/21", "definition": {"name": "modified-21", "tier": 1, "life_base": 121, "stamina_base": 7, "morale_base": 9, "ammo_base": 3, "speed": 2, "modifiers": []}},
            "37": {"content_id": "genesis:unit/37", "definition": {"name": "modified-37", "tier": 1, "life_base": 137, "stamina_base": 7, "morale_base": 9, "ammo_base": 3, "speed": 2, "modifiers": []}},
            "56": {"content_id": "genesis:unit/56", "definition": {"name": "modified-56", "tier": 1, "life_base": 156, "stamina_base": 7, "morale_base": 9, "ammo_base": 3, "speed": 2, "modifiers": []}},
            "65": {"content_id": "genesis:unit/65", "definition": {"name": "modified-65", "tier": 1, "life_base": 165, "stamina_base": 7, "morale_base": 9, "ammo_base": 3, "speed": 2, "modifiers": []}}
        },
        "battlefield": {"width": 5, "height": 5},
        "sides": [
            {"id": 0, "is_attacker": true, "leader_initiative": 1, "units": [
                {"id": "initiator", "name": "Initiator", "at": [1, 2], "attack": 100,
                 "counter_attack": 0, "defence": 0, "life": 20, "stamina": 10,
                 "morale": 5, "speed": 3}
            ]},
            {"id": 1, "leader_initiative": 0, "units": [
                {"id": "victim", "name": "Victim", "at": [2, 2], "attack": 0,
                 "counter_attack": 0, "defence": 0, "life": 1, "life_base": 12,
                 "stamina": 4, "stamina_base": 9, "morale": 7, "morale_base": 11,
                 "ammo": 2, "ammo_base": 5, "speed": 3, "tier": 1,
                 "original_definition": {"name": "Victim", "tier": 1, "ammo_base": 5},
                 "statuses": [{"id": "runtime-5b", "name": "Genesis replacement marker",
                     "duration": -1,
                     "modifiers": [{"ability": 91, "handler": "noop",
                         "hook": "STAT_PASSIVE", "power": 0, "params": {},
                         "source": "synthetic 0x5B marker"}]}]}
            ]}
        ],
        "commands": [{"op": "attack", "unit": "initiator", "target": "victim"}]
    })
}

fn ai_phase_spec() -> Value {
    json!({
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
    })
}

#[test]
fn fatal_lifecycle_revival_death_and_replacement() {
    // Revival: the defender survives the fatal event and keeps its place.
    let (log, final_state, _) = run_spec(&fatal_revival_spec());
    assert!(log.iter().any(|l| l.contains("revived life=12")));
    assert!(
        log.iter()
            .any(|l| l.contains("death_morale applied=true,delta=-1,morale=4,target=ally"))
    );
    assert_eq!(final_state["reviver"]["alive"], true);
    assert_eq!(final_state["reviver"]["life"], 12);

    // Battle-owned final death: removed from side, discarded, side is null.
    let (log, final_state, _) = run_spec(&fatal_death_spec());
    assert!(log.iter().any(|l| l == "Doomed(doomed) falls"));
    assert!(log.iter().any(|l| l == "== battle over =="));
    assert_eq!(final_state["doomed"]["alive"], false);
    assert_eq!(final_state["doomed"]["discarded"], true);
    assert_eq!(final_state["doomed"]["side"], Value::Null);

    // Genesis replacement: content identity and stats replaced.
    let (log, final_state, _) = run_spec(&genesis_replacement_spec());
    assert!(
        log.iter()
            .any(|l| l.contains("victim replaced definition_id=21,tier=1"))
    );
    assert_eq!(final_state["victim"]["content_id"], "genesis:unit/21");
    assert_eq!(final_state["victim"]["definition_id"], 21);
    assert_eq!(final_state["victim"]["life"], 121);
    assert_eq!(final_state["victim"]["stamina"], 7);
    assert_eq!(final_state["victim"]["morale"], 9);
    assert_eq!(final_state["victim"]["ammo"], 3);

    // Typed restriction: movement refused, melee still allowed.
    let (log, final_state, _) = run_spec(&status_restriction_spec());
    assert!(
        log.iter()
            .any(|l| l == "Bound(bound) cannot move: movement restricted by Tangled")
    );
    assert_eq!(final_state["victim"]["life"], 24);
}

#[test]
fn invalid_commands_refuse_with_stable_codes() {
    let mut battle = Battle::build(&ai_phase_spec());
    battle.begin_battle().unwrap();
    let q = |battle: &Battle, command: Command| battle.query_command(&command);

    // Unknown command, unknown unit, and a dead target after battle over.
    let reply = q(
        &battle,
        Command {
            op: "dance".to_string(),
            unit: Some("azure".to_string()),
            ..Command::default()
        },
    );
    assert!(!reply.accepted);
    assert_eq!(
        reply.refusal_code,
        ego_core::command::REASON_UNKNOWN_COMMAND
    );

    let reply = q(
        &battle,
        Command {
            op: "move".to_string(),
            unit: Some("ghost".to_string()),
            to: Some([0, 0]),
            ..Command::default()
        },
    );
    assert!(!reply.accepted);
    assert_eq!(reply.refusal_code, ego_core::command::REASON_UNKNOWN_UNIT);

    // Azure has no ammunition, so a ranged attack is refused with OUT_OF_AMMO
    // (ammo is checked before ranged-attack presence).
    let reply = q(
        &battle,
        Command {
            op: "shoot".to_string(),
            unit: Some("azure".to_string()),
            target: Some("crimson".to_string()),
            ..Command::default()
        },
    );
    assert!(!reply.accepted);
    assert_eq!(reply.refusal_code, ego_core::command::REASON_OUT_OF_AMMO);
}

fn manual_refusal_spec() -> Value {
    json!({
        "name": "movement and command refusal through the manual gate", "profile": "native", "seed": 101,
        "battlefield": {"width": 6, "height": 3, "tiles": [{"col": 2, "row": 1, "move_cost": 0}]},
        "sides": [
            {"id": 0, "name": "attackers", "leader_initiative": 2, "is_attacker": true, "units": [
                {"id": "actor", "name": "Actor", "at": [0, 0], "attack": 8,
                 "counter_attack": 3, "defence": 2, "life": 20, "speed": 3,
                 "stamina": 10, "morale": 10},
                {"id": "ally", "name": "Ally", "at": [0, 2], "attack": 4,
                 "counter_attack": 2, "defence": 2, "life": 20, "speed": 1,
                 "stamina": 10, "morale": 10}
            ]},
            {"id": 1, "name": "defenders", "leader_initiative": 1, "units": [
                {"id": "target", "name": "Target", "at": [4, 0], "attack": 5,
                 "counter_attack": 4, "defence": 2, "life": 30, "speed": 2,
                 "stamina": 10, "morale": 10},
                {"id": "far", "name": "Far", "at": [5, 2], "attack": 5,
                 "counter_attack": 4, "defence": 2, "life": 30, "speed": 2,
                 "stamina": 10, "morale": 10}
            ]}
        ]
    })
}

#[test]
fn manual_command_session_matches_probe() {
    let mut battle = Battle::build(&manual_refusal_spec());
    battle.begin_battle().unwrap();

    // Blocked move (impassable tile) is refused with the exact reason string.
    let move_blocked = Command {
        op: "move".to_string(),
        unit: Some("actor".to_string()),
        to: Some([2, 1]),
        ..Command::default()
    };
    let reply = battle.execute_command(&move_blocked);
    assert!(!reply.accepted);
    assert_eq!(reply.reason, "Actor(actor) cannot reach 2,1");
    assert_eq!(reply.refusal_code, ego_core::command::REASON_CANNOT_REACH);

    // A legal move is accepted and emits the ordered move event plus a PHASE
    // observation carrying the progression-facing state snapshot.
    let move_ok = Command {
        op: "move".to_string(),
        unit: Some("actor".to_string()),
        to: Some([1, 0]),
        ..Command::default()
    };
    let reply = battle.execute_command(&move_ok);
    assert!(reply.accepted);
    assert_eq!(
        reply.events,
        vec!["Actor(actor) moves to 1,0 (1 steps, 1 total this round)".to_string()]
    );
    assert_eq!(reply.observations.len(), 2);
    assert_eq!(
        reply.observations[0].kind,
        ego_core::battle::event::ObservationKind::Move
    );
    assert_eq!(reply.observations[0].source, "actor");
    assert_eq!(
        reply.observations[1].kind,
        ego_core::battle::event::ObservationKind::Phase
    );

    // Acting twice is refused: the unit has already acted.
    let attack = Command {
        op: "attack".to_string(),
        unit: Some("actor".to_string()),
        target: Some("target".to_string()),
        ..Command::default()
    };
    let first = battle.execute_command(&attack);
    assert!(first.accepted);
    let second = battle.execute_command(&attack);
    assert!(!second.accepted);
    assert_eq!(second.reason, "Actor(actor) has already acted");
    assert_eq!(second.refusal_code, ego_core::command::REASON_ALREADY_ACTED);

    // An unknown command name is refused.
    let unknown = battle.execute_command(&Command {
        op: "dance".to_string(),
        unit: Some("actor".to_string()),
        ..Command::default()
    });
    assert!(!unknown.accepted);
    assert_eq!(unknown.reason, "unknown command 'dance'");
}

#[test]
fn crimson_ai_runs_a_phase() {
    let spec = ai_phase_spec();
    let mut battle = Battle::build(&spec);
    battle.begin_battle().unwrap();
    // Azure (side 0) passes so Crimson (side 1) owns the phase.
    let pass = battle.execute_command(&Command {
        op: "end_phase".to_string(),
        ..Command::default()
    });
    assert!(pass.accepted);
    assert_eq!(battle.active_side(), ai::CRIMSON);

    let before_choice = battle.snapshot();
    let single = battle
        .ai_choose_command(ai::CRIMSON)
        .expect("native single choice");
    assert_eq!(
        battle.snapshot(),
        before_choice,
        "single-choice query must not mutate"
    );
    let report = ai::run_phase(&mut battle);
    assert_eq!(single.to_json(), report.commands[0].to_json());
    // The sealed baseline moves Crimson toward Azure and then passes.
    assert_eq!(report.commands.len(), 2);
    assert_eq!(report.commands[0].op, "move");
    assert_eq!(report.commands[0].unit.as_deref(), Some("crimson"));
    assert_eq!(report.commands[0].to, Some([2, 0]));
    assert_eq!(report.commands[1].op, "end_phase");
    assert!(report.reason.is_empty());
    for result in &report.results {
        assert!(result.accepted, "AI command refused: {}", result.reason);
        assert!(!result.errored);
    }
    assert_eq!(battle.final_state()["crimson"]["at"], "2,0");
}

#[test]
fn snapshot_restore_and_clone_round_trip() {
    let spec = status_aura_spec();
    let cmds = commands(&spec);

    // Deterministic fresh runs.
    let mut a = Battle::build(&spec);
    let ra = a.run(&cmds);
    let mut b = Battle::build(&spec);
    let rb = b.run(&cmds);
    assert_eq!(ra.log, rb.log);
    assert_eq!(ra.final_state, rb.final_state);

    // Mid-battle snapshot/restore reproduces the identical remainder.
    let mut c = Battle::build(&spec);
    c.begin_battle().unwrap();
    let split = 3;
    for command in cmds.iter().take(split) {
        // execute manually to stop mid-run
        c.execute_command(command);
    }
    let snapshot = c.snapshot();
    let mut d = Battle::default();
    d.restore(&snapshot).unwrap();
    assert_eq!(c.snapshot(), d.snapshot());
    for command in cmds.iter().skip(split) {
        c.execute_command(command);
        d.execute_command(command);
    }
    assert_eq!(c.final_state(), d.final_state());
    assert_eq!(c.snapshot(), d.snapshot());

    // In-memory clone is independent.
    let e = c.clone();
    assert_eq!(c.snapshot(), e.snapshot());
    let mut f = c.clone();
    let reply = f.execute_command(&Command {
        op: "end_phase".to_string(),
        ..Command::default()
    });
    assert!(reply.accepted);
    assert_ne!(
        c.snapshot(),
        f.snapshot(),
        "clone must not share mutable state"
    );
    let _ = e;
}

#[test]
fn battle_facts_account_an_exchange() {
    let spec = json!({
        "name": "battle facts accounting over an ordinary exchange", "profile": "native", "seed": 3,
        "battlefield": {"width": 5, "height": 3, "tiles": []},
        "sides": [
            {"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
                {"id": "fact_att", "name": "fact_att", "at": [1, 0], "attack": 8,
                 "counter_attack": 8, "defence": 3, "life": 20, "speed": 2,
                 "stamina": 10, "morale": 10}
            ]},
            {"id": 1, "leader_initiative": 1, "units": [
                {"id": "fact_def", "name": "fact_def", "at": [2, 0], "attack": 5,
                 "counter_attack": 4, "defence": 2, "life": 30, "speed": 2,
                 "stamina": 10, "morale": 10}
            ]}
        ],
        "commands": [
            {"op": "attack", "unit": "fact_att", "target": "fact_def"},
            {"op": "end_phase"}
        ]
    });
    let mut battle = Battle::build(&spec);
    assert!(battle.enable_battle_facts());
    let result = battle.run(&commands(&spec));
    let facts = result.facts.unwrap();
    assert_eq!(facts["ok"], true);
    assert_eq!(facts["participants"]["fact_att"]["melee_damage"], 7);
    assert_eq!(facts["participants"]["fact_def"]["counter_damage"], 1);
    assert_eq!(facts["participants"]["fact_att"]["damage_received"], 1);
}

#[test]
fn action_catalogue_and_payments() {
    use ego_core::battle::action::{Action, ActionRefusal};
    use ego_core::combatant::Combatant;
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/action_fixture.json"
    ))
    .unwrap();
    let catalogue = fixture["catalogue"].as_array().unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!((catalogue.len(), cases.len()), (14, 12));
    let mut actions = std::collections::BTreeMap::new();
    for spec in catalogue {
        let action = Action::from_dict(spec).unwrap();
        let normalized = action.to_dict();
        assert_eq!(
            action.resolved_stamina(),
            spec["cost_stamina"].as_i64().unwrap()
                + i64::from(spec["attack_surcharge"].as_bool().unwrap())
        );
        let resolution = ego_core::battle::plan::resolve(&action);
        assert_eq!(
            resolution.supported,
            matches!(action.id.as_str(), "crushing_blow" | "shield_bash")
        );
        for (field, value) in spec.as_object().unwrap() {
            if field == "damage_scale" {
                assert_eq!(action.damage_scale, value.as_f64().unwrap());
            } else {
                assert_eq!(normalized[field], *value, "{} {field}", action.id);
            }
        }
        assert!(actions.insert(action.id.clone(), action).is_none());
    }
    assert_eq!(actions.values().filter(|a| a.is_attack).count(), 7);
    use ego_core::modifier::{Hook, Modifier, ModifierSemantic, Params};
    let mut immune = Combatant::new();
    immune.set_stamina(4);
    immune.modifiers.push(Modifier::make(
        0x12,
        "modifier_0x12",
        Hook::Stamina,
        0,
        Params::new(),
        "0x12",
        vec![ModifierSemantic::StaminaMutationSuppressed],
    ));
    let trace = actions["forced_march"].pay(&mut immune, false);
    assert_eq!(immune.stamina(), 4);
    assert!(
        trace
            .steps
            .iter()
            .any(|s| s.source == "stamina.mutation_suppressed")
    );
    let resources = |a: &Combatant| json!({"stamina":a.stamina(), "ammo":a.ammo(),"action_spent":a.action_spent()});
    for case in cases {
        let action = &actions[case["action"].as_str().unwrap()];
        let mut actor = Combatant::new();
        let data = &case["actor"];
        actor.set_stamina(data["stamina"].as_i64().unwrap_or(10));
        actor.set_ammo(data["ammo"].as_i64().unwrap_or(4));
        actor.set_action_spent(data["action_spent"].as_bool().unwrap_or(false));
        for (key, dest) in [
            ("flags", &mut actor.flags),
            ("subtypes", &mut actor.subtypes),
        ] {
            for item in data[key].as_array().into_iter().flatten() {
                dest.insert(item.as_str().unwrap().into());
            }
        }
        let result = action.availability(&actor, false);
        assert_eq!(case["availability"], result.code());
        assert_eq!(case["resolved_stamina"], action.resolved_stamina());
        assert_eq!(case["before"], resources(&actor));
        if result == ActionRefusal::Ok {
            action.pay(&mut actor, false);
        }
        assert_eq!(case["after"], resources(&actor), "{}", case["label"]);
    }
}

#[test]
fn valid_action_scales_pair_is_accepted() {
    let mut spec = rng_attack_spec("native");
    spec["actions"] = json!([
        {"id": "scaled_strike", "name": "Scaled", "target": "enemy_melee",
         "scales": [["identity", 2]]}
    ]);
    let battle = Battle::build(&spec);
    assert_eq!(battle.construction_error, "");
    let action = battle.actions.get("scaled_strike").unwrap();
    assert_eq!(action.scales.get("identity"), Some(&2.0));
}

#[test]
fn opening_instance_lifetime() {
    use ego_core::rules::{death_lifecycle as death, statuses};
    use ego_core::status::Status;
    let effect = Status::from_dict(
        &json!({"id":"opening","restrictions":["ranged"],"stacking":"CUMULATIVE"}),
    )
    .unwrap();
    for case in ["transfer", "remove", "death"] {
        let mut battle = Battle::build(&json!({"profile":"native","sides":[
            {"id":0,"is_attacker":true,"units":[{"id":"a","at":[0,0]}]},
            {"id":1,"units":[{"id":"b","at":[2,0],"life":1},{"id":"c","at":[3,0]}]}]}));
        assert_eq!(battle.setup_opening_restriction("b", effect.clone()), "");
        match case {
            "transfer" => {
                assert!(death::transfer_to_opposite_side(&mut battle, "b").unwrap());
            }
            "remove" => {
                assert_eq!(
                    statuses::remove(battle.unit_mut("b").unwrap(), "opening"),
                    1
                );
            }
            _ => {
                death::apply_damage_world(
                    &mut battle,
                    "b",
                    1,
                    0,
                    death::DeathResolver::Lifecycle(&death::no_replacement),
                )
                .unwrap();
                let unit = battle.unit("b").unwrap();
                assert!(!unit.alive && unit.statuses.is_empty());
            }
        }
        statuses::apply(battle.unit_mut("b").unwrap(), effect.clone());
        battle.begin_battle().unwrap();
        assert_eq!(battle.active_side(), 0);
        let pass = Command::from_json(&json!({"op":"end_phase"}));
        assert!(battle.execute_command(&pass).accepted);
        assert_eq!(battle.active_side(), 1);
        assert_eq!(
            battle.opening_restriction_description("b").is_empty(),
            case != "transfer"
        );
        assert!(battle.execute_command(&pass).accepted);
        assert_eq!(
            battle.unit("b").unwrap().statuses.as_slice(),
            std::slice::from_ref(&effect)
        );
        assert_eq!(
            battle
                .log
                .iter()
                .filter(|l| l.contains("expires at end of"))
                .count(),
            usize::from(case == "transfer")
        );
    }
}

#[test]
fn restriction_contributors() {
    use ego_core::{
        combatant::Combatant,
        rules::statuses,
        status::{Capability, Status},
    };
    let mut unit = Combatant::new();
    for (id, cap) in [("a", "melee"), ("b", "melee"), ("c", "ranged")] {
        statuses::apply(
            &mut unit,
            Status::from_dict(&json!({"id":id,"duration":1,"restrictions":[cap]})).unwrap(),
        );
    }
    let allowed = |u: &Combatant, cap| statuses::can_perform_capability(u, cap).0;
    assert_eq!(statuses::remove(&mut unit, "a"), 1);
    assert!(!allowed(&unit, Capability::Melee));
    assert_eq!(statuses::remove(&mut unit, "b"), 1);
    assert!(allowed(&unit, Capability::Melee));
    assert!(!allowed(&unit, Capability::Ranged));
    statuses::reduce_duration(&mut unit, 1, false, &[]);
    assert!(allowed(&unit, Capability::Ranged));
}

#[test]
fn snapshot_restores_continuation_state_and_behavior() {
    use ego_core::status::Status;
    let spec = json!({
        "name": "snapshot continuation", "profile": "native", "seed": 42,
        "battlefield": {"width": 4, "height": 2, "tiles": []},
        "sides": [
            {"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
                {"id": "a", "name": "A", "at": [0, 0], "attack": 8,
                 "counter_attack": 0, "defence": 1, "life": 30, "stamina": 10,
                 "speed": 3, "morale": 10}]},
            {"id": 1, "leader_initiative": 1, "units": [
                {"id": "b", "name": "B", "at": [1, 0], "attack": 5,
                 "counter_attack": 4, "defence": 1, "life": 30, "stamina": 10,
                 "speed": 2, "morale": 10}]}
        ]
    });
    let hold = Status::from_dict(
        &json!({"id": "hold", "name": "Hold", "duration": 1, "restrictions": ["movement"]}),
    )
    .unwrap();
    let mut battle = Battle::build(&spec);
    assert_eq!(battle.setup_opening_restriction("a", hold), "");
    assert!(battle.enable_battle_facts());
    battle.begin_battle().unwrap();
    assert_eq!(battle.active_side(), 0);
    let snapshot = battle.snapshot();
    assert_eq!(snapshot["log"].as_array().unwrap().len(), 2);
    assert!(snapshot["facts"].is_object());
    assert_eq!(
        snapshot["opening_restrictions"].as_array().unwrap().len(),
        1
    );
    assert_eq!(battle.battle_facts()["ok"], true);
    assert!(!battle.opening_restriction_description("a").is_empty());

    let mut restored = Battle::default();
    restored.restore(&snapshot).unwrap();
    assert_eq!(restored.log, battle.log);
    assert_eq!(restored.battle_facts(), battle.battle_facts());
    assert_eq!(
        restored.opening_restriction_description("a"),
        battle.opening_restriction_description("a")
    );

    let mut battle_clone = battle.clone();
    let mut restored_attack = Battle::default();
    restored_attack.restore(&snapshot).unwrap();
    let attack = Command {
        op: "attack".to_string(),
        unit: Some("a".to_string()),
        target: Some("b".to_string()),
        ..Command::default()
    };
    let original_reply = battle_clone.execute_command(&attack);
    let restored_reply = restored_attack.execute_command(&attack);
    assert!(original_reply.accepted && restored_reply.accepted);
    assert_eq!(battle_clone.battle_facts(), restored_attack.battle_facts());
    assert!(
        restored_attack.battle_facts()["participants"]["a"]["melee_damage"]
            .as_i64()
            .unwrap_or(0)
            > 0
    );

    let follow = [
        Command {
            op: "move".to_string(),
            unit: Some("a".to_string()),
            to: Some([0, 1]),
            ..Command::default()
        },
        Command {
            op: "end_phase".to_string(),
            ..Command::default()
        },
        Command {
            op: "end_phase".to_string(),
            ..Command::default()
        },
        Command {
            op: "move".to_string(),
            unit: Some("a".to_string()),
            to: Some([0, 1]),
            ..Command::default()
        },
    ];
    for (index, command) in follow.iter().enumerate() {
        let original_reply = battle.execute_command(command);
        let restored_reply = restored.execute_command(command);
        assert_eq!(
            original_reply.accepted, restored_reply.accepted,
            "step {index}"
        );
        assert_eq!(original_reply.reason, restored_reply.reason, "step {index}");
        assert_eq!(original_reply.events, restored_reply.events, "step {index}");
        assert_eq!(
            original_reply.state_changed, restored_reply.state_changed,
            "step {index}"
        );
        assert_eq!(battle.log, restored.log, "step {index}");
        assert_eq!(
            battle.battle_facts(),
            restored.battle_facts(),
            "step {index}"
        );
        assert_eq!(
            battle.opening_restriction_description("a"),
            restored.opening_restriction_description("a"),
            "step {index}"
        );
        assert_eq!(battle.snapshot(), restored.snapshot(), "step {index}");
        assert_eq!(battle.final_state(), restored.final_state(), "step {index}");
        if index == 1 {
            assert!(battle.opening_restriction_description("a").is_empty());
            assert!(restored.opening_restriction_description("a").is_empty());
            assert_eq!(
                restored.snapshot()["opening_restrictions"]
                    .as_array()
                    .unwrap()
                    .len(),
                0
            );
        }
        if index == 3 {
            assert!(original_reply.accepted);
            assert!(restored_reply.accepted);
        }
    }
}

#[test]
fn restore_rejects_invalid_occupancy_atomically() {
    use ego_core::bridge::ExactValue;
    let spec = json!({
        "name": "collision restore", "profile": "native", "seed": 1,
        "battlefield": {"width": 3, "height": 2},
        "sides": [
            {"id": 0, "is_attacker": true, "units": [
                {"id": "a", "at": [0, 0], "life": 20},
                {"id": "b", "at": [1, 0], "life": 20}]},
            {"id": 1, "units": [{"id": "c", "at": [0, 1], "life": 20}]}
        ]
    });
    let mut source = Battle::build(&spec);
    source.begin_battle().unwrap();
    let mut snapshot = source.snapshot();
    let units = snapshot["units"].as_array_mut().unwrap();
    units[1]["position"] = units[0]["position"].clone();
    let exact = ExactValue::from_json(&snapshot).unwrap();
    let mut target = Battle::build(&spec);
    target.begin_battle().unwrap();
    let before = target.snapshot();
    assert!(target.restore_from_exact(&exact).is_err());
    assert_eq!(target.snapshot(), before);
    assert_eq!(target.final_state(), source.final_state());

    let mut outside = source.snapshot();
    let width = outside["field"]["width"].as_i64().unwrap();
    let row = 0_i64;
    let col = width;
    let q = col - (row - (row & 1)) / 2;
    outside["field"]["tiles"]
        .as_array_mut()
        .unwrap()
        .push(json!({"q": q, "r": row, "bf_object": 1, "move_cost": 1, "stam_cost": 0}));
    let outside_exact = ExactValue::from_json(&outside).unwrap();
    assert!(target.restore_from_exact(&outside_exact).is_err());
    assert_eq!(target.snapshot(), before);
}

fn rng_attack_spec(profile: &str) -> Value {
    json!({
        "name": "rng ownership fixture", "profile": profile, "seed": 17,
        "death_replacement_load_mode": "permissive",
        "battlefield": {"width": 4, "height": 2},
        "sides": [
            {"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
                {"id": "attacker", "name": "Attacker", "at": [0, 0], "attack": 8,
                 "counter_attack": 0, "defence": 1, "life": 40, "stamina": 10,
                 "speed": 3, "morale": 10}]},
            {"id": 1, "leader_initiative": 1, "units": [
                {"id": "target", "name": "Target", "at": [1, 0], "attack": 0,
                 "counter_attack": 0, "defence": 1, "life": 100, "stamina": 10,
                 "speed": 1, "morale": 10}]}
        ]
    })
}

fn attack_command() -> Command {
    Command {
        op: "attack".to_string(),
        unit: Some("attacker".to_string()),
        target: Some("target".to_string()),
        ..Command::default()
    }
}

fn end_phase_command() -> Command {
    Command {
        op: "end_phase".to_string(),
        ..Command::default()
    }
}

#[test]
fn plan_move_negative_budget_distinguishes_passable_goal_cost() {
    use ego_core::Hex;
    use ego_core::activation::Activation;
    use ego_core::command::{MovePlanResult, MoveRefusal, plan_move};
    use ego_core::spatial::Spatial;
    // Supported movement behavior: a normal budget spends the declared tile cost.
    let spec = json!({
        "name": "movement cost budget", "profile": "native", "seed": 7,
        "battlefield": {"width": 4, "height": 2, "tiles": [
            {"col": 1, "row": 0, "move_cost": 2, "stam_cost": 0}
        ]},
        "sides": [
            {"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
                {"id": "mover", "at": [0, 0], "attack": 4, "counter_attack": 0,
                 "defence": 1, "life": 20, "stamina": 10, "stamina_base": 10,
                 "morale": 10, "speed": 2},
                {"id": "other", "at": [3, 0], "attack": 4, "counter_attack": 0,
                 "defence": 1, "life": 20, "stamina": 10, "stamina_base": 10,
                 "morale": 10, "speed": 1}]},
            {"id": 1, "leader_initiative": 1, "units": [
                {"id": "target", "at": [3, 1], "attack": 4, "counter_attack": 0,
                 "defence": 1, "life": 20, "stamina": 10, "stamina_base": 10,
                 "morale": 10, "speed": 1}]}
        ]
    });
    let mut battle = Battle::build(&spec);
    assert!(
        battle.construction_error.is_empty(),
        "{}",
        battle.construction_error
    );
    battle.begin_battle().unwrap();
    let move_cmd = Command {
        op: "move".to_string(),
        unit: Some("mover".to_string()),
        to: Some([1, 0]),
        ..Command::default()
    };
    let reply = battle.execute_command(&move_cmd);
    assert!(reply.accepted, "{}", reply.reason);
    assert_eq!(battle.unit("mover").unwrap().movement_remaining(), 0);
    assert_eq!(battle.unit_position("mover"), Some(Hex(1, 0)));

    // DESIGN_REVIEW: negative remaining movement is not produced by supported
    // Battle commands; this direct Activation setup isolates the internal
    // negative-budget arithmetic branch without asserting a gameplay contract.
    let mut spatial = Spatial::new(3, 2).unwrap();
    let start = Hex(0, 0);
    let goal = Hex(1, 0);
    spatial.set_move_cost(goal, 2);
    let mut activation = Activation::new();
    activation.set_movement_remaining(-1);
    assert_eq!(
        plan_move(&spatial, &activation, start, goal, false).unwrap(),
        MovePlanResult::Refused(MoveRefusal::LacksMovement)
    );
}

#[test]
fn rng_override_preserves_named_state_and_continuation() {
    use ego_core::bridge::ExactValue;
    let mut spec = rng_attack_spec("genesis");
    spec["rng_override"] = json!({
        "kind": "named", "seed": 999,
        "streams": {"attack": 1234567},
        "calls": {"attack": 7}
    });
    let mut battle = Battle::build(&spec);
    assert!(
        battle.construction_error.is_empty(),
        "{}",
        battle.construction_error
    );
    let initial = battle.snapshot();
    assert_eq!(initial["rng"]["kind"], "named");
    assert_eq!(initial["rng"]["seed"], 999);
    assert_eq!(initial["rng"]["streams"]["attack"], 1234567);
    assert_eq!(initial["rng"]["calls"]["attack"], 7);
    battle.begin_battle().unwrap();
    let reply = battle.execute_command(&attack_command());
    assert!(reply.accepted);
    let snap = battle.snapshot();
    assert_eq!(snap["rng"]["calls"]["attack"], 8);
    assert_ne!(snap["rng"]["streams"]["attack"], 1234567);

    let mut restored = Battle::default();
    restored.restore(&snap).unwrap();
    assert_eq!(restored.snapshot(), snap);
    for command in [end_phase_command(), attack_command()] {
        let a = battle.execute_command(&command);
        let b = restored.execute_command(&command);
        assert_eq!(a.accepted, b.accepted);
        assert_eq!(a.reason, b.reason);
        assert_eq!(a.events, b.events);
        assert_eq!(battle.log, restored.log);
        assert_eq!(battle.final_state(), restored.final_state());
        assert_eq!(battle.snapshot(), restored.snapshot());
    }
    assert_eq!(battle.snapshot()["rng"]["calls"]["attack"], 9);

    let mut invalid = rng_attack_spec("native");
    invalid["rng_override"] = json!({"kind": "named", "seed": 1});
    let exact = ExactValue::from_json(&invalid).unwrap();
    assert!(Battle::build_from_exact(&exact).is_err());
    let mut invalid_kind = rng_attack_spec("native");
    invalid_kind["rng_override"] = json!({"kind": "bogus"});
    let exact = ExactValue::from_json(&invalid_kind).unwrap();
    assert!(Battle::build_from_exact(&exact).is_err());
}

#[test]
fn rng_override_preserves_legacy_state_tracing_and_continuation() {
    let mut disabled_spec = rng_attack_spec("genesis");
    disabled_spec["rng_override"] = json!({
        "kind": "legacy", "state": 123, "calls": 5, "epoch": "manual",
        "tracing": false, "trace": []
    });
    let mut disabled = Battle::build(&disabled_spec);
    assert!(
        disabled.construction_error.is_empty(),
        "{}",
        disabled.construction_error
    );
    let initial = disabled.snapshot();
    assert_eq!(initial["rng"]["state"], 123);
    assert_eq!(initial["rng"]["calls"], 5);
    assert_eq!(initial["rng"]["epoch"], "manual");
    assert_eq!(initial["rng"]["tracing"], false);
    assert!(initial["rng"]["trace"].as_array().unwrap().is_empty());
    disabled.begin_battle().unwrap();
    assert!(disabled.execute_command(&attack_command()).accepted);
    let after_disabled = disabled.snapshot();
    assert_eq!(after_disabled["rng"]["epoch"], "manual");
    assert_eq!(after_disabled["rng"]["tracing"], false);
    assert!(
        after_disabled["rng"]["trace"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(after_disabled["rng"]["calls"].as_i64().unwrap() > 5);
    assert_ne!(after_disabled["rng"]["state"], 123);

    let mut enabled_spec = rng_attack_spec("genesis");
    enabled_spec["rng_override"] = json!({
        "kind": "legacy", "state": 321, "calls": 2, "epoch": "epoch-a",
        "tracing": true,
        "trace": [{"consumer": "below", "bound": 7, "state_before": 1,
                   "state_after": 2745024, "advances": 1, "value": 6,
                   "epoch": "unseeded"}]
    });
    let mut enabled = Battle::build(&enabled_spec);
    assert!(
        enabled.construction_error.is_empty(),
        "{}",
        enabled.construction_error
    );
    let initial = enabled.snapshot();
    assert_eq!(initial["rng"]["trace"].as_array().unwrap().len(), 1);
    assert_eq!(initial["rng"]["tracing"], true);
    enabled.begin_battle().unwrap();
    assert!(enabled.execute_command(&attack_command()).accepted);
    let after = enabled.snapshot();
    assert_eq!(after["rng"]["trace"].as_array().unwrap().len(), 2);
    assert_eq!(after["rng"]["trace"][1]["consumer"], "below");
    assert_eq!(after["rng"]["tracing"], true);

    let mut restored = Battle::default();
    restored.restore(&after).unwrap();
    assert_eq!(restored.snapshot(), after);
    let follow = [end_phase_command(), attack_command()];
    for command in &follow {
        let a = enabled.execute_command(command);
        let b = restored.execute_command(command);
        assert_eq!(a.accepted, b.accepted);
        assert_eq!(a.reason, b.reason);
        assert_eq!(a.events, b.events);
        assert_eq!(enabled.log, restored.log);
        assert_eq!(enabled.final_state(), restored.final_state());
        assert_eq!(enabled.snapshot(), restored.snapshot());
    }
    assert_eq!(
        enabled.snapshot()["rng"]["trace"].as_array().unwrap().len(),
        3
    );

    enabled.enable_rng_trace(false);
    restored.enable_rng_trace(false);
    for command in [end_phase_command(), attack_command()] {
        let a = enabled.execute_command(&command);
        let b = restored.execute_command(&command);
        assert_eq!(a.accepted, b.accepted);
        assert_eq!(enabled.snapshot(), restored.snapshot());
    }
    assert_eq!(
        enabled.snapshot()["rng"]["trace"].as_array().unwrap().len(),
        3
    );
    assert_eq!(enabled.snapshot()["rng"]["tracing"], false);

    let mut invalid = rng_attack_spec("genesis");
    invalid["rng_override"] = json!({
        "kind": "legacy", "state": 1, "calls": 0, "epoch": "", "tracing": true
    });
    let exact = ego_core::bridge::ExactValue::from_json(&invalid).unwrap();
    assert!(Battle::build_from_exact(&exact).is_err());
}

#[test]
fn crimson_ai_respects_command_limit_and_hands_off() {
    let units: Vec<Value> = (0..65)
        .map(|index| {
            json!({
                "id": format!("u{index:02}"), "name": format!("U{index}"),
                "at": [index + 1, 0], "life": 20, "ranged_attack": 1,
                "shooting_range": 100, "ammo": 1, "attack": 0,
                "counter_attack": 0, "defence": 0, "speed": 1,
                "stamina": 10, "morale": 10
            })
        })
        .collect();
    let spec = json!({
        "name": "ai phase limit", "profile": "native", "seed": 42,
        "battlefield": {"width": 70, "height": 1, "tiles": []},
        "sides": [
            {"id": 0, "name": "Azure", "is_attacker": true, "leader_initiative": 2,
             "units": [{"id": "azure", "name": "Azure", "at": [0, 0], "life": 100000,
                 "attack": 0, "counter_attack": 0, "defence": 0, "ranged_defence": 0,
                 "speed": 1, "stamina": 10, "morale": 10}]},
            {"id": 1, "name": "Crimson", "leader_initiative": 1, "units": units}
        ]
    });
    let mut battle = Battle::build(&spec);
    assert!(
        battle.construction_error.is_empty(),
        "{}",
        battle.construction_error
    );
    battle.begin_battle().unwrap();
    let pass = battle.execute_command(&end_phase_command());
    assert!(pass.accepted);
    assert_eq!(battle.active_side(), ai::CRIMSON);
    let report = ai::run_phase(&mut battle);
    assert_eq!(report.commands.len(), ai::COMMAND_LIMIT + 1);
    for command in &report.commands[..ai::COMMAND_LIMIT] {
        assert_ne!(command.op, "end_phase");
    }
    assert_eq!(report.commands[ai::COMMAND_LIMIT].op, "end_phase");
    assert_eq!(report.results.len(), report.commands.len());
    assert!(
        report
            .results
            .iter()
            .all(|result| result.accepted && !result.errored)
    );
    assert_eq!(battle.active_side(), 0);
    assert!(!battle.battle_over());
}
