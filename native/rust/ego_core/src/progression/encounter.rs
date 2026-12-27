//! Documented encounter outcome collection over detached battle facts
//! (CX-043 P2).
//!
//! Deployment composition/projection remains on the content side; this module
//! validates participant identity, merges normalized definitions into detached
//! facts and applies the documented XP distribution.

use crate::canonical::Sha256Provider;
use crate::ordered::{OrderedMap, OrderedValue};
use crate::progression::experience;
use crate::progression::profile;

fn fail(message: &str) -> OrderedValue {
    OrderedValue::object([
        ("ok", OrderedValue::Bool(false)),
        ("error", OrderedValue::String(message.to_string())),
    ])
}

fn is_ok(value: &OrderedValue) -> bool {
    matches!(value.get("ok"), Some(OrderedValue::Bool(true)))
}

#[derive(Clone, Debug)]
pub struct DocumentedEncounter {
    definitions: OrderedMap<String, OrderedValue>,
    rules: OrderedValue,
    battle: String,
    profile: String,
    content: OrderedValue,
    closed: bool,
}

impl Default for DocumentedEncounter {
    fn default() -> Self {
        Self {
            definitions: OrderedMap::new(),
            rules: OrderedValue::Object(OrderedMap::new()),
            battle: String::new(),
            profile: String::new(),
            content: OrderedValue::Object(OrderedMap::new()),
            closed: false,
        }
    }
}

impl DocumentedEncounter {
    pub fn configure(
        &mut self,
        definitions: &OrderedValue,
        rules: &OrderedValue,
        battle: &str,
        profile: &str,
        content: &OrderedValue,
    ) -> bool {
        let Some(definitions_map) = definitions.as_object() else {
            return false;
        };
        if definitions_map.is_empty()
            || !profile::valid(rules)
            || battle.is_empty()
            || !matches!(profile, "genesis" | "native")
            || content.as_object().is_none_or(OrderedMap::is_empty)
        {
            return false;
        }
        for (id, definition) in definitions_map.iter() {
            if id.is_empty() {
                return false;
            }
            let Some(entry) = definition.as_object() else {
                return false;
            };
            let text = |key: &str| {
                entry
                    .get(&key.to_string())
                    .and_then(OrderedValue::as_str)
                    .is_some_and(|value| !value.is_empty())
            };
            let level_ok = matches!(
                entry.get(&"level".to_string()),
                Some(OrderedValue::Int(level)) if (0..=100).contains(level)
            );
            let base_ok = matches!(
                entry.get(&"base_xp".to_string()),
                Some(OrderedValue::Int(base)) if (0..=1000).contains(base)
            );
            let hero_ok = matches!(entry.get(&"hero".to_string()), Some(OrderedValue::Bool(_)));
            let summoned_ok = matches!(
                entry.get(&"summoned".to_string()),
                Some(OrderedValue::Bool(_))
            );
            let side_ok = matches!(
                entry.get(&"side".to_string()),
                Some(OrderedValue::Int(side)) if (0..=1).contains(side)
            );
            if !text("def")
                || !text("projection")
                || !level_ok
                || !base_ok
                || !hero_ok
                || !summoned_ok
                || !side_ok
            {
                return false;
            }
            if entry
                .get(&"hero".to_string())
                .and_then(OrderedValue::as_bool)
                == Some(true)
            {
                for key in ["army_bonus", "personal_bonus"] {
                    if !matches!(
                        entry.get(&key.to_string()),
                        Some(OrderedValue::Int(value)) if (-100..=100).contains(value)
                    ) {
                        return false;
                    }
                }
            }
        }
        self.definitions = definitions_map.clone();
        self.rules = rules.clone();
        self.battle = battle.to_string();
        self.profile = profile.to_string();
        self.content = content.clone();
        self.closed = false;
        true
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn preview(
        &self,
        observation: &OrderedValue,
        winner: i64,
        provider: &dyn Sha256Provider,
    ) -> OrderedValue {
        if self.closed {
            return fail("closed, altered or unfinished battle");
        }
        if !matches!(winner, 0 | 1) {
            return fail("invalid encounter winner");
        }
        let Some(participants_value) = observation.get("participants") else {
            return fail("changed participant");
        };
        let Some(mut participants) = participants_value.as_object().cloned() else {
            return fail("changed participant");
        };
        let Some(units) = observation.get("units").and_then(OrderedValue::as_object) else {
            return fail("changed participant");
        };
        if participants.len() != self.definitions.len() || units.len() != self.definitions.len() {
            return fail("changed participant");
        }
        for (id, _) in self.definitions.iter() {
            if !participants.contains_key(&id.to_string()) || !units.contains_key(&id.to_string()) {
                return fail("changed participant");
            }
        }
        let keys: Vec<String> = participants.keys().cloned().collect();
        let mut enemies: Vec<OrderedValue> = Vec::new();
        let mut army: OrderedMap<String, OrderedValue> = OrderedMap::new();
        let mut side_counts = [0usize; 2];
        for id in keys {
            let Some(mut row) = participants.get(&id).cloned() else {
                continue;
            };
            let Some(row_fields) = row.as_object() else {
                return fail("changed participant");
            };
            let row_id_ok = row_fields
                .get(&"id".to_string())
                .and_then(OrderedValue::as_str)
                == Some(id.as_str());
            let side_value = row_fields
                .get(&"side".to_string())
                .and_then(OrderedValue::as_i64);
            let side_ok = matches!(side_value, Some(0 | 1));
            let alive_ok = matches!(
                row_fields.get(&"alive".to_string()),
                Some(OrderedValue::Bool(_))
            );
            let rounds_ok = matches!(
                row_fields.get(&"start_round".to_string()),
                Some(OrderedValue::Int(value)) if *value >= 0
            ) && matches!(
                row_fields.get(&"end_round".to_string()),
                Some(OrderedValue::Int(value)) if *value >= 0
            );
            let facts_ok = [
                "melee_kills",
                "ranged_kills",
                "melee_damage",
                "ranged_damage",
                "damage_received",
                "casting_stamina",
                "healing",
                "stamina_spent",
                "counter_kills",
                "counter_damage",
            ]
            .iter()
            .all(|key| {
                matches!(
                    row_fields.get(&key.to_string()),
                    Some(OrderedValue::Int(value)) if *value >= 0
                )
            });
            if !row_id_ok || !side_ok || !alive_ok || !rounds_ok || !facts_ok {
                return fail("invalid participant outcome");
            }
            let Some(unit) = units.get(&id).and_then(OrderedValue::as_object) else {
                return fail("changed participant");
            };
            let Some(definition) = self.definitions.get(&id).and_then(OrderedValue::as_object)
            else {
                return fail("changed participant");
            };
            let expected_side = definition
                .get(&"side".to_string())
                .and_then(OrderedValue::as_i64);
            if side_value != expected_side {
                return fail("changed participant");
            }
            side_counts[side_value.unwrap_or(0) as usize] += 1;
            let content_id = unit
                .get(&"content_id".to_string())
                .and_then(OrderedValue::as_str)
                .unwrap_or("");
            let projection = definition
                .get(&"projection".to_string())
                .and_then(OrderedValue::as_str)
                .unwrap_or("");
            let discarded = unit
                .get(&"discarded".to_string())
                .and_then(OrderedValue::as_bool)
                .unwrap_or(false);
            let battle_owned = unit
                .get(&"battle_owned".to_string())
                .and_then(OrderedValue::as_bool)
                .unwrap_or(false);
            let original_empty = unit
                .get(&"original_definition_empty".to_string())
                .and_then(OrderedValue::as_bool)
                .unwrap_or(false);
            if content_id != projection || discarded || battle_owned || !original_empty {
                return fail("changed participant");
            }
            let Some(life) = unit
                .get(&"life".to_string())
                .and_then(OrderedValue::as_i64)
                .filter(|value| *value >= 0)
            else {
                return fail("changed participant");
            };
            let Some(row_map) = row.as_object_mut() else {
                return fail("changed participant");
            };
            for (key, value) in definition.iter() {
                row_map.insert(key.clone(), value.clone());
            }
            row_map.insert("life".to_string(), OrderedValue::Int(life));
            let end_round = row_map
                .get(&"end_round".to_string())
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0);
            let start_round = row_map
                .get(&"start_round".to_string())
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0);
            row_map.insert(
                "rounds".to_string(),
                OrderedValue::Int(end_round - start_round + 1),
            );
            let side = row_map
                .get(&"side".to_string())
                .and_then(OrderedValue::as_i64)
                .unwrap_or(-1);
            if side == 1 {
                enemies.push(row.clone());
            } else {
                let Some(mut copy) = row.as_object().cloned() else {
                    return fail("changed participant");
                };
                let counter_damage = copy
                    .get(&"counter_damage".to_string())
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0);
                let counter_kills = copy
                    .get(&"counter_kills".to_string())
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0);
                let melee_damage = copy
                    .get(&"melee_damage".to_string())
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0)
                    + counter_damage;
                let melee_kills = copy
                    .get(&"melee_kills".to_string())
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0)
                    + counter_kills;
                copy.insert("melee_damage".to_string(), OrderedValue::Int(melee_damage));
                copy.insert("melee_kills".to_string(), OrderedValue::Int(melee_kills));
                army.insert(id.clone(), OrderedValue::Object(copy));
            }
            participants.insert(id, row);
        }
        if side_counts[0] == 0 || side_counts[1] == 0 {
            return fail("invalid participant outcome");
        }
        let identity = match profile::identity(Some(&self.rules), provider) {
            Ok(identity) => identity,
            Err(error) => return fail(&error),
        };
        let payout = if self.profile == "genesis" {
            experience::distribute(
                &self.rules,
                &identity,
                winner == 0,
                &OrderedValue::Array(enemies),
                &OrderedValue::Object(army),
            )
        } else {
            OrderedValue::object([
                ("ok", OrderedValue::Bool(true)),
                ("awards", OrderedValue::Object(OrderedMap::new())),
            ])
        };
        if !is_ok(&payout) {
            return payout;
        }
        OrderedValue::object([
            ("ok", OrderedValue::Bool(true)),
            ("winner", OrderedValue::Int(winner)),
            ("battle", OrderedValue::String(self.battle.clone())),
            ("xp", payout),
            ("content", self.content.clone()),
            ("participants", OrderedValue::Object(participants)),
        ])
    }

    pub fn collect(
        &mut self,
        observation: &OrderedValue,
        winner: i64,
        provider: &dyn Sha256Provider,
    ) -> OrderedValue {
        let outcome = self.preview(observation, winner, provider);
        if is_ok(&outcome) {
            self.closed = true;
        }
        outcome
    }
}
