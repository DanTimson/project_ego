//! Bounded Genesis Warrior hero advancement (CX-043 P1).
//!
//! Ported from `hero_advancement.gd`; content/selection order and label
//! strings match the accepted baseline.

use crate::ordered::{OrderedMap, OrderedValue};
use crate::progression::thresholds::hero_base_xp;

pub const BODY: &str = "genesis:unit/40";
pub const WARRIOR: &str = "genesis:hero_class/1";
pub const BERSERKER: &str = "genesis:hero_class/5";
pub const ASSASSIN: &str = "genesis:hero_class/6";
pub const CHIEF: &str = "genesis:hero_class/21";
pub const MASTER: &str = "genesis:hero_class/22";
pub const WEAPON: &str = "genesis:skill/8";
pub const ARMOUR: &str = "genesis:skill/9";
pub const BUILD: &str = "genesis:skill/10";
pub const WILL: &str = "genesis:skill/11";
pub const LIMITS: [&str; 2] = [
    "Melee subset: no regeneration, conditional talents, spell or recruitment slots.",
    "Other classes and skills unavailable. Class passives are adaptations.",
];
const SKILLS: [(&str, &str); 4] = [
    (WEAPON, "Arms"),
    (ARMOUR, "Guard"),
    (BUILD, "Conditioning"),
    (WILL, "Will"),
];

fn title(branch: &str) -> Option<&'static str> {
    match branch {
        WARRIOR => Some("Warrior"),
        BERSERKER => Some("Berserker"),
        ASSASSIN => Some("Assassin"),
        CHIEF => Some("Chieftain"),
        MASTER => Some("Master Assassin"),
        _ => None,
    }
}

fn promotion(branch: &str) -> Option<&'static str> {
    match branch {
        BERSERKER => Some(CHIEF),
        ASSASSIN => Some(MASTER),
        _ => None,
    }
}

fn skill_display(skill: &str) -> Option<&'static str> {
    SKILLS
        .iter()
        .find(|(key, _)| *key == skill)
        .map(|(_, display)| *display)
}

fn describe(changes: &OrderedValue) -> String {
    let Some(map) = changes.as_object() else {
        return String::new();
    };
    let mut parts = Vec::new();
    for (stat, value) in map.iter() {
        let Some(value) = value.as_i64() else {
            continue;
        };
        let cleaned = stat.strip_prefix("max_").unwrap_or(stat).replace('_', " ");
        parts.push(format!("+{value} {cleaned}"));
    }
    parts.join(", ")
}

fn transition(branch: &str) -> Option<(String, OrderedValue, String)> {
    let fury = branch == BERSERKER || branch == CHIEF;
    let passive = if fury { "Fury" } else { "Riposte" };
    let effect = if fury {
        OrderedValue::object([("attack", OrderedValue::Int(2))])
    } else {
        OrderedValue::object([("counter", OrderedValue::Int(2))])
    };
    let label = format!("{}: {} {}", title(branch)?, passive, describe(&effect));
    Some((passive.to_string(), effect, label))
}

fn skill_effect(skill: &str, rank: i64) -> OrderedValue {
    match skill {
        WEAPON => OrderedValue::object([
            (
                "attack",
                OrderedValue::Int(if rank == 1 || rank == 3 { 1 } else { 2 }),
            ),
            ("counter", OrderedValue::Int(if rank < 3 { 1 } else { 2 })),
        ]),
        ARMOUR => OrderedValue::object([
            ("defence", OrderedValue::Int(if rank == 5 { 2 } else { 1 })),
            (
                "ranged_defence",
                OrderedValue::Int(if rank == 4 { 2 } else { 1 }),
            ),
        ]),
        BUILD => OrderedValue::object([
            ("max_life", OrderedValue::Int(rank.max(2))),
            (
                "max_stamina",
                OrderedValue::Int(if rank < 4 { 1 } else { 2 }),
            ),
        ]),
        WILL => OrderedValue::object([
            ("resist", OrderedValue::Int(1)),
            ("morale", OrderedValue::Int(if rank < 4 { 1 } else { 2 })),
        ]),
        _ => OrderedValue::Object(OrderedMap::new()),
    }
}

fn floor_div(value: i64, divisor: i64) -> i64 {
    (value as f64 / divisor as f64).floor() as i64
}

fn growth(unit: &OrderedValue, target: i64) -> OrderedValue {
    if target > 20 {
        return OrderedValue::object([("max_life", OrderedValue::Int(1))]);
    }
    let class_id = unit
        .get("class_id")
        .and_then(OrderedValue::as_str)
        .unwrap_or("");
    let hybrid = class_id == ASSASSIN;
    if matches!(target, 5 | 14 | 18) || (target == 20 && hybrid) {
        return OrderedValue::object([("magic", OrderedValue::Int(1))]);
    }
    if matches!(target, 3 | 7 | 9 | 12 | 16 | 19) || (target == 20 && !hybrid) {
        return OrderedValue::object([("leadership", OrderedValue::Int(1))]);
    }
    let health = unit
        .get("health")
        .and_then(OrderedValue::as_i64)
        .unwrap_or(0)
        + 1;
    OrderedValue::object([
        ("health", OrderedValue::Int(1)),
        ("max_life", OrderedValue::Int(3 + floor_div(health - 1, 2))),
        (
            "max_stamina",
            OrderedValue::Int(1 + floor_div(health - 1, 3)),
        ),
        ("morale", OrderedValue::Int(if health <= 5 { 1 } else { 2 })),
    ])
}

fn valid_branch(level: i64, branch: &str) -> bool {
    if level < 10 {
        return branch == WARRIOR;
    }
    if level < 20 {
        return branch == BERSERKER || branch == ASSASSIN;
    }
    branch == CHIEF || branch == MASTER
}

fn empty_result() -> OrderedValue {
    OrderedValue::object([
        ("choices", OrderedValue::Array(Vec::new())),
        ("labels", OrderedValue::Object(OrderedMap::new())),
        (
            "unsupported",
            OrderedValue::Array(
                LIMITS
                    .iter()
                    .map(|text| OrderedValue::String((*text).to_string()))
                    .collect(),
            ),
        ),
    ])
}

/// Port of `hero_advancement.offer` (rules and seed are intentionally unused).
pub fn offer(unit: &OrderedValue, _rules: &OrderedValue, _seed_value: i64) -> OrderedValue {
    if unit.as_object().is_none() {
        return empty_result();
    }
    let hero = unit
        .get("hero")
        .and_then(OrderedValue::as_bool)
        .unwrap_or(false);
    if unit.get("def").and_then(OrderedValue::as_str) != Some(BODY) || !hero {
        return empty_result();
    }
    let Some(level) = unit.get("level").and_then(OrderedValue::as_i64) else {
        return empty_result();
    };
    let Some(xp) = unit.get("xp").and_then(OrderedValue::as_i64) else {
        return empty_result();
    };
    let Some(life) = unit.get("life").and_then(OrderedValue::as_i64) else {
        return empty_result();
    };
    let target = level + 1;
    let required = hero_base_xp(target);
    if required < 0 || xp < required || life <= 0 {
        return empty_result();
    }
    let class_id = unit
        .get("class_id")
        .and_then(OrderedValue::as_str)
        .unwrap_or("");
    if !valid_branch(level, class_id) {
        return empty_result();
    }
    let auto = growth(unit, target);
    let mut suffix = format!(" / {}", describe(&auto));
    if target == 20 {
        let Some(branch) = promotion(class_id) else {
            return empty_result();
        };
        let Some((_, _, label)) = transition(branch) else {
            return empty_result();
        };
        suffix.push_str(&format!(" / {label}"));
    }
    let mut labels: OrderedMap<String, OrderedValue> = OrderedMap::new();
    if target == 10 {
        for branch in [BERSERKER, ASSASSIN] {
            let Some((_, _, label)) = transition(branch) else {
                return empty_result();
            };
            labels.insert(
                branch.to_string(),
                OrderedValue::String(format!("{label}{suffix}")),
            );
        }
    } else {
        let cap = if class_id == BERSERKER || class_id == CHIEF {
            5
        } else {
            3
        };
        let skills = unit.get("skills").and_then(OrderedValue::as_object);
        for (skill, display) in SKILLS {
            let current = skills
                .and_then(|map| map.get(&skill.to_string()))
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0);
            let rank = current + 1;
            if rank <= cap {
                let effect = describe(&skill_effect(skill, rank));
                labels.insert(
                    skill.to_string(),
                    OrderedValue::String(format!("{display} {rank}: {effect}{suffix}")),
                );
            }
        }
        if labels.len() < 2 {
            labels.insert(
                "training:stamina".to_string(),
                OrderedValue::String(format!("Extra drill: +1 stamina{suffix}")),
            );
        }
        if labels.len() < 2 {
            labels.insert(
                "training:life".to_string(),
                OrderedValue::String(format!("Extra drill: +2 life{suffix}")),
            );
        }
    }
    let choices = labels
        .keys()
        .map(|key| OrderedValue::String(key.clone()))
        .collect();
    OrderedValue::object([
        ("choices", OrderedValue::Array(choices)),
        ("labels", OrderedValue::Object(labels)),
        (
            "unsupported",
            OrderedValue::Array(
                LIMITS
                    .iter()
                    .map(|text| OrderedValue::String((*text).to_string()))
                    .collect(),
            ),
        ),
    ])
}

fn add_changes(map: &mut OrderedMap<String, OrderedValue>, changes: &OrderedValue) -> bool {
    let Some(changes_map) = changes.as_object() else {
        return false;
    };
    let mut life_delta = 0;
    for (stat, change) in changes_map.iter() {
        let Some(delta) = change.as_i64() else {
            return false;
        };
        let Some(OrderedValue::Int(current)) = map.get(stat).cloned() else {
            return false;
        };
        map.insert(stat.clone(), OrderedValue::Int(current + delta));
        if stat == "max_life" {
            life_delta = delta;
        }
    }
    if life_delta != 0 {
        let Some(OrderedValue::Int(life)) = map.get("life").cloned() else {
            return false;
        };
        map.insert("life".to_string(), OrderedValue::Int(life + life_delta));
    }
    true
}

/// Port of `hero_advancement.apply`. Returns the updated unit on success.
pub fn apply(unit: &OrderedValue, choice: &str) -> Option<OrderedValue> {
    let offered = offer(unit, &OrderedValue::Object(OrderedMap::new()), 0);
    let allowed = offered
        .get("choices")
        .and_then(OrderedValue::as_array)
        .is_some_and(|choices| {
            choices
                .iter()
                .any(|candidate| candidate.as_str() == Some(choice))
        });
    if !allowed {
        return None;
    }
    let mut map = unit.as_object().cloned()?;
    let level = map.get("level").and_then(OrderedValue::as_i64)?;
    let target = level + 1;
    let growth_changes = growth(unit, target);
    if !add_changes(&mut map, &growth_changes) {
        return None;
    }
    if target == 10 || target == 20 {
        let branch = if target == 10 {
            choice.to_string()
        } else {
            let current = map.get("class_id").and_then(OrderedValue::as_str)?;
            promotion(current)?.to_string()
        };
        let (passive, effect, _) = transition(&branch)?;
        map.insert("class_id".to_string(), OrderedValue::String(branch.clone()));
        map.insert(
            "name".to_string(),
            OrderedValue::String(title(&branch)?.to_string()),
        );
        let Some(OrderedValue::Array(passives)) = map.get_mut(&"passives".to_string()) else {
            return None;
        };
        passives.push(OrderedValue::String(passive));
        if !add_changes(&mut map, &effect) {
            return None;
        }
    }
    if skill_display(choice).is_some() {
        let current = map
            .get("skills")
            .and_then(OrderedValue::as_object)
            .and_then(|skills| skills.get(&choice.to_string()))
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        let rank = current + 1;
        let Some(OrderedValue::Object(skills)) = map.get_mut(&"skills".to_string()) else {
            return None;
        };
        skills.insert(choice.to_string(), OrderedValue::Int(rank));
        if !add_changes(&mut map, &skill_effect(choice, rank)) {
            return None;
        }
    } else if choice == "training:life" {
        let changes = OrderedValue::object([("max_life", OrderedValue::Int(2))]);
        if !add_changes(&mut map, &changes) {
            return None;
        }
    } else if choice == "training:stamina" {
        let changes = OrderedValue::object([("max_stamina", OrderedValue::Int(1))]);
        if !add_changes(&mut map, &changes) {
            return None;
        }
    }
    map.insert("level".to_string(), OrderedValue::Int(target));
    Some(OrderedValue::Object(map))
}

/// Port of `hero_advancement.create`. Returns `{}` for unsupported starts.
pub fn create(level: i64) -> OrderedValue {
    let empty = OrderedValue::Object(OrderedMap::new());
    if !matches!(level, 0 | 9 | 19) {
        return empty;
    }
    let xp = hero_base_xp(level + 1) - 1;
    let mut unit = OrderedValue::object([
        ("id", OrderedValue::String("hero".to_string())),
        ("def", OrderedValue::String(BODY.to_string())),
        ("name", OrderedValue::String("Warrior".to_string())),
        ("class_id", OrderedValue::String(WARRIOR.to_string())),
        ("level", OrderedValue::Int(0)),
        ("xp", OrderedValue::Int(xp)),
        ("hero", OrderedValue::Bool(true)),
        ("ordinary", OrderedValue::Bool(false)),
        ("inventory", OrderedValue::Array(Vec::new())),
        ("skills", OrderedValue::Object(OrderedMap::new())),
        ("passives", OrderedValue::Array(Vec::new())),
        ("health", OrderedValue::Int(0)),
        ("magic", OrderedValue::Int(0)),
        ("leadership", OrderedValue::Int(0)),
        ("life", OrderedValue::Int(22)),
        ("max_life", OrderedValue::Int(22)),
        ("attack", OrderedValue::Int(6)),
        ("counter", OrderedValue::Int(4)),
        ("defence", OrderedValue::Int(0)),
        ("ranged_attack", OrderedValue::Int(0)),
        ("ranged_defence", OrderedValue::Int(0)),
        ("resist", OrderedValue::Int(1)),
        ("ammo", OrderedValue::Int(0)),
        ("shooting_range", OrderedValue::Int(0)),
        ("max_stamina", OrderedValue::Int(10)),
        ("morale", OrderedValue::Int(10)),
        ("speed", OrderedValue::Int(2)),
        ("gold_upkeep", OrderedValue::Int(0)),
        ("medals", OrderedValue::Array(Vec::new())),
        ("medal_history", OrderedValue::Object(OrderedMap::new())),
        ("upgrades", OrderedValue::Array(Vec::new())),
        ("exp_mod", OrderedValue::Int(130)),
        ("base_xp", OrderedValue::Int(30)),
        ("army_bonus", OrderedValue::Int(0)),
        ("personal_bonus", OrderedValue::Int(0)),
    ]);
    for previous in 0..level {
        let offer = offer(&unit, &OrderedValue::Object(OrderedMap::new()), 0);
        let Some(choices) = offer.get("choices").and_then(OrderedValue::as_array) else {
            return empty;
        };
        if choices.is_empty() {
            return empty;
        }
        let pick = if previous == 9 {
            BERSERKER.to_string()
        } else {
            let index = (previous as usize) % choices.len();
            let Some(text) = choices[index].as_str() else {
                return empty;
            };
            text.to_string()
        };
        let Some(updated) = apply(&unit, &pick) else {
            return empty;
        };
        unit = updated;
    }
    unit
}
