//! Genesis ordinary survivor medal rules (CX-043 P1).
//!
//! Ported from `medal_progression.gd`: validation, nomination order,
//! exclusive deterministic draws, per-battle/lifetime limits, effects and
//! history.

use crate::ordered::{OrderedMap, OrderedValue};
use crate::progression::rng::{GodotRng, medal_rng_seed};

pub struct MedalOutcome {
    pub result: OrderedValue,
    pub unit: Option<OrderedValue>,
}

fn fail(message: &str) -> MedalOutcome {
    MedalOutcome {
        result: OrderedValue::object([
            ("ok", OrderedValue::Bool(false)),
            ("error", OrderedValue::String(message.to_string())),
        ]),
        unit: None,
    }
}

fn ok_result(message: OrderedValue, unit: OrderedValue) -> MedalOutcome {
    MedalOutcome {
        result: message,
        unit: Some(unit),
    }
}

const E1: [(&str, i64); 3] = [("attack", 1), ("morale", 4), ("gold_upkeep", 3)];
const E2: [(&str, i64); 5] = [
    ("defence", 1),
    ("counter", 1),
    ("life", 4),
    ("max_life", 4),
    ("gold_upkeep", 4),
];
const E8: [(&str, i64); 6] = [
    ("attack", 2),
    ("counter", 2),
    ("defence", 1),
    ("ranged_defence", 1),
    ("resist", 1),
    ("gold_upkeep", 10),
];
const E10: [(&str, i64); 6] = [
    ("attack", 2),
    ("counter", 1),
    ("morale", 3),
    ("life", 5),
    ("max_life", 5),
    ("gold_upkeep", 10),
];
const E11: [(&str, i64); 3] = [
    ("ranged_defence", 2),
    ("max_stamina", 2),
    ("gold_upkeep", 3),
];
const E12: [(&str, i64); 3] = [("defence", 2), ("counter", 1), ("gold_upkeep", 4)];
const E13: [(&str, i64); 3] = [("resist", 2), ("morale", 2), ("gold_upkeep", 3)];
const E4: [(&str, i64); 3] = [("attack", 2), ("counter", 2), ("gold_upkeep", 5)];
const E5: [(&str, i64); 3] = [("max_stamina", 3), ("counter", 1), ("gold_upkeep", 3)];

fn effect(medal: i64) -> Option<&'static [(&'static str, i64)]> {
    match medal {
        1 => Some(&E1),
        2 => Some(&E2),
        8 => Some(&E8),
        10 => Some(&E10),
        11 => Some(&E11),
        12 => Some(&E12),
        13 => Some(&E13),
        4 => Some(&E4),
        5 => Some(&E5),
        _ => None,
    }
}

fn bounded(row: &OrderedValue, key: &str) -> bool {
    matches!(
        row.get(key),
        Some(OrderedValue::Int(number)) if (0..=1_000_000_000).contains(number)
    )
}

fn bounded_all(row: &OrderedValue, keys: &[&str]) -> bool {
    keys.iter().all(|key| bounded(row, key))
}

fn int_of(value: &OrderedValue, key: &str) -> i64 {
    value.get(key).and_then(OrderedValue::as_i64).unwrap_or(0)
}

fn validate_combat(row: &OrderedValue, unit: &OrderedValue) -> Option<String> {
    let def_ok = unit
        .get("def")
        .and_then(OrderedValue::as_str)
        .is_some_and(|def| def.starts_with("genesis:unit/"));
    let hero_ok = matches!(unit.get("hero"), Some(OrderedValue::Bool(false)));
    let summoned_ok = matches!(row.get("summoned"), None | Some(OrderedValue::Bool(false)));
    if !def_ok || !hero_ok || !summoned_ok {
        return Some("expected ordinary Genesis unit".to_string());
    }
    if !bounded_all(
        unit,
        &[
            "life",
            "max_life",
            "defence",
            "ranged_defence",
            "resist",
            "morale",
        ],
    ) || int_of(unit, "life") == 0
        || int_of(unit, "life") > int_of(unit, "max_life")
    {
        return Some("invalid medal stats".to_string());
    }
    if !bounded_all(
        row,
        &[
            "melee_kills",
            "counter_kills",
            "ranged_kills",
            "counter_damage",
        ],
    ) {
        return Some("missing or invalid medal counters".to_string());
    }
    for key in [
        "received_spell",
        "received_melee",
        "received_ranged",
        "army_start",
        "army_survivors",
        "end_morale",
        "map_bonus",
    ] {
        if row.has_key(key) && !bounded(row, key) {
            return Some(format!("invalid medal fact: {key}"));
        }
    }
    let received = int_of(row, "received_spell")
        + int_of(row, "received_melee")
        + int_of(row, "received_ranged");
    if received > int_of(row, "damage_received") {
        return Some("invalid damage totals".to_string());
    }
    None
}

fn validate(row: &OrderedValue, unit: &OrderedValue, isolated: bool) -> Option<String> {
    let ordinary = matches!(unit.get("ordinary"), Some(OrderedValue::Bool(true)));
    let alive = matches!(row.get("alive"), Some(OrderedValue::Bool(true)));
    let Some(row_id) = row.get("id").and_then(OrderedValue::as_str) else {
        return Some("expected ordinary surviving participant".to_string());
    };
    if !ordinary
        || !alive
        || row_id.is_empty()
        || unit.get("id").and_then(OrderedValue::as_str) != Some(row_id)
    {
        return Some("expected ordinary surviving participant".to_string());
    }
    if !bounded_all(unit, &["attack", "counter", "gold_upkeep", "max_stamina"])
        || !bounded_all(row, &["melee_damage", "stamina_spent", "damage_received"])
        || unit
            .get("medals")
            .and_then(OrderedValue::as_array)
            .is_none()
        || unit
            .get("medal_history")
            .and_then(OrderedValue::as_object)
            .is_none()
    {
        return Some("invalid medal inputs".to_string());
    }
    if let Some(medals) = unit.get("medals").and_then(OrderedValue::as_array) {
        for medal in medals {
            match medal {
                OrderedValue::Int(number) if (1..=15).contains(number) => {}
                _ => return Some("unknown Genesis medal".to_string()),
            }
        }
    }
    if !isolated {
        return validate_combat(row, unit);
    }
    for field in [
        "melee_kills",
        "counter_kills",
        "ranged_kills",
        "healing",
        "counter_damage",
        "ranged_damage",
        "casting_stamina",
    ] {
        match row.get(field) {
            Some(OrderedValue::Int(0)) => {}
            _ => return Some(format!("unsupported or missing: {field}")),
        }
    }
    if int_of(row, "stamina_spent") == int_of(unit, "max_stamina") {
        return Some("unresolved stamina equality".to_string());
    }
    None
}

fn nominate(
    row: &OrderedValue,
    unit: &OrderedValue,
    unsupported: &mut Vec<String>,
) -> OrderedMap<i64, i64> {
    let melee = int_of(row, "melee_kills") + int_of(row, "counter_kills");
    let kills = melee + int_of(row, "ranged_kills");
    let taken = int_of(row, "damage_received");
    let mut nominees: OrderedMap<i64, i64> = OrderedMap::new();
    if kills >= 5 && 3 * taken >= 2 * int_of(unit, "max_life") {
        nominees.insert(8, 11 + kills);
    }
    let excess = int_of(row, "melee_damage") + int_of(row, "counter_damage")
        - 3 * (int_of(unit, "attack") + int_of(unit, "counter"));
    if excess > 0 {
        nominees.insert(4, 21 + excess);
    }
    if taken >= int_of(unit, "max_life") && kills > 0 {
        nominees.insert(2, 21 + taken - int_of(unit, "max_life"));
    }
    if !row.has_key("army_start")
        || !row.has_key("army_survivors")
        || int_of(row, "army_survivors") == 0
    {
        unsupported.push("/10: missing army counts or no ordinary survivors".to_string());
    } else if kills > 0 && int_of(row, "army_start") >= 6 * int_of(row, "army_survivors") {
        nominees.insert(10, 21 + int_of(row, "army_start") + kills);
    }
    let half = int_of(unit, "life") / 2;
    let channels: [(i64, &str); 3] = [
        (13, "received_spell"),
        (12, "received_melee"),
        (11, "received_ranged"),
    ];
    for (id, key) in channels {
        if !row.has_key(key) {
            unsupported.push(format!("/{id}: missing {key}"));
        } else if int_of(row, key) > half && (if id == 12 { melee } else { kills }) > 0 {
            nominees.insert(id, 21 + int_of(row, key) - half);
        }
    }
    if !row.has_key("end_morale") || !row.has_key("map_bonus") {
        unsupported.push("/1: missing final morale or map bonus".to_string());
    } else {
        let gain = int_of(row, "end_morale") - int_of(unit, "morale");
        if 2 * gain - int_of(row, "map_bonus") > 10 && kills > 0 {
            nominees.insert(1, 21 + gain);
        }
    }
    if int_of(row, "stamina_spent") >= int_of(unit, "max_stamina") {
        nominees.insert(
            5,
            21 + int_of(row, "stamina_spent") - int_of(unit, "max_stamina"),
        );
    }
    nominees
}

fn limit(rules: &OrderedValue, key: &str) -> Option<i64> {
    match rules.get(key) {
        None | Some(OrderedValue::Null) => None,
        Some(OrderedValue::Int(number)) => Some(*number),
        _ => Some(0),
    }
}

fn resolve(
    rules: &OrderedValue,
    battle: &str,
    unit: &OrderedValue,
    seed_value: i64,
    nominees: &OrderedMap<i64, i64>,
    isolated: bool,
    unsupported: Vec<String>,
) -> MedalOutcome {
    let Some(unit_id) = unit.get("id").and_then(OrderedValue::as_str) else {
        return fail("expected ordinary surviving participant");
    };
    let Some(mut map) = unit.as_object().cloned() else {
        return fail("invalid medal inputs");
    };
    let existing_medals = map
        .get("medals")
        .and_then(OrderedValue::as_array)
        .map(|items| items.len() as i64)
        .unwrap_or(0);
    let mut rng = GodotRng::new(medal_rng_seed(seed_value, battle, unit_id));
    let mut draws: Vec<OrderedValue> = Vec::new();
    let mut awards: Vec<i64> = Vec::new();
    let per_battle = limit(rules, "per_battle");
    let lifetime = limit(rules, "lifetime");
    for (medal, bound) in nominees.iter() {
        let count = awards.len() as i64;
        if let Some(per_battle) = per_battle
            && count >= per_battle
        {
            break;
        }
        if let Some(lifetime) = lifetime
            && existing_medals + count >= lifetime
        {
            break;
        }
        if isolated {
            let repeated = map
                .get("medals")
                .and_then(OrderedValue::as_array)
                .is_some_and(|medals| {
                    medals
                        .iter()
                        .any(|existing| existing.as_i64() == Some(*medal))
                });
            if repeated {
                return fail("repeat eligibility unresolved");
            }
        }
        if *bound > 2_147_483_647 {
            return fail("unsupported medal RNG bound");
        }
        let roll = rng.randi_range(0, *bound - 1);
        draws.push(OrderedValue::object([
            ("nominee", OrderedValue::Int(*medal)),
            ("roll", OrderedValue::Int(roll)),
            ("bound", OrderedValue::Int(*bound)),
        ]));
        let threshold = if *medal == 8 {
            13
        } else if *medal == 1 {
            30
        } else {
            20
        };
        if roll >= threshold {
            awards.push(*medal);
        }
    }
    let Some(OrderedValue::Array(medals)) = map.get_mut(&"medals".to_string()) else {
        return fail("invalid medal inputs");
    };
    for medal in &awards {
        medals.push(OrderedValue::Int(*medal));
    }
    for medal in &awards {
        if let Some(entries) = effect(*medal) {
            for (key, delta) in entries {
                let current = map.get(*key).and_then(OrderedValue::as_i64).unwrap_or(0);
                map.insert((*key).to_string(), OrderedValue::Int(current + delta));
            }
        }
    }
    let candidates: Vec<OrderedValue> = nominees
        .keys()
        .map(|medal| OrderedValue::Int(*medal))
        .collect();
    let awards_value: Vec<OrderedValue> = awards
        .iter()
        .map(|medal| OrderedValue::Int(*medal))
        .collect();
    let mut fields: Vec<(String, OrderedValue)> = vec![
        ("ok".to_string(), OrderedValue::Bool(true)),
        ("candidates".to_string(), OrderedValue::Array(candidates)),
        ("draws".to_string(), OrderedValue::Array(draws)),
        ("awards".to_string(), OrderedValue::Array(awards_value)),
    ];
    if !isolated {
        fields.push((
            "unsupported".to_string(),
            OrderedValue::Array(unsupported.into_iter().map(OrderedValue::String).collect()),
        ));
    }
    let result = OrderedValue::object_from(fields);
    match map.get_mut(&"medal_history".to_string()) {
        Some(OrderedValue::Object(history)) => {
            history.insert(battle.to_string(), result.clone());
        }
        _ => return fail("invalid medal inputs"),
    }
    ok_result(result, OrderedValue::Object(map))
}

/// Port of `medal_progression.apply` (earlier isolated /4 /5 contract).
pub fn apply(
    rules: &OrderedValue,
    victory: bool,
    battle: &str,
    row: &OrderedValue,
    unit: &OrderedValue,
    seed_value: i64,
) -> MedalOutcome {
    if !victory || rules.as_object().is_none_or(|map| map.is_empty()) || battle.is_empty() {
        return fail("expected configured victory");
    }
    if let Some(error) = validate(row, unit, true) {
        return fail(&error);
    }
    if unit
        .get("medal_history")
        .and_then(OrderedValue::as_object)
        .is_some_and(|history| history.contains_key(&battle.to_string()))
    {
        return fail("already processed");
    }
    let mut nominees: OrderedMap<i64, i64> = OrderedMap::new();
    for medal in [4_i64, 5_i64] {
        let excess = if medal == 4 {
            int_of(row, "melee_damage") - 3 * (int_of(unit, "attack") + int_of(unit, "counter"))
        } else {
            int_of(row, "stamina_spent") - int_of(unit, "max_stamina")
        };
        if excess > 0 {
            nominees.insert(medal, 21 + excess);
        }
    }
    resolve(rules, battle, unit, seed_value, &nominees, true, Vec::new())
}

/// Port of `medal_progression.battle_awards`.
pub fn battle_awards(
    rules: &OrderedValue,
    battle: &str,
    row: &OrderedValue,
    unit: &OrderedValue,
    seed_value: i64,
) -> MedalOutcome {
    if rules.as_object().is_none_or(|map| map.is_empty()) || battle.is_empty() {
        return fail("expected configured victory");
    }
    if let Some(error) = validate(row, unit, false) {
        return fail(&error);
    }
    if unit
        .get("medal_history")
        .and_then(OrderedValue::as_object)
        .is_some_and(|history| history.contains_key(&battle.to_string()))
    {
        return fail("already processed");
    }
    let mut unsupported: Vec<String> = vec![
        "/7 /3 /15: special shot effects unsupported".to_string(),
        "/9: healer ability and gem upkeep unsupported".to_string(),
        "/6: tavern only".to_string(),
        "/14: spellbook attribution and gem upkeep unsupported".to_string(),
    ];
    let nominees = nominate(row, unit, &mut unsupported);
    resolve(
        rules,
        battle,
        unit,
        seed_value,
        &nominees,
        false,
        unsupported,
    )
}
