//! Normalized unit-advancement input boundary (CX-043 P0).
//!
//! Content ingestion (`load_unit`, VAR record reading, pin checks and the
//! upgrade/schedule shaping that produces normalized dictionaries) remains on
//! the content side. These types are the native input to later pure rule
//! functions.

use crate::ordered::{OrderedMap, OrderedValue, has_exact_keys};

/// Effect opcode to unit stat name, matching `unit_advancement.STATS`.
pub const STATS: [&str; 13] = [
    "",
    "max_life",
    "attack",
    "counter",
    "defence",
    "ranged_defence",
    "resist",
    "speed",
    "ranged_attack",
    "shooting_range",
    "ammo",
    "max_stamina",
    "morale",
];

/// Normalized scalar upgrade definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpgradeEffect {
    pub opcode: i64,
    pub power: i64,
    pub once: bool,
    pub need: i64,
}

impl UpgradeEffect {
    pub fn from_value(value: &OrderedValue) -> Result<Self, &'static str> {
        if !has_exact_keys(value, &["opcode", "power", "once", "need"]) {
            return Err("invalid normalized unit advancement");
        }
        let opcode = value
            .get("opcode")
            .and_then(OrderedValue::as_i64)
            .ok_or("invalid normalized unit advancement")?;
        let power = value
            .get("power")
            .and_then(OrderedValue::as_i64)
            .ok_or("invalid normalized unit advancement")?;
        let once = value
            .get("once")
            .and_then(OrderedValue::as_bool)
            .ok_or("invalid normalized unit advancement")?;
        let need = value
            .get("need")
            .and_then(OrderedValue::as_i64)
            .ok_or("invalid normalized unit advancement")?;
        if !(1..=(STATS.len() as i64 - 1)).contains(&opcode) || power <= 0 || need < 0 {
            return Err("invalid normalized unit advancement");
        }
        Ok(Self {
            opcode,
            power,
            once,
            need,
        })
    }

    pub fn to_value(&self) -> OrderedValue {
        OrderedValue::object([
            ("opcode", OrderedValue::Int(self.opcode)),
            ("power", OrderedValue::Int(self.power)),
            ("once", OrderedValue::Bool(self.once)),
            ("need", OrderedValue::Int(self.need)),
        ])
    }
}

/// Normalized advancement state and definitions consumed by rule functions.
/// An empty upgrade definition map entry represents an unsupported scalar
/// upgrade produced by the content adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizedAdvancement {
    pub level: i64,
    pub upgrades: Vec<String>,
    pub schedule: Vec<Vec<(String, i64)>>,
    pub upgrade_defs: OrderedMap<String, Option<UpgradeEffect>>,
}

impl NormalizedAdvancement {
    pub fn from_unit(value: &OrderedValue) -> Result<Self, &'static str> {
        if value.as_object().is_none() {
            return Err("invalid normalized unit advancement");
        }
        let level = value
            .get("level")
            .and_then(OrderedValue::as_i64)
            .ok_or("invalid normalized unit advancement")?;
        let upgrades = value
            .get("upgrades")
            .and_then(OrderedValue::as_array)
            .ok_or("invalid normalized unit advancement")?
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_string)
                    .ok_or("invalid normalized unit advancement")
            })
            .collect::<Result<Vec<String>, &'static str>>()?;
        let schedule_rows = value
            .get("schedule")
            .and_then(OrderedValue::as_array)
            .ok_or("invalid normalized unit advancement")?;
        let mut schedule = Vec::with_capacity(schedule_rows.len());
        for row in schedule_rows {
            let options = row
                .as_array()
                .ok_or("invalid normalized unit advancement")?;
            let mut parsed = Vec::with_capacity(options.len());
            for option in options {
                let Some(pair) = option.as_array() else {
                    return Err("invalid normalized unit advancement");
                };
                if pair.len() != 2 {
                    return Err("invalid normalized unit advancement");
                }
                let key = pair[0]
                    .as_str()
                    .ok_or("invalid normalized unit advancement")?;
                let weight = pair[1]
                    .as_i64()
                    .ok_or("invalid normalized unit advancement")?;
                parsed.push((key.to_string(), weight));
            }
            schedule.push(parsed);
        }
        let defs_value = value
            .get("upgrade_defs")
            .and_then(OrderedValue::as_object)
            .ok_or("invalid normalized unit advancement")?;
        let mut upgrade_defs: OrderedMap<String, Option<UpgradeEffect>> = OrderedMap::new();
        for (key, def) in defs_value.iter() {
            let Some(def_map) = def.as_object() else {
                return Err("invalid normalized unit advancement");
            };
            let effect = if def_map.is_empty() {
                None
            } else {
                Some(UpgradeEffect::from_value(def)?)
            };
            upgrade_defs.insert(key.clone(), effect);
        }
        Ok(Self {
            level,
            upgrades,
            schedule,
            upgrade_defs,
        })
    }
}

/// Read the weighting policy exactly as `unit_advancement.offer` does:
/// missing means `"cumulative"`; anything other than `"cumulative"` behaves
/// like the latest-row policy.
pub fn cumulative_policy(rules: &OrderedValue) -> bool {
    match rules.get("weighting") {
        None => true,
        Some(OrderedValue::String(policy)) => policy == "cumulative",
        _ => false,
    }
}

fn weights_inner(
    unit: &OrderedValue,
    cumulative: bool,
) -> Result<(OrderedMap<String, i64>, Vec<String>), &'static str> {
    let advancement = NormalizedAdvancement::from_unit(unit)?;
    let mut pool: OrderedMap<String, i64> = OrderedMap::new();
    let limit = (advancement.level + 1).min(advancement.schedule.len() as i64);
    if limit > 0 {
        for row in &advancement.schedule[..limit as usize] {
            for (key, weight) in row {
                if *weight > 0 {
                    let prior = if cumulative {
                        *pool.get(key).unwrap_or(&0)
                    } else {
                        0
                    };
                    pool.insert(key.clone(), prior + weight);
                }
            }
        }
    }
    let mut unsupported = Vec::new();
    for key in pool.keys().cloned().collect::<Vec<String>>() {
        let effect = advancement.upgrade_defs.get(&key).cloned().unwrap_or(None);
        let Some(effect) = effect else {
            unsupported.push(format!("{key}: outside scalar upgrade subset"));
            pool.remove(&key);
            continue;
        };
        if effect.once && advancement.upgrades.iter().any(|earlier| earlier == &key) {
            pool.remove(&key);
            continue;
        }
        if effect.need == 0 {
            continue;
        }
        let mut satisfied = false;
        for earlier in &advancement.upgrades {
            if let Some(Some(prior)) = advancement.upgrade_defs.get(earlier)
                && prior.opcode == effect.need
            {
                satisfied = true;
                break;
            }
        }
        if !satisfied {
            pool.remove(&key);
        }
    }
    Ok((pool, unsupported))
}

/// Eligibility-filtered upgrade weight pool in insertion order.
pub fn weights(
    unit: &OrderedValue,
    policy: &str,
) -> Result<(OrderedMap<String, i64>, Vec<String>), &'static str> {
    weights_inner(unit, policy == "cumulative")
}

fn godot_capitalize(text: &str) -> String {
    let mut out = String::new();
    let mut start = true;
    for character in text.chars() {
        if character == '_' || character.is_whitespace() {
            out.push(' ');
            start = true;
            continue;
        }
        if start {
            out.extend(character.to_uppercase());
            start = false;
        } else {
            out.extend(character.to_lowercase());
        }
    }
    out
}

fn offer_empty_result() -> OrderedValue {
    OrderedValue::object([
        ("choices", OrderedValue::Array(Vec::new())),
        ("labels", OrderedValue::Object(OrderedMap::new())),
        ("unsupported", OrderedValue::Array(Vec::new())),
    ])
}

/// Port of `unit_advancement.offer`.
pub fn offer(unit: &OrderedValue, rules: &OrderedValue, seed_value: i64) -> OrderedValue {
    let Ok((mut pool, unsupported)) = weights_inner(unit, cumulative_policy(rules)) else {
        return offer_empty_result();
    };
    let Ok(advancement) = NormalizedAdvancement::from_unit(unit) else {
        return offer_empty_result();
    };
    let mut choices: Vec<OrderedValue> = Vec::new();
    let mut labels: OrderedMap<String, OrderedValue> = OrderedMap::new();
    let mut rng = crate::progression::rng::GodotRng::new(crate::progression::rng::unit_offer_seed(
        seed_value,
    ));
    while choices.len() < 2 && !pool.is_empty() {
        let Some(key) = crate::progression::rng::weighted_choice(&pool, &mut rng) else {
            break;
        };
        pool.remove(&key);
        let Some(Some(effect)) = advancement.upgrade_defs.get(&key) else {
            continue;
        };
        let stat = STATS[effect.opcode as usize];
        let label = format!("{} +{}", godot_capitalize(stat), effect.power);
        labels.insert(key.clone(), OrderedValue::String(label));
        choices.push(OrderedValue::String(key));
    }
    OrderedValue::object([
        ("choices", OrderedValue::Array(choices)),
        ("labels", OrderedValue::Object(labels)),
        (
            "unsupported",
            OrderedValue::Array(unsupported.into_iter().map(OrderedValue::String).collect()),
        ),
    ])
}

/// Port of `unit_advancement.auto_pick`.
pub fn auto_pick(choices: &OrderedValue, seed_value: i64) -> String {
    let Some(items) = choices.as_array() else {
        return String::new();
    };
    if items.is_empty() {
        return String::new();
    }
    let mut rng =
        crate::progression::rng::GodotRng::new(crate::progression::rng::unit_auto_seed(seed_value));
    let index = rng.randi_range(0, items.len() as i64 - 1) as usize;
    items
        .get(index)
        .and_then(OrderedValue::as_str)
        .unwrap_or("")
        .to_string()
}

/// Port of `unit_advancement.apply`. Returns the updated unit on success.
pub fn apply(unit: &OrderedValue, choice: &str) -> Option<OrderedValue> {
    let Ok((pool, _)) = weights(unit, "cumulative") else {
        return None;
    };
    if !pool.contains_key(&choice.to_string()) {
        return None;
    }
    let advancement = NormalizedAdvancement::from_unit(unit).ok()?;
    let Some(Some(effect)) = advancement.upgrade_defs.get(&choice.to_string()) else {
        return None;
    };
    let mut map = unit.as_object().cloned()?;
    let stat = *STATS.get(effect.opcode as usize)?;
    let Some(OrderedValue::Int(current_stat)) = map.get(&stat.to_string()).cloned() else {
        return None;
    };
    if stat == "max_life" {
        let Some(OrderedValue::Int(current_life)) = map.get("life").cloned() else {
            return None;
        };
        map.insert(
            "life".to_string(),
            OrderedValue::Int(current_life + effect.power),
        );
    }
    map.insert(
        stat.to_string(),
        OrderedValue::Int(current_stat + effect.power),
    );
    let Some(OrderedValue::Array(upgrades)) = map.get_mut(&"upgrades".to_string()) else {
        return None;
    };
    upgrades.push(OrderedValue::String(choice.to_string()));
    let Some(OrderedValue::Int(level)) = map.get(&"level".to_string()).cloned() else {
        return None;
    };
    map.insert("level".to_string(), OrderedValue::Int(level + 1));
    Some(OrderedValue::Object(map))
}
