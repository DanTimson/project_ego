//! Battle experience distribution (CX-043 P1).
//!
//! Ported from `battle_experience.gd`: STATED mechanics with a shared
//! denominator, integer-share distribution and the ordinary NH scope check.

use crate::ordered::{OrderedMap, OrderedValue};

pub const NH_PREFIX: &str = "nh-26.0620.f01:";
pub const NH_POLICY: &str = "nh-26.0620.f01/ordinary";

fn fail(message: &str) -> OrderedValue {
    OrderedValue::object([
        ("ok", OrderedValue::Bool(false)),
        ("error", OrderedValue::String(message.to_string())),
    ])
}

fn bounded(row: &OrderedValue, key: &str, maximum: i64) -> bool {
    matches!(
        row.get(key),
        Some(OrderedValue::Int(number)) if (0..=maximum).contains(number)
    )
}

fn pool(enemies: &OrderedValue) -> Option<i64> {
    let items = enemies.as_array()?;
    let mut amount: i64 = 0;
    let mut seen_hero = false;
    for enemy in items {
        enemy.as_object()?;
        let Some(OrderedValue::Bool(hero)) = enemy.get("hero") else {
            return None;
        };
        if !bounded(enemy, "level", 30) {
            return None;
        }
        let level = enemy.get("level").and_then(OrderedValue::as_i64)?;
        if *hero && !seen_hero {
            seen_hero = true;
            amount += 100 * level;
        } else if !*hero && bounded(enemy, "base_xp", 1000) {
            let base_xp = enemy.get("base_xp").and_then(OrderedValue::as_i64)?;
            amount += base_xp * (10 + level);
        } else {
            return None;
        }
        if amount > 10000 {
            return None;
        }
    }
    Some(amount)
}

struct Activities {
    turns: i64,
    rating: i64,
    scores: OrderedMap<String, i64>,
    hero: String,
    bonus: i64,
    personal: i64,
}

fn activities(army: &OrderedValue, rules: &OrderedValue) -> Option<Activities> {
    let army_map = army.as_object()?;
    let weights = rules.get("weights").and_then(OrderedValue::as_object)?;
    let base = rules.get("base").and_then(OrderedValue::as_i64)?;
    let mut totals = Activities {
        turns: 0,
        rating: 0,
        scores: OrderedMap::new(),
        hero: String::new(),
        bonus: 0,
        personal: 0,
    };
    for (id, unit) in army_map.iter() {
        if id.is_empty() || unit.as_object().is_none() || !bounded(unit, "rounds", 1000) {
            return None;
        }
        let alive = match unit.get("alive") {
            Some(OrderedValue::Bool(flag)) => *flag,
            _ => return None,
        };
        let summoned = match unit.get("summoned") {
            Some(OrderedValue::Bool(flag)) => *flag,
            _ => return None,
        };
        let hero = match unit.get("hero") {
            Some(OrderedValue::Bool(flag)) => *flag,
            _ => return None,
        };
        if hero {
            if !totals.hero.is_empty()
                || summoned
                || !bounded(unit, "army_bonus", 100)
                || !bounded(unit, "personal_bonus", 100)
            {
                return None;
            }
            totals.hero = id.clone();
            totals.bonus = if alive {
                unit.get("army_bonus").and_then(OrderedValue::as_i64)?
            } else {
                0
            };
            totals.personal = unit.get("personal_bonus").and_then(OrderedValue::as_i64)?;
        }
        let mut score = base;
        for (key, weight) in weights.iter() {
            if !bounded(unit, key, 100000) {
                return None;
            }
            let weight = weight.as_i64()?;
            let field = unit.get(key).and_then(OrderedValue::as_i64)?;
            score += field * weight;
        }
        totals.scores.insert(id.clone(), score);
        let rounds = unit.get("rounds").and_then(OrderedValue::as_i64)?;
        totals.turns += rounds;
        totals.rating += score;
        if totals.turns > 1000 || totals.rating > 100000 {
            return None;
        }
    }
    Some(totals)
}

/// Port of `battle_experience.distribute`.
pub fn distribute(
    rules: &OrderedValue,
    identity: &str,
    victory: bool,
    enemies: &OrderedValue,
    army: &OrderedValue,
) -> OrderedValue {
    if rules.as_object().is_none_or(|map| map.is_empty()) {
        return fail("no documented profile");
    }
    if !victory {
        return OrderedValue::object([
            ("ok", OrderedValue::Bool(true)),
            ("awards", OrderedValue::Object(OrderedMap::new())),
            (
                "reason",
                OrderedValue::String("not the winning army".to_string()),
            ),
        ]);
    }
    let Some(tenths) = pool(enemies) else {
        return fail("unsupported XP input, missing facts or range exceeded");
    };
    let Some(totals) = activities(army, rules) else {
        return fail("unsupported XP input, missing facts or range exceeded");
    };
    if tenths < 0 {
        return fail("unsupported XP input, missing facts or range exceeded");
    }
    let pool = i128::from(tenths) * (100 + i128::from(totals.bonus));
    let direct: i128 = if totals.hero.is_empty() {
        0
    } else {
        i128::from(
            rules
                .get("direct_percent")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0),
        )
    };
    let duration_percent = i128::from(
        rules
            .get("duration_percent")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0),
    );
    let duration = (100 - direct) * duration_percent;
    let activity = (100 - direct) * (100 - duration_percent);
    let turns = i128::from(totals.turns.max(1));
    let rating = i128::from(totals.rating.max(1));
    let denominator = 1000 * 10000 * turns * rating;
    let mut available = pool * (10000 + direct * i128::from(totals.personal)) * turns * rating;
    let Some(army_map) = army.as_object() else {
        return fail("unsupported XP input, missing facts or range exceeded");
    };
    let mut awards: OrderedMap<String, OrderedValue> = OrderedMap::new();
    let mut lost: i128 = 0;
    for (id, unit) in army_map.iter() {
        let rounds = i128::from(
            unit.get("rounds")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0),
        );
        let score = i128::from(*totals.scores.get(id).unwrap_or(&0));
        let hero = unit
            .get("hero")
            .and_then(OrderedValue::as_bool)
            .unwrap_or(false);
        let alive = unit
            .get("alive")
            .and_then(OrderedValue::as_bool)
            .unwrap_or(false);
        let summoned = unit
            .get("summoned")
            .and_then(OrderedValue::as_bool)
            .unwrap_or(false);
        let mut share = duration * rounds * rating + activity * score * turns;
        if hero {
            share += direct * (100 + i128::from(totals.personal)) * turns * rating;
        } else if !alive || summoned {
            lost += pool * share;
            continue;
        }
        let amount = pool * share / denominator;
        available -= amount * denominator;
        awards.insert(
            id.clone(),
            OrderedValue::object([
                ("xp", OrderedValue::Int(amount as i64)),
                ("deferred", OrderedValue::Bool(!alive)),
            ]),
        );
    }
    let scores_value = OrderedValue::Object(
        totals
            .scores
            .iter()
            .map(|(key, value)| (key.clone(), OrderedValue::Int(*value)))
            .collect(),
    );
    OrderedValue::object([
        ("ok", OrderedValue::Bool(true)),
        ("awards", OrderedValue::Object(awards)),
        ("config", OrderedValue::String(identity.to_string())),
        ("pool_thousandths", OrderedValue::Int(pool as i64)),
        ("denominator", OrderedValue::Int(denominator as i64)),
        ("lost", OrderedValue::Int(lost as i64)),
        ("unallocated", OrderedValue::Int((available - lost) as i64)),
        ("activity", scores_value),
    ])
}

/// Port of `battle_experience.nh_ordinary`.
pub fn nh_ordinary(rules: &OrderedValue, identity: &str, outcome: &OrderedValue) -> OrderedValue {
    let outside = || fail("Outside ordinary NH XP scope");
    let Some(participants) = outcome
        .get("participants")
        .and_then(OrderedValue::as_object)
    else {
        return outside();
    };
    let Some(winner) = outcome.get("winner").and_then(OrderedValue::as_i64) else {
        return outside();
    };
    let mut army: OrderedMap<String, OrderedValue> = OrderedMap::new();
    let mut enemies: Vec<OrderedValue> = Vec::new();
    for row in participants.values() {
        let Some(row_map) = row.as_object() else {
            return outside();
        };
        let truthy = |key: &str| match row_map.get(&key.to_string()) {
            Some(OrderedValue::Bool(flag)) => *flag,
            Some(OrderedValue::Null) => false,
            _ => true,
        };
        let level = row_map.get("level").and_then(OrderedValue::as_i64);
        let def = row_map.get("def").and_then(OrderedValue::as_str);
        if truthy("hero")
            || truthy("summoned")
            || level.is_none_or(|level| level >= 30)
            || def.is_none_or(|def| !def.starts_with(NH_PREFIX))
        {
            return outside();
        }
        let side = row_map
            .get("side")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(-1);
        if side == 1 {
            enemies.push(row.clone());
        } else {
            let Some(id) = row_map.get("id").and_then(OrderedValue::as_str) else {
                return outside();
            };
            let counter_damage = row_map
                .get("counter_damage")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0);
            let counter_kills = row_map
                .get("counter_kills")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0);
            let Some(mut unit) = row.as_object().cloned() else {
                return outside();
            };
            let melee_damage = unit
                .get("melee_damage")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0)
                + counter_damage;
            let melee_kills = unit
                .get("melee_kills")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0)
                + counter_kills;
            unit.insert("melee_damage".to_string(), OrderedValue::Int(melee_damage));
            unit.insert("melee_kills".to_string(), OrderedValue::Int(melee_kills));
            army.insert(id.to_string(), OrderedValue::Object(unit));
        }
    }
    let enemies_value = OrderedValue::Array(enemies);
    let army_value = OrderedValue::Object(army);
    let mut payout = distribute(rules, identity, winner == 0, &enemies_value, &army_value);
    if let Some(map) = payout.as_object_mut() {
        map.insert(
            "policy".to_string(),
            OrderedValue::String(NH_POLICY.to_string()),
        );
    }
    payout
}
