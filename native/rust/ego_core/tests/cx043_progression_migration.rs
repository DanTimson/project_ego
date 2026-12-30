use ego_core::canonical::{Sha256Provider, canonical_json};
use ego_core::ordered::{OrderedMap, OrderedValue};
use ego_core::progression::decisions::Registry;
use ego_core::progression::encounter::DocumentedEncounter;
use ego_core::progression::expedition::{
    Expedition, ReplayEvent, SCHEMA as EXPEDITION_SCHEMA, classify_event, validate_restore_envelope,
};
use ego_core::progression::experience;
use ego_core::progression::heroes;
use ego_core::progression::medals;
use ego_core::progression::profile;
use ego_core::progression::queue::Queue;
use ego_core::progression::thresholds;
use ego_core::progression::units;

fn json_value(value: serde_json::Value) -> OrderedValue {
    match value {
        serde_json::Value::Null => OrderedValue::Null,
        serde_json::Value::Bool(flag) => OrderedValue::Bool(flag),
        serde_json::Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                OrderedValue::Int(integer)
            } else {
                OrderedValue::Float(number.as_f64().unwrap())
            }
        }
        serde_json::Value::String(text) => OrderedValue::String(text),
        serde_json::Value::Array(items) => {
            OrderedValue::Array(items.into_iter().map(json_value).collect())
        }
        serde_json::Value::Object(map) => OrderedValue::Object(
            map.into_iter()
                .map(|(key, item)| (key, json_value(item)))
                .collect(),
        ),
    }
}

fn json(text: &str) -> OrderedValue {
    json_value(serde_json::from_str(text).unwrap())
}

fn to_json(value: &OrderedValue) -> OrderedValue {
    json(&canonical_json(value))
}

struct FixedDigest;

impl Sha256Provider for FixedDigest {
    fn sha256_hex(&self, text: &str) -> Result<String, String> {
        if text.starts_with('{') {
            Ok("8c857b8867f3457b1ed2f16e3458e08f4a7afac6bec9f91638fdd35113a8033d".to_string())
        } else {
            let mut hash = 0xcbf29ce484222325u64;
            for byte in text.as_bytes() {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x100000001b3);
            }
            Ok(format!(
                "{hash:016x}{:016x}{:016x}{:016x}",
                hash.rotate_left(13),
                hash.rotate_left(29),
                hash.rotate_left(47)
            ))
        }
    }
}

const SYNTHETIC_UNIT: &str = r#"{"id":"guard","def":"genesis:unit/1","name":"Guard","hero":false,"ordinary":true,"xp":0,"level":0,"medals":[],"medal_history":{},"upgrades":[],"schedule":[[["genesis:unit_upg/1",3],["genesis:unit_upg/2",1]],[["genesis:unit_upg/2",2],["genesis:unit_upg/3",3]]],"upgrade_defs":{"genesis:unit_upg/1":{"opcode":2,"power":1,"once":false,"need":0},"genesis:unit_upg/2":{"opcode":4,"power":2,"once":true,"need":0},"genesis:unit_upg/3":{"opcode":3,"power":1,"once":false,"need":0}},"life":20,"max_life":20,"stamina":10,"stamina_base":10,"max_stamina":10,"morale":10,"morale_base":10,"attack":8,"counter":4,"counter_attack":4,"defence":2,"ranged_defence":1,"resist":1,"ranged_attack":0,"shooting_range":0,"ammo":0,"ammo_base":0,"speed":2,"gold_upkeep":2,"base_xp":10,"exp_mod":100,"army_bonus":0,"personal_bonus":0}"#;

const SYNTHETIC_ACTIVITY: &str = r#"{"id":"guard","alive":true,"summoned":false,"hero":false,"rounds":3,"melee_kills":2,"ranged_kills":0,"melee_damage":12,"ranged_damage":0,"damage_received":8,"casting_stamina":0,"healing":0,"stamina_spent":5,"counter_kills":1,"counter_damage":4,"received_spell":0,"received_melee":8,"received_ranged":0,"end_morale":10,"map_bonus":0,"life":12}"#;

const ENEMY: &str = r#"{"id":"raider","alive":true,"summoned":false,"hero":false,"rounds":0,"melee_kills":0,"ranged_kills":0,"melee_damage":0,"ranged_damage":0,"damage_received":0,"casting_stamina":0,"healing":0,"stamina_spent":0,"level":0,"base_xp":20}"#;

#[test]
fn thresholds_match_sealed_vectors() {
    let genesis: &[(i64, i64, i64)] = &[
        (0, 1, -1),
        (1, 1, 0),
        (1, 10, 6),
        (1, 30, 49),
        (1, 31, -1),
        (100, 1, 20),
        (100, 10, 650),
        (100, 30, 4950),
        (500, 30, 24750),
        (501, 1, -1),
        (70, 1, 14),
        (77, 3, 69),
    ];
    for (exp_mod, level, expected) in genesis {
        assert_eq!(thresholds::unit_genesis(*exp_mod, *level), *expected);
    }
    assert_eq!(thresholds::unit_genesis_level(1, 0), 3);
    assert_eq!(thresholds::unit_genesis_level(1, 19), 18);
    assert_eq!(thresholds::unit_genesis_level(1, 20), 19);
    assert_eq!(thresholds::unit_genesis_level(1, 9999), 30);
    assert_eq!(thresholds::unit_genesis_level(100, 10000), 30);
    assert_eq!(thresholds::unit_genesis_level(100, 0), 0);
    assert_eq!(thresholds::unit_genesis_level(77, 68), 2);
    assert_eq!(thresholds::unit_genesis_level(77, 69), 3);
    assert_eq!(thresholds::unit_genesis_level(100, 4949), 29);
    assert_eq!(thresholds::unit_genesis_level(100, 4950), 30);
    assert_eq!(thresholds::unit_genesis_level(0, 0), -1);

    let nh: &[(i64, i64, i64)] = &[
        (1, 1, -1),
        (20, 1, 4),
        (21, 1, -1),
        (600, 20, 13800),
        (601, 1, -1),
        (20, 21, -1),
        (35, 1, 7),
        (35, 2, -1),
        (60, 2, 30),
    ];
    for (exp_mod, level, expected) in nh {
        assert_eq!(thresholds::unit_nh_260620_f01(*exp_mod, *level), *expected);
    }

    let hero: &[(i64, i64)] = &[
        (0, -1),
        (1, 40),
        (2, 110),
        (10, 1750),
        (11, 2120),
        (20, 8150),
        (21, 9150),
        (30, 22200),
        (31, -1),
    ];
    for (level, expected) in hero {
        assert_eq!(thresholds::hero_base_xp(*level), *expected);
    }
}

#[test]
fn profile_validation_and_identity_match_sealed() {
    let enhanced = profile::defaults("enhanced");
    let strict = profile::defaults("strict");
    assert!(profile::valid(&enhanced));
    assert!(profile::valid(&strict));
    assert_ne!(enhanced, strict);
    let mut bad = enhanced.clone();
    if let Some(weights) = bad.get_mut("weights").and_then(OrderedValue::as_object_mut) {
        weights.insert("melee_kills".to_string(), OrderedValue::Int(-1));
    }
    assert!(!profile::valid(&bad));
    let mut invalid_strict = strict.clone();
    if let Some(map) = invalid_strict.as_object_mut() {
        map.insert("per_battle".to_string(), OrderedValue::Null);
    }
    assert!(!profile::valid(&invalid_strict));
    for invalid_limit in [
        OrderedValue::Int(-1),
        OrderedValue::Float(0.1),
        OrderedValue::Bool(true),
        OrderedValue::String("3".to_string()),
    ] {
        let mut config = profile::defaults("enhanced");
        if let Some(map) = config.as_object_mut() {
            map.insert("lifetime".to_string(), invalid_limit);
        }
        assert!(!profile::valid(&config));
    }
    let mut profile_state = profile::Profile::new();
    assert_eq!(profile_state.identity(&FixedDigest), Ok(String::new()));
    assert!(profile_state.configure(&enhanced));
    assert!(!profile_state.configure(&enhanced));
    assert_eq!(
        profile_state.identity(&FixedDigest),
        Ok("8c857b8867f3457b1ed2f16e3458e08f4a7afac6bec9f91638fdd35113a8033d".to_string())
    );
    let mut rules = profile_state.rules();
    if let Some(map) = rules
        .get_mut("weights")
        .and_then(OrderedValue::as_object_mut)
    {
        map.insert("healing".to_string(), OrderedValue::Int(1));
    }
    assert_eq!(
        profile_state.rules(),
        enhanced,
        "rules return a detached value"
    );
}

#[test]
fn unit_advancement_matches_sealed_offer_and_apply() {
    let unit = json(SYNTHETIC_UNIT);
    let rules = profile::defaults("enhanced");
    let offer = units::offer(&unit, &rules, 7);
    assert_eq!(
        to_json(&offer),
        json(
            r#"{"choices":["genesis:unit_upg/1","genesis:unit_upg/2"],"labels":{"genesis:unit_upg/1":"Attack +1","genesis:unit_upg/2":"Defence +2"},"unsupported":[]}"#
        )
    );
    let choices = offer.get("choices").unwrap();
    assert_eq!(units::auto_pick(choices, 7), "genesis:unit_upg/2");
    let applied = units::apply(&unit, "genesis:unit_upg/1").unwrap();
    assert_eq!(applied.get("level").and_then(OrderedValue::as_i64), Some(1));
    assert_eq!(
        applied.get("attack").and_then(OrderedValue::as_i64),
        Some(9)
    );
    assert_eq!(applied.get("life").and_then(OrderedValue::as_i64), Some(20));
    let mut latest = rules.clone();
    if let Some(map) = latest.as_object_mut() {
        map.insert(
            "weighting".to_string(),
            OrderedValue::String("latest".to_string()),
        );
    }
    let latest_offer = units::offer(&applied, &latest, 7);
    assert_eq!(
        to_json(&latest_offer),
        json(
            r#"{"choices":["genesis:unit_upg/1","genesis:unit_upg/3"],"labels":{"genesis:unit_upg/1":"Attack +1","genesis:unit_upg/3":"Counter +1"},"unsupported":[]}"#
        )
    );
    let latest_choice = latest_offer.get("choices").unwrap().as_array().unwrap()[0]
        .as_str()
        .unwrap()
        .to_string();
    let applied_latest = units::apply(&applied, &latest_choice).unwrap();
    assert_eq!(
        applied_latest.get("level").and_then(OrderedValue::as_i64),
        Some(2)
    );
    assert_eq!(
        to_json(&applied_latest.get("upgrades").unwrap().clone()),
        json(r#"["genesis:unit_upg/1","genesis:unit_upg/1"]"#)
    );

    let policy_unit = json(
        r#"{"level":0,"xp":99,"upgrades":[],"life":8,"max_life":13,"speed":1,"schedule":[[["a",7],["a",3],["b",2],["z",0]],[["c",5]]],"upgrade_defs":{"a":{"once":true,"opcode":1,"power":2,"need":0},"b":{"once":true,"opcode":7,"power":1,"need":1}}}"#,
    );
    let (weights, unsupported) = units::weights(&policy_unit, "cumulative").unwrap();
    assert!(unsupported.is_empty());
    assert_eq!(weights.len(), 1);
    assert_eq!(weights.get(&"a".to_string()), Some(&10));
    let (latest_weights, _) = units::weights(&policy_unit, "latest").unwrap();
    assert_eq!(latest_weights.get(&"a".to_string()), Some(&3));
    assert_eq!(
        units::offer(&policy_unit, &json("{}"), 5)
            .get("choices")
            .and_then(OrderedValue::as_array)
            .map(|items| items.len()),
        Some(1)
    );
    assert!(units::apply(&policy_unit, "b").is_none());
    let once_applied = units::apply(&policy_unit, "a").unwrap();
    assert!(units::apply(&once_applied, "a").is_none());
    assert_eq!(
        once_applied.get("life").and_then(OrderedValue::as_i64),
        Some(10)
    );
    assert_eq!(
        once_applied.get("max_life").and_then(OrderedValue::as_i64),
        Some(15)
    );
    let offer_after = units::offer(&once_applied, &json("{}"), 5);
    assert_eq!(
        to_json(offer_after.get("choices").unwrap()),
        json(r#"["b"]"#)
    );
    let b_applied = units::apply(&once_applied, "b").unwrap();
    assert_eq!(
        b_applied.get("speed").and_then(OrderedValue::as_i64),
        Some(2)
    );
    assert_eq!(
        b_applied.get("level").and_then(OrderedValue::as_i64),
        Some(2)
    );
    let empty_offer = units::offer(&b_applied, &json("{}"), 5);
    assert_eq!(
        empty_offer
            .get("unsupported")
            .and_then(OrderedValue::as_array)
            .map(|items| items.len()),
        Some(1)
    );
    assert!(
        empty_offer
            .get("choices")
            .and_then(OrderedValue::as_array)
            .is_some_and(|items| items.is_empty())
    );
}

#[test]
fn hero_advancement_matches_sealed_tables_and_offers() {
    type HeroRow = (i64, i64, &'static str, i64, i64, i64, i64, i64);
    let expected: &[HeroRow] = &[
        (0, 0, "genesis:hero_class/1", 39, 6, 4, 22, 0),
        (9, 9, "genesis:hero_class/1", 1749, 10, 8, 45, 2),
        (19, 19, "genesis:hero_class/5", 8149, 16, 12, 83, 4),
    ];
    for (start, level, class_id, xp, attack, counter, life, defence) in expected {
        let hero = heroes::create(*start);
        assert_eq!(
            hero.get("level").and_then(OrderedValue::as_i64),
            Some(*level)
        );
        assert_eq!(
            hero.get("class_id").and_then(OrderedValue::as_str),
            Some(*class_id)
        );
        assert_eq!(hero.get("xp").and_then(OrderedValue::as_i64), Some(*xp));
        assert_eq!(
            hero.get("attack").and_then(OrderedValue::as_i64),
            Some(*attack)
        );
        assert_eq!(
            hero.get("counter").and_then(OrderedValue::as_i64),
            Some(*counter)
        );
        assert_eq!(hero.get("life").and_then(OrderedValue::as_i64), Some(*life));
        assert_eq!(
            hero.get("max_life").and_then(OrderedValue::as_i64),
            Some(*life)
        );
        assert_eq!(
            hero.get("defence").and_then(OrderedValue::as_i64),
            Some(*defence)
        );
    }
    let mut milestone = heroes::create(9);
    if let Some(map) = milestone.as_object_mut() {
        map.insert(
            "xp".to_string(),
            OrderedValue::Int(thresholds::hero_base_xp(10)),
        );
    }
    let offer = heroes::offer(&milestone, &json("{}"), 0);
    assert_eq!(
        to_json(offer.get("choices").unwrap()),
        json(r#"["genesis:hero_class/5","genesis:hero_class/6"]"#)
    );
    assert_eq!(
        offer
            .get("labels")
            .unwrap()
            .get("genesis:hero_class/5")
            .and_then(OrderedValue::as_str),
        Some("Berserker: Fury +2 attack / +1 health, +5 life, +2 stamina, +2 morale")
    );
    let applied = heroes::apply(&milestone, "genesis:hero_class/5").unwrap();
    assert_eq!(
        applied.get("level").and_then(OrderedValue::as_i64),
        Some(10)
    );
    assert_eq!(
        applied.get("class_id").and_then(OrderedValue::as_str),
        Some("genesis:hero_class/5")
    );
    assert_eq!(
        applied.get("name").and_then(OrderedValue::as_str),
        Some("Berserker")
    );
    assert_eq!(
        applied.get("attack").and_then(OrderedValue::as_i64),
        Some(12)
    );
    assert_eq!(
        applied.get("counter").and_then(OrderedValue::as_i64),
        Some(8)
    );
    assert_eq!(applied.get("life").and_then(OrderedValue::as_i64), Some(50));
    let mut promotion = heroes::create(19);
    if let Some(map) = promotion.as_object_mut() {
        map.insert(
            "xp".to_string(),
            OrderedValue::Int(thresholds::hero_base_xp(20)),
        );
    }
    let promotion_offer = heroes::offer(&promotion, &json("{}"), 0);
    assert_eq!(
        to_json(promotion_offer.get("choices").unwrap()),
        json(r#"["genesis:skill/9","genesis:skill/10"]"#)
    );
    let promoted = heroes::apply(
        &promotion,
        promotion_offer
            .get("choices")
            .and_then(OrderedValue::as_array)
            .unwrap()[0]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        promoted.get("class_id").and_then(OrderedValue::as_str),
        Some("genesis:hero_class/21")
    );
    assert_eq!(
        promoted.get("name").and_then(OrderedValue::as_str),
        Some("Chieftain")
    );
    assert_eq!(
        promoted.get("attack").and_then(OrderedValue::as_i64),
        Some(18)
    );
    assert_eq!(
        promoted.get("counter").and_then(OrderedValue::as_i64),
        Some(12)
    );

    let mut first = heroes::create(0);
    assert!(heroes::apply(&first, heroes::WEAPON).is_none());
    if let Some(map) = first.as_object_mut() {
        map.insert("xp".to_string(), OrderedValue::Int(40));
    }
    let first = heroes::apply(&first, heroes::WEAPON).unwrap();
    assert_eq!(first.get("attack").and_then(OrderedValue::as_i64), Some(7));
    assert_eq!(first.get("counter").and_then(OrderedValue::as_i64), Some(5));
    assert_eq!(
        first.get("max_life").and_then(OrderedValue::as_i64),
        Some(25)
    );
    assert_eq!(first.get("morale").and_then(OrderedValue::as_i64), Some(11));
    assert!(heroes::apply(&first, heroes::WEAPON).is_none());
    assert!(
        heroes::create(1)
            .as_object()
            .is_some_and(|map| map.is_empty())
    );
}

#[test]
fn experience_and_medals_match_sealed_values() {
    let rules = profile::defaults("enhanced");
    let identity = profile::identity(Some(&rules), &FixedDigest).unwrap();
    let activity = json(SYNTHETIC_ACTIVITY);
    let enemy = json(ENEMY);
    let loss = experience::distribute(
        &rules,
        &identity,
        false,
        &OrderedValue::Array(vec![enemy.clone()]),
        &OrderedValue::Object(OrderedMap::from_iter([(
            "guard".to_string(),
            activity.clone(),
        )])),
    );
    assert_eq!(
        to_json(&loss),
        json(r#"{"ok":true,"awards":{},"reason":"not the winning army"}"#)
    );
    let payout = experience::distribute(
        &rules,
        &identity,
        true,
        &OrderedValue::Array(vec![enemy.clone()]),
        &OrderedValue::Object(OrderedMap::from_iter([(
            "guard".to_string(),
            activity.clone(),
        )])),
    );
    assert_eq!(
        to_json(&payout),
        json(
            r#"{"ok":true,"awards":{"guard":{"xp":20,"deferred":false}},"config":"8c857b8867f3457b1ed2f16e3458e08f4a7afac6bec9f91638fdd35113a8033d","pool_thousandths":20000,"denominator":2340000000,"lost":0,"unallocated":0,"activity":{"guard":78}}"#
        )
    );
    let mut hero_activity = activity.clone();
    if let Some(map) = hero_activity.as_object_mut() {
        map.insert("id".to_string(), OrderedValue::String("hero".to_string()));
        map.insert("hero".to_string(), OrderedValue::Bool(true));
        map.insert("army_bonus".to_string(), OrderedValue::Int(10));
        map.insert("personal_bonus".to_string(), OrderedValue::Int(5));
    }
    let with_hero = experience::distribute(
        &rules,
        &identity,
        true,
        &OrderedValue::Array(vec![enemy]),
        &OrderedValue::Object(OrderedMap::from_iter([
            ("guard".to_string(), activity.clone()),
            ("hero".to_string(), hero_activity),
        ])),
    );
    assert_eq!(
        to_json(&with_hero),
        json(
            r#"{"ok":true,"awards":{"guard":{"xp":7,"deferred":false},"hero":{"xp":14,"deferred":false}},"config":"8c857b8867f3457b1ed2f16e3458e08f4a7afac6bec9f91638fdd35113a8033d","pool_thousandths":22000,"denominator":9360000000,"lost":0,"unallocated":12448800000,"activity":{"guard":78,"hero":78}}"#
        )
    );

    let mut medal_unit = json(SYNTHETIC_UNIT);
    if let Some(map) = medal_unit.as_object_mut() {
        map.insert("life".to_string(), OrderedValue::Int(12));
    }
    let seed_value = i64::from(ego_core::progression::rng::godot_hash(&json(
        r#"["cx043",7]"#,
    )));
    let outcome = medals::battle_awards(&rules, "case-battle", &activity, &medal_unit, seed_value);
    assert_eq!(
        to_json(&outcome.result),
        json(
            r#"{"ok":true,"candidates":[12],"draws":[{"nominee":12,"roll":21,"bound":23}],"awards":[12],"unsupported":["/7 /3 /15: special shot effects unsupported","/9: healer ability and gem upkeep unsupported","/6: tavern only","/14: spellbook attribution and gem upkeep unsupported","/10: missing army counts or no ordinary survivors"]}"#
        )
    );
    let updated = outcome.unit.unwrap();
    assert_eq!(
        updated.get("defence").and_then(OrderedValue::as_i64),
        Some(4)
    );
    assert_eq!(
        updated.get("gold_upkeep").and_then(OrderedValue::as_i64),
        Some(6)
    );
    assert_eq!(updated.get("life").and_then(OrderedValue::as_i64), Some(12));
    assert_eq!(
        updated.get("max_life").and_then(OrderedValue::as_i64),
        Some(20)
    );
    assert_eq!(
        updated
            .get("medals")
            .and_then(OrderedValue::as_array)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn decision_registry_matches_probe_sequence() {
    let mut registry = Registry::new("config-cx043", "source-cx043", "enhanced");
    let first = json(
        r#"{"id":"first","owner":"player","entity":"guard","kind":"unit","battle":"battle-1","turn":1,"dependencies":[],"revision":"rev-1","choices":["a","b"],"notification":false,"deadline":"next_turn","restrictions":["deploy","transfer","dismiss"]}"#,
    );
    let second = json(
        r#"{"id":"second","owner":"player","entity":"hero","kind":"hero","battle":"battle-1","turn":1,"dependencies":["first"],"revision":"rev-2","choices":null,"notification":false,"deadline":"next_turn","restrictions":["deploy"]}"#,
    );
    let note = json(
        r#"{"id":"note","owner":"player","entity":"guard","kind":"medal","battle":"battle-1","turn":1,"dependencies":[],"revision":"rev-3","choices":[],"notification":true,"deadline":"none","restrictions":[]}"#,
    );
    let submit = registry.submit(&OrderedValue::Array(vec![first.clone(), second, note]));
    assert_eq!(to_json(&submit), json(r#"{"ok":true}"#));
    let pending = registry.pending("", "");
    assert_eq!(pending.as_array().unwrap().len(), 3);
    assert_eq!(
        registry.pending("", "").as_array().unwrap()[0]
            .get("blocked")
            .and_then(OrderedValue::as_str),
        Some("")
    );
    assert_eq!(
        registry.pending("", "").as_array().unwrap()[1]
            .get("blocked")
            .and_then(OrderedValue::as_str),
        Some("Waiting for dependency: first")
    );
    assert_eq!(
        to_json(&registry.blockers("next_turn", "", false)),
        json(r#"["first","second"]"#)
    );
    assert_eq!(
        to_json(&registry.blockers("deploy", "hero", false)),
        json(r#"["second"]"#)
    );
    assert_eq!(
        to_json(&registry.blockers("other", "guard", true)),
        json(r#"["first"]"#)
    );
    assert_eq!(
        to_json(&registry.resolve("first", "player", "rev-1", "b")),
        json(r#"{"ok":true,"notification":false}"#)
    );
    assert_eq!(
        to_json(&registry.offer(
            "second",
            "player",
            "rev-2",
            &json(r#"["c","d"]"#),
            &OrderedValue::String("rev-2b".to_string())
        )),
        json(r#"{"ok":true}"#)
    );
    assert_eq!(
        to_json(&registry.resolve("note", "player", "rev-3", "")),
        json(r#"{"ok":true,"notification":true}"#)
    );
    assert_eq!(
        to_json(&registry.resolve("second", "player", "rev-2b", "c")),
        json(r#"{"ok":true,"notification":false}"#)
    );
    assert_eq!(
        to_json(&registry.resolve("second", "player", "rev-2b", "c")),
        json(r#"{"ok":false,"error":"Already resolved"}"#)
    );
    assert_eq!(
        to_json(&registry.resolve("missing", "player", "rev-1", "a")),
        json(r#"{"ok":false,"error":"Unknown decision"}"#)
    );
    assert_eq!(
        to_json(&registry.submit(&OrderedValue::Array(vec![first.clone()]))),
        json(r#"{"ok":false,"error":"Malformed or duplicate row"}"#)
    );
    let snapshot = registry.snapshot();
    let roundtrip: OrderedValue = json(&canonical_json(&snapshot));
    let mut restored = Registry::new("config-cx043", "source-cx043", "enhanced");
    assert_eq!(
        to_json(&restored.restore(&roundtrip)),
        json(r#"{"ok":true}"#)
    );
    assert_eq!(restored.pending("", ""), registry.pending("", ""));
    assert_eq!(
        to_json(&Registry::new("other", "source-cx043", "enhanced").restore(&roundtrip)),
        json(r#"{"ok":false,"error":"Incompatible checkpoint: config"}"#)
    );
    assert_eq!(
        to_json(&Registry::new("config-cx043", "source-cx043", "strict").restore(&roundtrip)),
        json(r#"{"ok":false,"error":"Incompatible checkpoint: policy"}"#)
    );
    let mut strict = Registry::new("config-cx043", "source-cx043", "strict");
    assert_eq!(
        to_json(&strict.submit(&OrderedValue::Array(vec![
            json(r#"{"id":"first","owner":"player","entity":"guard","kind":"unit","battle":"battle-1","turn":1,"dependencies":[],"revision":"rev-1","choices":["a","b"],"notification":false,"deadline":"next_turn","restrictions":["deploy","transfer","dismiss"]}"#),
            json(r#"{"id":"visit","owner":"player","entity":"port","kind":"province","battle":"battle-1","turn":1,"dependencies":[],"revision":"rev-1","choices":["a","b"],"notification":false,"deadline":"next_turn","restrictions":["edit"]}"#)
        ]))),
        json(r#"{"ok":true}"#)
    );
    assert_eq!(
        to_json(&strict.resolve("visit", "player", "rev-1", "a")),
        json(r#"{"ok":false,"error":"Strict order: first"}"#)
    );
    assert_eq!(
        to_json(&strict.resolve("first", "player", "rev-1", "a")),
        json(r#"{"ok":true,"notification":false}"#)
    );
}

#[test]
fn queue_flow_matches_sealed_progression_case() {
    let rules = profile::defaults("enhanced");
    let identity = profile::identity(Some(&rules), &FixedDigest).unwrap();
    let unit = json(SYNTHETIC_UNIT);
    let party = OrderedValue::Object(OrderedMap::from_iter([("guard".to_string(), unit.clone())]));
    let activity = json(SYNTHETIC_ACTIVITY);
    let enemy = json(ENEMY);
    let payout = experience::distribute(
        &rules,
        &identity,
        true,
        &OrderedValue::Array(vec![enemy]),
        &OrderedValue::Object(OrderedMap::from_iter([(
            "guard".to_string(),
            activity.clone(),
        )])),
    );
    let outcome = OrderedValue::object([
        ("battle", OrderedValue::String("battle-1".to_string())),
        ("winner", OrderedValue::Int(0)),
        (
            "participants",
            OrderedValue::Object(OrderedMap::from_iter([("guard".to_string(), activity)])),
        ),
        ("xp", payout.clone()),
    ]);
    let mut queue = Queue::new(&rules, &identity, "source-cx043", 7, &party);
    assert_eq!(
        to_json(&queue.finalize(&outcome, &FixedDigest)),
        json(r#"{"ok":true}"#)
    );
    assert_eq!(
        to_json(&queue.finalize(&outcome, &FixedDigest)),
        json(r#"{"ok":false,"error":"Already collected or awaiting decisions"}"#)
    );
    let pending = queue.pending();
    let rows = pending.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(
        row.get("id").and_then(OrderedValue::as_str),
        Some("battle-1/guard/unit/1")
    );
    assert_eq!(
        row.get("message").and_then(OrderedValue::as_str),
        Some("Guard • Level 1")
    );
    assert_eq!(
        to_json(row.get("choices").unwrap()),
        json(r#"["genesis:unit_upg/2","genesis:unit_upg/1"]"#)
    );
    assert_eq!(
        row.get("labels")
            .unwrap()
            .get("genesis:unit_upg/2")
            .and_then(OrderedValue::as_str),
        Some("Defence +2")
    );
    let expected_revision = FixedDigest
        .sha256_hex(&format!(
            "source-cx043{}battle-1/guard/unit/1{}7",
            identity, ""
        ))
        .unwrap();
    assert_eq!(
        row.get("revision").and_then(OrderedValue::as_str),
        Some(expected_revision.as_str())
    );
    let id = row
        .get("id")
        .and_then(OrderedValue::as_str)
        .unwrap()
        .to_string();
    let revision = row
        .get("revision")
        .and_then(OrderedValue::as_str)
        .unwrap()
        .to_string();
    let resolution = queue.choose(&id, "player", &revision, "genesis:unit_upg/2", &FixedDigest);
    assert_eq!(to_json(&resolution), json(r#"{"ok":true}"#));
    assert!(queue.pending().as_array().unwrap().is_empty());
    let final_unit = queue.roster().get(&"guard".to_string()).unwrap();
    assert_eq!(
        final_unit.get("level").and_then(OrderedValue::as_i64),
        Some(1)
    );
    assert_eq!(
        final_unit.get("defence").and_then(OrderedValue::as_i64),
        Some(4)
    );
    assert_eq!(
        final_unit.get("life").and_then(OrderedValue::as_i64),
        Some(12)
    );
    assert_eq!(
        final_unit.get("xp").and_then(OrderedValue::as_i64),
        Some(20)
    );
    assert_eq!(
        to_json(queue.snapshot().get("events").unwrap()),
        json(r#"["battle-1 • Victory","Guard +20 XP","Guard • Level 1: Defence +2"]"#)
    );
    let fork = queue.clone();
    assert_eq!(fork.snapshot(), queue.snapshot());
}

#[test]
fn documented_encounter_preview_and_collection() {
    let rules = profile::defaults("enhanced");
    let definitions = json(
        r#"{"a":{"def":"genesis:unit/1","projection":"genesis:unit/1","side":0,"level":0,"base_xp":10,"hero":false,"summoned":false},"b":{"def":"genesis:unit/4","projection":"genesis:unit/4","side":1,"level":0,"base_xp":20,"hero":false,"summoned":false}}"#,
    );
    let content = json(r#"{"pack":"genesis","identity":"x"}"#);
    let mut encounter = DocumentedEncounter::default();
    assert!(encounter.configure(&definitions, &rules, "case", "genesis", &content));
    let observation = json(
        r#"{"participants":{"a":{"id":"a","side":0,"alive":true,"summoned":false,"hero":false,"level":0,"rounds":0,"melee_kills":1,"ranged_kills":0,"melee_damage":4,"ranged_damage":0,"damage_received":2,"casting_stamina":0,"healing":0,"stamina_spent":1,"counter_kills":1,"counter_damage":1,"received_spell":0,"received_melee":2,"received_ranged":0,"end_morale":10,"map_bonus":0,"start_round":1,"end_round":2,"life":9},"b":{"id":"b","side":1,"alive":false,"summoned":false,"hero":false,"level":0,"rounds":0,"melee_kills":0,"ranged_kills":0,"melee_damage":0,"ranged_damage":0,"damage_received":2,"casting_stamina":0,"healing":0,"stamina_spent":0,"counter_kills":0,"counter_damage":0,"received_spell":0,"received_melee":0,"received_ranged":0,"end_morale":0,"map_bonus":0,"start_round":1,"end_round":2,"life":0}},"units":{"a":{"content_id":"genesis:unit/1","discarded":false,"battle_owned":false,"original_definition_empty":true,"life":9},"b":{"content_id":"genesis:unit/4","discarded":false,"battle_owned":false,"original_definition_empty":true,"life":0}}}"#,
    );
    let preview = encounter.preview(&observation, 0, &FixedDigest);
    assert_eq!(
        to_json(preview.get("xp").unwrap()),
        json(
            r#"{"ok":true,"awards":{"a":{"xp":20,"deferred":false}},"config":"8c857b8867f3457b1ed2f16e3458e08f4a7afac6bec9f91638fdd35113a8033d","pool_thousandths":20000,"denominator":1080000000,"lost":0,"unallocated":0,"activity":{"a":54}}"#
        )
    );
    let participant = preview.get("participants").unwrap().get("a").unwrap();
    assert_eq!(
        participant.get("life").and_then(OrderedValue::as_i64),
        Some(9)
    );
    assert_eq!(
        participant.get("rounds").and_then(OrderedValue::as_i64),
        Some(2)
    );
    assert_eq!(
        participant.get("projection").and_then(OrderedValue::as_str),
        Some("genesis:unit/1")
    );
    assert_eq!(
        participant.get("base_xp").and_then(OrderedValue::as_i64),
        Some(10)
    );
    let mut bad = observation.clone();
    if let Some(units) = bad.get_mut("units").and_then(OrderedValue::as_object_mut)
        && let Some(unit) = units
            .get_mut(&"a".to_string())
            .and_then(OrderedValue::as_object_mut)
    {
        unit.insert("discarded".to_string(), OrderedValue::Bool(true));
    }
    assert_eq!(
        to_json(&encounter.preview(&bad, 0, &FixedDigest)),
        json(r#"{"ok":false,"error":"changed participant"}"#)
    );
    let mut changed_identity = observation.clone();
    if let Some(units) = changed_identity
        .get_mut("units")
        .and_then(OrderedValue::as_object_mut)
        && let Some(unit) = units
            .get_mut(&"a".to_string())
            .and_then(OrderedValue::as_object_mut)
    {
        unit.insert(
            "content_id".to_string(),
            OrderedValue::String("genesis:unit/2".to_string()),
        );
    }
    assert_eq!(
        to_json(&encounter.preview(&changed_identity, 0, &FixedDigest)),
        json(r#"{"ok":false,"error":"changed participant"}"#)
    );
    let collected = encounter.collect(&observation, 0, &FixedDigest);
    assert!(collected.get("ok").and_then(OrderedValue::as_bool) == Some(true));
    assert_eq!(
        to_json(&encounter.collect(&observation, 0, &FixedDigest)),
        json(r#"{"ok":false,"error":"closed, altered or unfinished battle"}"#)
    );
}

#[test]
fn expedition_lifecycle_and_restore_envelope() {
    let rules = profile::defaults("enhanced");
    let unit = json(SYNTHETIC_UNIT);
    let mut expedition = Expedition::start("genesis", &rules, 11, &unit, &FixedDigest).unwrap();
    assert_eq!(expedition.phase(), "ready");
    assert!(
        expedition
            .checkpoint(&FixedDigest)
            .as_object()
            .is_some_and(|map| !map.is_empty())
    );
    let plan = expedition.prepare_fight().unwrap();
    assert_eq!(plan.battle_id, "genesis-1");
    assert_eq!(plan.seed, 11);
    assert_eq!(plan.deployed.len(), 2);
    assert_eq!(
        plan.opponent.get("id").and_then(OrderedValue::as_str),
        Some("raider")
    );
    assert_eq!(
        plan.opponent.get("life").and_then(OrderedValue::as_i64),
        Some(6)
    );
    assert!(expedition.record_fight());
    assert_eq!(expedition.phase(), "battle");
    assert!(
        expedition
            .checkpoint(&FixedDigest)
            .as_object()
            .is_some_and(|map| map.is_empty())
    );
    let observation = json(
        r#"{"participants":{"guard":{"id":"guard","side":0,"alive":true,"summoned":false,"hero":false,"level":0,"rounds":0,"melee_kills":1,"ranged_kills":0,"melee_damage":4,"ranged_damage":0,"damage_received":2,"casting_stamina":0,"healing":0,"stamina_spent":1,"counter_kills":0,"counter_damage":0,"received_spell":0,"received_melee":2,"received_ranged":0,"end_morale":10,"map_bonus":0,"start_round":1,"end_round":2,"life":9},"raider":{"id":"raider","side":1,"alive":false,"summoned":false,"hero":false,"level":0,"rounds":0,"melee_kills":0,"ranged_kills":0,"melee_damage":0,"ranged_damage":0,"damage_received":2,"casting_stamina":0,"healing":0,"stamina_spent":0,"counter_kills":0,"counter_damage":0,"received_spell":0,"received_melee":0,"received_ranged":0,"end_morale":0,"map_bonus":0,"start_round":1,"end_round":2,"life":0}}}"#,
    );
    let payout = experience::distribute(
        &rules,
        expedition.identity(),
        true,
        &OrderedValue::Array(vec![json(r#"{"hero":false,"level":0,"base_xp":10}"#)]),
        &OrderedValue::Object(OrderedMap::from_iter([(
            "guard".to_string(),
            observation
                .get("participants")
                .unwrap()
                .get("guard")
                .unwrap()
                .clone(),
        )])),
    );
    let outcome = OrderedValue::object([
        ("battle", OrderedValue::String("genesis-1".to_string())),
        ("winner", OrderedValue::Int(0)),
        (
            "participants",
            observation.get("participants").unwrap().clone(),
        ),
        ("xp", payout),
    ]);
    assert_eq!(
        to_json(&expedition.stage_finalize(&outcome, &FixedDigest)),
        json(r#"{"ok":true}"#)
    );
    assert_eq!(expedition.phase(), "battle");
    assert!(expedition.commit_staged());
    assert_eq!(expedition.phase(), "pending");
    let pending = expedition.pending();
    assert_eq!(pending.as_array().unwrap().len(), 1);
    let row = &pending.as_array().unwrap()[0];
    let id = row
        .get("id")
        .and_then(OrderedValue::as_str)
        .unwrap()
        .to_string();
    let revision = row
        .get("revision")
        .and_then(OrderedValue::as_str)
        .unwrap()
        .to_string();
    let choice = row.get("choices").unwrap().as_array().unwrap()[0]
        .as_str()
        .unwrap()
        .to_string();
    let resolved = expedition.resolve(&id, "player", &revision, &choice, &FixedDigest);
    assert_eq!(to_json(&resolved), json(r#"{"ok":true}"#));
    let checkpoint = expedition.checkpoint(&FixedDigest);
    assert_eq!(
        checkpoint.get("schema").and_then(OrderedValue::as_str),
        Some(EXPEDITION_SCHEMA)
    );
    assert_eq!(
        checkpoint.get("route").and_then(OrderedValue::as_str),
        Some("genesis")
    );
    assert_eq!(
        checkpoint.get("seed").and_then(OrderedValue::as_i64),
        Some(11)
    );
    let expected_identity = profile::identity(Some(&rules), &FixedDigest).unwrap();
    assert_eq!(
        checkpoint.get("config").and_then(OrderedValue::as_str),
        Some(expected_identity.as_str())
    );
    assert_eq!(
        outcome
            .get("xp")
            .and_then(|xp| xp.get("config"))
            .and_then(OrderedValue::as_str),
        checkpoint.get("config").and_then(OrderedValue::as_str),
        "payout config and checkpoint provenance share the expedition identity"
    );
    let envelope_value = json(&canonical_json(&checkpoint));
    let envelope = validate_restore_envelope(&envelope_value).unwrap();
    assert_eq!(envelope.route, "genesis");
    assert_eq!(envelope.seed, 11);
    assert_eq!(envelope.commands.len(), 2);
    assert!(matches!(
        classify_event(&envelope.commands[0]),
        ReplayEvent::Fight
    ));
    assert!(matches!(
        classify_event(&envelope.commands[1]),
        ReplayEvent::Resolve { .. }
    ));
    assert!(matches!(
        classify_event(&json(r#"["unknown"]"#)),
        ReplayEvent::Invalid
    ));
    assert!(validate_restore_envelope(&json(r#"{"schema":"wrong"}"#)).is_err());
    assert!(expedition.provenance_matches(checkpoint.get("config"), checkpoint.get("source")));
    assert!(!expedition.provenance_matches(None, checkpoint.get("source")));
    let mut too_many = checkpoint.clone();
    if let Some(map) = too_many.as_object_mut() {
        map.insert(
            "commands".to_string(),
            OrderedValue::Array(vec![OrderedValue::Null; 4097]),
        );
    }
    assert!(validate_restore_envelope(&too_many).is_err());
    let _ = heroes::WEAPON;
}

fn lifecycle_outcome() -> OrderedValue {
    let rules = profile::defaults("enhanced");
    let identity = profile::identity(Some(&rules), &FixedDigest).unwrap();
    let observation = json(
        r#"{"participants":{"guard":{"id":"guard","side":0,"alive":true,"summoned":false,"hero":false,"level":0,"rounds":0,"melee_kills":1,"ranged_kills":0,"melee_damage":4,"ranged_damage":0,"damage_received":2,"casting_stamina":0,"healing":0,"stamina_spent":1,"counter_kills":0,"counter_damage":0,"received_spell":0,"received_melee":2,"received_ranged":0,"end_morale":10,"map_bonus":0,"start_round":1,"end_round":2,"life":9},"raider":{"id":"raider","side":1,"alive":false,"summoned":false,"hero":false,"level":0,"rounds":0,"melee_kills":0,"ranged_kills":0,"melee_damage":0,"ranged_damage":0,"damage_received":2,"casting_stamina":0,"healing":0,"stamina_spent":0,"counter_kills":0,"counter_damage":0,"received_spell":0,"received_melee":0,"received_ranged":0,"end_morale":0,"map_bonus":0,"start_round":1,"end_round":2,"life":0}}}"#,
    );
    let payout = experience::distribute(
        &rules,
        &identity,
        true,
        &OrderedValue::Array(vec![json(r#"{"hero":false,"level":0,"base_xp":10}"#)]),
        &OrderedValue::Object(OrderedMap::from_iter([(
            "guard".to_string(),
            observation
                .get("participants")
                .unwrap()
                .get("guard")
                .unwrap()
                .clone(),
        )])),
    );
    OrderedValue::object([
        ("battle", OrderedValue::String("genesis-1".to_string())),
        ("winner", OrderedValue::Int(0)),
        (
            "participants",
            observation.get("participants").unwrap().clone(),
        ),
        ("xp", payout),
    ])
}

#[test]
fn expedition_native_lifecycle_requires_active_matching_battle_and_single_stage() {
    let rules = profile::defaults("enhanced");
    let unit = json(SYNTHETIC_UNIT);
    let mut expedition = Expedition::start("genesis", &rules, 11, &unit, &FixedDigest).unwrap();
    let outcome = lifecycle_outcome();
    let idle = expedition.stage_finalize(&outcome, &FixedDigest);
    assert_eq!(
        to_json(&idle).get("ok").and_then(OrderedValue::as_bool),
        Some(false)
    );
    assert_eq!(expedition.phase(), "ready");
    assert!(expedition.journal().as_array().unwrap().is_empty());
    let null_command = OrderedValue::Null;
    assert!(!expedition.validate_issue(&null_command));
    assert!(!expedition.record_issue(&null_command));

    let plan = expedition.prepare_fight().unwrap();
    assert_eq!(plan.battle_id, "genesis-1");
    assert!(expedition.record_fight());
    assert!(!expedition.record_fight());
    assert_eq!(expedition.phase(), "battle");
    assert_eq!(expedition.journal().as_array().unwrap().len(), 1);
    assert!(!expedition.record_issue(&OrderedValue::Null));

    let mut wrong = outcome.clone();
    if let Some(map) = wrong.as_object_mut() {
        map.insert(
            "battle".to_string(),
            OrderedValue::String("genesis-2".to_string()),
        );
    }
    let mismatched = expedition.stage_finalize(&wrong, &FixedDigest);
    assert_eq!(
        to_json(&mismatched)
            .get("ok")
            .and_then(OrderedValue::as_bool),
        Some(false)
    );
    assert_eq!(expedition.phase(), "battle");
    assert!(!expedition.commit_staged());

    let staged = expedition.stage_finalize(&outcome, &FixedDigest);
    assert_eq!(to_json(&staged), json(r#"{"ok":true}"#));
    assert_eq!(expedition.phase(), "battle");
    assert_eq!(expedition.journal().as_array().unwrap().len(), 1);
    let command = json(r#"{"op":"end_phase"}"#);
    assert!(!expedition.validate_issue(&command));
    assert!(!expedition.record_issue(&command));
    assert_eq!(expedition.journal().as_array().unwrap().len(), 1);
    expedition.discard_staged();
    assert_eq!(expedition.phase(), "battle");
    assert!(expedition.validate_issue(&command));
    let retried = expedition.stage_finalize(&outcome, &FixedDigest);
    assert_eq!(to_json(&retried), json(r#"{"ok":true}"#));
    assert!(!expedition.validate_issue(&command));
    assert!(!expedition.record_issue(&command));
    assert!(expedition.commit_staged());
    assert!(!expedition.commit_staged());
    assert_eq!(expedition.phase(), "pending");
    assert_eq!(expedition.journal().as_array().unwrap().len(), 1);
    assert!(!expedition.record_fight());
}

const SYNTHETIC_NH_UNIT: &str = r#"{"id":"guard","def":"nh-26.0620.f01:unit/1","name":"Vanguard","hero":false,"ordinary":true,"xp":0,"level":0,"medals":[],"medal_history":{},"upgrades":[],"schedule":[[["nh-26.0620.f01:unit_upg/1",1000000000],["nh-26.0620.f01:unit_upg/2",300000000],["nh-26.0620.f01:unit_upg/3",200000000]]],"upgrade_defs":{"nh-26.0620.f01:unit_upg/1":{"opcode":2,"power":1,"once":false,"need":0},"nh-26.0620.f01:unit_upg/2":{"opcode":4,"power":2,"once":true,"need":0},"nh-26.0620.f01:unit_upg/3":{"opcode":3,"power":1,"once":false,"need":0}},"life":20,"max_life":20,"stamina":10,"stamina_base":10,"max_stamina":10,"morale":10,"morale_base":10,"attack":8,"counter":4,"counter_attack":4,"defence":2,"ranged_defence":1,"resist":1,"ranged_attack":0,"shooting_range":0,"ammo":0,"ammo_base":0,"speed":2,"gold_upkeep":2,"base_xp":10,"exp_mod":100,"army_bonus":0,"personal_bonus":0}"#;

#[test]
fn expedition_nh_stage_derives_ordinary_payout_from_native_route() {
    let rules = profile::defaults("enhanced");
    let unit = json(SYNTHETIC_NH_UNIT);
    let mut expedition = Expedition::start("nh", &rules, 11, &unit, &FixedDigest).unwrap();
    assert_eq!(expedition.prepare_fight().unwrap().battle_id, "nh-1");
    assert!(expedition.record_fight());
    let participants = json(
        r#"{"guard":{"id":"guard","def":"nh-26.0620.f01:unit/1","side":0,"alive":true,"summoned":false,"hero":false,"level":0,"base_xp":0,"rounds":2,"melee_kills":1,"ranged_kills":0,"melee_damage":4,"ranged_damage":0,"damage_received":2,"casting_stamina":0,"healing":0,"stamina_spent":1,"counter_kills":0,"counter_damage":0,"life":9},"raider":{"id":"raider","def":"nh-26.0620.f01:unit/1","side":1,"alive":false,"summoned":false,"hero":false,"level":0,"base_xp":10,"rounds":2,"melee_kills":0,"ranged_kills":0,"melee_damage":0,"ranged_damage":0,"damage_received":2,"casting_stamina":0,"healing":0,"stamina_spent":0,"counter_kills":0,"counter_damage":0,"life":0}}"#,
    );
    // Native-profile encounter previews carry no awards; staging derives the
    // ordinary NH payout from the authoritative route, rules and identity.
    let outcome = OrderedValue::object([
        ("battle", OrderedValue::String("nh-1".to_string())),
        ("winner", OrderedValue::Int(0)),
        ("participants", participants.clone()),
        ("xp", json(r#"{"ok":true,"awards":{}}"#)),
    ]);
    let expected = expedition.nh_ordinary(&outcome);
    assert_eq!(
        expected.get("ok").and_then(OrderedValue::as_bool),
        Some(true)
    );
    let expected_guard = expected
        .get("awards")
        .and_then(|awards| awards.get("guard"))
        .and_then(|award| award.get("xp"))
        .and_then(OrderedValue::as_i64)
        .unwrap();
    assert!(expected_guard > 0);
    let staged = expedition.stage_finalize(&outcome, &FixedDigest);
    assert_eq!(to_json(&staged), json(r#"{"ok":true}"#));
    assert!(expedition.commit_staged());
    let guard = expedition
        .queue()
        .roster()
        .get(&"guard".to_string())
        .unwrap();
    assert_eq!(
        guard.get("xp").and_then(OrderedValue::as_i64),
        Some(expected_guard)
    );
    // A supplied payout never overrides the native route selection.
    let mut second = Expedition::start("nh", &rules, 11, &unit, &FixedDigest).unwrap();
    assert!(second.record_fight());
    let tampered = OrderedValue::object([
        ("battle", OrderedValue::String("nh-1".to_string())),
        ("winner", OrderedValue::Int(0)),
        ("participants", participants),
        (
            "xp",
            json(r#"{"ok":true,"awards":{"guard":{"xp":1,"deferred":false}}}"#),
        ),
    ]);
    assert_eq!(
        to_json(&second.stage_finalize(&tampered, &FixedDigest)),
        json(r#"{"ok":true}"#)
    );
    assert!(second.commit_staged());
    let second_guard = second.queue().roster().get(&"guard".to_string()).unwrap();
    assert_eq!(
        second_guard.get("xp").and_then(OrderedValue::as_i64),
        Some(expected_guard)
    );
}

#[test]
fn queue_finalize_and_choose_roll_back_failed_transactions() {
    let rules = profile::defaults("enhanced");
    let identity = profile::identity(Some(&rules), &FixedDigest).unwrap();
    let unit = json(SYNTHETIC_UNIT);
    let party = OrderedValue::Object(OrderedMap::from_iter([("guard".to_string(), unit.clone())]));
    // Late medal validation failure after turn/life/XP/events have been computed.
    let bad_row =
        json(r#"{"id":"guard","alive":true,"life":1,"counter_damage":0,"counter_kills":0}"#);
    let bad_outcome = OrderedValue::object([
        ("battle", OrderedValue::String("battle-bad".to_string())),
        ("winner", OrderedValue::Int(0)),
        (
            "participants",
            OrderedValue::Object(OrderedMap::from_iter([("guard".to_string(), bad_row)])),
        ),
        (
            "xp",
            json(r#"{"ok":true,"awards":{"guard":{"xp":1,"deferred":false}}}"#),
        ),
    ]);
    let mut queue = Queue::new(&rules, &identity, "source-cx043", 7, &party);
    let before = queue.snapshot();
    let failed = queue.finalize(&bad_outcome, &FixedDigest);
    assert_eq!(
        to_json(&failed).get("ok").and_then(OrderedValue::as_bool),
        Some(false)
    );
    assert_eq!(
        queue.snapshot(),
        before,
        "failed finalize publishes nothing"
    );
    let repeated = queue.finalize(&bad_outcome, &FixedDigest);
    assert_eq!(
        to_json(&repeated).get("ok").and_then(OrderedValue::as_bool),
        Some(false)
    );
    assert_eq!(queue.snapshot(), before, "retry still atomic");
    let missing_winner = mutate_outcome(&bad_outcome, |map| {
        map.remove(&"winner".to_string());
    });
    let missing = queue.finalize(&missing_winner, &FixedDigest);
    assert_eq!(
        to_json(&missing),
        json(r#"{"ok":false,"error":"Invalid outcome envelope"}"#)
    );
    assert_eq!(queue.snapshot(), before);

    // Corrected outcome commits once.
    let activity = json(SYNTHETIC_ACTIVITY);
    let enemy = json(ENEMY);
    let payout = experience::distribute(
        &rules,
        &identity,
        true,
        &OrderedValue::Array(vec![enemy]),
        &OrderedValue::Object(OrderedMap::from_iter([(
            "guard".to_string(),
            activity.clone(),
        )])),
    );
    let good_outcome = OrderedValue::object([
        ("battle", OrderedValue::String("battle-1".to_string())),
        ("winner", OrderedValue::Int(0)),
        (
            "participants",
            OrderedValue::Object(OrderedMap::from_iter([("guard".to_string(), activity)])),
        ),
        ("xp", payout),
    ]);
    let missing_deferred = mutate_outcome(&good_outcome, |map| {
        if let Some(awards) = map
            .get_mut(&"xp".to_string())
            .and_then(OrderedValue::as_object_mut)
            .and_then(|xp| xp.get_mut(&"awards".to_string()))
            .and_then(OrderedValue::as_object_mut)
            && let Some(guard) = awards
                .get_mut(&"guard".to_string())
                .and_then(OrderedValue::as_object_mut)
        {
            guard.remove(&"deferred".to_string());
        }
    });
    assert_eq!(
        to_json(&queue.finalize(&missing_deferred, &FixedDigest)),
        json(r#"{"ok":false,"error":"Invalid outcome envelope"}"#)
    );
    assert_eq!(
        queue.snapshot(),
        before,
        "incomplete award publishes nothing"
    );
    assert_eq!(
        to_json(&queue.finalize(&good_outcome, &FixedDigest)),
        json(r#"{"ok":true}"#)
    );

    // Decision application failure rolls back resolution and pending details.
    let broken_unit = mutate_unit_missing_attack(&unit);
    let broken_party =
        OrderedValue::Object(OrderedMap::from_iter([("guard".to_string(), broken_unit)]));
    let mut broken_queue = Queue::new(&rules, &identity, "source-cx043", 7, &broken_party);
    let broken_outcome = OrderedValue::object([
        ("battle", OrderedValue::String("battle-1".to_string())),
        ("winner", OrderedValue::Int(0)),
        (
            "participants",
            OrderedValue::Object(OrderedMap::from_iter([(
                "guard".to_string(),
                json(SYNTHETIC_ACTIVITY),
            )])),
        ),
        (
            "xp",
            json(r#"{"ok":true,"awards":{"guard":{"xp":20,"deferred":false}}}"#),
        ),
    ]);
    let fin = broken_queue.finalize(&broken_outcome, &FixedDigest);
    assert_eq!(to_json(&fin), json(r#"{"ok":true}"#));
    let pending = broken_queue.pending();
    let row = &pending.as_array().unwrap()[0];
    let id = row
        .get("id")
        .and_then(OrderedValue::as_str)
        .unwrap()
        .to_string();
    let revision = row
        .get("revision")
        .and_then(OrderedValue::as_str)
        .unwrap()
        .to_string();
    let choices = row.get("choices").and_then(OrderedValue::as_array).unwrap();
    let labels = row.get("labels").and_then(OrderedValue::as_object).unwrap();
    let attack_choice = choices
        .iter()
        .filter_map(OrderedValue::as_str)
        .find(|choice| {
            labels
                .get(&choice.to_string())
                .and_then(OrderedValue::as_str)
                .is_some_and(|label| label.starts_with("Attack"))
        })
        .unwrap()
        .to_string();
    let before_choose = broken_queue.snapshot();
    let refused = broken_queue.choose(&id, "player", &revision, &attack_choice, &FixedDigest);
    assert_eq!(
        to_json(&refused),
        json(r#"{"ok":false,"error":"Invalid level or unsupported effect"}"#)
    );
    assert_eq!(broken_queue.snapshot(), before_choose);
    let other_choice = choices
        .iter()
        .filter_map(OrderedValue::as_str)
        .find(|choice| *choice != attack_choice)
        .unwrap()
        .to_string();
    assert_eq!(
        to_json(&broken_queue.choose(&id, "player", &revision, &other_choice, &FixedDigest)),
        json(r#"{"ok":true}"#)
    );
}

fn award_outcome(battle: &str, xp: i64) -> OrderedValue {
    OrderedValue::object([
        ("battle", OrderedValue::String(battle.to_string())),
        ("winner", OrderedValue::Int(0)),
        ("participants", json(r#"{"guard":{"id":"guard","life":9}}"#)),
        (
            "xp",
            OrderedValue::object([
                ("ok", OrderedValue::Bool(true)),
                (
                    "awards",
                    OrderedValue::object([(
                        "guard",
                        OrderedValue::object([
                            ("xp", OrderedValue::Int(xp)),
                            ("deferred", OrderedValue::Bool(false)),
                        ]),
                    )]),
                ),
            ]),
        ),
    ])
}

#[test]
fn queue_nh_threshold_and_exhaustion_advance_policy() {
    let rules = profile::defaults("enhanced");
    let identity = profile::identity(Some(&rules), &FixedDigest).unwrap();
    let mut nh = json(SYNTHETIC_NH_UNIT);
    if let Some(map) = nh.as_object_mut() {
        map.insert("exp_mod".to_string(), OrderedValue::Int(20));
    }
    let nh_party = OrderedValue::Object(OrderedMap::from_iter([("guard".to_string(), nh)]));
    let unit_row = |queue: &Queue| {
        queue.pending().as_array().unwrap().iter().any(|row| {
            row.get("kind").and_then(OrderedValue::as_str) == Some("unit")
                && row.get("entity").and_then(OrderedValue::as_str) == Some("guard")
        })
    };
    // Sealed NH vector (20, 1) -> 4 (thresholds_match_sealed_vectors).
    let nh_threshold = 4;
    assert_eq!(thresholds::unit_nh_260620_f01(20, 1), nh_threshold);
    let mut at_threshold = Queue::new(&rules, &identity, "source-cx043", 7, &nh_party);
    assert_eq!(
        to_json(&at_threshold.finalize(
            &award_outcome("nh-threshold-ok", nh_threshold),
            &FixedDigest
        )),
        json(r#"{"ok":true}"#)
    );
    assert!(
        unit_row(&at_threshold),
        "XP at the NH level-0 threshold submits an offer"
    );
    let mut below_threshold = Queue::new(&rules, &identity, "source-cx043", 7, &nh_party);
    assert_eq!(
        to_json(&below_threshold.finalize(
            &award_outcome("nh-threshold-low", nh_threshold - 1),
            &FixedDigest
        )),
        json(r#"{"ok":true}"#)
    );
    assert!(
        !unit_row(&below_threshold),
        "XP below the NH level-0 threshold submits no offer"
    );

    let mut exhausted_unit = json(SYNTHETIC_UNIT);
    if let Some(map) = exhausted_unit.as_object_mut() {
        map.insert("ordinary".to_string(), OrderedValue::Bool(false));
        map.insert("upgrades".to_string(), json(r#"["genesis:unit_upg/2"]"#));
        map.insert(
            "schedule".to_string(),
            json(r#"[[["genesis:unit_upg/2", 1]]]"#),
        );
    }
    let party = OrderedValue::Object(OrderedMap::from_iter([(
        "guard".to_string(),
        exhausted_unit,
    )]));
    let mut advance_rules = profile::defaults("enhanced");
    if let Some(map) = advance_rules.as_object_mut() {
        map.insert(
            "exhaustion".to_string(),
            OrderedValue::String("advance".to_string()),
        );
    }
    let advance_identity = profile::identity(Some(&advance_rules), &FixedDigest).unwrap();
    let mut advance_queue =
        Queue::new(&advance_rules, &advance_identity, "source-cx043", 7, &party);
    assert_eq!(
        to_json(
            &advance_queue.finalize(&award_outcome("genesis-exhaust-advance", 20), &FixedDigest)
        ),
        json(r#"{"ok":true}"#)
    );
    let guard = advance_queue.roster().get(&"guard".to_string()).unwrap();
    assert_eq!(guard.get("level").and_then(OrderedValue::as_i64), Some(1));
    assert_eq!(
        guard
            .get("upgrades")
            .and_then(OrderedValue::as_array)
            .unwrap()
            .len(),
        2
    );
    let mut defer_queue = Queue::new(&rules, &identity, "source-cx043", 7, &party);
    assert_eq!(
        to_json(&defer_queue.finalize(&award_outcome("genesis-exhaust-defer", 20), &FixedDigest)),
        json(r#"{"ok":true}"#)
    );
    let guard = defer_queue.roster().get(&"guard".to_string()).unwrap();
    assert_eq!(guard.get("level").and_then(OrderedValue::as_i64), Some(0));
    assert_eq!(
        guard
            .get("upgrades")
            .and_then(OrderedValue::as_array)
            .unwrap()
            .len(),
        1
    );
}

fn mutate_outcome(
    outcome: &OrderedValue,
    change: impl FnOnce(&mut OrderedMap<String, OrderedValue>),
) -> OrderedValue {
    let mut copy = outcome.clone();
    if let Some(map) = copy.as_object_mut() {
        change(map);
    }
    copy
}

fn mutate_unit_missing_attack(unit: &OrderedValue) -> OrderedValue {
    let mut copy = unit.clone();
    if let Some(map) = copy.as_object_mut() {
        map.remove(&"attack".to_string());
        map.insert(
            "schedule".to_string(),
            json(r#"[[["genesis:unit_upg/1",1],["genesis:unit_upg/2",1]]]"#),
        );
        map.insert(
            "upgrade_defs".to_string(),
            json(
                r#"{"genesis:unit_upg/1":{"opcode":2,"power":1,"once":false,"need":0},"genesis:unit_upg/2":{"opcode":3,"power":1,"once":false,"need":0}}"#,
            ),
        );
        map.insert("ordinary".to_string(), OrderedValue::Bool(false));
        map.insert("life".to_string(), OrderedValue::Int(20));
        map.insert("max_life".to_string(), OrderedValue::Int(20));
        map.insert("attack".to_string(), OrderedValue::Int(4));
    }
    // Remove attack only after defs/schedule are built; the apply path reads roster stats.
    if let Some(map) = copy.as_object_mut() {
        map.remove(&"attack".to_string());
    }
    copy
}

#[test]
fn documented_encounter_validates_participants_sides_winner_and_retryable_failures() {
    let rules = profile::defaults("enhanced");
    let definitions = json(
        r#"{"a":{"def":"genesis:unit/1","projection":"genesis:unit/1","side":0,"level":0,"base_xp":10,"hero":false,"summoned":false},"b":{"def":"genesis:unit/4","projection":"genesis:unit/4","side":1,"level":0,"base_xp":20,"hero":false,"summoned":false}}"#,
    );
    let content = json(r#"{"pack":"genesis","identity":"x"}"#);
    let mut encounter = DocumentedEncounter::default();
    assert!(!encounter.configure(&json("{}"), &rules, "case", "genesis", &content));
    assert!(!encounter.configure(
        &definitions,
        &rules,
        "case",
        "genesis",
        &OrderedValue::Object(OrderedMap::new())
    ));
    let unsided = json(
        r#"{"a":{"def":"genesis:unit/1","projection":"genesis:unit/1","level":0,"base_xp":10,"hero":false,"summoned":false}}"#,
    );
    assert!(!encounter.configure(&unsided, &rules, "case", "genesis", &content));
    let out_of_range = json(
        r#"{"a":{"def":"genesis:unit/1","projection":"genesis:unit/1","side":2,"level":0,"base_xp":10,"hero":false,"summoned":false}}"#,
    );
    assert!(!encounter.configure(&out_of_range, &rules, "case", "genesis", &content));
    assert!(encounter.configure(&definitions, &rules, "case", "genesis", &content));
    let observation = json(
        r#"{"participants":{"a":{"id":"a","side":0,"alive":true,"summoned":false,"hero":false,"level":0,"rounds":0,"melee_kills":1,"ranged_kills":0,"melee_damage":4,"ranged_damage":0,"damage_received":2,"casting_stamina":0,"healing":0,"stamina_spent":1,"counter_kills":1,"counter_damage":1,"received_spell":0,"received_melee":2,"received_ranged":0,"end_morale":10,"map_bonus":0,"start_round":1,"end_round":2,"life":9},"b":{"id":"b","side":1,"alive":false,"summoned":false,"hero":false,"level":0,"rounds":0,"melee_kills":0,"ranged_kills":0,"melee_damage":0,"ranged_damage":0,"damage_received":2,"casting_stamina":0,"healing":0,"stamina_spent":0,"counter_kills":0,"counter_damage":0,"received_spell":0,"received_melee":0,"received_ranged":0,"end_morale":0,"map_bonus":0,"start_round":1,"end_round":2,"life":0}},"units":{"a":{"content_id":"genesis:unit/1","discarded":false,"battle_owned":false,"original_definition_empty":true,"life":9},"b":{"content_id":"genesis:unit/4","discarded":false,"battle_owned":false,"original_definition_empty":true,"life":0}}}"#,
    );
    // Omitted participant and omitted unit are refused.
    let mut omitted = observation.clone();
    if let Some(participants) = omitted
        .get_mut("participants")
        .and_then(OrderedValue::as_object_mut)
    {
        participants.remove(&"b".to_string());
    }
    assert_eq!(
        to_json(&encounter.preview(&omitted, 0, &FixedDigest)),
        json(r#"{"ok":false,"error":"changed participant"}"#)
    );
    // Invalid side, contradicted deployment side, missing fact and invalid
    // winner are refused before payout.
    let mut bad_side = observation.clone();
    set_value(
        &mut bad_side,
        &["participants", "b", "side"],
        OrderedValue::Int(2),
    );
    assert_eq!(
        to_json(&encounter.preview(&bad_side, 0, &FixedDigest)),
        json(r#"{"ok":false,"error":"invalid participant outcome"}"#)
    );
    let mut wrong_team = observation.clone();
    set_value(
        &mut wrong_team,
        &["participants", "b", "side"],
        OrderedValue::Int(0),
    );
    assert_eq!(
        to_json(&encounter.preview(&wrong_team, 0, &FixedDigest)),
        json(r#"{"ok":false,"error":"changed participant"}"#)
    );
    let mut missing_fact = observation.clone();
    if let Some(row) = missing_fact
        .get_mut("participants")
        .and_then(OrderedValue::as_object_mut)
        .and_then(|map| map.get_mut(&"a".to_string()))
        .and_then(OrderedValue::as_object_mut)
    {
        row.remove(&"melee_kills".to_string());
    }
    assert_eq!(
        to_json(&encounter.preview(&missing_fact, 0, &FixedDigest)),
        json(r#"{"ok":false,"error":"invalid participant outcome"}"#)
    );
    assert_eq!(
        to_json(&encounter.preview(&observation, 2, &FixedDigest)),
        json(r#"{"ok":false,"error":"invalid encounter winner"}"#)
    );
    // Failed collect stays open and retryable; one successful collect includes casualty.
    assert_eq!(
        to_json(&encounter.collect(&omitted, 0, &FixedDigest)),
        json(r#"{"ok":false,"error":"changed participant"}"#)
    );
    assert_eq!(
        to_json(&encounter.collect(&wrong_team, 0, &FixedDigest)),
        json(r#"{"ok":false,"error":"changed participant"}"#)
    );
    assert!(!encounter.is_closed());
    let collected = encounter.collect(&observation, 0, &FixedDigest);
    assert_eq!(
        collected.get("ok").and_then(OrderedValue::as_bool),
        Some(true)
    );
    assert!(collected.get("participants").unwrap().get("b").is_some());
    assert!(
        collected
            .get("xp")
            .unwrap()
            .get("awards")
            .unwrap()
            .get("a")
            .is_some()
    );
    assert!(
        collected
            .get("xp")
            .unwrap()
            .get("awards")
            .unwrap()
            .get("b")
            .is_none()
    );
    assert_eq!(
        to_json(&encounter.collect(&observation, 0, &FixedDigest)),
        json(r#"{"ok":false,"error":"closed, altered or unfinished battle"}"#)
    );
}

fn set_value(root: &mut OrderedValue, path: &[&str], value: OrderedValue) {
    let mut current = root;
    for key in &path[..path.len() - 1] {
        current = current.get_mut(key).expect("missing parent");
    }
    if let Some(map) = current.as_object_mut() {
        map.insert((*path[path.len() - 1]).to_string(), value);
    }
}
