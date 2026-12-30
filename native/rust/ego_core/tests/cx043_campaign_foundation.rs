use ego_core::campaign::checkpoint::{
    MAX_BATTLE_COMMANDS, MAX_COMPACT_LENGTH, MAX_EVENTS, MAX_TACTICAL_COMMANDS, content_matches,
    envelope_key_count, fingerprint_matches, is_integer_between, is_whole_between, mode_matches,
    normalize, replay_bounds_error, tactical_shape, version_matches,
};
use ego_core::campaign::design::{
    ContestedDesign, ProvinceDesign, StrategicDesign, contested_definition_error,
    contested_state_error, opening_contested_state, province_definition_error,
    strategic_definition_error,
};
use ego_core::campaign::identity::{
    ContentProvenance, is_allocated_id, is_campaign_unit_definition, is_canonical_content_id,
};
use ego_core::campaign::roster::{Roster, values_only};
use ego_core::canonical::{
    ClosureSha256, Sha256Provider, canonical_json, canonical_json_with, content_fingerprint,
};
use ego_core::ordered::{OrderedMap, OrderedValue, has_exact_keys};
use std::cell::RefCell;

fn from_json_value(value: serde_json::Value) -> OrderedValue {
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
            OrderedValue::Array(items.into_iter().map(from_json_value).collect())
        }
        serde_json::Value::Object(map) => OrderedValue::Object(
            map.into_iter()
                .map(|(key, item)| (key, from_json_value(item)))
                .collect(),
        ),
    }
}

fn json(text: &str) -> OrderedValue {
    from_json_value(serde_json::from_str(text).unwrap())
}

fn child_mut<'a>(current: &'a mut OrderedValue, key: &str) -> &'a mut OrderedValue {
    if let Some(index) = key.parse::<usize>().ok()
        && current.as_array().is_some()
    {
        return &mut current.as_array_mut().unwrap()[index];
    }
    current.get_mut(key).unwrap()
}

fn set_path(root: &mut OrderedValue, path: &[&str], value: OrderedValue) {
    let (leaf, parents) = path.split_last().unwrap();
    let mut current = root;
    for key in parents {
        current = child_mut(current, key);
    }
    if let Some(index) = leaf.parse::<usize>().ok()
        && current.as_array().is_some()
    {
        current.as_array_mut().unwrap()[index] = value;
    } else {
        current
            .as_object_mut()
            .unwrap()
            .insert((*leaf).to_string(), value);
    }
}

fn remove_path(root: &mut OrderedValue, path: &[&str]) {
    let (leaf, parents) = path.split_last().unwrap();
    let mut current = root;
    for key in parents {
        current = child_mut(current, key);
    }
    if let Some(index) = leaf.parse::<usize>().ok()
        && current.as_array().is_some()
    {
        current.as_array_mut().unwrap().remove(index);
    } else {
        current
            .as_object_mut()
            .unwrap()
            .remove(&(*leaf).to_string());
    }
}

fn mutate(base: &OrderedValue, change: impl FnOnce(&mut OrderedValue)) -> OrderedValue {
    let mut value = base.clone();
    change(&mut value);
    value
}

const STRATEGIC_DESIGN: &str = r#"{"id":"test-strategic-v1","rules":"test-rules-v1","recruit_def":"campaign:unit/1","definitions":{"campaign:unit/1":{"name":"Guard","life":10,"attack":5}},"provinces":{"home":{"name":"Home","links":["ford"],"income":2},"ford":{"name":"Ford","links":["home"],"income":3}},"buildings":{},"recruits":{},"opening_gold":10,"turn_limit":5,"living_cap":4,"recovery_cost":3,"recovery_life":2,"recruit_cost":4,"opening":[{"id":"a","def":"campaign:unit/1"}],"deployment":[[0,0]],"battlefield":{"width":2,"height":1}}"#;

const CONTESTED_DESIGN: &str = r#"{"id":"test-contested-v1","rules":"test-rules-v1","player":"azure","objective":"ford","seed":42,"round_limit":5,"army_limit":1,"army_cap":2,"garrison_cap":1,"battlefield":{"width":3,"height":2},"deployment":[[[0,0],[1,0],[2,0]],[[0,1],[1,1],[2,1]]],"recovery_cost":3,"recovery_life":2,"recruit_def":"campaign:unit/1","recruits":{},"buildings":{},"definitions":{"campaign:unit/1":{"name":"Guard","life":10,"attack":5}},"factions":{"azure":{"name":"Azure","home":"home","gold":10},"crimson":{"name":"Crimson","home":"ford","gold":0}},"policy":{"commands":4,"enemy":30,"neutral":20,"objective":50,"advance":10,"hold":0},"provinces":{"home":{"name":"Home","links":["ford"],"owner":"azure","income":2,"point":[0.1,0.5]},"ford":{"name":"Ford","links":["home"],"owner":"crimson","income":3,"point":[0.9,0.5]}},"armies":{"azure-first":{"faction":"azure","province":"home","moves":1},"crimson-first":{"faction":"crimson","province":"ford","moves":1}},"units":[{"id":"azure-unit","def":"campaign:unit/1","faction":"azure","army":"azure-first","province":"home"},{"id":"crimson-unit","def":"campaign:unit/1","faction":"crimson","army":"crimson-first","province":"ford"}]}"#;

const PROVINCE_DESIGN: &str = r#"{"id":"test-province-v1","rules":"test-province-rules-v1","player":"azure","objective":"ford","seed":42,"round_limit":5,"army_limit":1,"army_cap":2,"garrison_cap":1,"battlefield":{"width":3,"height":2},"deployment":[[[0,0],[1,0],[2,0]],[[0,1],[1,1],[2,1]]],"recovery_cost":3,"recovery_life":2,"recruit_def":"campaign:unit/1","recruits":{},"buildings":{"farm":{"name":"Farm","cost":2,"requires":[],"effect":"income","value":1,"district":"capital","crystals":0,"crystal_yield":1,"terrains":["Plains","Woodland"]}},"definitions":{"campaign:unit/1":{"name":"Guard","life":10,"attack":5},"campaign:unit/2":{"name":"WardenBody","life":10,"attack":5},"campaign:unit/3":{"name":"WardenA","life":10,"attack":5},"campaign:unit/4":{"name":"WardenC","life":10,"attack":5},"campaign:unit/5":{"name":"RangerBody","life":10,"attack":5},"campaign:unit/6":{"name":"RangerA","life":10,"attack":5},"campaign:unit/7":{"name":"RangerC","life":10,"attack":5}},"factions":{"azure":{"name":"Azure","home":"home","gold":10,"crystals":0},"crimson":{"name":"Crimson","home":"ford","gold":0,"crystals":0}},"policy":{"commands":4,"enemy":30,"neutral":20,"objective":50,"advance":10,"hold":0},"provinces":{"home":{"name":"Home","links":["ford"],"owner":"azure","income":2,"point":[0.1,0.5],"terrain":"Plains","tier":"capital","stability":100,"crystals":1,"resource":{"name":"Seam","threshold":50,"gold":1,"crystals":1},"site":{},"tribute":{"gold":1,"crystals":0}},"ford":{"name":"Ford","links":["home"],"owner":"crimson","income":3,"point":[0.9,0.5],"terrain":"Woodland","tier":"village","stability":100,"crystals":0,"resource":{"name":"Seam","threshold":50,"gold":1,"crystals":1},"site":{"name":"Ruin","threshold":50,"guards":["campaign:unit/1"],"reward":{"gold":1,"crystals":1},"tribute":{"gold":1,"crystals":0}},"tribute":{"gold":1,"crystals":0}}},"armies":{"azure-first":{"faction":"azure","province":"home","moves":1},"crimson-first":{"faction":"crimson","province":"ford","moves":1}},"units":[{"id":"azure-unit","def":"campaign:unit/1","faction":"azure","army":"azure-first","province":"home"},{"id":"crimson-unit","def":"campaign:unit/1","faction":"crimson","army":"crimson-first","province":"ford"}],"province_rules":{"explore":50,"capture_loss":30,"recovery":10,"stability":[[0,50],[50,100]],"xp":5,"levels":[0,5],"level_attack":3,"policy":{"explore":80,"site":90,"travel":20,"service":10}},"heroes":{"warden":{"name":"Warden","def":"campaign:unit/2","gold":8,"crystals":2,"faction_defs":{"azure":"campaign:unit/3","crimson":"campaign:unit/4"}},"ranger":{"name":"Ranger","def":"campaign:unit/5","gold":8,"crystals":2,"faction_defs":{"azure":"campaign:unit/6","crimson":"campaign:unit/7"}}},"equipment":{"steel":{"name":"Steel","slot":"hand","stat":"attack","value":4,"gold":4,"crystals":1}}}"#;

const ENTRIES_JSON: &str = r#"[{"def":"campaign:unit/2","definition":{"attack":3,"life":4,"name":"Scout","speed":2},"id":"azure-scout","life":4},{"def":"campaign:unit/1","definition":{"attack":30,"life":20,"name":"Vanguard"},"id":"azure-vanguard","life":20}]"#;
const INITIAL_ROSTER_JSON: &str = r#"{"entries":{"azure-scout":{"def":"campaign:unit/2","definition":{"attack":3,"life":4,"name":"Scout","speed":2},"id":"azure-scout","life":4},"azure-vanguard":{"def":"campaign:unit/1","definition":{"attack":30,"life":20,"name":"Vanguard"},"id":"azure-vanguard","life":20}},"pins":{"content":{"fingerprint":"sha256:f86b7663706df84888a1fe2157642931ebc844bbc887887ad293a48c8c884671","pack":"campaign"},"profile":"native","rules":"native-strategy-cx028-v1"},"receipts":{},"revision":0}"#;
const FORD_ROSTER_JSON: &str = r#"{"entries":{"azure-scout":{"def":"campaign:unit/2","definition":{"attack":3,"life":4,"name":"Scout","speed":2},"id":"azure-scout","life":0},"azure-vanguard":{"def":"campaign:unit/1","definition":{"attack":30,"life":20,"name":"Vanguard"},"id":"azure-vanguard","life":14}},"pins":{"content":{"fingerprint":"sha256:f86b7663706df84888a1fe2157642931ebc844bbc887887ad293a48c8c884671","pack":"campaign"},"profile":"native","rules":"native-strategy-cx028-v1"},"receipts":{"ford:attempt-1":{"outcome":{"encounter_id":"ford:attempt-1","owner":0,"pins":{"content":{"fingerprint":"sha256:f86b7663706df84888a1fe2157642931ebc844bbc887887ad293a48c8c884671","pack":"campaign"},"profile":"native","rules":"native-strategy-cx028-v1"},"source_revision":0,"units":[{"def":"campaign:unit/1","instance_id":"ford:attempt-1:azure-vanguard","life":14,"roster_id":"azure-vanguard"},{"def":"campaign:unit/2","instance_id":"ford:attempt-1:azure-scout","life":0,"roster_id":"azure-scout"}],"winner":0},"revision":1}},"revision":1}"#;
const FORD_OUTCOME_JSON: &str = r#"{"encounter_id":"ford:attempt-1","owner":0,"pins":{"content":{"fingerprint":"sha256:f86b7663706df84888a1fe2157642931ebc844bbc887887ad293a48c8c884671","pack":"campaign"},"profile":"native","rules":"native-strategy-cx028-v1"},"source_revision":0,"units":[{"def":"campaign:unit/1","instance_id":"ford:attempt-1:azure-vanguard","life":14,"roster_id":"azure-vanguard"},{"def":"campaign:unit/2","instance_id":"ford:attempt-1:azure-scout","life":0,"roster_id":"azure-scout"}],"winner":0}"#;

fn sealed_provenance() -> ContentProvenance {
    ContentProvenance::from_value(json(
        r#"{"fingerprint":"sha256:f86b7663706df84888a1fe2157642931ebc844bbc887887ad293a48c8c884671","pack":"campaign"}"#,
    ))
    .unwrap()
}

fn make_roster() -> Roster {
    Roster::create(
        &json(ENTRIES_JSON),
        "native-strategy-cx028-v1",
        sealed_provenance(),
    )
    .unwrap()
}

#[test]
fn ordered_map_preserves_godot_insertion_semantics() {
    let mut map: OrderedMap<String, i64> = OrderedMap::new();
    map.insert("b".to_string(), 2);
    map.insert("a".to_string(), 1);
    map.insert("b".to_string(), 5);
    let keys: Vec<&String> = map.keys().collect();
    assert_eq!(keys, vec!["b", "a"]);
    assert_eq!(map.get(&"b".to_string()), Some(&5));
    assert_eq!(map.remove(&"b".to_string()), Some(5));
    let keys: Vec<&String> = map.keys().collect();
    assert_eq!(keys, vec!["a"]);

    let left = OrderedValue::object([("a", OrderedValue::Int(1)), ("b", OrderedValue::Int(2))]);
    let right = OrderedValue::object([("b", OrderedValue::Int(2)), ("a", OrderedValue::Int(1))]);
    assert_eq!(left, right);
    assert_exact_type_distinction();
}

fn assert_exact_type_distinction() {
    assert_ne!(json(r#"{"a":1}"#), json(r#"{"a":1.0}"#));
    assert_ne!(json(r#"[1]"#), json(r#"[1.0]"#));
    assert_ne!(OrderedValue::Bool(true), OrderedValue::Int(1));
}

#[test]
fn detached_values_only_accepts_finite_numbers() {
    assert!(values_only(&json(r#"{"a":[1,2.5,"x",true,null]}"#)));
    assert!(!values_only(&OrderedValue::Float(f64::NAN)));
    assert!(!values_only(&OrderedValue::Float(f64::INFINITY)));
}

#[test]
fn identity_boundaries_match_content_rules() {
    assert!(is_canonical_content_id("campaign:unit/12"));
    assert!(is_canonical_content_id("genesis:hero_class/1"));
    assert!(!is_canonical_content_id("campaign:unit/"));
    assert!(!is_canonical_content_id("Campaign:unit/1"));
    assert!(!is_canonical_content_id("campaign:unit/1x"));
    assert!(is_campaign_unit_definition("campaign:unit/3"));
    assert!(!is_campaign_unit_definition("genesis:unit/3"));
    assert!(is_allocated_id("formed-12", "formed-", 13));
    assert!(!is_allocated_id("formed-0", "formed-", 13));
    assert!(!is_allocated_id("formed-01", "formed-", 13));
    assert!(!is_allocated_id("formed-13", "formed-", 13));
    assert!(!is_allocated_id("formed-+1", "formed-", 13));
    let provenance = sealed_provenance();
    assert_eq!(provenance.pack(), "campaign");
    assert_eq!(
        provenance.fingerprint(),
        "sha256:f86b7663706df84888a1fe2157642931ebc844bbc887887ad293a48c8c884671"
    );
    assert!(ContentProvenance::from_value(json(r#"{"pack":"campaign"}"#)).is_err());
    assert!(
        ContentProvenance::from_value(json(r#"{"pack":"campaign","fingerprint":"x","extra":"y"}"#))
            .is_err()
    );
}

#[test]
fn canonical_json_matches_godot_observed_vectors() {
    assert_eq!(
        canonical_json(&json(r#"{"b":2,"a":1,"c":{"z":1,"y":[2,3]}}"#)),
        r#"{"a":1,"b":2,"c":{"y":[2,3],"z":1}}"#
    );
    assert_eq!(
        canonical_json(&json(r#"{"nested":{"k":"v"},"list":[{"b":1,"a":2}]}"#)),
        r#"{"list":[{"a":2,"b":1}],"nested":{"k":"v"}}"#
    );
    assert_eq!(canonical_json(&json("null")), "null");
    assert_eq!(canonical_json(&json("true")), "true");
    assert_eq!(canonical_json(&json("false")), "false");
    assert_eq!(canonical_json(&json("0")), "0");
    assert_eq!(canonical_json(&json("-1")), "-1");
    assert_eq!(
        canonical_json(&OrderedValue::String("a\"b\\c".to_string())),
        r#""a\"b\\c""#
    );
    assert_eq!(
        canonical_json(&OrderedValue::String("line\nfeed\ttab\rret".to_string())),
        r#""line\nfeed\ttab\rret""#
    );
    let controls = format!("{}\u{0001}\u{0002}\u{0008}\u{000c}\u{001f}", '\u{0000}');
    assert_eq!(
        canonical_json(&OrderedValue::String(controls)),
        "\"\u{0000}\u{0001}\u{0002}\\b\\f\u{001f}\""
    );
    for text in ["café", "•", "😀", "slash/solid", "\u{007f}"] {
        assert_eq!(
            canonical_json(&OrderedValue::String(text.to_string())),
            format!("\"{text}\"")
        );
    }
}

#[test]
fn canonical_json_floats_match_godot_default_and_full_precision() {
    let default_cases: &[(f64, &str)] = &[
        (1.0, "1.0"),
        (2.0, "2.0"),
        (0.5, "0.5"),
        (0.38, "0.38"),
        (100.0, "100.0"),
        (-0.0, "0.0"),
        (1.234567890123456, "1.23456789012346"),
        (std::f64::consts::PI, "3.14159265358979"),
        (123_456_789.123_456_79, "123456789.123457"),
        (-123_456_789_012_345.67, "-123456789012345.7"),
        (1_234_567_890_123_456.8, "1234567890123456.8"),
        (1e20, "100000000000000000000.0"),
        (1e-7, "0.0000001"),
        (1e-15, "0.000000000000001"),
        (1e-16, "0.0000000000000001"),
        (1e-31, "0.0000000000000000000000000000001"),
        (1e-32, "0.00000000000000000000000000000001"),
        (1e-33, "0.0"),
        (1.5e-31, "0.00000000000000000000000000000015"),
        (1.234567890123456e-30, "0.00000000000000000000000000000123"),
        (1.234567890123456e-31, "0.00000000000000000000000000000012"),
        (1.234567890123456e-32, "0.00000000000000000000000000000001"),
    ];
    for (number, expected) in default_cases {
        assert_eq!(
            canonical_json(&OrderedValue::Float(*number)),
            *expected,
            "default float {number:?}"
        );
    }
    let full_cases: &[(f64, &str)] = &[
        (1.0, "1.0"),
        (2.0, "2.0"),
        (0.5, "0.5"),
        (0.38, "0.38"),
        (100.0, "100.0"),
        (-0.0, "0.0"),
        (1e14, "100000000000000.0"),
        (1e15, "1e+15"),
        (1e20, "1e+20"),
        (1e-4, "0.0001"),
        (1e-5, "1e-05"),
        (1e-7, "1e-07"),
        (1e-16, "1e-16"),
        (1.234567890123456, "1.234567890123456"),
        (-123_456_789_012_345.67, "-123456789012345.67"),
    ];
    for (number, expected) in full_cases {
        assert_eq!(
            canonical_json_with(&OrderedValue::Float(*number), true),
            *expected,
            "full float {number:?}"
        );
    }
}

struct CaptureDigest(RefCell<String>);

const TEST_DIGEST: &str = "deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef";

impl Sha256Provider for CaptureDigest {
    fn sha256_hex(&self, text: &str) -> Result<String, String> {
        self.0.replace(text.to_string());
        Ok(TEST_DIGEST.to_string())
    }
}

#[test]
fn content_fingerprint_is_injected_and_uses_full_precision_text() {
    let digest = CaptureDigest(RefCell::new(String::new()));
    let snapshot = json(
        r#"{"pack":"campaign","version":"","build":null,"definitions":{"u":{"x":1.0,"y":0.38}}}"#,
    );
    let fingerprint = content_fingerprint(&snapshot, &digest).unwrap();
    assert_eq!(fingerprint, format!("sha256:{TEST_DIGEST}"));
    assert_eq!(
        digest.0.borrow().as_str(),
        r#"{"build":null,"definitions":{"u":{"x":1,"y":0.38}},"pack":"campaign","version":""}"#
    );
    let fixed = ClosureSha256(|text: &str| {
        assert_eq!(text, "x");
        "abc".to_string()
    });
    assert_eq!(fixed.sha256_hex("x"), Ok("abc".to_string()));
}

#[test]
fn roster_snapshot_and_apply_match_sealed_probe_vectors() {
    let mut roster = make_roster();
    assert_eq!(roster.snapshot(), json(INITIAL_ROSTER_JSON));
    assert_eq!(roster.revision(), 0);
    let outcome = json(FORD_OUTCOME_JSON);
    let receipt = roster.apply(&outcome).unwrap();
    assert_eq!(
        receipt.get("revision").and_then(OrderedValue::as_i64),
        Some(1)
    );
    assert_eq!(roster.revision(), 1, "apply advances the roster revision");
    assert_eq!(
        Some(roster.revision()),
        receipt.get("revision").and_then(OrderedValue::as_i64),
        "roster revision matches the published receipt"
    );
    assert_eq!(roster.snapshot(), json(FORD_ROSTER_JSON));
    assert_eq!(roster.apply(&outcome).unwrap(), receipt);
    assert_eq!(roster.revision(), 1, "exact retry advances no further");
}

#[test]
fn roster_apply_refuses_stale_conflicting_and_malformed_outcomes() {
    let mut roster = make_roster();
    let outcome = json(FORD_OUTCOME_JSON);
    let receipt = roster.apply(&outcome).unwrap();

    let conflicting = mutate(&outcome, |value| {
        set_path(value, &["units", "0", "life"], OrderedValue::Int(15));
    });
    assert_eq!(
        roster.apply(&conflicting).unwrap_err(),
        "conflicting encounter retry"
    );
    assert_eq!(
        roster.apply(&outcome).unwrap(),
        receipt,
        "exact retry returns the stored receipt"
    );

    let stale = mutate(&outcome, |value| {
        set_path(
            value,
            &["encounter_id"],
            OrderedValue::String("other".to_string()),
        );
    });
    assert_eq!(
        roster.apply(&stale).unwrap_err(),
        "stale revision, wrong pins or malformed outcome"
    );
    let malformed = OrderedValue::object([("encounter_id", OrderedValue::String(String::new()))]);
    assert_eq!(
        roster.apply(&malformed).unwrap_err(),
        "invalid outcome envelope"
    );

    let mut fresh = make_roster();
    let bad_pins = mutate(&outcome, |value| {
        set_path(
            value,
            &["pins", "profile"],
            OrderedValue::String("other".to_string()),
        );
    });
    assert_eq!(
        fresh.apply(&bad_pins).unwrap_err(),
        "stale revision, wrong pins or malformed outcome"
    );
    let bad_owner = mutate(&outcome, |value| {
        set_path(value, &["owner"], OrderedValue::Int(1));
    });
    assert_eq!(
        fresh.apply(&bad_owner).unwrap_err(),
        "stale revision, wrong pins or malformed outcome"
    );
    let bad_winner = mutate(&outcome, |value| {
        set_path(value, &["winner"], OrderedValue::Int(2));
    });
    assert_eq!(
        fresh.apply(&bad_winner).unwrap_err(),
        "stale revision, wrong pins or malformed outcome"
    );
    let empty_units = mutate(&outcome, |value| {
        set_path(value, &["units"], OrderedValue::Array(Vec::new()));
    });
    assert_eq!(
        fresh.apply(&empty_units).unwrap_err(),
        "stale revision, wrong pins or malformed outcome"
    );
    let duplicate_roster = mutate(&outcome, |value| {
        set_path(
            value,
            &["units", "1", "roster_id"],
            OrderedValue::String("azure-vanguard".to_string()),
        );
    });
    assert_eq!(
        fresh.apply(&duplicate_roster).unwrap_err(),
        "invalid mapped unit"
    );
    let wrong_def = mutate(&outcome, |value| {
        set_path(
            value,
            &["units", "0", "def"],
            OrderedValue::String("campaign:unit/2".to_string()),
        );
    });
    assert_eq!(
        fresh.apply(&wrong_def).unwrap_err(),
        "invalid mapped definition or life"
    );
    let over_life = mutate(&outcome, |value| {
        set_path(value, &["units", "0", "life"], OrderedValue::Int(21));
    });
    assert_eq!(
        fresh.apply(&over_life).unwrap_err(),
        "invalid mapped definition or life"
    );
}

#[test]
fn roster_create_rejects_malformed_entries_and_provenance() {
    let empty = OrderedValue::Array(Vec::new());
    assert_eq!(
        Roster::create(&empty, "rules", sealed_provenance()).unwrap_err(),
        "invalid roster values or rules pin"
    );
    let base = json(ENTRIES_JSON);
    let cases: Vec<(OrderedValue, &str)> = vec![
        (
            mutate(&base, |value| {
                set_path(value, &["1", "id"], json("\"azure-scout\""))
            }),
            "invalid or duplicate roster entry",
        ),
        (
            mutate(&base, |value| {
                set_path(value, &["0", "def"], json("\"genesis:unit/2\""))
            }),
            "invalid or duplicate roster entry",
        ),
        (
            mutate(&base, |value| {
                set_path(value, &["0", "definition", "extra"], json("1"))
            }),
            "unsupported authored definition field",
        ),
        (
            mutate(&base, |value| {
                set_path(value, &["0", "definition", "name"], json("\"\""))
            }),
            "invalid definition name",
        ),
        (
            mutate(&base, |value| {
                set_path(value, &["0", "definition", "flags"], json("1"))
            }),
            "invalid definition collection",
        ),
        (
            mutate(&base, |value| {
                set_path(value, &["0", "definition", "flags"], json("[1]"))
            }),
            "invalid definition item",
        ),
        (
            mutate(&base, |value| {
                set_path(value, &["0", "definition", "attack"], json("2.5"))
            }),
            "invalid definition number",
        ),
        (
            mutate(&base, |value| set_path(value, &["0", "life"], json("5"))),
            "invalid definition or life",
        ),
    ];
    for (entries, expected) in cases {
        assert_eq!(
            Roster::create(&entries, "rules", sealed_provenance()).unwrap_err(),
            expected
        );
    }
    let duplicate_def = json(
        r#"[{"id":"a","def":"campaign:unit/1","life":10,"definition":{"name":"A","life":10}},{"id":"b","def":"campaign:unit/1","life":10,"definition":{"name":"B","life":10}}]"#,
    );
    assert_eq!(
        Roster::create(&duplicate_def, "rules", sealed_provenance()).unwrap_err(),
        "invalid definition or life"
    );
    let other_provenance =
        ContentProvenance::from_value(json(r#"{"pack":"other","fingerprint":"opaque"}"#)).unwrap();
    assert_eq!(
        Roster::create(&base, "rules", other_provenance).unwrap_err(),
        "invalid roster values or rules pin"
    );
}

fn design_cases() -> Vec<(&'static str, OrderedValue, &'static str)> {
    let strategic = json(STRATEGIC_DESIGN);
    let contested = json(CONTESTED_DESIGN);
    let province = json(PROVINCE_DESIGN);
    vec![
        (
            "strategic",
            mutate(&strategic, |value| {
                set_path(value, &["buildings"], json("[]"))
            }),
            "Invalid catalogue or default recruit reference.",
        ),
        (
            "strategic",
            mutate(&strategic, |value| {
                set_path(
                    value,
                    &["buildings", "b"],
                    json(r#"{"name":"B","cost":1,"requires":[],"effect":"bogus","value":1}"#),
                );
            }),
            "Invalid building.",
        ),
        (
            "strategic",
            mutate(&strategic, |value| {
                set_path(
                    value,
                    &["buildings", "b"],
                    json(r#"{"name":"B","cost":1,"requires":["x"],"effect":"income","value":1}"#),
                );
            }),
            "Missing prerequisite.",
        ),
        (
            "strategic",
            mutate(&strategic, |value| {
                set_path(
                    value,
                    &["buildings"],
                    json(
                        r#"{"b1":{"name":"B1","cost":1,"requires":["b2"],"effect":"income","value":1},"b2":{"name":"B2","cost":1,"requires":["b1"],"effect":"income","value":1}}"#,
                    ),
                );
            }),
            "Cyclic prerequisites.",
        ),
        (
            "strategic",
            mutate(&strategic, |value| {
                set_path(
                    value,
                    &["buildings", "b"],
                    json(
                        r#"{"name":"B","cost":1,"requires":[],"effect":"recruit","value":"missing"}"#,
                    ),
                );
            }),
            "Invalid building recruit reference.",
        ),
        (
            "strategic",
            mutate(&strategic, |value| {
                set_path(
                    value,
                    &["buildings", "b"],
                    json(r#"{"name":"B","cost":1,"requires":[],"effect":"income","value":0}"#),
                );
            }),
            "Invalid building effect.",
        ),
        (
            "strategic",
            mutate(&strategic, |value| {
                set_path(
                    value,
                    &["recruits"],
                    json(r#"{"campaign:unit/1":{"cost":1,"requires":"missing"}}"#),
                );
            }),
            "Invalid recruit unlock.",
        ),
        (
            "contested",
            mutate(&contested, |value| set_path(value, &["id"], json("\"\""))),
            "Missing content identity/reference.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["policy"], json("null"))
            }),
            "Missing content collection.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["army_limit"], json("0"))
            }),
            "Invalid authored limit or service.",
        ),
        (
            "contested",
            mutate(&contested, |value| set_path(value, &["seed"], json("-1"))),
            "Invalid factions, objective or seed.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["objective"], json("\"home\""))
            }),
            "Objective must open under a rival.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["battlefield", "width"], json("1"))
            }),
            "Invalid battlefield size.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["deployment", "0"], json("[[0,0]]"))
            }),
            "Legal army plus garrison cannot deploy completely.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["deployment", "1", "0"], json("[0,0]"))
            }),
            "Invalid or overlapping deployment.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["factions", "crimson", "home"], json("\"missing\""))
            }),
            "Invalid faction/Home.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["provinces", "ford", "owner"], json("\"azure\""))
            }),
            "Opening Home must belong to its faction.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["provinces", "ford", "links"], json("\"x\""))
            }),
            "Invalid province.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["provinces", "ford", "point"], json("[1.5,0.5]"))
            }),
            "Invalid map point.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["provinces", "ford", "links"], json("[]"))
            }),
            "Graph links must be distinct and reciprocal.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(
                    value,
                    &["armies", "formed-1"],
                    json(r#"{"faction":"azure","province":"home","moves":1}"#),
                )
            }),
            "Reserved or empty army ID.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["armies", "azure-first", "moves"], json("2"))
            }),
            "Invalid opening army.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["definitions", "campaign:unit/1"], json("5"))
            }),
            "Invalid definition.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                remove_path(value, &["units", "0", "province"])
            }),
            "Invalid/duplicate opening unit identity.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                remove_path(value, &["definitions", "campaign:unit/1", "life"])
            }),
            "Invalid troop definitions.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(
                    value,
                    &["definitions", "campaign:unit/99"],
                    json(r#"{"name":"Bad","life":"x"}"#),
                )
            }),
            "Invalid definition.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["policy", "commands"], json("0"))
            }),
            "Invalid policy command bound.",
        ),
        (
            "contested",
            mutate(&contested, |value| {
                set_path(value, &["policy", "enemy"], json("-1"))
            }),
            "Invalid policy weight.",
        ),
        (
            "province",
            mutate(&province, |value| remove_path(value, &["province_rules"])),
            "Invalid province rules.",
        ),
        (
            "province",
            mutate(&province, |value| {
                remove_path(value, &["province_rules", "capture_loss"])
            }),
            "Invalid province rules.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(value, &["province_rules", "levels"], json("[0,0]"))
            }),
            "Invalid XP thresholds.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(
                    value,
                    &["province_rules", "stability"],
                    json("[[0,50],[50,101]]"),
                )
            }),
            "Invalid stability thresholds.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(value, &["province_rules", "stability"], json("[[1,50]]"))
            }),
            "Stability must cover zero.",
        ),
        (
            "province",
            mutate(&province, |value| {
                remove_path(value, &["province_rules", "policy", "site"])
            }),
            "Invalid province policy.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(value, &["factions", "azure", "crystals"], json("-1"))
            }),
            "Invalid crystal treasury.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(value, &["provinces", "ford", "terrain"], json("5"))
            }),
            "Invalid province context.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(value, &["provinces", "ford", "resource"], json("5"))
            }),
            "Invalid discovery definition.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(
                    value,
                    &["provinces", "ford", "resource", "threshold"],
                    json("200"),
                )
            }),
            "Invalid discovery threshold.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(
                    value,
                    &["provinces", "ford", "resource", "gold"],
                    json("-1"),
                )
            }),
            "Invalid resource yield.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(value, &["provinces", "ford", "site", "guards"], json("[]"))
            }),
            "Invalid site.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(
                    value,
                    &["provinces", "ford", "site", "guards"],
                    json(r#"["campaign:unit/999"]"#),
                )
            }),
            "Unknown site guard.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(
                    value,
                    &["provinces", "ford", "tribute"],
                    json(r#"{"gold":1,"crystals":"x"}"#),
                )
            }),
            "Invalid tribute.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(value, &["buildings", "farm", "district"], json("\"field\""))
            }),
            "Invalid district or facility yield.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(value, &["buildings", "farm", "terrains"], json("[1]"))
            }),
            "Invalid terrain eligibility.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(
                    value,
                    &["recruits"],
                    json(r#"{"campaign:unit/1":{"cost":1,"requires":"","crystals":-1}}"#),
                )
            }),
            "Invalid recruit price.",
        ),
        (
            "province",
            mutate(&province, |value| remove_path(value, &["equipment"])),
            "Missing hero/equipment catalogue.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(value, &["heroes", "warden", "gold"], json("-1"))
            }),
            "Invalid hero.",
        ),
        (
            "province",
            mutate(&province, |value| {
                remove_path(value, &["heroes", "warden", "faction_defs", "crimson"])
            }),
            "Missing faction hero definitions.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(
                    value,
                    &["heroes", "ranger", "faction_defs", "crimson"],
                    json("\"campaign:unit/3\""),
                )
            }),
            "Unknown or shared hero definition.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(value, &["equipment", "steel", "slot"], json("\"head\""))
            }),
            "Invalid equipment.",
        ),
        (
            "province",
            mutate(&province, |value| {
                set_path(value, &["units", "0", "province"], json("\"ford\""))
            }),
            "Duplicate identity or invalid troop control.",
        ),
    ]
}

#[test]
fn design_validation_matches_godot_baseline_and_mutations() {
    let strategic = json(STRATEGIC_DESIGN);
    let contested = json(CONTESTED_DESIGN);
    let province = json(PROVINCE_DESIGN);
    assert_eq!(strategic_definition_error(&strategic), None);
    assert_eq!(contested_definition_error(&contested), None);
    assert_eq!(province_definition_error(&province), None);
    assert_eq!(
        StrategicDesign::parse(strategic.clone()).unwrap().content(),
        &strategic
    );
    assert_eq!(
        ContestedDesign::parse(contested.clone()).unwrap().content(),
        &contested
    );
    assert_eq!(
        ProvinceDesign::parse(province.clone()).unwrap().content(),
        &province
    );
    assert_eq!(
        StrategicDesign::parse(json("null")).unwrap_err(),
        "Invalid catalogue or default recruit reference."
    );
    let detached_violation = OrderedValue::object([("bad", OrderedValue::Float(f64::NAN))]);
    assert_eq!(
        ContestedDesign::parse(detached_violation).unwrap_err(),
        "Content must contain detached values."
    );

    for (kind, value, expected) in design_cases() {
        let actual = match kind {
            "strategic" => strategic_definition_error(&value),
            "contested" => contested_definition_error(&value),
            "province" => province_definition_error(&value),
            _ => unreachable!(),
        };
        assert_eq!(actual, Some(expected), "{kind} case expected {expected}");
    }
}

#[test]
fn contested_state_validation_checks_opening_and_tampering() {
    let contested = json(CONTESTED_DESIGN);
    let opening = opening_contested_state(&contested);
    assert_eq!(contested_state_error(&contested, &opening), None);
    assert!(has_exact_keys(
        &opening,
        &[
            "round",
            "completed",
            "phase",
            "status",
            "rival_index",
            "rival_commands",
            "serial",
            "next_army",
            "next_unit",
            "factions",
            "provinces",
            "armies",
            "units",
            "casualties",
            "trace"
        ]
    ));
    assert_eq!(
        contested_state_error(
            &contested,
            &mutate(&opening, |value| { set_path(value, &["round"], json("0")) })
        ),
        Some("Impossible phase/counters or rival boundary.")
    );
    assert_eq!(
        contested_state_error(&contested, &json("null")),
        Some("Malformed strategic state.")
    );
    assert_eq!(
        contested_state_error(
            &contested,
            &mutate(&opening, |value| {
                set_path(
                    value,
                    &["factions", "azure", "services"],
                    json(r#"[{"round":1,"op":"recover","id":""}]"#),
                )
            })
        ),
        Some("Inconsistent service counter, building ledger or paid treasury.")
    );
}

#[test]
fn checkpoint_helpers_normalize_and_bound_values() {
    let raw = OrderedValue::object_from(vec![
        ("b".to_string(), OrderedValue::Float(1.0)),
        (
            "a".to_string(),
            OrderedValue::Array(vec![
                OrderedValue::Float(2.0),
                OrderedValue::Float(2.5),
                OrderedValue::Float(1_000_000_000_000.0),
                OrderedValue::Float(999_999_999_999.0),
                OrderedValue::Float(-0.0),
            ]),
        ),
        (
            "c".to_string(),
            OrderedValue::object([("d", OrderedValue::Bool(true))]),
        ),
    ]);
    let normalized = normalize(&raw);
    assert_eq!(
        canonical_json(&normalized),
        r#"{"a":[2,2.5,1000000000000.0,999999999999,0],"b":1,"c":{"d":true}}"#
    );
    let keys: Vec<&String> = normalized.as_object().unwrap().keys().collect();
    assert_eq!(keys, vec!["b", "a", "c"]);

    assert!(is_whole_between(&json("2"), 0, 5));
    assert!(is_whole_between(&json("2.0"), 0, 5));
    assert!(!is_whole_between(&json("2.5"), 0, 5));
    assert!(!is_whole_between(&json("true"), 0, 5));
    assert!(is_integer_between(&json("2"), 0, 5));
    assert!(!is_integer_between(&json("2.0"), 0, 5));

    let finish = |count: usize| {
        let mut commands = Vec::with_capacity(count);
        for _ in 0..count {
            commands.push(json(r#"{"op":"end_phase"}"#));
        }
        OrderedValue::object([
            ("op", OrderedValue::String("finish".to_string())),
            ("commands", OrderedValue::Array(commands)),
        ])
    };
    assert_eq!(replay_bounds_error(&json(r#"{"journal":[]}"#)), None);
    let mut events = Vec::new();
    for _ in 0..=MAX_EVENTS {
        events.push(json(r#"{"op":"command"}"#));
    }
    assert_eq!(
        replay_bounds_error(&OrderedValue::object([(
            "journal",
            OrderedValue::Array(events),
        )])),
        Some("Checkpoint command journal bound exceeded.")
    );
    assert_eq!(
        replay_bounds_error(&OrderedValue::object([(
            "journal",
            OrderedValue::Array(vec![finish(MAX_BATTLE_COMMANDS + 1)]),
        )])),
        Some("Invalid or oversized tactical transcript.")
    );
    let mut transcript_events = Vec::new();
    for _ in 0..=MAX_TACTICAL_COMMANDS / MAX_BATTLE_COMMANDS + 1 {
        transcript_events.push(finish(MAX_BATTLE_COMMANDS));
    }
    assert_eq!(
        replay_bounds_error(&OrderedValue::object([(
            "journal",
            OrderedValue::Array(transcript_events),
        )])),
        Some("Checkpoint transcript bound exceeded.")
    );
    let huge = OrderedValue::object([
        ("journal", OrderedValue::Array(Vec::new())),
        (
            "state",
            OrderedValue::String("x".repeat(MAX_COMPACT_LENGTH)),
        ),
    ]);
    assert_eq!(
        replay_bounds_error(&huge),
        Some("Checkpoint size bound exceeded.")
    );

    assert!(tactical_shape(&json(
        r#"{"op":"attack","unit":"u1","target":"u2","to":[1,2]}"#
    )));
    assert!(!tactical_shape(&json(r#"{"op":"attack","to":[1]}"#)));
    assert!(!tactical_shape(&json(r#"{"op":"attack","extra":"x"}"#)));
    assert!(!tactical_shape(&json(r#"{"op":"attack","unit":1}"#)));

    let envelope = json(
        r#"{"version":3.0,"mode":"contested","content":"c1","fingerprint":"opaque","state":{}}"#,
    );
    assert_eq!(envelope_key_count(&envelope), Some(5));
    assert!(version_matches(&envelope, 3));
    assert!(!version_matches(&envelope, 4));
    assert!(mode_matches(&envelope, "contested"));
    assert!(content_matches(&envelope, "c1"));
    assert!(fingerprint_matches(&envelope, "opaque"));
    assert!(!fingerprint_matches(&envelope, "other"));
}
