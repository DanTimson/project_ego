use ego_core::campaign::contested::ContestedModel;
use ego_core::campaign::encounter::{
    ReplayError, collect_contest, prepare_contest, prepare_open, replay_contest, run_auto_contest,
};
use ego_core::campaign::roster::Roster;
use ego_core::campaign::strategic::StrategicModel;
use ego_core::canonical::{Sha256Provider, canonical_json};
use ego_core::ordered::{OrderedMap, OrderedValue};

struct TestSha;

impl Sha256Provider for TestSha {
    fn sha256_hex(&self, text: &str) -> Result<String, String> {
        let mut out = String::with_capacity(64);
        for seed in [0xcbf29ce484222325u64, 0x84222325cbf29ce4u64] {
            let mut hash = seed;
            for byte in text.as_bytes() {
                hash ^= *byte as u64;
                hash = hash.wrapping_mul(0x100000001b3);
            }
            out.push_str(&format!(
                "{hash:016x}{:016x}{:016x}",
                hash.rotate_left(17),
                hash.rotate_left(31)
            ));
        }
        out.truncate(64);
        Ok(out)
    }
}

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

fn field<'a>(value: &'a OrderedValue, key: &str) -> &'a OrderedValue {
    value
        .get(key)
        .unwrap_or_else(|| panic!("missing field {key}"))
}

fn int_field(value: &OrderedValue, key: &str) -> i64 {
    field(value, key).as_i64().unwrap()
}

fn str_field<'a>(value: &'a OrderedValue, key: &str) -> &'a str {
    field(value, key).as_str().unwrap()
}

fn set_field(root: &mut OrderedValue, key: &str, value: OrderedValue) {
    root.as_object_mut().unwrap().insert(key.to_string(), value);
}

fn child_mut<'a>(current: &'a mut OrderedValue, key: &str) -> &'a mut OrderedValue {
    if let Ok(index) = key.parse::<usize>()
        && current.as_array().is_some()
    {
        return &mut current.as_array_mut().unwrap()[index];
    }
    current.get_mut(key).unwrap()
}

fn at(value: &OrderedValue, index: usize) -> &OrderedValue {
    &value.as_array().unwrap()[index]
}

fn set_path(root: &mut OrderedValue, path: &[&str], value: OrderedValue) {
    let (leaf, parents) = path.split_last().unwrap();
    let mut current = root;
    for key in parents {
        current = child_mut(current, key);
    }
    if let Ok(index) = leaf.parse::<usize>()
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
    if let Ok(index) = leaf.parse::<usize>()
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

const STRATEGIC_DESIGN: &str = r#"
{"id":"test-strategic-v1","rules":"test-rules-v1","recruit_def":"campaign:unit/1",
"definitions":{"campaign:unit/1":{"name":"Guard","life":10,"attack":5}},
"provinces":{"home":{"name":"Home","links":["ford"],"income":2},"ford":{"name":"Ford","links":["home"],"income":3}},
"buildings":{"market":{"name":"Market","cost":4,"requires":[],"effect":"income","value":2}},
"opening_gold":10,"turn_limit":5,"living_cap":4,"recovery_cost":3,"recovery_life":2,"recruit_cost":4,
"opening":[{"id":"a","def":"campaign:unit/1"}],
"deployment":[[0,0]],
"battlefield":{"width":2,"height":1}}
"#;

const CONTESTED_DESIGN: &str = r#"
{"id":"test-contested-v1","rules":"test-rules-v1","player":"azure","objective":"ford","seed":42,
"round_limit":5,"army_limit":2,"army_cap":2,"garrison_cap":1,
"battlefield":{"width":3,"height":2},
"deployment":[[[0,0],[1,0],[2,0]],[[0,1],[1,1],[2,1]]],
"recovery_cost":3,"recovery_life":2,"recruit_def":"campaign:unit/1",
"recruits":{"campaign:unit/1":{"cost":4,"requires":""}},
"buildings":{"market":{"name":"Market","cost":4,"requires":[],"effect":"income","value":2}},
"definitions":{"campaign:unit/1":{"name":"Guard","life":10,"attack":5}},
"factions":{"azure":{"name":"Azure","home":"home","gold":10},"crimson":{"name":"Crimson","home":"ford","gold":0}},
"policy":{"commands":4,"enemy":30,"neutral":20,"objective":50,"advance":10,"hold":0},
"provinces":{"home":{"name":"Home","links":["ford"],"owner":"azure","income":2,"point":[0.1,0.5]},"ford":{"name":"Ford","links":["home"],"owner":"crimson","income":3,"point":[0.9,0.5]}},
"armies":{"azure-first":{"faction":"azure","province":"home","moves":1},"crimson-first":{"faction":"crimson","province":"ford","moves":1}},
"units":[{"id":"azure-unit","def":"campaign:unit/1","faction":"azure","army":"azure-first","province":"home"},{"id":"crimson-unit","def":"campaign:unit/1","faction":"crimson","army":"crimson-first","province":"ford"}]}
"#;

const PROVINCE_DESIGN: &str = r#"
{"id":"test-province-v1","rules":"test-province-rules-v1","player":"azure","objective":"ford","seed":42,
"round_limit":5,"army_limit":1,"army_cap":2,"garrison_cap":1,
"battlefield":{"width":3,"height":2},
"deployment":[[[0,0],[1,0],[2,0]],[[0,1],[1,1],[2,1]]],
"recovery_cost":3,"recovery_life":2,"recruit_def":"campaign:unit/1","recruits":{},
"buildings":{"farm":{"name":"Farm","cost":2,"requires":[],"effect":"income","value":1,"district":"capital","crystals":0,"crystal_yield":1,"terrains":["Plains","Woodland"]}},
"definitions":{
"campaign:unit/1":{"name":"Guard","life":20,"attack":30},
"campaign:unit/2":{"name":"WardenBody","life":20,"attack":5},
"campaign:unit/3":{"name":"WardenA","life":20,"attack":5},
"campaign:unit/4":{"name":"WardenC","life":20,"attack":5},
"campaign:unit/5":{"name":"RangerBody","life":20,"attack":5},
"campaign:unit/6":{"name":"RangerA","life":20,"attack":5},
"campaign:unit/7":{"name":"RangerC","life":20,"attack":5},
"campaign:unit/8":{"name":"Weakling","life":2,"attack":1}},
"factions":{"azure":{"name":"Azure","home":"home","gold":10,"crystals":0},"crimson":{"name":"Crimson","home":"ford","gold":0,"crystals":0}},
"policy":{"commands":4,"enemy":30,"neutral":20,"objective":50,"advance":10,"hold":0},
"provinces":{
"home":{"name":"Home","links":["ford"],"owner":"azure","income":2,"point":[0.1,0.5],"terrain":"Plains","tier":"capital","stability":100,"crystals":1,"resource":{"name":"Seam","threshold":50,"gold":1,"crystals":1},"site":{"name":"Ruin","threshold":20,"guards":["campaign:unit/8"],"reward":{"gold":2,"crystals":1},"tribute":{"gold":1,"crystals":0}},"tribute":{"gold":1,"crystals":0}},
"ford":{"name":"Ford","links":["home"],"owner":"crimson","income":3,"point":[0.9,0.5],"terrain":"Woodland","tier":"village","stability":100,"crystals":0,"resource":{"name":"Seam","threshold":50,"gold":1,"crystals":1},"site":{},"tribute":{"gold":1,"crystals":0}}},
"armies":{"azure-first":{"faction":"azure","province":"home","moves":1},"crimson-first":{"faction":"crimson","province":"ford","moves":1}},
"units":[{"id":"azure-unit","def":"campaign:unit/1","faction":"azure","army":"azure-first","province":"home"},{"id":"crimson-unit","def":"campaign:unit/1","faction":"crimson","army":"crimson-first","province":"ford"}],
"province_rules":{"explore":50,"capture_loss":30,"recovery":10,"stability":[[0,50],[50,100]],"xp":5,"levels":[0,5],"level_attack":3,"policy":{"explore":0,"site":0,"travel":0,"service":0}},
"heroes":{"warden":{"name":"Warden","def":"campaign:unit/2","gold":8,"crystals":2,"faction_defs":{"azure":"campaign:unit/3","crimson":"campaign:unit/4"}},"ranger":{"name":"Ranger","def":"campaign:unit/5","gold":8,"crystals":2,"faction_defs":{"azure":"campaign:unit/6","crimson":"campaign:unit/7"}}},
"equipment":{"steel":{"name":"Steel","slot":"hand","stat":"attack","value":4,"gold":4,"crystals":1}}}
"#;

#[test]
fn strategic_create_build_travel_abandon_and_checkpoint_rules() {
    let sha = TestSha;
    let content = json(STRATEGIC_DESIGN);
    let mut model = StrategicModel::create(content.clone(), &sha).unwrap();
    assert_eq!(int_field(&model.snapshot(), "turn"), 0);
    assert_eq!(int_field(&model.snapshot(), "gold"), 10);
    assert_eq!(
        model.query("travel", "keep").unwrap_err(),
        "Choose an adjacent province."
    );
    assert_eq!(
        model.query("recover", "").unwrap_err(),
        "No wounded survivors to heal. Casualties cannot recover."
    );
    assert!(
        model
            .build("missing")
            .get("ok")
            .and_then(OrderedValue::as_bool)
            == Some(false)
    );
    let built = model.build("market");
    assert_eq!(built.get("ok").and_then(OrderedValue::as_bool), Some(true));
    let snapshot = model.snapshot();
    assert_eq!(int_field(&snapshot, "turn"), 1);
    assert_eq!(int_field(&snapshot, "gold"), 8);
    assert_eq!(model.province_income("home"), 4);
    // Encounter open is atomic and blocks checkpointing until abandoned.
    let opened = model.travel("ford", &sha);
    assert_eq!(opened.get("ok").and_then(OrderedValue::as_bool), Some(true));
    assert!(opened.get("encounter_request").is_some());
    assert!(model.in_battle());
    assert_eq!(
        model
            .checkpoint()
            .get("reason")
            .and_then(OrderedValue::as_str),
        Some("Checkpoint is available only on the strategic map.")
    );
    assert_eq!(
        model.query("travel", "home").unwrap_err(),
        "Return from the current encounter first."
    );
    let token = model.pending.as_ref().unwrap().encounter_id.clone();
    let abandoned = model.abandon(&token);
    assert_eq!(
        abandoned.get("ok").and_then(OrderedValue::as_bool),
        Some(true)
    );
    assert!(!model.in_battle());
    let checkpoint = model.checkpoint();
    assert_eq!(
        checkpoint.get("ok").and_then(OrderedValue::as_bool),
        Some(true)
    );
    let data = checkpoint.get("data").unwrap().clone();
    let restored = StrategicModel::restore(content.clone(), &data, &sha).unwrap();
    assert_eq!(restored.snapshot(), model.snapshot());
    assert_eq!(restored.checkpoint().get("data"), Some(&data));

    // Envelope and state tampering is refused atomically with stable reasons.
    let mut bad = data.clone();
    set_field(
        &mut bad,
        "fingerprint",
        OrderedValue::String("forged".into()),
    );
    assert_eq!(
        StrategicModel::restore(content.clone(), &bad, &sha).unwrap_err(),
        "Checkpoint content does not match this authored campaign."
    );
    let mut bad = data.clone();
    set_path(&mut bad, &["state", "gold"], OrderedValue::Int(10000));
    assert_eq!(
        StrategicModel::restore(content.clone(), &bad, &sha).unwrap_err(),
        "Gold exceeds the campaign income range."
    );
    let mut bad = data.clone();
    set_path(&mut bad, &["members", "0", "life"], OrderedValue::Int(11));
    assert_eq!(
        StrategicModel::restore(content.clone(), &bad, &sha).unwrap_err(),
        "Invalid roster life."
    );
    let mut bad = data.clone();
    set_path(
        &mut bad,
        &["state", "position"],
        OrderedValue::String("ford".into()),
    );
    assert_eq!(
        StrategicModel::restore(content.clone(), &bad, &sha).unwrap_err(),
        "A Home action cannot finish at another province."
    );
    let mut bad = data.clone();
    set_path(&mut bad, &["state", "turn"], OrderedValue::Int(0));
    assert_eq!(
        StrategicModel::restore(content.clone(), &bad, &sha).unwrap_err(),
        "Unknown, duplicate or inconsistent construction."
    );

    // Legacy v1 checkpoint conversion through legacy_v1 definition.
    let mut legacy_content = json(STRATEGIC_DESIGN);
    set_field(&mut legacy_content, "legacy_v1", {
        let mut legacy = json(STRATEGIC_DESIGN);
        set_field(
            &mut legacy,
            "id",
            OrderedValue::String("test-legacy-v1".into()),
        );
        legacy
    });
    let legacy_def = field(&legacy_content, "legacy_v1").clone();
    let legacy_fingerprint = sha.sha256_hex(&canonical_json(&legacy_def)).unwrap();
    let legacy_data = json(&format!(
        r#"{{"version":1,"content":"test-legacy-v1","fingerprint":"{}","state":{{"position":"home","owned":["home"],"turn":1,"gold":8,"status":"active","next_recruit":1,"battle_serial":0}},"members":[{{"id":"a","def":"campaign:unit/1","life":10}}]}}"#,
        legacy_fingerprint
    ));
    let restored = StrategicModel::restore(legacy_content.clone(), &legacy_data, &sha).unwrap();
    let snapshot = restored.snapshot();
    assert_eq!(int_field(&snapshot, "turn"), 1);
    assert!(field(&snapshot, "buildings").as_array().unwrap().is_empty());
    assert!(
        field(&snapshot, "recruit_turns")
            .as_array()
            .unwrap()
            .is_empty()
    );
    let fresh = json(STRATEGIC_DESIGN);
    assert_eq!(
        StrategicModel::restore(fresh, &legacy_data, &sha).unwrap_err(),
        "Unsupported checkpoint version."
    );
}

#[test]
fn strategic_crafted_wound_restores_and_services_commit() {
    let sha = TestSha;
    let content = json(STRATEGIC_DESIGN);
    let model = StrategicModel::create(content.clone(), &sha).unwrap();
    let mut data = model.checkpoint().get("data").unwrap().clone();
    set_path(&mut data, &["state", "turn"], OrderedValue::Int(1));
    set_path(&mut data, &["members", "0", "life"], OrderedValue::Int(5));
    let mut restored = StrategicModel::restore(content.clone(), &data, &sha).unwrap();
    let recovered = restored.recover(&sha);
    assert_eq!(
        recovered.get("ok").and_then(OrderedValue::as_bool),
        Some(true)
    );
    let snapshot = restored.snapshot();
    assert_eq!(int_field(&snapshot, "turn"), 2);
    assert_eq!(int_field(&snapshot, "gold"), 9);
    let entries = field(field(&snapshot, "roster"), "entries");
    assert_eq!(int_field(field(entries, "a"), "life"), 7);
    assert_eq!(
        recovered.get("reason").and_then(OrderedValue::as_str),
        Some("Paid recovery at Home. Turn 2; income +2.")
    );
    let recruited = restored.recruit("", &sha);
    assert_eq!(
        recruited.get("ok").and_then(OrderedValue::as_bool),
        Some(true)
    );
    let snapshot = restored.snapshot();
    assert_eq!(int_field(&snapshot, "next_recruit"), 2);
    assert_eq!(int_field(&snapshot, "gold"), 7);
    let entries = field(field(&snapshot, "roster"), "entries");
    assert_eq!(int_field(field(entries, "recruit-1"), "life"), 10);
    assert!(
        restored
            .checkpoint()
            .get("ok")
            .and_then(OrderedValue::as_bool)
            == Some(true)
    );
    assert_eq!(
        StrategicModel::restore(
            content,
            &restored.checkpoint().get("data").unwrap().clone(),
            &sha
        )
        .unwrap()
        .snapshot(),
        restored.snapshot()
    );
}

#[test]
fn contested_services_policy_contest_abandon_and_concede_restore() {
    let sha = TestSha;
    let content = json(CONTESTED_DESIGN);
    let mut model = ContestedModel::create(content.clone(), &sha).unwrap();
    assert!(model.active_faction_name() == "azure");
    assert_eq!(
        model.members_ids("azure-first", ""),
        vec!["azure-unit".to_string()]
    );
    assert_eq!(model.field_at("home"), "azure-first");
    assert_eq!(model.army_count("azure"), 1);

    let built = model.execute(&json(r#"{"op":"build","id":"market"}"#), &sha);
    assert_eq!(built.get("ok").and_then(OrderedValue::as_bool), Some(true));
    let snapshot = model.snapshot();
    assert_eq!(
        int_field(field(field(&snapshot, "factions"), "azure"), "gold"),
        6
    );
    assert_eq!(
        field(field(field(&snapshot, "provinces"), "home"), "buildings")
            .get("market")
            .and_then(OrderedValue::as_i64),
        Some(1)
    );
    assert_eq!(
        field(&snapshot, "trace").as_array().unwrap()[0].as_str(),
        Some("azure {\"id\":\"market\",\"op\":\"build\"}")
    );

    // Visible-state policy is deterministic and consumes no state or RNG.
    let mut policy_model = ContestedModel::create(content.clone(), &sha).unwrap();
    set_field(
        &mut policy_model.state,
        "phase",
        OrderedValue::String("rival".into()),
    );
    set_field(&mut policy_model.state, "rival_index", OrderedValue::Int(0));
    let before = policy_model.snapshot();
    let first = policy_model.choose_policy_public("crimson", &sha);
    let second = policy_model.choose_policy_public("crimson", &sha);
    assert_eq!(first, second);
    assert_eq!(
        first,
        json(r#"{"op":"travel","army":"crimson-first","to":"home"}"#)
    );
    assert_eq!(policy_model.snapshot(), before);

    // Player attack opens a pending encounter; abandon preserves everything but serial.
    let attack = model.execute(
        &json(r#"{"op":"travel","army":"azure-first","to":"ford"}"#),
        &sha,
    );
    assert_eq!(attack.get("ok").and_then(OrderedValue::as_bool), Some(true));
    assert!(attack.get("encounter_request").is_some());
    assert_eq!(
        model
            .contest()
            .get("attacker_side")
            .and_then(OrderedValue::as_i64),
        Some(0)
    );
    let token = model.pending.as_ref().unwrap().encounter_id.clone();
    assert!(model.checkpoint().get("ok").and_then(OrderedValue::as_bool) == Some(false));
    let abandoned = model.abandon(&token, &sha);
    assert_eq!(
        abandoned.get("ok").and_then(OrderedValue::as_bool),
        Some(true)
    );
    assert!(!model.in_battle_public());
    let snapshot = model.snapshot();
    assert_eq!(int_field(&snapshot, "serial"), 1);
    assert_eq!(
        str_field(field(field(&snapshot, "provinces"), "ford"), "owner"),
        "crimson"
    );
    assert_eq!(
        int_field(field(field(&snapshot, "units"), "azure-unit"), "life"),
        10
    );
    assert_eq!(
        int_field(field(field(&snapshot, "armies"), "azure-first"), "moves"),
        1
    );

    // End Turn: crimson attacks Home, suspends for interactive defense.
    let end = model.execute(&json(r#"{"op":"end_turn"}"#), &sha);
    assert_eq!(end.get("ok").and_then(OrderedValue::as_bool), Some(true));
    assert!(end.get("encounter_request").is_some());
    assert_eq!(
        model.snapshot().get("phase").and_then(OrderedValue::as_str),
        Some("rival")
    );
    assert!(model.in_battle_public());
    assert_eq!(
        model
            .contest()
            .get("defense")
            .and_then(OrderedValue::as_bool),
        Some(true)
    );
    assert!(model.checkpoint().get("ok").and_then(OrderedValue::as_bool) == Some(false));
    assert_eq!(
        model
            .abandon("__other__", &sha)
            .get("reason")
            .and_then(OrderedValue::as_str),
        Some("Only a player attack may be abandoned; defense must resolve or concede.")
    );

    let conceded = model.concede(&sha);
    assert_eq!(
        conceded.get("ok").and_then(OrderedValue::as_bool),
        Some(true)
    );
    let snapshot = model.snapshot();
    assert_eq!(str_field(&snapshot, "status"), "defeat");
    assert_eq!(str_field(&snapshot, "phase"), "complete");
    assert_eq!(
        str_field(field(field(&snapshot, "provinces"), "home"), "owner"),
        "crimson"
    );
    assert_eq!(
        int_field(field(field(&snapshot, "casualties"), "azure-unit"), "life"),
        0
    );
    assert!(!field(&snapshot, "units").get("azure-unit").is_some());
    assert!(!field(&snapshot, "armies").get("azure-first").is_some());
    assert_eq!(
        int_field(field(field(&snapshot, "units"), "crimson-unit"), "life"),
        10
    );
    let checkpoint = model.checkpoint();
    assert_eq!(
        checkpoint.get("ok").and_then(OrderedValue::as_bool),
        Some(true)
    );
    let data = checkpoint.get("data").unwrap().clone();
    let restored = ContestedModel::from_checkpoint(content.clone(), &data, &sha).unwrap();
    assert_eq!(restored.snapshot(), model.snapshot());
    let mut bad = data.clone();
    set_path(
        &mut bad,
        &["state", "provinces", "home", "owner"],
        OrderedValue::String("missing".into()),
    );
    assert_eq!(
        ContestedModel::from_checkpoint(content.clone(), &bad, &sha).unwrap_err(),
        "Invalid control or buildings."
    );
    let mut bad = data.clone();
    set_path(
        &mut bad,
        &["state", "units", "crimson-unit", "life"],
        OrderedValue::Int(11),
    );
    assert_eq!(
        ContestedModel::from_checkpoint(content.clone(), &bad, &sha).unwrap_err(),
        "Invalid unit values."
    );
    let mut bad = data.clone();
    set_field(&mut bad, "mode", OrderedValue::String("native".into()));
    assert_eq!(
        ContestedModel::from_checkpoint(content.clone(), &bad, &sha).unwrap_err(),
        "Wrong mode, version or content fingerprint."
    );
}

#[test]
fn province_redaction_decisions_site_battle_and_v4_replay() {
    let sha = TestSha;
    let content = json(PROVINCE_DESIGN);
    let mut model = ContestedModel::create(content.clone(), &sha).unwrap();

    let azure_view = model.faction_view_value("azure");
    let azure_home = field(field(&azure_view, "provinces"), "home");
    assert_eq!(str_field(azure_home, "visibility"), "current");
    assert_eq!(str_field(azure_home, "terrain"), "Plains");
    let crimson_view = model.faction_view_value("crimson");
    let crimson_home = field(field(&crimson_view, "provinces"), "home");
    assert_eq!(str_field(crimson_home, "visibility"), "frontier");
    assert!(!crimson_home.has_key("terrain"));

    let explored = model.execute(&json(r#"{"op":"explore","army":"azure-first"}"#), &sha);
    assert_eq!(
        explored.get("ok").and_then(OrderedValue::as_bool),
        Some(true)
    );
    let knowledge = field(
        field(field(&model.snapshot(), "knowledge"), "azure"),
        "home",
    )
    .clone();
    assert_eq!(int_field(&knowledge, "progress"), 50);
    assert_eq!(
        knowledge.get("resource").and_then(OrderedValue::as_bool),
        Some(true)
    );
    assert_eq!(
        knowledge.get("site").and_then(OrderedValue::as_bool),
        Some(true)
    );

    let end_turn = model.execute(&json(r#"{"op":"end_turn"}"#), &sha);
    assert_eq!(
        end_turn.get("ok").and_then(OrderedValue::as_bool),
        Some(true)
    );
    let snapshot = model.snapshot();
    assert_eq!(int_field(&snapshot, "round"), 2);
    let azure_faction = field(field(&snapshot, "factions"), "azure");
    assert_eq!(int_field(azure_faction, "gold"), 13);
    assert_eq!(int_field(azure_faction, "crystals"), 2);
    assert_eq!(field(&snapshot, "money_log").as_array().unwrap().len(), 2);

    let site = model.execute(&json(r#"{"op":"site","army":"azure-first"}"#), &sha);
    assert_eq!(site.get("ok").and_then(OrderedValue::as_bool), Some(true));
    let choice = model.decision();
    assert_eq!(str_field(&choice, "kind"), "site");
    assert_eq!(
        choice.get("negotiate").and_then(OrderedValue::as_bool),
        Some(true)
    );
    let token = str_field(&choice, "token").to_string();
    assert!(token.starts_with("1:"));
    assert_eq!(int_field(&choice, "attempt"), 1);
    let stale = model.execute(
        &json(r#"{"op":"decide","choice":"fight","token":"stale"}"#),
        &sha,
    );
    assert_eq!(
        stale.get("reason").and_then(OrderedValue::as_str),
        Some("Stale encounter terms; position, control or funds changed.")
    );
    let fight = model.execute(
        &OrderedValue::object([
            ("op", OrderedValue::String("decide".into())),
            ("choice", OrderedValue::String("fight".into())),
            ("token", OrderedValue::String(token)),
        ]),
        &sha,
    );
    assert_eq!(fight.get("ok").and_then(OrderedValue::as_bool), Some(true));
    assert!(fight.get("encounter_request").is_some());
    assert_eq!(
        model.contest().get("kind").and_then(OrderedValue::as_str),
        Some("site")
    );

    let resolved = model.auto_contest_public(&sha);
    assert_eq!(
        resolved.get("ok").and_then(OrderedValue::as_bool),
        Some(true)
    );
    let snapshot = model.snapshot();
    let home = field(field(&snapshot, "provinces"), "home");
    assert_eq!(str_field(field(home, "site"), "status"), "cleared");
    assert_eq!(str_field(field(home, "site"), "resolved_by"), "azure");
    assert_eq!(
        int_field(field(field(&snapshot, "factions"), "azure"), "gold"),
        15
    );
    assert_eq!(
        int_field(field(field(&snapshot, "factions"), "azure"), "crystals"),
        3
    );
    assert_eq!(
        str_field(at(field(&snapshot, "outcomes"), 0), "decision"),
        "win"
    );

    let checkpoint = model.checkpoint();
    assert_eq!(
        checkpoint.get("ok").and_then(OrderedValue::as_bool),
        Some(true)
    );
    let data = checkpoint.get("data").unwrap().clone();
    assert_eq!(int_field(&data, "version"), 4);
    let journal = field(&data, "journal").as_array().unwrap();
    assert_eq!(journal.len(), 5);
    assert_eq!(
        journal
            .last()
            .unwrap()
            .get("op")
            .and_then(OrderedValue::as_str),
        Some("finish")
    );
    let restored = ContestedModel::from_checkpoint(content.clone(), &data, &sha).unwrap();
    assert_eq!(restored.snapshot(), model.snapshot());
    assert_eq!(restored.journal(), model.journal());

    // Tampered state/journal must fail replay through production guards.
    let mut bad = data.clone();
    set_path(
        &mut bad,
        &["state", "units", "azure-unit", "life"],
        OrderedValue::Int(999),
    );
    assert_eq!(
        ContestedModel::from_checkpoint(content.clone(), &bad, &sha).unwrap_err(),
        "Checkpoint state disagrees with legal command replay."
    );
    let mut bad = data.clone();
    remove_path(&mut bad, &["journal", "4"]);
    assert_eq!(
        ContestedModel::from_checkpoint(content.clone(), &bad, &sha).unwrap_err(),
        "Checkpoint state disagrees with legal command replay."
    );
    let mut bad = data.clone();
    field_mut(&mut bad, "journal")
        .as_array_mut()
        .unwrap()
        .push(json(
            r#"{"op":"command","command":{"op":"buy","id":"unknown"}}"#,
        ));
    assert_eq!(
        ContestedModel::from_checkpoint(content.clone(), &bad, &sha).unwrap_err(),
        "Checkpoint contains an illegal transition."
    );
    let mut bad = data.clone();
    set_field(
        &mut bad,
        "fingerprint",
        OrderedValue::String("forged".into()),
    );
    assert_eq!(
        ContestedModel::from_checkpoint(content.clone(), &bad, &sha).unwrap_err(),
        "Malformed or cross-content province checkpoint."
    );
}

fn field_mut<'a>(value: &'a mut OrderedValue, key: &str) -> &'a mut OrderedValue {
    value.get_mut(key).unwrap()
}

#[test]
fn encounter_replay_and_collection_validate_identity_and_transcript() {
    let sha = TestSha;
    let mut definitions: OrderedMap<String, OrderedValue> = OrderedMap::new();
    definitions.insert(
        "campaign:unit/1".into(),
        json(r#"{"name":"Striker","life":20,"attack":40}"#),
    );
    definitions.insert(
        "campaign:unit/2".into(),
        json(r#"{"name":"Target","life":4,"attack":1}"#),
    );
    let entries = json(
        r#"[{"id":"a","def":"campaign:unit/1","life":20,"definition":{"name":"Striker","life":20,"attack":40}},{"id":"b","def":"campaign:unit/2","life":4,"definition":{"name":"Target","life":4,"attack":1}}]"#,
    );
    let rules = "test-rules-v1";
    let mappings = json(
        r#"[{"a":{"instance_id":"e1:a","at":[0,0]}},{"b":{"instance_id":"e1:b","at":[1,0]}}]"#,
    );
    let battlefield = json(r#"{"width":3,"height":2}"#);
    let side_names = json(r#"["Azure","Crimson"]"#);
    let prepared = prepare_contest(
        &entries,
        rules,
        "e1",
        7,
        &mappings,
        &battlefield,
        0,
        &side_names,
        &sha,
    )
    .unwrap();
    assert_eq!(prepared.binding.members.len(), 2);
    let outcome = run_auto_contest(&prepared.binding).unwrap();
    assert_eq!(outcome.winner, 0);
    assert_eq!(outcome.units.len(), 2);
    assert!(!outcome.commands.is_empty());
    let replayed = replay_contest(&prepared.binding, &outcome.commands).unwrap();
    assert_eq!(replayed.winner, outcome.winner);
    assert_eq!(replayed.units, outcome.units);
    let mut tampered = outcome.commands.clone();
    tampered.push(json(r#"{"op":"attack","unit":"missing","target":"e1:b"}"#));
    assert!(matches!(
        replay_contest(&prepared.binding, &tampered),
        Err(ReplayError::IllegalTranscript)
    ));
    let mut bad_shape = outcome.commands.clone();
    bad_shape.push(json(r#"{"op":"move","unit":"e1:a","to":[0,0,0]}"#));
    assert!(matches!(
        replay_contest(&prepared.binding, &bad_shape),
        Err(ReplayError::IllegalTranscript)
    ));
    // Empty/malformed detached observation is refused by collection validation.
    assert_eq!(
        collect_contest(&prepared.binding, &json(r#"{}"#)).unwrap_err(),
        "encounter unfinished, halted or changed"
    );

    // Standalone open validates roster snapshot pins through injected provenance.
    let mut roster_defs: OrderedMap<String, OrderedValue> = OrderedMap::new();
    roster_defs.insert(
        "campaign:unit/1".into(),
        json(r#"{"name":"Striker","life":20,"attack":40}"#),
    );
    let provenance =
        ego_core::campaign::encounter::provider_provenance(&roster_defs, &sha).unwrap();
    let roster = Roster::create(
        &json(
            r#"[{"id":"a","def":"campaign:unit/1","life":20,"definition":{"name":"Striker","life":20,"attack":40}}]"#,
        ),
        rules,
        provenance,
    )
    .unwrap();
    let source = roster.snapshot();
    let mapping = json(r#"{"a":{"instance_id":"e1:a","at":[0,0]}}"#);
    let enemies = json(r#"[{"id":"e1:b","name":"Target","at":[1,0],"life":4,"attack":1}]"#);
    let opened = prepare_open(
        &source,
        "e1",
        7,
        &mapping,
        &battlefield,
        &enemies,
        0,
        &side_names,
        &sha,
    );
    assert!(opened.is_ok());
    let mut bad_source = source.clone();
    set_path(
        &mut bad_source,
        &["pins", "content", "fingerprint"],
        OrderedValue::String("sha256:wrong".into()),
    );
    assert_eq!(
        prepare_open(
            &bad_source,
            "e1",
            7,
            &mapping,
            &battlefield,
            &enemies,
            0,
            &side_names,
            &sha,
        )
        .unwrap_err(),
        "invalid source snapshot or pins"
    );
}

struct ToggleSha {
    fail: std::cell::Cell<bool>,
}

impl Sha256Provider for ToggleSha {
    fn sha256_hex(&self, text: &str) -> Result<String, String> {
        if self.fail.get() {
            Err("digest provider failed".to_string())
        } else {
            TestSha.sha256_hex(text)
        }
    }
}

struct BadSha;

impl Sha256Provider for BadSha {
    fn sha256_hex(&self, _text: &str) -> Result<String, String> {
        Ok("not-a-sha256-digest".to_string())
    }
}

#[test]
fn failed_provider_and_same_id_content_changes_refuse_before_publication() {
    let failing = ToggleSha {
        fail: std::cell::Cell::new(true),
    };
    assert!(StrategicModel::create(json(STRATEGIC_DESIGN), &failing).is_err());
    assert!(ContestedModel::create(json(CONTESTED_DESIGN), &failing).is_err());
    assert!(ContestedModel::create(json(PROVINCE_DESIGN), &failing).is_err());
    assert!(StrategicModel::create(json(STRATEGIC_DESIGN), &BadSha).is_err());
    assert!(ContestedModel::create(json(PROVINCE_DESIGN), &BadSha).is_err());

    let good = ToggleSha {
        fail: std::cell::Cell::new(false),
    };
    let mut province = ContestedModel::create(json(PROVINCE_DESIGN), &good).unwrap();
    let explore = json(r#"{"op":"explore","army":"azure-first"}"#);
    assert_eq!(
        province
            .execute(&explore, &good)
            .get("ok")
            .and_then(OrderedValue::as_bool),
        Some(true)
    );
    assert_eq!(
        province
            .execute(&json(r#"{"op":"end_turn"}"#), &good)
            .get("ok")
            .and_then(OrderedValue::as_bool),
        Some(true)
    );
    assert_eq!(
        province
            .execute(&json(r#"{"op":"site","army":"azure-first"}"#), &good)
            .get("ok")
            .and_then(OrderedValue::as_bool),
        Some(true)
    );
    let decision = province.decision();
    let token = decision
        .get("token")
        .and_then(OrderedValue::as_str)
        .unwrap()
        .to_string();
    let decide = OrderedValue::object([
        ("op", OrderedValue::String("decide".to_string())),
        ("choice", OrderedValue::String("withdraw".to_string())),
        ("token", OrderedValue::String(token)),
    ]);
    let before = province.snapshot();
    good.fail.set(true);
    assert!(province.query(&decide, &good).is_err());
    let refused = province.execute(&decide, &good);
    assert_eq!(
        refused.get("ok").and_then(OrderedValue::as_bool),
        Some(false)
    );
    assert_eq!(province.snapshot(), before);
    assert!(
        !province
            .decision()
            .as_object()
            .is_some_and(|map| map.is_empty())
    );
    good.fail.set(false);
    assert_eq!(
        province
            .execute(&decide, &good)
            .get("ok")
            .and_then(OrderedValue::as_bool),
        Some(true)
    );

    // Same content ID with a changed definition fingerprint is refused.
    let sha = TestSha;
    let mut contested = ContestedModel::create(json(CONTESTED_DESIGN), &sha).unwrap();
    let save = contested.checkpoint();
    assert_eq!(save.get("ok").and_then(OrderedValue::as_bool), Some(true));
    let data = save.get("data").unwrap().clone();
    let mut changed = json(CONTESTED_DESIGN);
    set_field(&mut changed, "round_limit", OrderedValue::Int(6));
    assert!(ContestedModel::from_checkpoint(changed, &data, &sha).is_err());
    assert!(ContestedModel::from_checkpoint(json(CONTESTED_DESIGN), &data, &sha).is_ok());
    let _ = contested.execute(&json(r#"{"op":"build","id":"market"}"#), &sha);
}
