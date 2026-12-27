use ego_core::canonical::{Sha256Provider, canonical_json};
use ego_core::ordered::{OrderedMap, OrderedValue};
use ego_core::progression::profile;
use ego_core::progression::rng::{
    GodotRng, godot_hash, godot_hash_string, medal_rng_seed, queue_auto_seed, queue_medal_seed,
    queue_offer_seed, unit_auto_seed, unit_offer_seed, weighted_choice,
};
use ego_core::progression::units::{self, NormalizedAdvancement, UpgradeEffect};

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

const SYNTHETIC_UNIT: &str = r#"{"id":"guard","def":"genesis:unit/1","name":"Guard","hero":false,"ordinary":true,"xp":0,"level":0,"medals":[],"medal_history":{},"upgrades":[],"schedule":[[["genesis:unit_upg/1",3],["genesis:unit_upg/2",1]],[["genesis:unit_upg/2",2],["genesis:unit_upg/3",3]]],"upgrade_defs":{"genesis:unit_upg/1":{"opcode":2,"power":1,"once":false,"need":0},"genesis:unit_upg/2":{"opcode":4,"power":2,"once":true,"need":0},"genesis:unit_upg/3":{"opcode":3,"power":1,"once":false,"need":0}},"life":20,"max_life":20,"stamina":10,"stamina_base":10,"max_stamina":10,"morale":10,"morale_base":10,"attack":8,"counter":4,"counter_attack":4,"defence":2,"ranged_defence":1,"resist":1,"ranged_attack":0,"shooting_range":0,"ammo":0,"ammo_base":0,"speed":2,"gold_upkeep":2,"base_xp":10,"exp_mod":100,"army_bonus":0,"personal_bonus":0}"#;

#[test]
fn godot_hash_string_and_scalars_match_observed_vectors() {
    let string_cases: &[(&str, u32)] = &[
        ("", 5381),
        ("unit.offer:7", 1_075_636_566),
        ("unit.auto:7", 804_505_757),
        ("medals", 226_327_835),
        ("café", 2_090_140_600),
        ("•", 185_799),
        ("😀", 306_085),
    ];
    for (text, expected) in string_cases {
        assert_eq!(godot_hash_string(text), *expected, "hash string {text:?}");
    }
    let scalar_cases: &[(OrderedValue, u32)] = &[
        (OrderedValue::Int(0), 720_020_139),
        (OrderedValue::Int(1), 357_654_460),
        (OrderedValue::Int(-1), 532_412_650),
        (OrderedValue::Int(7), 2_503_556_531),
        (OrderedValue::Int(2_147_483_647), 2_011_537_724),
        (OrderedValue::Int(-2_147_483_648), 1_315_592_998),
        (OrderedValue::Int(9_223_372_036_854_775_807), 2_317_618_108),
        (OrderedValue::Bool(true), 1),
        (OrderedValue::Bool(false), 0),
        (OrderedValue::Null, 0),
        (OrderedValue::Float(0.0), 546_098_158),
        (OrderedValue::Float(1.0), 3_617_861_189),
        (OrderedValue::Float(-1.0), 799_276_961),
        (OrderedValue::Float(0.5), 520_826_237),
        (OrderedValue::Float(2.0), 479_014_664),
        (OrderedValue::Float(1.5), 3_990_958_085),
        (OrderedValue::Float(1.25), 1_690_628_676),
        (OrderedValue::Float(100.0), 3_351_012_935),
        (OrderedValue::Float(std::f64::consts::PI), 753_214_052),
    ];
    for (value, expected) in scalar_cases {
        assert_eq!(godot_hash(value), *expected, "hash scalar {value:?}");
    }
}

#[test]
fn godot_hash_collections_match_observed_vectors() {
    assert_eq!(godot_hash(&json("[]")), 4_100_093_049);
    assert_eq!(godot_hash(&json("[1]")), 1_008_395_022);
    assert_eq!(godot_hash(&json("[1,2]")), 4_002_157_302);
    assert_eq!(godot_hash(&json("[true,false,null]")), 1_423_706_923);
    assert_eq!(godot_hash(&json(r#"["cx043",7]"#)), 369_281_728);
    assert_eq!(
        godot_hash(&json(r#"[7,"battle-1","guard","medals"]"#)),
        1_460_538_107
    );
    assert_eq!(
        godot_hash(&json(r#"[7,"battle-1","guard",0,"offer"]"#)),
        2_490_298_704
    );
    assert_eq!(
        godot_hash(&json(r#"[7,"battle-1/guard/unit/1","auto"]"#)),
        4_113_399_466
    );
    assert_eq!(
        godot_hash(&json(r#"["a",["b",2],{"k":"v"}]"#)),
        1_656_432_607
    );
    assert_eq!(godot_hash(&json("{}")), 2_697_048_408);
    assert_eq!(godot_hash(&json(r#"{"a":1}"#)), 120_477_264);
    assert_eq!(godot_hash(&json(r#"{"a":0}"#)), 111_417_619);
    let first_order =
        OrderedValue::object([("b", OrderedValue::Int(2)), ("a", OrderedValue::Int(1))]);
    let second_order =
        OrderedValue::object([("a", OrderedValue::Int(1)), ("b", OrderedValue::Int(2))]);
    assert_eq!(godot_hash(&first_order), 3_651_836_896);
    assert_eq!(godot_hash(&second_order), 3_047_696_024);
}

#[test]
fn godot_rng_matches_observed_pcg32_vectors() {
    let range_cases: &[(i64, i64, &[i64])] = &[
        (0, 10, &[3, 3, 8, 8, 7, 0]),
        (7, 10, &[3, 1, 8, 1, 7, 7]),
        (-1, 10, &[7, 2, 8, 9, 0, 9]),
        (1_075_636_566, 2, &[0, 1, 0, 0, 1, 0]),
        (804_505_757, 2, &[1, 1, 0, 1, 1, 1]),
        (369_281_728, 23, &[12, 16, 1, 2, 9, 17]),
        (1_460_538_107, 23, &[9, 16, 8, 11, 6, 10]),
        (
            123_456_789,
            1_000_000,
            &[221_112, 107_306, 688_667, 764_607, 378_429, 89_443],
        ),
    ];
    for (seed, bound, expected) in range_cases {
        let mut rng = GodotRng::new(*seed);
        let actual: Vec<i64> = (0..expected.len())
            .map(|_| rng.randi_range(0, *bound - 1))
            .collect();
        assert_eq!(&actual, expected, "randi_range seed {seed} bound {bound}");
    }
    let mut rng = GodotRng::new(0);
    let raw: Vec<u32> = (0..6).map(|_| rng.randi()).collect();
    assert_eq!(
        raw,
        vec![
            881_477_183,
            1_327_520_283,
            692_503_688,
            2_153_658_078,
            2_046_399_657,
            3_080_186_220
        ]
    );
    let mut seeded = GodotRng::new(7);
    assert_eq!(seeded.randi(), 1_352_667_803);
    assert_eq!(seeded.randi(), 3_706_616_521);
}

#[test]
fn bounded_draws_match_godot_rejection_and_historical_medal_vector() {
    // Expedition seed 262676489 -> queue medal stream argument -> medal RNG seed.
    let stream = queue_medal_seed(262676489, "genesis-1", "guard");
    assert_eq!(stream, 2_565_180_979);
    assert_eq!(medal_rng_seed(stream, "genesis-1", "guard"), 3_268_077_014);
    let mut raw = GodotRng::new(3_268_077_014);
    assert_eq!(raw.randi(), 13);
    assert_eq!(raw.randi(), 354_866_447);

    // Bound 24 has bias 2^32 mod 24 = 16, so raw word 13 is rejected and
    // the accepted word 354866447 yields 23, consuming one extra word.
    let mut bounded = GodotRng::new(3_268_077_014);
    assert_eq!(bounded.randi_range(0, 23), 23);
    assert_eq!(bounded.randi(), 1_913_898_367);

    // Bound 22 has bias 4; raw word 13 is accepted without extra consumption.
    let mut accepted = GodotRng::new(3_268_077_014);
    assert_eq!(accepted.randi_range(0, 21), 13);
    assert_eq!(accepted.randi(), 354_866_447);

    // Expedition seed 143698230 vectors from the frozen Godot runtime.
    let second_stream = queue_medal_seed(143698230, "genesis-1", "guard");
    assert_eq!(second_stream, 1_935_032_255);
    assert_eq!(
        medal_rng_seed(second_stream, "genesis-1", "guard"),
        799_222_021
    );
    let mut second = GodotRng::new(799_222_021);
    assert_eq!(second.randi(), 0);
    assert_eq!(second.randi(), 592_949_676);
    let mut second_bound22 = GodotRng::new(799_222_021);
    assert_eq!(second_bound22.randi_range(0, 21), 0);
    assert_eq!(second_bound22.randi(), 508_905_901);
    let mut second_bound24 = GodotRng::new(799_222_021);
    assert_eq!(second_bound24.randi_range(0, 23), 12);
    assert_eq!(second_bound24.randi(), 508_905_901);

    // Equal endpoints consume no word.
    let mut equal = GodotRng::new(11);
    assert_eq!(equal.randi_range(4, 4), 4);
    assert_eq!(equal.randi(), 3_351_202_525);
}

#[test]
fn bounded_draws_match_godot_endpoint_width_and_wide_bounds() {
    // Vectors measured on the frozen Godot 4.8 runtime. Endpoints truncate to
    // 32 bits, reversed endpoints swap, and the range spans at most 2^32.
    let mut reversed = GodotRng::new(3_268_077_014);
    assert_eq!(reversed.randi_range(23, 0), 23);
    assert_eq!(reversed.randi(), 1_913_898_367);

    let mut wide = GodotRng::new(3_268_077_014);
    assert_eq!(wide.randi_range(0, 4_499_999_999), 149_833_743);
    assert_eq!(wide.randi(), 1_913_898_367);

    let mut truncated_equal = GodotRng::new(3_268_077_014);
    assert_eq!(truncated_equal.randi_range(0, 4_294_967_296), 0);
    assert_eq!(truncated_equal.randi(), 13);

    let mut small_wide = GodotRng::new(3_268_077_014);
    assert_eq!(small_wide.randi_range(0, 8_590_000_000), 22_622);
    assert_eq!(small_wide.randi(), 1_913_898_367);

    let mut negated = GodotRng::new(3_268_077_014);
    assert_eq!(negated.randi_range(1_000_000_000_000, 0), -268_241_539);
    assert_eq!(negated.randi(), 1_665_564_782);

    let mut full = GodotRng::new(3_268_077_014);
    assert_eq!(
        full.randi_range(-2_147_483_648, 2_147_483_647),
        -2_147_483_635
    );
    assert_eq!(full.randi(), 354_866_447);

    let mut upper = GodotRng::new(0);
    assert_eq!(upper.randi_range(0, 2_147_483_647), 881_477_183);
    assert_eq!(upper.randi(), 1_327_520_283);

    let mut seed7 = GodotRng::new(7);
    assert_eq!(seed7.randi_range(0, 4_499_999_999), 122_471_579);
    assert_eq!(seed7.randi(), 3_706_616_521);
}

#[test]
fn weighted_offer_without_replacement_matches_frozen_base_vector() {
    let unit = json(
        r#"{"id":"u","def":"genesis:unit/1","name":"Vanguard","hero":false,"ordinary":true,"xp":0,"level":0,"medals":[],"medal_history":{},"upgrades":[],"upgrade_defs":{"genesis:unit_upg/1":{"opcode":1,"power":2,"once":false,"need":0},"genesis:unit_upg/2":{"opcode":2,"power":3,"once":false,"need":0},"genesis:unit_upg/3":{"opcode":3,"power":4,"once":false,"need":0}},"schedule":[[["genesis:unit_upg/1",1000000000],["genesis:unit_upg/2",300000000],["genesis:unit_upg/3",200000000]]]}"#,
    );
    let rules = json(r#"{"weighting":"cumulative"}"#);
    let offer = units::offer(&unit, &rules, 2);
    assert_eq!(
        to_json(&offer).get("choices").cloned().unwrap(),
        json(r#"["genesis:unit_upg/2","genesis:unit_upg/1"]"#)
    );
    assert_eq!(
        to_json(&offer).get("labels").cloned().unwrap(),
        json(r#"{"genesis:unit_upg/1":"Max Life +2","genesis:unit_upg/2":"Attack +3"}"#)
    );
    assert_eq!(
        to_json(&offer).get("unsupported").cloned().unwrap(),
        json("[]")
    );
    // Oversized weights exceed 2^32 in total; the draw must terminate and
    // keep the frozen Godot 4.8 truncated-endpoint result.
    let wide = json(
        r#"{"id":"u","def":"genesis:unit/1","name":"Vanguard","hero":false,"ordinary":true,"xp":0,"level":0,"medals":[],"medal_history":{},"upgrades":[],"upgrade_defs":{"genesis:unit_upg/1":{"opcode":1,"power":2,"once":false,"need":0},"genesis:unit_upg/2":{"opcode":2,"power":3,"once":false,"need":0},"genesis:unit_upg/3":{"opcode":3,"power":4,"once":false,"need":0}},"schedule":[[["genesis:unit_upg/1",1500000000],["genesis:unit_upg/2",1500000000],["genesis:unit_upg/3",1500000000]]]}"#,
    );
    let wide_offer = units::offer(&wide, &rules, 2);
    assert_eq!(
        to_json(&wide_offer).get("choices").cloned().unwrap(),
        json(r#"["genesis:unit_upg/1","genesis:unit_upg/2"]"#)
    );
}

#[test]
fn progression_stream_seeds_and_baseline_choices_match_probe() {
    assert_eq!(unit_offer_seed(7), 1_075_636_566);
    assert_eq!(unit_auto_seed(7), 804_505_757);
    assert_eq!(queue_offer_seed(7, "battle-1", "guard", 0), 2_490_298_704);
    assert_eq!(queue_auto_seed(7, "battle-1/guard/unit/1"), 4_113_399_466);
    assert_eq!(queue_medal_seed(7, "battle-1", "guard"), 1_460_538_107);

    let mut cumulative: OrderedMap<String, i64> = OrderedMap::new();
    cumulative.insert("genesis:unit_upg/1".to_string(), 3);
    cumulative.insert("genesis:unit_upg/2".to_string(), 1);
    let mut rng = GodotRng::new(unit_offer_seed(7));
    assert_eq!(
        weighted_choice(&cumulative, &mut rng).as_deref(),
        Some("genesis:unit_upg/1")
    );
    cumulative.remove(&"genesis:unit_upg/1".to_string());
    assert_eq!(
        weighted_choice(&cumulative, &mut rng).as_deref(),
        Some("genesis:unit_upg/2")
    );

    let mut latest: OrderedMap<String, i64> = OrderedMap::new();
    latest.insert("genesis:unit_upg/1".to_string(), 3);
    latest.insert("genesis:unit_upg/2".to_string(), 2);
    latest.insert("genesis:unit_upg/3".to_string(), 3);
    let mut rng = GodotRng::new(unit_offer_seed(7));
    assert_eq!(
        weighted_choice(&latest, &mut rng).as_deref(),
        Some("genesis:unit_upg/1")
    );
    latest.remove(&"genesis:unit_upg/1".to_string());
    assert_eq!(
        weighted_choice(&latest, &mut rng).as_deref(),
        Some("genesis:unit_upg/3")
    );

    let mut auto_rng = GodotRng::new(unit_auto_seed(7));
    assert_eq!(auto_rng.randi_range(0, 1), 1);

    let mut queue_pool: OrderedMap<String, i64> = OrderedMap::new();
    queue_pool.insert("genesis:unit_upg/1".to_string(), 3);
    queue_pool.insert("genesis:unit_upg/2".to_string(), 1);
    let mut queue_rng = GodotRng::new(queue_offer_seed(7, "battle-1", "guard", 0));
    assert_eq!(
        weighted_choice(&queue_pool, &mut queue_rng).as_deref(),
        Some("genesis:unit_upg/2")
    );
    queue_pool.remove(&"genesis:unit_upg/2".to_string());
    assert_eq!(
        weighted_choice(&queue_pool, &mut queue_rng).as_deref(),
        Some("genesis:unit_upg/1")
    );

    let mut queue_auto = GodotRng::new(queue_auto_seed(7, "battle-1/guard/unit/1"));
    assert_eq!(queue_auto.randi_range(0, 1), 1);

    let experience_seed = godot_hash(&json(r#"["cx043",7]"#)) as i64;
    let mut medal_seed = GodotRng::new(medal_rng_seed(experience_seed, "case-battle", "guard"));
    assert_eq!(medal_seed.randi_range(0, 22), 21);

    let mut queue_medal = GodotRng::new(medal_rng_seed(
        queue_medal_seed(7, "battle-1", "guard"),
        "battle-1",
        "guard",
    ));
    assert_eq!(queue_medal.randi_range(0, 22), 5);
}

const ENHANCED_TEXT: &str = r#"{"base":1,"direct_percent":30,"duration_percent":40,"exhaustion":"defer","lifetime":3,"medal_preset":"enhanced","per_battle":null,"resolution":"enhanced","unit_choice":"manual","version":"genesis-doc-1.05.1/floor-final-v1","weighting":"cumulative","weights":{"casting_stamina":3,"damage_received":1,"healing":2,"melee_damage":2,"melee_kills":20,"ranged_damage":1,"ranged_kills":10,"stamina_spent":1}}"#;
const STRICT_TEXT: &str = r#"{"base":1,"direct_percent":30,"duration_percent":40,"exhaustion":"defer","lifetime":3,"medal_preset":"strict","per_battle":1,"resolution":"strict","unit_choice":"manual","version":"genesis-doc-1.05.1/floor-final-v1","weighting":"cumulative","weights":{"casting_stamina":3,"damage_received":1,"healing":2,"melee_damage":2,"melee_kills":20,"ranged_damage":1,"ranged_kills":10,"stamina_spent":1}}"#;
const ENHANCED_IDENTITY: &str = "8c857b8867f3457b1ed2f16e3458e08f4a7afac6bec9f91638fdd35113a8033d";
const STRICT_IDENTITY: &str = "88406802d2b1538c345f989ec9b9f1feef16997060ffdc91f1332d7447d6b499";

struct SealedDigest;

impl Sha256Provider for SealedDigest {
    fn sha256_hex(&self, text: &str) -> Result<String, String> {
        match text {
            ENHANCED_TEXT => Ok(ENHANCED_IDENTITY.to_string()),
            STRICT_TEXT => Ok(STRICT_IDENTITY.to_string()),
            other => panic!("unexpected canonical profile text: {other}"),
        }
    }
}

struct PanicDigest;

impl Sha256Provider for PanicDigest {
    fn sha256_hex(&self, _text: &str) -> Result<String, String> {
        panic!("unconfigured profile must not hash");
    }
}

#[test]
fn profile_identity_boundary_matches_sealed_profiles() {
    let enhanced = json(ENHANCED_TEXT);
    let strict = json(STRICT_TEXT);
    assert_eq!(canonical_json(&enhanced), ENHANCED_TEXT);
    assert_eq!(canonical_json(&strict), STRICT_TEXT);
    assert_eq!(
        profile::identity(Some(&enhanced), &SealedDigest),
        Ok(ENHANCED_IDENTITY.to_string())
    );
    assert_eq!(
        profile::identity(Some(&strict), &SealedDigest),
        Ok(STRICT_IDENTITY.to_string())
    );
    assert_eq!(profile::identity(None, &PanicDigest), Ok(String::new()));
    assert_eq!(
        profile::identity(Some(&json("{}")), &PanicDigest),
        Ok(String::new())
    );
}

#[test]
fn normalized_unit_advancement_input_parses_probe_unit() {
    let unit = json(SYNTHETIC_UNIT);
    let parsed = NormalizedAdvancement::from_unit(&unit).unwrap();
    assert_eq!(parsed.level, 0);
    assert!(parsed.upgrades.is_empty());
    assert_eq!(parsed.schedule.len(), 2);
    assert_eq!(
        parsed.schedule[0],
        vec![
            ("genesis:unit_upg/1".to_string(), 3),
            ("genesis:unit_upg/2".to_string(), 1)
        ]
    );
    assert_eq!(
        parsed.upgrade_defs.get(&"genesis:unit_upg/2".to_string()),
        Some(&Some(UpgradeEffect {
            opcode: 4,
            power: 2,
            once: true,
            need: 0,
        }))
    );
    let mut emptied = unit.clone();
    emptied
        .get_mut("upgrade_defs")
        .unwrap()
        .as_object_mut()
        .unwrap()
        .insert(
            "genesis:unit_upg/2".to_string(),
            OrderedValue::Object(OrderedMap::new()),
        );
    let parsed_empty = NormalizedAdvancement::from_unit(&emptied).unwrap();
    assert_eq!(
        parsed_empty
            .upgrade_defs
            .get(&"genesis:unit_upg/2".to_string()),
        Some(&None)
    );

    let mut bad_weight = unit.clone();
    bad_weight
        .get_mut("schedule")
        .unwrap()
        .as_array_mut()
        .unwrap()[0]
        .as_array_mut()
        .unwrap()[0]
        .as_array_mut()
        .unwrap()[1] = OrderedValue::String("x".to_string());
    assert_eq!(
        NormalizedAdvancement::from_unit(&bad_weight).unwrap_err(),
        "invalid normalized unit advancement"
    );
    let mut bad_effect = unit.clone();
    bad_effect
        .get_mut("upgrade_defs")
        .unwrap()
        .get_mut("genesis:unit_upg/1")
        .unwrap()
        .as_object_mut()
        .unwrap()
        .insert("extra".to_string(), OrderedValue::Int(1));
    assert_eq!(
        NormalizedAdvancement::from_unit(&bad_effect).unwrap_err(),
        "invalid normalized unit advancement"
    );
    assert_eq!(
        UpgradeEffect::from_value(&json(r#"{"opcode":0,"power":1,"once":false,"need":0}"#))
            .unwrap_err(),
        "invalid normalized unit advancement"
    );
}
