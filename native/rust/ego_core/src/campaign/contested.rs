//! Contested and province campaign simulation authority (CX-043 C2/C3).
//!
//! Province mode composes the shared contested state and primitives rather
//! than inheriting duplicate rules. All authoritative state, validation,
//! rival policy, journal replay and checkpoint logic lives here.

use crate::campaign::checkpoint::{normalize, replay_bounds_error};
use crate::campaign::design::{
    contested_definition_error, contested_state_error, opening_contested_state,
    province_definition_error,
};
use crate::campaign::encounter::{
    EncounterBinding, ReplayError, collect_contest, prepare_contest, prepared_to_value,
    replay_contest,
};
use crate::campaign::roster::values_only;
use crate::campaign::values::{base_life, content_field_i64, content_field_str, set, whole_value};
use crate::canonical::{Sha256Provider, canonical_json, checked_sha256};
use crate::ordered::{OrderedMap, OrderedValue};

pub const SAVE_VERSION: i64 = 3;

fn empty_object() -> OrderedValue {
    OrderedValue::Object(OrderedMap::new())
}

fn object(pairs: Vec<(&str, OrderedValue)>) -> OrderedValue {
    OrderedValue::object_from(
        pairs
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn str_value(text: impl Into<String>) -> OrderedValue {
    OrderedValue::String(text.into())
}

fn int_value(value: i64) -> OrderedValue {
    OrderedValue::Int(value)
}

fn bool_value(value: bool) -> OrderedValue {
    OrderedValue::Bool(value)
}

pub fn refuse(reason: impl Into<String>) -> OrderedValue {
    object(vec![
        ("ok", bool_value(false)),
        ("reason", str_value(reason)),
    ])
}

pub fn ok(reason: impl Into<String>) -> OrderedValue {
    object(vec![
        ("ok", bool_value(true)),
        ("reason", str_value(reason)),
    ])
}

#[derive(Clone, Debug)]
pub struct ContestedModel {
    pub province: bool,
    pub content: OrderedValue,
    pub state: OrderedValue,
    pub pending: Option<EncounterBinding>,
    pub contest: OrderedValue,
    pub decision: OrderedValue,
    pub journal: Vec<OrderedValue>,
    pub depth: i64,
    pub fingerprint: String,
}

impl ContestedModel {
    // ---------------------------------------------------------------- accessors

    fn unit(&self, id: &str) -> Option<&OrderedValue> {
        self.state
            .get("units")
            .and_then(OrderedValue::as_object)
            .and_then(|units| units.get(&id.to_string()))
    }

    fn unit_mut(&mut self, id: &str) -> Option<&mut OrderedValue> {
        self.state
            .get_mut("units")
            .and_then(OrderedValue::as_object_mut)
            .and_then(|units| units.get_mut(&id.to_string()))
    }

    fn set_unit_field(&mut self, id: &str, key: &str, value: OrderedValue) -> bool {
        if let Some(unit) = self.unit_mut(id) {
            set(unit, key, value);
            true
        } else {
            false
        }
    }

    fn army(&self, id: &str) -> Option<&OrderedValue> {
        self.state
            .get("armies")
            .and_then(OrderedValue::as_object)
            .and_then(|armies| armies.get(&id.to_string()))
    }

    fn army_mut(&mut self, id: &str) -> Option<&mut OrderedValue> {
        self.state
            .get_mut("armies")
            .and_then(OrderedValue::as_object_mut)
            .and_then(|armies| armies.get_mut(&id.to_string()))
    }

    fn set_army_field(&mut self, id: &str, key: &str, value: OrderedValue) {
        if let Some(army) = self.army_mut(id) {
            set(army, key, value);
        }
    }

    fn province_state(&self, id: &str) -> Option<&OrderedValue> {
        self.state
            .get("provinces")
            .and_then(OrderedValue::as_object)
            .and_then(|provinces| provinces.get(&id.to_string()))
    }

    fn province_state_mut(&mut self, id: &str) -> Option<&mut OrderedValue> {
        self.state
            .get_mut("provinces")
            .and_then(OrderedValue::as_object_mut)
            .and_then(|provinces| provinces.get_mut(&id.to_string()))
    }

    fn faction_state(&self, id: &str) -> Option<&OrderedValue> {
        self.state
            .get("factions")
            .and_then(OrderedValue::as_object)
            .and_then(|factions| factions.get(&id.to_string()))
    }

    fn faction_state_mut(&mut self, id: &str) -> Option<&mut OrderedValue> {
        self.state
            .get_mut("factions")
            .and_then(OrderedValue::as_object_mut)
            .and_then(|factions| factions.get_mut(&id.to_string()))
    }

    fn set_faction_field(&mut self, id: &str, key: &str, value: OrderedValue) {
        if let Some(faction) = self.faction_state_mut(id) {
            set(faction, key, value);
        }
    }

    fn knowledge(&self, faction: &str, id: &str) -> Option<&OrderedValue> {
        self.state
            .get("knowledge")
            .and_then(OrderedValue::as_object)
            .and_then(|knowledge| knowledge.get(&faction.to_string()))
            .and_then(OrderedValue::as_object)
            .and_then(|provinces| provinces.get(&id.to_string()))
    }

    fn knowledge_mut(&mut self, faction: &str, id: &str) -> Option<&mut OrderedValue> {
        self.state
            .get_mut("knowledge")
            .and_then(OrderedValue::as_object_mut)
            .and_then(|knowledge| knowledge.get_mut(&faction.to_string()))
            .and_then(OrderedValue::as_object_mut)
            .and_then(|provinces| provinces.get_mut(&id.to_string()))
    }

    fn content_object(&self, key: &str) -> Option<&OrderedMap<String, OrderedValue>> {
        self.content.get(key).and_then(OrderedValue::as_object)
    }

    fn content_province(&self, id: &str) -> Option<&OrderedValue> {
        self.content_object("provinces")
            .and_then(|provinces| provinces.get(&id.to_string()))
    }

    fn content_definition(&self, def: &str) -> Option<&OrderedValue> {
        self.content_object("definitions")
            .and_then(|definitions| definitions.get(&def.to_string()))
    }

    fn max_life_def(&self, def: &str) -> i64 {
        self.content_definition(def).map(base_life).unwrap_or(0)
    }

    fn active_faction(&self) -> String {
        let phase = self
            .state
            .get("phase")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        if phase != "rival" {
            return content_field_str(&self.content, "player").to_string();
        }
        let order = self.rival_order();
        let index = self.state.get("rival_index").map(whole_value).unwrap_or(0) as usize;
        order.get(index).cloned().unwrap_or_default()
    }

    fn rival_order(&self) -> Vec<String> {
        let player = content_field_str(&self.content, "player").to_string();
        let mut order: Vec<String> = self
            .content_object("factions")
            .map(|factions| {
                factions
                    .keys()
                    .filter(|id| **id != player)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        order.sort();
        order
    }

    fn status(&self) -> String {
        self.state
            .get("status")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string()
    }

    fn phase(&self) -> String {
        self.state
            .get("phase")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string()
    }

    fn state_int(&self, key: &str) -> i64 {
        self.state.get(key).map(whole_value).unwrap_or(0)
    }

    fn in_battle(&self) -> bool {
        self.pending.is_some()
    }

    fn note(&mut self, message: String) {
        if let Some(trace) = self
            .state
            .get_mut("trace")
            .and_then(OrderedValue::as_array_mut)
        {
            trace.push(str_value(message));
        }
    }
}

impl ContestedModel {
    pub fn create(definition: OrderedValue, hasher: &dyn Sha256Provider) -> Result<Self, String> {
        let province = definition.get("province_rules").is_some();
        if province {
            if let Some(error) = province_definition_error(&definition) {
                return Err(error.to_string());
            }
        } else {
            if let Some(error) = contested_definition_error(&definition) {
                return Err(error.to_string());
            }
            let opening = opening_contested_state(&definition);
            if let Some(error) = contested_state_error(&definition, &opening) {
                return Err(error.to_string());
            }
        }
        let fingerprint = checked_sha256(hasher, &canonical_json(&definition))?;
        let state = opening_contested_state(&definition);
        let mut model = Self {
            province,
            content: definition,
            state,
            pending: None,
            contest: empty_object(),
            decision: empty_object(),
            journal: Vec::new(),
            depth: 0,
            fingerprint,
        };
        if province {
            model.initialize_provinces();
        }
        Ok(model)
    }

    pub fn content(&self) -> &OrderedValue {
        &self.content
    }

    pub fn snapshot(&self) -> OrderedValue {
        self.state.clone()
    }

    pub fn contest(&self) -> OrderedValue {
        self.contest.clone()
    }

    pub fn in_battle_public(&self) -> bool {
        self.in_battle()
    }

    pub fn auto_contest_public(&mut self, hasher: &dyn Sha256Provider) -> OrderedValue {
        let mut trial = self.clone();
        let result = trial.auto_contest(hasher);
        if result.get("ok").and_then(OrderedValue::as_bool) == Some(true) {
            *self = trial;
        }
        result
    }

    pub fn choose_policy_public(&self, faction: &str, hasher: &dyn Sha256Provider) -> OrderedValue {
        self.choose_policy(faction, hasher)
    }

    pub fn decision(&self) -> OrderedValue {
        self.decision.clone()
    }

    pub fn journal(&self) -> Vec<OrderedValue> {
        self.journal.clone()
    }

    pub fn active_faction_name(&self) -> String {
        self.active_faction()
    }

    pub fn rival_order_list(&self) -> Vec<String> {
        self.rival_order()
    }

    pub fn members_ids(&self, army: &str, province: &str) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        if let Some(units) = self.state.get("units").and_then(OrderedValue::as_object) {
            for (_, unit) in units.iter() {
                let unit_army = unit
                    .get("army")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let unit_province = unit
                    .get("province")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                if unit_army == army
                    && (!army.is_empty() || unit_province == province)
                    && let Some(id) = unit.get("id").and_then(OrderedValue::as_str)
                {
                    ids.push(id.to_string());
                }
            }
        }
        ids.sort();
        if self.province && !army.is_empty() && self.state.has_key("formation") {
            let order: Vec<String> = self
                .state
                .get("formation")
                .and_then(|formation| formation.get(army))
                .and_then(OrderedValue::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let mut sorted: Vec<String> = order
                .into_iter()
                .filter(|id| ids.iter().any(|existing| existing == id))
                .collect();
            for id in &ids {
                if !sorted.iter().any(|existing| existing == id) {
                    sorted.push(id.clone());
                }
            }
            return sorted;
        }
        ids
    }

    pub fn field_at(&self, province: &str) -> String {
        if let Some(armies) = self.state.get("armies").and_then(OrderedValue::as_object) {
            for (id, army) in armies.iter() {
                if army.get("province").and_then(OrderedValue::as_str) == Some(province) {
                    return id.clone();
                }
            }
        }
        String::new()
    }

    pub fn army_count(&self, faction: &str) -> i64 {
        let mut total = 0;
        if let Some(armies) = self.state.get("armies").and_then(OrderedValue::as_object) {
            for (_, army) in armies.iter() {
                if army.get("faction").and_then(OrderedValue::as_str) == Some(faction) {
                    total += 1;
                }
            }
        }
        total
    }

    fn bonus(&self, province: &str, effect: &str, delayed: bool) -> i64 {
        let mut value = 0;
        if let Some(p) = self.province_state(province)
            && let Some(buildings) = p.get("buildings").and_then(OrderedValue::as_object)
        {
            let round = self.state_int("round");
            for (id, turn) in buildings.iter() {
                let Some(building) = self.content_object("buildings").and_then(|all| all.get(id))
                else {
                    continue;
                };
                if building.get("effect").and_then(OrderedValue::as_str) != Some(effect) {
                    continue;
                }
                let built_round = turn.as_i64().unwrap_or(0);
                if !delayed || built_round < round {
                    value += building
                        .get("value")
                        .and_then(OrderedValue::as_i64)
                        .unwrap_or(0);
                }
            }
        }
        value
    }

    fn stability_scale(&self, stability: i64) -> i64 {
        let mut scale = 0;
        if let Some(steps) = self
            .content
            .get("province_rules")
            .and_then(|rules| rules.get("stability"))
            .and_then(OrderedValue::as_array)
        {
            for step in steps {
                let Some(pair) = step.as_array() else {
                    continue;
                };
                if let (Some(threshold), Some(value)) = (
                    pair.first().and_then(OrderedValue::as_i64),
                    pair.get(1).and_then(OrderedValue::as_i64),
                ) && stability >= threshold
                {
                    scale = value;
                }
            }
        }
        scale
    }

    fn yields_value(&self, id: &str, delayed: bool) -> (i64, i64) {
        let Some(authored) = self.content_province(id) else {
            return (0, 0);
        };
        let base_income = authored
            .get("income")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        let base_crystals = authored
            .get("crystals")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        let mut gold = base_income + self.bonus(id, "income", delayed);
        let mut crystals = base_crystals;
        if let Some(p) = self.province_state(id) {
            let round = self.state_int("round");
            if let Some(buildings) = p.get("buildings").and_then(OrderedValue::as_object) {
                for (building_id, turn) in buildings.iter() {
                    let built_round = turn.as_i64().unwrap_or(0);
                    if !delayed || built_round < round {
                        crystals += self
                            .content_object("buildings")
                            .and_then(|all| all.get(building_id))
                            .and_then(|building| building.get("crystal_yield"))
                            .and_then(OrderedValue::as_i64)
                            .unwrap_or(0);
                    }
                }
            }
            let owner = p.get("owner").and_then(OrderedValue::as_str).unwrap_or("");
            let discovered = !owner.is_empty()
                && self
                    .knowledge(owner, id)
                    .and_then(|knowledge| knowledge.get("resource"))
                    .and_then(OrderedValue::as_bool)
                    == Some(true);
            if discovered && let Some(resource) = authored.get("resource") {
                gold += resource
                    .get("gold")
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0);
                crystals += resource
                    .get("crystals")
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0);
            }
            let scale = self.stability_scale(p.get("stability").map(whole_value).unwrap_or(0));
            gold = gold * scale / 100;
            crystals = crystals * scale / 100;
        }
        (gold, crystals)
    }

    pub fn yields_value_public(&self, id: &str, delayed: bool) -> OrderedValue {
        let (gold, crystals) = self.yields_value(id, delayed);
        object(vec![
            ("gold", int_value(gold)),
            ("crystals", int_value(crystals)),
        ])
    }

    pub fn province_income(&self, id: &str, payout: bool) -> i64 {
        if self.province {
            return self.yields_value(id, payout).0;
        }
        let base = self
            .content_province(id)
            .and_then(|province| province.get("income"))
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        base + self.bonus(id, "income", payout)
    }

    pub fn unit_definition(&self, id: &str) -> OrderedValue {
        let Some(unit) = self.unit(id) else {
            return empty_object();
        };
        let def = unit
            .get("def")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let mut result = self
            .content_definition(&def)
            .cloned()
            .unwrap_or_else(empty_object);
        if self.province
            && let Some(hero) = self
                .state
                .get("heroes")
                .and_then(OrderedValue::as_object)
                .and_then(|heroes| heroes.get(&id.to_string()))
        {
            let level = hero
                .get("level")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(1);
            let level_attack = self
                .content
                .get("province_rules")
                .and_then(|rules| rules.get("level_attack"))
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0);
            let attack = result
                .get("attack")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0)
                + (level - 1) * level_attack;
            set(&mut result, "attack", int_value(attack));
            if let Some(slots) = hero.get("slots").and_then(OrderedValue::as_object) {
                for (_, item) in slots.iter() {
                    let Some(item_id) = item.as_str() else {
                        continue;
                    };
                    let Some(inventory_item) = self
                        .state
                        .get("inventory")
                        .and_then(OrderedValue::as_object)
                        .and_then(|inventory| inventory.get(&item_id.to_string()))
                    else {
                        continue;
                    };
                    let Some(equipment_type) =
                        inventory_item.get("type").and_then(OrderedValue::as_str)
                    else {
                        continue;
                    };
                    let Some(equipment) = self
                        .content_object("equipment")
                        .and_then(|all| all.get(equipment_type))
                    else {
                        continue;
                    };
                    let Some(stat) = equipment.get("stat").and_then(OrderedValue::as_str) else {
                        continue;
                    };
                    let value = equipment
                        .get("value")
                        .and_then(OrderedValue::as_i64)
                        .unwrap_or(0);
                    let current = result.get(stat).and_then(OrderedValue::as_i64).unwrap_or(0);
                    set(&mut result, stat, int_value(current + value));
                }
            }
        }
        result
    }

    pub fn hero_stats(&self, id: &str) -> OrderedValue {
        if self.unit(id).is_none()
            || self
                .state
                .get("heroes")
                .and_then(OrderedValue::as_object)
                .is_none_or(|heroes| !heroes.contains_key(&id.to_string()))
        {
            return empty_object();
        }
        let base = self
            .unit(id)
            .and_then(|unit| unit.get("def"))
            .and_then(OrderedValue::as_str)
            .and_then(|def| self.content_definition(def))
            .cloned()
            .unwrap_or_else(empty_object);
        let progress = self
            .state
            .get("heroes")
            .and_then(OrderedValue::as_object)
            .and_then(|heroes| heroes.get(&id.to_string()))
            .cloned()
            .unwrap_or_else(empty_object);
        object(vec![
            ("base", base),
            ("effective", self.unit_definition(id)),
            ("progress", progress),
        ])
    }

    fn price(&self, command: &OrderedValue) -> OrderedValue {
        let op = command
            .get("op")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let id = command
            .get("id")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        match op {
            "build" => {
                let Some(building) = self.content_object("buildings").and_then(|all| all.get(id))
                else {
                    return empty_object();
                };
                object(vec![
                    (
                        "gold",
                        building.get("cost").cloned().unwrap_or(int_value(0)),
                    ),
                    (
                        "crystals",
                        building.get("crystals").cloned().unwrap_or(int_value(0)),
                    ),
                ])
            }
            "recruit" => {
                let Some(recruit) = self.content_object("recruits").and_then(|all| all.get(id))
                else {
                    return empty_object();
                };
                object(vec![
                    ("gold", recruit.get("cost").cloned().unwrap_or(int_value(0))),
                    (
                        "crystals",
                        recruit.get("crystals").cloned().unwrap_or(int_value(0)),
                    ),
                ])
            }
            "hire" => self
                .content_object("heroes")
                .and_then(|all| all.get(id))
                .cloned()
                .unwrap_or_else(empty_object),
            "buy" => self
                .content_object("equipment")
                .and_then(|all| all.get(id))
                .cloned()
                .unwrap_or_else(empty_object),
            _ => object(vec![
                (
                    "gold",
                    self.content
                        .get("recovery_cost")
                        .cloned()
                        .unwrap_or(int_value(0)),
                ),
                ("crystals", int_value(0)),
            ]),
        }
    }

    pub fn price_value(&self, command: &OrderedValue) -> OrderedValue {
        self.price(command)
    }

    fn afford(&self, faction: &str, price: &OrderedValue) -> Result<(), String> {
        for currency in ["gold", "crystals"] {
            let have = self
                .faction_state(faction)
                .and_then(|state| state.get(currency))
                .map(whole_value)
                .unwrap_or(0);
            let need = price.get(currency).map(whole_value).unwrap_or(0);
            if have < need {
                return Err(format!("Not enough {currency} before income."));
            }
        }
        Ok(())
    }

    fn budget(&self, army: &str) -> Result<(), String> {
        let valid_army = self.army(army).is_some_and(|entry| {
            entry.get("faction").and_then(OrderedValue::as_str)
                == Some(self.active_faction().as_str())
        });
        if !valid_army {
            return Err("Select a living active faction army.".to_string());
        }
        let moves = self
            .army(army)
            .and_then(|entry| entry.get("moves"))
            .map(whole_value)
            .unwrap_or(0);
        let moved = self.members_ids(army, "").iter().any(|id| {
            self.unit(id)
                .and_then(|unit| unit.get("moved"))
                .and_then(OrderedValue::as_bool)
                == Some(true)
        });
        if moves == 0 || moved {
            return Err("Travel, Explore and encounters share one movement budget.".to_string());
        }
        Ok(())
    }

    fn spend_move(&mut self, id: &str) {
        self.set_army_field(id, "moves", int_value(0));
        for unit in self.members_ids(id, "") {
            self.set_unit_field(&unit, "moved", bool_value(true));
        }
    }

    fn relocate(&mut self, id: &str, destination: &str) {
        if self.army(id).is_none() {
            return;
        }
        self.set_army_field(id, "province", str_value(destination));
        for unit in self.members_ids(id, "") {
            self.set_unit_field(&unit, "province", str_value(destination));
        }
    }

    fn disband_empty(&mut self, id: &str) {
        if !id.is_empty()
            && self.members_ids(id, "").is_empty()
            && let Some(armies) = self
                .state
                .get_mut("armies")
                .and_then(OrderedValue::as_object_mut)
        {
            armies.remove(&id.to_string());
        }
    }

    fn check_terminal(&mut self) {
        let player = content_field_str(&self.content, "player").to_string();
        let home = self
            .content_object("factions")
            .and_then(|factions| factions.get(&player))
            .and_then(|faction| faction.get("home"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let objective = content_field_str(&self.content, "objective").to_string();
        let home_owner = self
            .province_state(&home)
            .and_then(|province| province.get("owner"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let objective_owner = self
            .province_state(&objective)
            .and_then(|province| province.get("owner"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let completed = self.state_int("completed");
        let round_limit = content_field_i64(&self.content, "round_limit");
        let status = if home_owner != player {
            "defeat"
        } else if objective_owner == player {
            "victory"
        } else if completed >= round_limit {
            "defeat"
        } else {
            "active"
        };
        set(&mut self.state, "status", str_value(status));
        if status != "active" {
            set(&mut self.state, "phase", str_value("complete"));
            set(&mut self.state, "rival_index", int_value(0));
            set(&mut self.state, "rival_commands", int_value(0));
        }
    }
}

impl ContestedModel {
    pub fn query(&self, command: &OrderedValue, hasher: &dyn Sha256Provider) -> Result<(), String> {
        if self.province {
            self.query_province(command, hasher)
        } else {
            self.query_base(command, hasher)
        }
    }

    fn command_fields(op: &str) -> Option<&'static [&'static str]> {
        match op {
            "travel" => Some(&["army", "to"]),
            "transfer" => Some(&["unit", "army"]),
            "form" => Some(&["province", "units"]),
            "build" => Some(&["id"]),
            "recruit" => Some(&["id"]),
            "recover" => Some(&["units"]),
            "end_turn" => Some(&[]),
            _ => None,
        }
    }

    fn query_base(
        &self,
        command: &OrderedValue,
        _hasher: &dyn Sha256Provider,
    ) -> Result<(), String> {
        if self.status() != "active" {
            return Err("Campaign complete.".to_string());
        }
        if self.in_battle() {
            return Err("Resolve the pending encounter first.".to_string());
        }
        let op = command
            .get("op")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let Some(fields) = Self::command_fields(op) else {
            return Err("Unknown command or fields.".to_string());
        };
        let command_size = command.as_object().map(OrderedMap::len).unwrap_or(0);
        if command_size != fields.len() + 1 {
            return Err("Unknown command or fields.".to_string());
        }
        for key in fields {
            let valid = command.get(key).is_some_and(|value| {
                if *key == "units" {
                    value.as_array().is_some()
                } else {
                    value.as_str().is_some()
                }
            });
            if !valid {
                return Err("Invalid command fields.".to_string());
            }
        }
        let faction = self.active_faction();
        match op {
            "end_turn" => {
                if self.phase() != "player" {
                    return Err("Rivals are still resolving.".to_string());
                }
            }
            "travel" => {
                let army = command
                    .get("army")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let to = command
                    .get("to")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                self.travel_query(army, to, &faction)?;
            }
            "transfer" => {
                let unit = command
                    .get("unit")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let army = command
                    .get("army")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                self.transfer_query(unit, army, &faction)?;
            }
            "form" => {
                let province = command
                    .get("province")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let units = command
                    .get("units")
                    .and_then(OrderedValue::as_array)
                    .unwrap_or(&[]);
                self.form_query(province, units, &faction)?;
            }
            _ => {
                self.service_query(command, &faction)?;
            }
        }
        Ok(())
    }

    fn travel_query(&self, army_id: &str, destination: &str, faction: &str) -> Result<(), String> {
        let army = match self.army(army_id) {
            Some(army) if army.get("faction").and_then(OrderedValue::as_str) == Some(faction) => {
                army
            }
            _ => return Err("Select an active faction army.".to_string()),
        };
        let origin = army
            .get("province")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let Some(province_links) = self
            .content_province(origin)
            .and_then(|province| province.get("links"))
            .and_then(OrderedValue::as_array)
        else {
            return Err("Choose an adjacent province.".to_string());
        };
        let linked = self.content_province(destination).is_some()
            && province_links
                .iter()
                .any(|link| link.as_str() == Some(destination));
        if !linked {
            return Err("Choose an adjacent province.".to_string());
        }
        if army.get("moves").map(whole_value).unwrap_or(0) == 0 {
            return Err("Army has no move this round.".to_string());
        }
        for id in self.members_ids(army_id, "") {
            if self
                .unit(&id)
                .and_then(|unit| unit.get("moved"))
                .and_then(OrderedValue::as_bool)
                == Some(true)
            {
                return Err("A troop already moved this round.".to_string());
            }
        }
        let occupant = self.field_at(destination);
        if !occupant.is_empty()
            && self
                .army(&occupant)
                .and_then(|entry| entry.get("faction"))
                .and_then(OrderedValue::as_str)
                == Some(faction)
        {
            return Err("One friendly field army per province.".to_string());
        }
        if self.state_int("serial") >= 1_000_000 {
            return Err("Encounter serial exhausted.".to_string());
        }
        Ok(())
    }

    fn transfer_query(&self, id: &str, army: &str, faction: &str) -> Result<(), String> {
        let unit = match self.unit(id) {
            Some(unit) if unit.get("faction").and_then(OrderedValue::as_str) == Some(faction) => {
                unit
            }
            _ => return Err("Choose a living friendly troop.".to_string()),
        };
        let unit_army = unit
            .get("army")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let unit_province = unit
            .get("province")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let owner = self
            .province_state(unit_province)
            .and_then(|province| province.get("owner"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        if unit_army == army || owner != faction {
            return Err(
                "Transfer requires a different container at a friendly province.".to_string(),
            );
        }
        if !army.is_empty()
            && !self.army(army).is_some_and(|entry| {
                entry.get("faction").and_then(OrderedValue::as_str) == Some(faction)
                    && entry.get("province").and_then(OrderedValue::as_str) == Some(unit_province)
            })
        {
            return Err("Transfer requires a co-located friendly army.".to_string());
        }
        let cap = if army.is_empty() {
            content_field_i64(&self.content, "garrison_cap")
        } else {
            content_field_i64(&self.content, "army_cap")
        };
        if self.members_ids(army, unit_province).len() as i64 >= cap {
            return Err("Destination roster is full.".to_string());
        }
        Ok(())
    }

    fn form_query(
        &self,
        province: &str,
        ids: &[OrderedValue],
        faction: &str,
    ) -> Result<(), String> {
        let owned = self
            .province_state(province)
            .and_then(|entry| entry.get("owner"))
            .and_then(OrderedValue::as_str)
            == Some(faction);
        if !owned {
            return Err("Form at a friendly province.".to_string());
        }
        if !self.field_at(province).is_empty()
            || self.army_count(faction) >= content_field_i64(&self.content, "army_limit")
        {
            return Err("Field army limit or province occupied.".to_string());
        }
        let recipe = ids
            .iter()
            .map(|id| id.as_str().unwrap_or("").to_string())
            .collect::<Vec<String>>();
        let garrison = self.members_ids("", province);
        if ids.is_empty()
            || ids.len() as i64 > content_field_i64(&self.content, "army_cap")
            || self.state_int("next_army") >= 1_000_000
        {
            return Err("Choose troops within army capacity.".to_string());
        }
        let mut seen: Vec<String> = Vec::new();
        for id in &recipe {
            if ids.iter().filter(|item| item.as_str().is_none()).count() > 0
                || seen.iter().any(|existing| existing == id)
                || !garrison.iter().any(|existing| existing == id)
            {
                return Err("Choose distinct living garrison troops here.".to_string());
            }
            seen.push(id.clone());
        }
        Ok(())
    }

    fn service_query(&self, command: &OrderedValue, faction: &str) -> Result<(), String> {
        let home = self
            .content_object("factions")
            .and_then(|factions| factions.get(faction))
            .and_then(|entry| entry.get("home"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let home_owner = self
            .province_state(&home)
            .and_then(|province| province.get("owner"))
            .and_then(OrderedValue::as_str);
        if home_owner != Some(faction) {
            return Err("Faction does not control its Home.".to_string());
        }
        if self
            .faction_state(faction)
            .and_then(|entry| entry.get("service"))
            .map(whole_value)
            .unwrap_or(0)
            == self.state_int("round")
        {
            return Err("One paid service per faction round.".to_string());
        }
        let op = command
            .get("op")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let id = command
            .get("id")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let mut price = content_field_i64(&self.content, "recovery_cost");
        let buildings = self
            .province_state(&home)
            .and_then(|province| province.get("buildings"))
            .and_then(OrderedValue::as_object)
            .cloned()
            .unwrap_or_default();
        match op {
            "build" => {
                let Some(building) = self.content_object("buildings").and_then(|all| all.get(id))
                else {
                    return Err("Unknown building.".to_string());
                };
                if buildings.contains_key(&id.to_string()) {
                    return Err("Already built.".to_string());
                }
                if let Some(requires) = building.get("requires").and_then(OrderedValue::as_array) {
                    for prerequisite in requires {
                        let Some(prerequisite) = prerequisite.as_str() else {
                            continue;
                        };
                        if !buildings.contains_key(&prerequisite.to_string()) {
                            let name = self
                                .content_object("buildings")
                                .and_then(|all| all.get(prerequisite))
                                .and_then(|row| row.get("name"))
                                .and_then(OrderedValue::as_str)
                                .unwrap_or("");
                            return Err(format!("Requires {name}."));
                        }
                    }
                }
                price = building
                    .get("cost")
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0);
            }
            "recruit" => {
                let Some(recruit) = self.content_object("recruits").and_then(|all| all.get(id))
                else {
                    return Err("Unknown recruit.".to_string());
                };
                let requires = recruit
                    .get("requires")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                if !requires.is_empty() && !buildings.contains_key(&requires.to_string()) {
                    let name = self
                        .content_object("buildings")
                        .and_then(|all| all.get(requires))
                        .and_then(|row| row.get("name"))
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("");
                    return Err(format!("Requires {name}."));
                }
                if self.members_ids("", &home).len() as i64
                    >= content_field_i64(&self.content, "garrison_cap")
                    || self.state_int("next_unit") >= 1_000_000
                {
                    return Err("Home garrison is full or allocation limit reached.".to_string());
                }
                price = recruit
                    .get("cost")
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0);
            }
            "recover" => {
                let ids = command
                    .get("units")
                    .and_then(OrderedValue::as_array)
                    .map(|items| items.to_vec())
                    .unwrap_or_default();
                if ids.is_empty() {
                    return Err("Select wounded troops at Home.".to_string());
                }
                let mut seen: Vec<String> = Vec::new();
                for item in &ids {
                    let Some(id) = item.as_str() else {
                        return Err("Choose distinct living wounded troops.".to_string());
                    };
                    if seen.iter().any(|existing| existing == id) || self.unit(id).is_none() {
                        return Err("Choose distinct living wounded troops.".to_string());
                    }
                    let unit = self.unit(id).cloned().unwrap_or_else(empty_object);
                    let unit_faction = unit
                        .get("faction")
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("");
                    let unit_province = unit
                        .get("province")
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("");
                    let def = unit.get("def").and_then(OrderedValue::as_str).unwrap_or("");
                    let life = unit.get("life").map(whole_value).unwrap_or(0);
                    if unit_faction != faction
                        || unit_province != home
                        || life >= self.max_life_def(def)
                    {
                        return Err(
                            "Recovery targets must be wounded friendly troops at Home.".to_string()
                        );
                    }
                    seen.push(id.to_string());
                }
            }
            _ => {}
        }
        let gold = self
            .faction_state(faction)
            .and_then(|entry| entry.get("gold"))
            .map(whole_value)
            .unwrap_or(0);
        if gold < price {
            return Err("Not enough gold before income.".to_string());
        }
        Ok(())
    }

    fn local_service_query(&self, command: &OrderedValue) -> Result<(), String> {
        let faction = self.active_faction();
        let province = command
            .get("province")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let owned = self
            .province_state(province)
            .and_then(|entry| entry.get("owner"))
            .and_then(OrderedValue::as_str)
            == Some(faction.as_str());
        if !owned {
            return Err("Service target must be an owned settlement.".to_string());
        }
        if self
            .faction_state(&faction)
            .and_then(|entry| entry.get("service"))
            .map(whole_value)
            .unwrap_or(0)
            == self.state_int("round")
        {
            return Err("One shared paid service per faction round.".to_string());
        }
        let state_province = self
            .province_state(province)
            .cloned()
            .unwrap_or_else(empty_object);
        let authored = self
            .content_province(province)
            .cloned()
            .unwrap_or_else(empty_object);
        let capital = authored.get("tier").and_then(OrderedValue::as_str) == Some("capital");
        let op = command
            .get("op")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let id = command
            .get("id")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let buildings = state_province
            .get("buildings")
            .and_then(OrderedValue::as_object)
            .cloned()
            .unwrap_or_default();
        match op {
            "build" => {
                let Some(building) = self.content_object("buildings").and_then(|all| all.get(id))
                else {
                    return Err("Unknown or already built facility.".to_string());
                };
                if buildings.contains_key(&id.to_string()) {
                    return Err("Unknown or already built facility.".to_string());
                }
                let district_capital =
                    building.get("district").and_then(OrderedValue::as_str) == Some("capital");
                if district_capital != capital {
                    return Err("Wrong settlement district.".to_string());
                }
                if let Some(terrains) = building.get("terrains").and_then(OrderedValue::as_array) {
                    let terrain = authored.get("terrain").and_then(OrderedValue::as_str);
                    if !terrain.is_some_and(|terrain| {
                        terrains.iter().any(|item| item.as_str() == Some(terrain))
                    }) {
                        return Err("Ineligible terrain.".to_string());
                    }
                }
                if let Some(requires) = building.get("requires").and_then(OrderedValue::as_array) {
                    for required in requires {
                        let Some(required) = required.as_str() else {
                            continue;
                        };
                        if !buildings.contains_key(&required.to_string()) {
                            let name = self
                                .content_object("buildings")
                                .and_then(|all| all.get(required))
                                .and_then(|row| row.get("name"))
                                .and_then(OrderedValue::as_str)
                                .unwrap_or("");
                            return Err(format!("Local prerequisite: {name}"));
                        }
                    }
                }
            }
            "recruit" => {
                let Some(recruit) = self.content_object("recruits").and_then(|all| all.get(id))
                else {
                    return Err("Unknown recruit.".to_string());
                };
                let required = recruit
                    .get("requires")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                if (!capital && required.is_empty())
                    || (!required.is_empty() && !buildings.contains_key(&required.to_string()))
                {
                    return Err("Local recruitment facility required.".to_string());
                }
                if self.members_ids("", province).len() as i64
                    >= content_field_i64(&self.content, "garrison_cap")
                {
                    return Err("Settlement garrison is full.".to_string());
                }
            }
            "recover" => {
                let units = command
                    .get("units")
                    .and_then(OrderedValue::as_array)
                    .map(|items| items.to_vec())
                    .unwrap_or_default();
                if units.is_empty() {
                    return Err("Select wounded local survivors.".to_string());
                }
                let mut seen: Vec<String> = Vec::new();
                for item in &units {
                    let Some(unit_id) = item.as_str() else {
                        return Err("Invalid recovery selection.".to_string());
                    };
                    if seen.iter().any(|existing| existing == unit_id)
                        || self.unit(unit_id).is_none()
                    {
                        return Err("Invalid recovery selection.".to_string());
                    }
                    let unit = self.unit(unit_id).cloned().unwrap_or_else(empty_object);
                    let unit_faction = unit
                        .get("faction")
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("");
                    let unit_province = unit
                        .get("province")
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("");
                    let def = unit.get("def").and_then(OrderedValue::as_str).unwrap_or("");
                    let life = unit.get("life").map(whole_value).unwrap_or(0);
                    if unit_faction != faction
                        || unit_province != province
                        || life >= self.max_life_def(def)
                    {
                        return Err("Recover wounded friendly local survivors only.".to_string());
                    }
                    seen.push(unit_id.to_string());
                }
            }
            "hire" => {
                let exists = self
                    .content_object("heroes")
                    .is_some_and(|heroes| heroes.contains_key(&id.to_string()));
                let hired = self
                    .state
                    .get("heroes")
                    .and_then(OrderedValue::as_object)
                    .is_some_and(|heroes| heroes.contains_key(&format!("{faction}:{id}")));
                if !exists || hired {
                    return Err("Unknown or already hired hero identity.".to_string());
                }
                if self.members_ids("", province).len() as i64
                    >= content_field_i64(&self.content, "garrison_cap")
                {
                    return Err("Settlement garrison is full, including leaders.".to_string());
                }
            }
            "buy" => {
                let hero = command
                    .get("hero")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let valid = self
                    .content_object("equipment")
                    .is_some_and(|equipment| equipment.contains_key(&id.to_string()))
                    && self.unit(hero).is_some()
                    && self
                        .state
                        .get("heroes")
                        .and_then(OrderedValue::as_object)
                        .is_some_and(|heroes| heroes.contains_key(&hero.to_string()))
                    && self.unit(hero).is_some_and(|unit| {
                        unit.get("faction").and_then(OrderedValue::as_str) == Some(faction.as_str())
                            && unit.get("province").and_then(OrderedValue::as_str) == Some(province)
                    });
                if !valid {
                    return Err("Buy equipment for a living local hero.".to_string());
                }
                let owned_item = self
                    .state
                    .get("inventory")
                    .and_then(OrderedValue::as_object)
                    .is_some_and(|inventory| inventory.contains_key(&format!("{hero}:{id}")));
                if owned_item {
                    return Err("Hero already owns this item.".to_string());
                }
            }
            _ => {}
        }
        let price = self.price_value(command);
        self.afford(&faction, &price)
    }
}

impl ContestedModel {
    fn query_province(
        &self,
        command: &OrderedValue,
        hasher: &dyn Sha256Provider,
    ) -> Result<(), String> {
        if !values_only(command)
            || command.as_object().is_none()
            || command.get("op").and_then(OrderedValue::as_str).is_none()
        {
            return Err("Invalid command.".to_string());
        }
        if self.status() != "active" || self.in_battle() {
            return Err("Resolve the encounter or campaign first.".to_string());
        }
        let op = command
            .get("op")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        if self.decision.as_object().is_some_and(|map| !map.is_empty()) {
            if op != "decide" {
                return Err("Choose Fight, Withdraw or Negotiate first.".to_string());
            }
            return self.decision_query(command, hasher);
        }
        let fields: Option<&'static [&'static str]> = match op {
            "explore" | "site" => Some(&["army"]),
            "build" | "recruit" => Some(&["id", "province"]),
            "recover" => Some(&["units", "province"]),
            "hire" => Some(&["id", "province"]),
            "buy" => Some(&["id", "hero", "province"]),
            "assign" => Some(&["hero", "army"]),
            "equip" => Some(&["hero", "item"]),
            "unequip" => Some(&["hero", "slot"]),
            "order" => Some(&["army", "units"]),
            _ => None,
        };
        let Some(fields) = fields else {
            if op == "transfer" || op == "form" {
                let base = self.query_base(command, hasher);
                if base.is_ok() {
                    if op == "transfer" {
                        let unit = command
                            .get("unit")
                            .and_then(OrderedValue::as_str)
                            .unwrap_or("");
                        if self
                            .state
                            .get("heroes")
                            .and_then(OrderedValue::as_object)
                            .is_some_and(|heroes| heroes.contains_key(&unit.to_string()))
                        {
                            return Err("Use the leader assignment command.".to_string());
                        }
                    }
                    if op == "form" {
                        let units = command
                            .get("units")
                            .and_then(OrderedValue::as_array)
                            .map(|items| items.to_vec())
                            .unwrap_or_default();
                        let has_hero = units.iter().any(|item| {
                            item.as_str().is_some_and(|id| {
                                self.state
                                    .get("heroes")
                                    .and_then(OrderedValue::as_object)
                                    .is_some_and(|heroes| heroes.contains_key(&id.to_string()))
                            })
                        });
                        if has_hero {
                            return Err("Form with troops, then assign a leader.".to_string());
                        }
                    }
                }
                return base;
            }
            return self.query_base(command, hasher);
        };
        let command_size = command.as_object().map(OrderedMap::len).unwrap_or(0);
        if command_size != fields.len() + 1 {
            return Err("Invalid command fields.".to_string());
        }
        for key in fields {
            let valid = command.get(key).is_some_and(|value| {
                if *key == "units" {
                    value.as_array().is_some()
                } else {
                    value.as_str().is_some()
                }
            });
            if !valid {
                return Err("Invalid command values.".to_string());
            }
        }
        match op {
            "explore" | "site" => {
                let army = command
                    .get("army")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                self.budget(army)?;
                let province = self
                    .army(army)
                    .and_then(|entry| entry.get("province"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let faction = self.active_faction();
                let knowledge = self
                    .knowledge(&faction, &province)
                    .cloned()
                    .unwrap_or_else(empty_object);
                if op == "explore" {
                    let owner = self
                        .province_state(&province)
                        .and_then(|entry| entry.get("owner"))
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("");
                    let progress = knowledge.get("progress").map(whole_value).unwrap_or(0);
                    if (!owner.is_empty() && owner != faction) || progress == 100 {
                        return Err("Explore a friendly/neutral province below 100%.".to_string());
                    }
                } else {
                    let site_discovered =
                        knowledge.get("site").and_then(OrderedValue::as_bool) == Some(true);
                    let site_status = self
                        .province_state(&province)
                        .and_then(|entry| entry.get("site"))
                        .and_then(|site| site.get("status"))
                        .and_then(OrderedValue::as_str);
                    if !site_discovered || site_status != Some("guarded") {
                        return Err("No discovered guarded site here.".to_string());
                    }
                }
                Ok(())
            }
            "build" | "recruit" | "recover" | "hire" | "buy" => self.local_service_query(command),
            "assign" | "equip" | "unequip" => self.hero_query(command),
            "order" => {
                let army = command
                    .get("army")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let valid_army = self.army(army).is_some_and(|entry| {
                    entry.get("faction").and_then(OrderedValue::as_str)
                        == Some(self.active_faction().as_str())
                });
                if !valid_army {
                    return Err("Select a friendly army.".to_string());
                }
                let units = command
                    .get("units")
                    .and_then(OrderedValue::as_array)
                    .map(|items| items.to_vec())
                    .unwrap_or_default();
                if units.iter().any(|item| item.as_str().is_none()) {
                    return Err("Formation IDs must be strings.".to_string());
                }
                let mut proposed: Vec<String> = units
                    .iter()
                    .map(|item| item.as_str().unwrap_or("").to_string())
                    .collect();
                let mut expected = self.members_ids(army, "");
                proposed.sort();
                expected.sort();
                if proposed != expected {
                    return Err("Order must contain each army member exactly once.".to_string());
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn decision_query(
        &self,
        command: &OrderedValue,
        hasher: &dyn Sha256Provider,
    ) -> Result<(), String> {
        let valid = command.as_object().map(OrderedMap::len) == Some(3)
            && command
                .get("choice")
                .and_then(OrderedValue::as_str)
                .is_some()
            && command
                .get("token")
                .and_then(OrderedValue::as_str)
                .is_some()
            && matches!(
                command.get("choice").and_then(OrderedValue::as_str),
                Some("fight" | "withdraw" | "negotiate")
            );
        if !valid {
            return Err("Invalid encounter decision.".to_string());
        }
        let token = command
            .get("token")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let decision_token = self
            .decision
            .get("token")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let stamp = self
            .decision
            .get("stamp")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let expected_stamp = self.terms_stamp(hasher)?;
        if token != decision_token || stamp != expected_stamp {
            return Err("Stale encounter terms; position, control or funds changed.".to_string());
        }
        let choice = command
            .get("choice")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        if choice == "withdraw" {
            return Ok(());
        }
        let army = self
            .decision
            .get("army")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        self.budget(army)?;
        if choice == "negotiate" {
            if self
                .decision
                .get("negotiate")
                .and_then(OrderedValue::as_bool)
                != Some(true)
            {
                return Err("Negotiation is not offered.".to_string());
            }
            let price = self
                .decision
                .get("price")
                .cloned()
                .unwrap_or_else(empty_object);
            return self.afford(&self.active_faction(), &price);
        }
        Ok(())
    }

    fn hero_query(&self, command: &OrderedValue) -> Result<(), String> {
        let faction = self.active_faction();
        let hero = command
            .get("hero")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let valid_hero = self
            .state
            .get("heroes")
            .and_then(OrderedValue::as_object)
            .is_some_and(|heroes| heroes.contains_key(&hero.to_string()))
            && self.unit(hero).is_some()
            && self
                .unit(hero)
                .and_then(|unit| unit.get("faction"))
                .and_then(OrderedValue::as_str)
                == Some(faction.as_str());
        if !valid_hero {
            return Err("Select a living friendly hero.".to_string());
        }
        let unit = self.unit(hero).cloned().unwrap_or_else(empty_object);
        let province = unit
            .get("province")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let owned = self
            .province_state(province)
            .and_then(|entry| entry.get("owner"))
            .and_then(OrderedValue::as_str)
            == unit.get("faction").and_then(OrderedValue::as_str);
        if !owned {
            return Err("Use an owned settlement.".to_string());
        }
        let hero_state = self
            .state
            .get("heroes")
            .and_then(OrderedValue::as_object)
            .and_then(|heroes| heroes.get(&hero.to_string()))
            .cloned()
            .unwrap_or_else(empty_object);
        let slots = hero_state
            .get("slots")
            .and_then(OrderedValue::as_object)
            .cloned()
            .unwrap_or_default();
        let op = command
            .get("op")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        match op {
            "assign" => {
                let army = command
                    .get("army")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let unit_army = unit
                    .get("army")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                if unit_army == army {
                    return Err("Leader already assigned there.".to_string());
                }
                if army.is_empty() {
                    if self.members_ids("", province).len() as i64
                        >= content_field_i64(&self.content, "garrison_cap")
                    {
                        return Err("Settlement garrison is full.".to_string());
                    }
                } else {
                    let army_row = self.army(army);
                    let valid_army = army_row.is_some_and(|entry| {
                        entry.get("faction").and_then(OrderedValue::as_str)
                            == unit.get("faction").and_then(OrderedValue::as_str)
                            && entry.get("province").and_then(OrderedValue::as_str)
                                == Some(province)
                    });
                    let members = self.members_ids(army, "");
                    let has_hero = members.iter().any(|id| {
                        self.state
                            .get("heroes")
                            .and_then(OrderedValue::as_object)
                            .is_some_and(|heroes| heroes.contains_key(id))
                    });
                    if !valid_army
                        || members.len() as i64 >= content_field_i64(&self.content, "army_cap")
                        || has_hero
                    {
                        return Err(
                            "Co-located army needs one free slot and no leader.".to_string()
                        );
                    }
                }
            }
            "equip" => {
                let item = command
                    .get("item")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let inventory_item = self
                    .state
                    .get("inventory")
                    .and_then(OrderedValue::as_object)
                    .and_then(|inventory| inventory.get(&item.to_string()));
                let belongs = inventory_item.is_some_and(|entry| {
                    entry.get("hero").and_then(OrderedValue::as_str) == Some(hero)
                });
                if !belongs {
                    return Err("Item must belong to this hero.".to_string());
                }
                let item_type = inventory_item
                    .and_then(|entry| entry.get("type"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let slot = self
                    .content_object("equipment")
                    .and_then(|all| all.get(item_type))
                    .and_then(|equipment| equipment.get("slot"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                if slots.contains_key(&slot.to_string()) {
                    return Err("Unequip the occupied slot first.".to_string());
                }
            }
            "unequip" => {
                let slot = command
                    .get("slot")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                if !slots.contains_key(&slot.to_string()) {
                    return Err("Slot is empty.".to_string());
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn terms_stamp(&self, hasher: &dyn Sha256Provider) -> Result<String, String> {
        let payload = object(vec![
            (
                "armies",
                self.state
                    .get("armies")
                    .cloned()
                    .unwrap_or_else(empty_object),
            ),
            (
                "units",
                self.state
                    .get("units")
                    .cloned()
                    .unwrap_or_else(empty_object),
            ),
            (
                "provinces",
                self.state
                    .get("provinces")
                    .cloned()
                    .unwrap_or_else(empty_object),
            ),
            (
                "factions",
                self.state
                    .get("factions")
                    .cloned()
                    .unwrap_or_else(empty_object),
            ),
        ]);
        checked_sha256(hasher, &canonical_json(&payload))
    }
}

impl ContestedModel {
    fn set_state(&mut self, key: &str, value: OrderedValue) {
        set(&mut self.state, key, value);
    }

    pub fn execute(&mut self, command: &OrderedValue, hasher: &dyn Sha256Provider) -> OrderedValue {
        let mut trial = self.clone();
        let result = trial.execute_inner(command, hasher);
        if result.get("ok").and_then(OrderedValue::as_bool) == Some(true) {
            *self = trial;
        }
        result
    }

    fn execute_inner(
        &mut self,
        command: &OrderedValue,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        if self.province {
            self.execute_province(command, hasher)
        } else {
            self.execute_base(command, hasher)
        }
    }

    fn execute_base(
        &mut self,
        command: &OrderedValue,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        if let Err(reason) = self.query_base(command, hasher) {
            return refuse(reason);
        }
        let faction = self.active_faction();
        let op = command
            .get("op")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        match op {
            "travel" => {
                let army = command
                    .get("army")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let to = command
                    .get("to")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                return self.travel_entry(&army, &to, hasher);
            }
            "transfer" => {
                let unit_id = command
                    .get("unit")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let army = command
                    .get("army")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let old = self
                    .unit(&unit_id)
                    .and_then(|unit| unit.get("army"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                self.set_unit_field(&unit_id, "army", str_value(&army));
                let moved = self
                    .unit(&unit_id)
                    .and_then(|unit| unit.get("moved"))
                    .and_then(OrderedValue::as_bool)
                    == Some(true);
                if !army.is_empty() && moved {
                    self.set_army_field(&army, "moves", int_value(0));
                }
                self.disband_empty(&old);
            }
            "form" => {
                let id = format!("formed-{}", self.state_int("next_army"));
                let next = self.state_int("next_army") + 1;
                self.set_state("next_army", int_value(next));
                let province = command
                    .get("province")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let round = self.state_int("round");
                if let Some(armies) = self
                    .state
                    .get_mut("armies")
                    .and_then(OrderedValue::as_object_mut)
                {
                    armies.insert(
                        id.clone(),
                        object(vec![
                            ("faction", str_value(&faction)),
                            ("province", str_value(&province)),
                            ("moves", int_value(0)),
                            ("formed_round", int_value(round)),
                        ]),
                    );
                }
                let units = command
                    .get("units")
                    .and_then(OrderedValue::as_array)
                    .map(|items| items.to_vec())
                    .unwrap_or_default();
                for unit in units {
                    if let Some(unit_id) = unit.as_str() {
                        self.set_unit_field(unit_id, "army", str_value(&id));
                    }
                }
            }
            "build" | "recruit" | "recover" => {
                self.service(command, &faction);
            }
            "end_turn" => {
                self.set_state("phase", str_value("rival"));
                self.note("End Turn: rival phases before payout".to_string());
                return self.advance_rivals(hasher);
            }
            _ => {}
        }
        self.note(format!("{faction} {}", canonical_json(command)));
        ok("Command applied.")
    }

    fn execute_province(
        &mut self,
        command: &OrderedValue,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        if let Err(reason) = self.query_province(command, hasher) {
            return refuse(reason);
        }
        self.depth += 1;
        let result = self.apply_province(command, hasher);
        self.depth -= 1;
        self.sync_memory();
        if self.decision.as_object().is_some_and(|map| !map.is_empty()) {
            let stamp = match self.terms_stamp(hasher) {
                Ok(stamp) => stamp,
                Err(error) => return refuse(error),
            };
            let attempt = self.decision.get("attempt").map(whole_value).unwrap_or(0);
            set(&mut self.decision, "stamp", str_value(&stamp));
            set(
                &mut self.decision,
                "token",
                str_value(format!("{attempt}:{stamp}")),
            );
        }
        if result.get("ok").and_then(OrderedValue::as_bool) == Some(true) && self.depth == 0 {
            self.journal.push(object(vec![
                ("op", str_value("command")),
                ("command", command.clone()),
            ]));
        }
        result
    }

    fn apply_province(
        &mut self,
        command: &OrderedValue,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        let op = command
            .get("op")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        match op {
            "explore" => {
                let army = command
                    .get("army")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let faction = self.active_faction();
                let id = self
                    .army(&army)
                    .and_then(|entry| entry.get("province"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let explore = self
                    .content
                    .get("province_rules")
                    .and_then(|rules| rules.get("explore"))
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0);
                let progress = self
                    .knowledge(&faction, &id)
                    .and_then(|knowledge| knowledge.get("progress"))
                    .map(whole_value)
                    .unwrap_or(0);
                let new_progress = std::cmp::min(100, progress + explore);
                if let Some(knowledge) = self.knowledge_mut(&faction, &id) {
                    set(knowledge, "progress", int_value(new_progress));
                }
                let authored = self
                    .content_province(&id)
                    .cloned()
                    .unwrap_or_else(empty_object);
                for feature in ["resource", "site"] {
                    let feature_value = authored.get(feature).cloned().unwrap_or_else(empty_object);
                    let non_empty = feature_value.as_object().is_some_and(|map| !map.is_empty());
                    let threshold = feature_value.get("threshold").map(whole_value).unwrap_or(0);
                    if non_empty
                        && new_progress >= threshold
                        && let Some(knowledge) = self.knowledge_mut(&faction, &id)
                    {
                        set(knowledge, feature, bool_value(true));
                    }
                }
                self.spend_move(&army);
                self.note(format!(
                    "{faction} explores {id} to {new_progress}%; discovery applies at next eligible payout"
                ));
            }
            "site" => {
                let army = command
                    .get("army")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let province = self
                    .army(&army)
                    .and_then(|entry| entry.get("province"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                return self.prepare_choice(&army, &province, "site", hasher);
            }
            "decide" => {
                let choice = command
                    .get("choice")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                return self.decide(&choice, hasher);
            }
            "build" | "recruit" | "recover" | "hire" | "buy" => {
                self.local_service(command);
            }
            "assign" => {
                let hero = command
                    .get("hero")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let army = command
                    .get("army")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let old = self
                    .unit(&hero)
                    .and_then(|unit| unit.get("army"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                self.set_unit_field(&hero, "army", str_value(&army));
                let moved = self
                    .unit(&hero)
                    .and_then(|unit| unit.get("moved"))
                    .and_then(OrderedValue::as_bool)
                    == Some(true);
                if !army.is_empty() && moved {
                    self.set_army_field(&army, "moves", int_value(0));
                }
                self.disband_empty(&old);
            }
            "equip" => {
                let hero = command
                    .get("hero")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let item = command
                    .get("item")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let item_type = self
                    .state
                    .get("inventory")
                    .and_then(OrderedValue::as_object)
                    .and_then(|inventory| inventory.get(&item))
                    .and_then(|entry| entry.get("type"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let slot = self
                    .content_object("equipment")
                    .and_then(|all| all.get(&item_type))
                    .and_then(|entry| entry.get("slot"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                if let Some(heroes) = self
                    .state
                    .get_mut("heroes")
                    .and_then(OrderedValue::as_object_mut)
                    && let Some(hero_row) = heroes.get_mut(&hero)
                    && let Some(slots) = hero_row
                        .get_mut("slots")
                        .and_then(OrderedValue::as_object_mut)
                {
                    slots.insert(slot, str_value(&item));
                }
                if let Some(inventory) = self
                    .state
                    .get_mut("inventory")
                    .and_then(OrderedValue::as_object_mut)
                    && let Some(entry) = inventory.get_mut(&item)
                {
                    set(entry, "equipped", bool_value(true));
                }
            }
            "unequip" => {
                let hero = command
                    .get("hero")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let slot = command
                    .get("slot")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let item = self
                    .state
                    .get("heroes")
                    .and_then(OrderedValue::as_object)
                    .and_then(|heroes| heroes.get(&hero))
                    .and_then(|row| row.get("slots"))
                    .and_then(OrderedValue::as_object)
                    .and_then(|slots| slots.get(&slot))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                if let Some(inventory) = self
                    .state
                    .get_mut("inventory")
                    .and_then(OrderedValue::as_object_mut)
                    && let Some(entry) = inventory.get_mut(&item)
                {
                    set(entry, "equipped", bool_value(false));
                }
                if let Some(heroes) = self
                    .state
                    .get_mut("heroes")
                    .and_then(OrderedValue::as_object_mut)
                    && let Some(hero_row) = heroes.get_mut(&hero)
                    && let Some(slots) = hero_row
                        .get_mut("slots")
                        .and_then(OrderedValue::as_object_mut)
                {
                    slots.remove(&slot);
                }
            }
            "order" => {
                let army = command
                    .get("army")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let units = command
                    .get("units")
                    .and_then(OrderedValue::as_array)
                    .map(|items| items.to_vec())
                    .unwrap_or_default();
                if let Some(formation) = self
                    .state
                    .get_mut("formation")
                    .and_then(OrderedValue::as_object_mut)
                {
                    formation.insert(army, OrderedValue::Array(units));
                }
            }
            _ => return self.execute_base(command, hasher),
        }
        let faction = self.active_faction();
        self.note(format!("{faction} {}", canonical_json(command)));
        ok("Command applied.")
    }

    fn service(&mut self, command: &OrderedValue, faction: &str) {
        let home = self
            .content_object("factions")
            .and_then(|factions| factions.get(faction))
            .and_then(|entry| entry.get("home"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let round = self.state_int("round");
        let op = command
            .get("op")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let id = command
            .get("id")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let mut price = content_field_i64(&self.content, "recovery_cost");
        let mut record_id = String::new();
        match op.as_str() {
            "build" => {
                price = self
                    .content_object("buildings")
                    .and_then(|all| all.get(&id))
                    .and_then(|building| building.get("cost"))
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0);
                if let Some(province) = self.province_state_mut(&home)
                    && let Some(buildings) = province
                        .get_mut("buildings")
                        .and_then(OrderedValue::as_object_mut)
                {
                    buildings.insert(id.clone(), int_value(round));
                }
                record_id = id;
            }
            "recruit" => {
                price = self
                    .content_object("recruits")
                    .and_then(|all| all.get(&id))
                    .and_then(|recruit| recruit.get("cost"))
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0);
                let unit_id = format!("recruited-{}", self.state_int("next_unit"));
                let next = self.state_int("next_unit") + 1;
                self.set_state("next_unit", int_value(next));
                let life = self.max_life_def(&id);
                if let Some(units) = self
                    .state
                    .get_mut("units")
                    .and_then(OrderedValue::as_object_mut)
                {
                    units.insert(
                        unit_id.clone(),
                        object(vec![
                            ("id", str_value(&unit_id)),
                            ("def", str_value(&id)),
                            ("life", int_value(life)),
                            ("faction", str_value(faction)),
                            ("army", str_value("")),
                            ("province", str_value(&home)),
                            ("moved", bool_value(false)),
                        ]),
                    );
                }
                record_id = unit_id;
            }
            "recover" => {
                let heal = content_field_i64(&self.content, "recovery_life")
                    + self.bonus(&home, "recovery", false);
                let ids = command
                    .get("units")
                    .and_then(OrderedValue::as_array)
                    .map(|items| items.to_vec())
                    .unwrap_or_default();
                for item in ids {
                    let Some(unit_id) = item.as_str() else {
                        continue;
                    };
                    let Some(def) = self
                        .unit(unit_id)
                        .and_then(|unit| unit.get("def"))
                        .and_then(OrderedValue::as_str)
                        .map(str::to_string)
                    else {
                        continue;
                    };
                    let life = self
                        .unit(unit_id)
                        .and_then(|unit| unit.get("life"))
                        .map(whole_value)
                        .unwrap_or(0);
                    let healed = std::cmp::min(self.max_life_def(&def), life + heal);
                    self.set_unit_field(unit_id, "life", int_value(healed));
                }
            }
            _ => {}
        }
        let gold = self
            .faction_state(faction)
            .and_then(|entry| entry.get("gold"))
            .map(whole_value)
            .unwrap_or(0);
        self.set_faction_field(faction, "gold", int_value(gold - price));
        self.set_faction_field(faction, "service", int_value(round));
        let record = object(vec![
            ("round", int_value(round)),
            ("op", str_value(&op)),
            ("id", str_value(record_id)),
        ]);
        if let Some(services) = self
            .state
            .get_mut("factions")
            .and_then(OrderedValue::as_object_mut)
            .and_then(|factions| factions.get_mut(&faction.to_string()))
            .and_then(|entry| entry.get_mut("services"))
            .and_then(OrderedValue::as_array_mut)
        {
            services.push(record);
        }
    }

    fn local_service(&mut self, command: &OrderedValue) {
        let faction = self.active_faction();
        let price = self.price(command);
        let round = self.state_int("round");
        let op = command
            .get("op")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let id = command
            .get("id")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let province = command
            .get("province")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        match op.as_str() {
            "build" => {
                if let Some(p) = self.province_state_mut(&province)
                    && let Some(buildings) =
                        p.get_mut("buildings").and_then(OrderedValue::as_object_mut)
                {
                    buildings.insert(id.clone(), int_value(round));
                }
            }
            "recruit" | "hire" => {
                let hero = op == "hire";
                let object_id = if hero {
                    format!("{faction}:{id}")
                } else {
                    format!("recruited-{}", self.state_int("next_unit"))
                };
                let type_def = if hero {
                    self.content_object("heroes")
                        .and_then(|heroes| heroes.get(&id))
                        .and_then(|entry| entry.get("faction_defs"))
                        .and_then(OrderedValue::as_object)
                        .and_then(|defs| defs.get(&faction))
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("")
                        .to_string()
                } else {
                    id.clone()
                };
                if hero {
                    if let Some(heroes) = self
                        .state
                        .get_mut("heroes")
                        .and_then(OrderedValue::as_object_mut)
                    {
                        heroes.insert(
                            object_id.clone(),
                            object(vec![
                                ("role", str_value(&id)),
                                ("xp", int_value(0)),
                                ("level", int_value(1)),
                                ("slots", empty_object()),
                            ]),
                        );
                    }
                } else {
                    let next = self.state_int("next_unit") + 1;
                    self.set_state("next_unit", int_value(next));
                }
                let life = self.max_life_def(&type_def);
                if let Some(units) = self
                    .state
                    .get_mut("units")
                    .and_then(OrderedValue::as_object_mut)
                {
                    units.insert(
                        object_id.clone(),
                        object(vec![
                            ("id", str_value(&object_id)),
                            ("def", str_value(&type_def)),
                            ("faction", str_value(&faction)),
                            ("province", str_value(&province)),
                            ("army", str_value("")),
                            ("life", int_value(life)),
                            ("moved", bool_value(false)),
                        ]),
                    );
                }
            }
            "recover" => {
                let heal = content_field_i64(&self.content, "recovery_life")
                    + self.bonus(&province, "recovery", false);
                let units = command
                    .get("units")
                    .and_then(OrderedValue::as_array)
                    .map(|items| items.to_vec())
                    .unwrap_or_default();
                for item in units {
                    let Some(unit_id) = item.as_str() else {
                        continue;
                    };
                    let Some(def) = self
                        .unit(unit_id)
                        .and_then(|unit| unit.get("def"))
                        .and_then(OrderedValue::as_str)
                        .map(str::to_string)
                    else {
                        continue;
                    };
                    let life = self
                        .unit(unit_id)
                        .and_then(|unit| unit.get("life"))
                        .map(whole_value)
                        .unwrap_or(0);
                    let healed = std::cmp::min(self.max_life_def(&def), life + heal);
                    self.set_unit_field(unit_id, "life", int_value(healed));
                }
            }
            "buy" => {
                let hero = command
                    .get("hero")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let item_key = format!("{hero}:{id}");
                if let Some(inventory) = self
                    .state
                    .get_mut("inventory")
                    .and_then(OrderedValue::as_object_mut)
                {
                    inventory.insert(
                        item_key,
                        object(vec![
                            ("hero", str_value(&hero)),
                            ("type", str_value(&id)),
                            ("equipped", bool_value(false)),
                        ]),
                    );
                }
            }
            _ => {}
        }
        let amounts = object(vec![
            ("gold", price.get("gold").cloned().unwrap_or(int_value(0))),
            (
                "crystals",
                price.get("crystals").cloned().unwrap_or(int_value(0)),
            ),
        ]);
        self.pay(&faction, &amounts, "service", -1);
        self.set_faction_field(&faction, "service", int_value(round));
        let record = object(vec![
            ("round", int_value(round)),
            ("command", command.clone()),
        ]);
        if let Some(services) = self
            .state
            .get_mut("factions")
            .and_then(OrderedValue::as_object_mut)
            .and_then(|factions| factions.get_mut(&faction))
            .and_then(|entry| entry.get_mut("services"))
            .and_then(OrderedValue::as_array_mut)
        {
            services.push(record);
        }
    }

    fn pay(&mut self, faction: &str, amounts: &OrderedValue, reason: &str, sign: i64) {
        for currency in ["gold", "crystals"] {
            let delta = sign * amounts.get(currency).map(whole_value).unwrap_or(0);
            let current = self
                .faction_state(faction)
                .and_then(|entry| entry.get(currency))
                .map(whole_value)
                .unwrap_or(0);
            self.set_faction_field(faction, currency, int_value(current + delta));
        }
        let round = self.state_int("round");
        let entry = object(vec![
            ("faction", str_value(faction)),
            ("round", int_value(round)),
            ("amounts", amounts.clone()),
            ("sign", int_value(sign)),
            ("reason", str_value(reason)),
        ]);
        if let Some(money_log) = self
            .state
            .get_mut("money_log")
            .and_then(OrderedValue::as_array_mut)
        {
            money_log.push(entry);
        }
        let gold = sign * amounts.get("gold").map(whole_value).unwrap_or(0);
        let crystals = sign * amounts.get("crystals").map(whole_value).unwrap_or(0);
        self.note(format!("{faction} {reason}: {gold}g {crystals}c"));
    }
}

impl ContestedModel {
    fn travel_entry(
        &mut self,
        army: &str,
        destination: &str,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        if self.province {
            self.travel_province(army, destination, hasher)
        } else {
            self.travel_base(army, destination, hasher)
        }
    }

    fn travel_province(
        &mut self,
        army: &str,
        destination: &str,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        let mut defenders = self.members_ids("", destination);
        let field = self.field_at(destination);
        if !field.is_empty() {
            defenders.extend(self.members_ids(&field, ""));
        }
        let owner = self
            .province_state(destination)
            .and_then(|province| province.get("owner"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let active = self.active_faction();
        let player = content_field_str(&self.content, "player");
        if !defenders.is_empty() && owner != active && owner != player {
            return self.prepare_choice(army, destination, "travel", hasher);
        }
        self.fight_travel(army, destination, hasher)
    }

    fn fight_travel(
        &mut self,
        army: &str,
        destination: &str,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        let prior = self
            .province_state(destination)
            .and_then(|province| province.get("owner"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let result = self.travel_base(army, destination, hasher);
        if result.get("ok").and_then(OrderedValue::as_bool) == Some(true) && !self.in_battle() {
            self.after_control(destination, &prior);
            if let Some(faction) = self
                .army(army)
                .and_then(|entry| entry.get("faction"))
                .and_then(OrderedValue::as_str)
                .map(str::to_string)
            {
                self.reveal(&faction, destination);
            }
        }
        result
    }

    fn travel_base(
        &mut self,
        army_id: &str,
        destination: &str,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        let army = self.army(army_id).cloned().unwrap_or_else(empty_object);
        let faction = army
            .get("faction")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let army_province = army
            .get("province")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let mut defenders = self.members_ids("", destination);
        let field = self.field_at(destination);
        if !field.is_empty() {
            defenders.extend(self.members_ids(&field, ""));
        }
        defenders.sort();
        let owner = self
            .province_state(destination)
            .and_then(|province| province.get("owner"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        if owner == faction || defenders.is_empty() {
            self.spend_move(army_id);
            self.relocate(army_id, destination);
            if let Some(province) = self.province_state_mut(destination) {
                set(province, "owner", str_value(&faction));
            }
            self.note(format!(
                "{army_id} moves to {destination}; control {faction}"
            ));
            self.check_terminal();
            return ok("Moved; edge budget spent.");
        }
        let serial = self.state_int("serial") + 1;
        let content_id = content_field_str(&self.content, "id").to_string();
        let encounter_id = format!("{content_id}:attempt-{serial}");
        let player = content_field_str(&self.content, "player").to_string();
        let mut attacker_side = if faction == player { 0i64 } else { 1i64 };
        let player_defending = owner == player;
        if faction != player && !player_defending {
            attacker_side = 0;
        }
        let mut participants: [Vec<String>; 2] = [Vec::new(), Vec::new()];
        participants[attacker_side as usize] = self.members_ids(army_id, "");
        participants[(1 - attacker_side) as usize] = defenders;
        let mut names = [String::new(), String::new()];
        names[attacker_side as usize] = self
            .content_object("factions")
            .and_then(|factions| factions.get(&faction))
            .and_then(|entry| entry.get("name"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        names[(1 - attacker_side) as usize] = if owner.is_empty() {
            "Neutral".to_string()
        } else {
            self.content_object("factions")
                .and_then(|factions| factions.get(&owner))
                .and_then(|entry| entry.get("name"))
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string()
        };
        let mut entries: Vec<OrderedValue> = Vec::new();
        let mut mappings: [OrderedMap<String, OrderedValue>; 2] =
            [OrderedMap::new(), OrderedMap::new()];
        let deployment = self
            .content
            .get("deployment")
            .and_then(OrderedValue::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        for side in 0..2usize {
            for id in participants[side].clone() {
                let unit = self.unit(&id).cloned().unwrap_or_else(empty_object);
                let def = unit
                    .get("def")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let life = unit.get("life").map(whole_value).unwrap_or(0);
                entries.push(object(vec![
                    ("id", str_value(&id)),
                    ("def", str_value(&def)),
                    ("life", int_value(life)),
                    ("definition", self.unit_definition(&id)),
                ]));
                let index = mappings[side].len();
                let at = deployment
                    .get(side)
                    .and_then(OrderedValue::as_array)
                    .and_then(|list| list.get(index))
                    .cloned();
                let Some(at) = at else {
                    return refuse("invalid deployment mapping");
                };
                mappings[side].insert(
                    id.clone(),
                    object(vec![
                        ("instance_id", str_value(format!("{encounter_id}:{id}"))),
                        ("at", at),
                    ]),
                );
            }
        }
        let seed = content_field_i64(&self.content, "seed") + self.state_int("completed");
        let battlefield = self
            .content
            .get("battlefield")
            .cloned()
            .unwrap_or_else(empty_object);
        let rules = content_field_str(&self.content, "rules").to_string();
        let mappings_value = OrderedValue::Array(vec![
            OrderedValue::Object(mappings[0].clone()),
            OrderedValue::Object(mappings[1].clone()),
        ]);
        let side_names = OrderedValue::Array(vec![str_value(&names[0]), str_value(&names[1])]);
        let prepared = match prepare_contest(
            &OrderedValue::Array(entries.clone()),
            &rules,
            &encounter_id,
            seed,
            &mappings_value,
            &battlefield,
            attacker_side,
            &side_names,
            hasher,
        ) {
            Ok(prepared) => prepared,
            Err(reason) => return refuse(reason),
        };
        let prepared_value = prepared_to_value(&prepared);
        self.set_state("serial", int_value(serial));
        self.pending = Some(prepared.binding);
        self.contest = object(vec![
            ("army", str_value(army_id)),
            ("from", str_value(&army_province)),
            ("to", str_value(destination)),
            ("attacker", str_value(&faction)),
            ("attacker_side", int_value(attacker_side)),
            ("defense", bool_value(player_defending)),
            (
                "participants",
                OrderedValue::Array(vec![
                    OrderedValue::Array(participants[0].iter().map(str_value).collect()),
                    OrderedValue::Array(participants[1].iter().map(str_value).collect()),
                ]),
            ),
        ]);
        self.note(format!(
            "Contest {encounter_id} at {destination}; attacker side {attacker_side}; phase suspended"
        ));
        let mut request = object(vec![
            ("kind", str_value("contest")),
            ("entries", OrderedValue::Array(entries)),
            ("rules", str_value(&rules)),
            ("encounter_id", str_value(&encounter_id)),
            ("seed", int_value(seed)),
            ("mappings", mappings_value),
            ("battlefield", battlefield),
            ("attacker_side", int_value(attacker_side)),
            ("side_names", side_names),
        ]);
        set(&mut request, "prepared", prepared_value);
        let mut result = ok(if player_defending {
            "Defend or concede."
        } else {
            "Attack opened."
        });
        set(&mut result, "encounter_request", request);
        result
    }

    fn prepare_choice(
        &mut self,
        army: &str,
        destination: &str,
        kind: &str,
        _hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        if self.state_int("serial") >= 1_000_000 {
            return refuse("Encounter allocation exhausted.");
        }
        let serial = self.state_int("serial") + 1;
        self.set_state("serial", int_value(serial));
        let authored = self
            .content_province(destination)
            .cloned()
            .unwrap_or_else(empty_object);
        let faction = self
            .army(army)
            .and_then(|entry| entry.get("faction"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let known = self
            .faction_view_value(&faction)
            .get("provinces")
            .and_then(|provinces| provinces.get(destination))
            .cloned()
            .unwrap_or_else(empty_object);
        let price = if kind == "site" {
            authored
                .get("site")
                .and_then(|site| site.get("tribute"))
                .cloned()
                .unwrap_or_else(empty_object)
        } else {
            authored
                .get("tribute")
                .cloned()
                .unwrap_or_else(empty_object)
        };
        let reward = if kind == "site" {
            authored
                .get("site")
                .and_then(|site| site.get("reward"))
                .cloned()
                .unwrap_or_else(empty_object)
        } else {
            empty_object()
        };
        let price_empty = price.as_object().is_some_and(OrderedMap::is_empty);
        let owner = self
            .province_state(destination)
            .and_then(|province| province.get("owner"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let negotiate = !price_empty && (kind == "site" || owner.is_empty());
        let from = self
            .army(army)
            .and_then(|entry| entry.get("province"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        self.decision = object(vec![
            ("army", str_value(army)),
            ("to", str_value(destination)),
            ("kind", str_value(kind)),
            ("from", str_value(&from)),
            ("faction", str_value(&faction)),
            ("attempt", int_value(serial)),
            ("reward", reward),
            ("token", str_value("")),
            ("stamp", str_value("")),
            ("known", known),
            ("price", price),
            ("negotiate", bool_value(negotiate)),
        ]);
        self.note(format!(
            "Encounter choice {serial}: {kind}; no movement spent"
        ));
        ok("Choose Fight, Withdraw or Negotiate.")
    }

    fn decide(&mut self, choice: &str, hasher: &dyn Sha256Provider) -> OrderedValue {
        let decision = self.decision.clone();
        self.decision = empty_object();
        let attempt = decision.get("attempt").map(whole_value).unwrap_or(0);
        if choice == "withdraw" {
            self.note(format!(
                "Withdraw attempt {attempt}; roster, movement, control and rewards preserved"
            ));
            let from = decision
                .get("from")
                .and_then(OrderedValue::as_str)
                .unwrap_or("");
            return ok(format!("Withdrawn to {from}."));
        }
        let kind = decision
            .get("kind")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let to = decision
            .get("to")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let army = decision
            .get("army")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let faction = decision
            .get("faction")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        if choice == "negotiate" {
            let price = decision.get("price").cloned().unwrap_or_else(empty_object);
            self.pay(&faction, &price, &format!("tribute attempt {attempt}"), -1);
            self.spend_move(&army);
            if kind == "site" {
                if let Some(site) = self
                    .province_state_mut(&to)
                    .and_then(|province| province.get_mut("site"))
                {
                    set(site, "status", str_value("negotiated"));
                    set(site, "resolved_by", str_value(&faction));
                }
            } else {
                let garrison = self.members_ids("", &to);
                for id in garrison {
                    self.retire(&id);
                }
                self.change_control(&to, &faction);
                self.relocate(&army, &to);
                self.reveal(&faction, &to);
            }
            let outcome = object(vec![
                ("attempt", int_value(attempt)),
                ("kind", str_value(&kind)),
                ("to", str_value(&to)),
                ("decision", str_value("negotiated")),
                ("faction", str_value(&faction)),
            ]);
            if let Some(outcomes) = self
                .state
                .get_mut("outcomes")
                .and_then(OrderedValue::as_array_mut)
            {
                outcomes.push(outcome);
            }
            self.check_terminal();
            return ok("Tribute paid once; no battle rewards or XP.");
        }
        if kind == "site" {
            return self.open_site(&army, &to, hasher);
        }
        self.fight_travel(&army, &to, hasher)
    }

    fn open_site(
        &mut self,
        army: &str,
        province: &str,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        let mut entries: Vec<OrderedValue> = Vec::new();
        let mut mappings: [OrderedMap<String, OrderedValue>; 2] =
            [OrderedMap::new(), OrderedMap::new()];
        let first_members = self.members_ids(army, "");
        let mut participants: [Vec<String>; 2] = [first_members.clone(), Vec::new()];
        let attacker_side = 0i64;
        let serial = self.state_int("serial");
        let content_id = content_field_str(&self.content, "id").to_string();
        let encounter_id = format!("{content_id}:site-attempt-{serial}");
        for id in &first_members {
            let unit = self.unit(id).cloned().unwrap_or_else(empty_object);
            let def = unit
                .get("def")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            let life = unit.get("life").map(whole_value).unwrap_or(0);
            entries.push(object(vec![
                ("id", str_value(id)),
                ("def", str_value(&def)),
                ("life", int_value(life)),
                ("definition", self.unit_definition(id)),
            ]));
        }
        let guards = self
            .province_state(province)
            .and_then(|p| p.get("site"))
            .and_then(|site| site.get("guards"))
            .and_then(OrderedValue::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        for guard in guards {
            let life = guard.get("life").map(whole_value).unwrap_or(0);
            if life <= 0 {
                continue;
            }
            let guard_id = guard
                .get("id")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            let guard_def = guard
                .get("def")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            participants[1].push(guard_id.clone());
            entries.push(object(vec![
                ("id", str_value(&guard_id)),
                ("def", str_value(&guard_def)),
                ("life", int_value(life)),
                (
                    "definition",
                    self.content_definition(&guard_def)
                        .cloned()
                        .unwrap_or_else(empty_object),
                ),
            ]));
        }
        let deployment = self
            .content
            .get("deployment")
            .and_then(OrderedValue::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        for side in 0..2usize {
            for id in &participants[side] {
                let index = mappings[side].len();
                let at = deployment
                    .get(side)
                    .and_then(OrderedValue::as_array)
                    .and_then(|list| list.get(index))
                    .cloned();
                let Some(at) = at else {
                    return refuse("invalid deployment mapping");
                };
                mappings[side].insert(
                    id.clone(),
                    object(vec![
                        ("instance_id", str_value(format!("{encounter_id}:{id}"))),
                        ("at", at),
                    ]),
                );
            }
        }
        let active = self.active_faction();
        let side_names = OrderedValue::Array(vec![
            str_value(
                self.content_object("factions")
                    .and_then(|factions| factions.get(&active))
                    .and_then(|entry| entry.get("name"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or(""),
            ),
            str_value(
                self.province_state(province)
                    .and_then(|p| p.get("site"))
                    .and_then(|site| site.get("name"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or(""),
            ),
        ]);
        let rules = content_field_str(&self.content, "rules").to_string();
        let seed = content_field_i64(&self.content, "seed") + self.state_int("completed");
        let battlefield = self
            .content
            .get("battlefield")
            .cloned()
            .unwrap_or_else(empty_object);
        let mappings_value = OrderedValue::Array(vec![
            OrderedValue::Object(mappings[0].clone()),
            OrderedValue::Object(mappings[1].clone()),
        ]);
        let prepared = match prepare_contest(
            &OrderedValue::Array(entries.clone()),
            &rules,
            &encounter_id,
            seed,
            &mappings_value,
            &battlefield,
            attacker_side,
            &side_names,
            hasher,
        ) {
            Ok(prepared) => prepared,
            Err(reason) => return refuse(reason),
        };
        let prepared_value = prepared_to_value(&prepared);
        self.pending = Some(prepared.binding);
        self.contest = object(vec![
            ("army", str_value(army)),
            ("from", str_value(province)),
            ("to", str_value(province)),
            ("attacker", str_value(&active)),
            ("attacker_side", int_value(attacker_side)),
            ("defense", bool_value(false)),
            (
                "participants",
                OrderedValue::Array(vec![
                    OrderedValue::Array(participants[0].iter().map(str_value).collect()),
                    OrderedValue::Array(participants[1].iter().map(str_value).collect()),
                ]),
            ),
            ("kind", str_value("site")),
            ("attempt", int_value(serial)),
        ]);
        self.note(format!(
            "Site battle {encounter_id}; independent guards; save blocked"
        ));
        let mut request = object(vec![
            ("kind", str_value("contest")),
            ("entries", OrderedValue::Array(entries)),
            ("rules", str_value(&rules)),
            ("encounter_id", str_value(&encounter_id)),
            ("seed", int_value(seed)),
            ("mappings", mappings_value),
            ("battlefield", battlefield),
            ("attacker_side", int_value(attacker_side)),
            ("side_names", side_names),
        ]);
        set(&mut request, "prepared", prepared_value);
        let mut result = ok("Site battle opened.");
        set(&mut result, "encounter_request", request);
        result
    }

    fn resolve_result(
        &mut self,
        winner: i64,
        results: Vec<OrderedValue>,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        if self.province {
            self.resolve_province(winner, results, hasher)
        } else {
            self.resolve_base(winner, results, hasher)
        }
    }

    fn resolve_base(
        &mut self,
        winner: i64,
        results: Vec<OrderedValue>,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        let mut next = self.state.clone();
        let contest = self.contest.clone();
        let mut expected: Vec<String> = Vec::new();
        if let Some(parts) = contest.get("participants").and_then(OrderedValue::as_array) {
            for part in parts {
                if let Some(items) = part.as_array() {
                    for item in items {
                        if let Some(id) = item.as_str() {
                            expected.push(id.to_string());
                        }
                    }
                }
            }
        }
        let mut seen: Vec<String> = Vec::new();
        if !matches!(winner, -1..=1) || results.len() != expected.len() {
            return refuse("Incomplete strategic result.");
        }
        for result in &results {
            let roster_id = result
                .get("roster_id")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            let def = result
                .get("def")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            if !expected.iter().any(|id| id == &roster_id) || seen.iter().any(|id| id == &roster_id)
            {
                return refuse("Stale strategic participant.");
            }
            let unit = next
                .get("units")
                .and_then(OrderedValue::as_object)
                .and_then(|units| units.get(&roster_id))
                .cloned();
            let Some(unit) = unit else {
                return refuse("Stale strategic participant.");
            };
            let unit_def = unit.get("def").and_then(OrderedValue::as_str).unwrap_or("");
            let life = match result.get("life") {
                Some(OrderedValue::Int(value)) => *value,
                _ => return refuse("Stale strategic participant."),
            };
            if unit_def != def || life < 0 || life > self.max_life_def(&def) {
                return refuse("Stale strategic participant.");
            }
            seen.push(roster_id.clone());
            if let Some(units) = next.get_mut("units").and_then(OrderedValue::as_object_mut)
                && let Some(entry) = units.get_mut(&roster_id)
            {
                set(entry, "life", int_value(life));
            }
            if life == 0 {
                if let Some(mut dead) = next
                    .get("units")
                    .and_then(OrderedValue::as_object)
                    .and_then(|units| units.get(&roster_id))
                    .cloned()
                {
                    set(&mut dead, "army", str_value(""));
                    set(&mut dead, "province", str_value(""));
                    if let Some(casualties) = next
                        .get_mut("casualties")
                        .and_then(OrderedValue::as_object_mut)
                    {
                        casualties.insert(roster_id.clone(), dead);
                    }
                }
                if let Some(units) = next.get_mut("units").and_then(OrderedValue::as_object_mut) {
                    units.remove(&roster_id);
                }
            }
        }
        self.state = next;
        let army_id = contest
            .get("army")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        if self.army(&army_id).is_some() {
            self.spend_move(&army_id);
        }
        let attacker_side = contest.get("attacker_side").map(whole_value).unwrap_or(0);
        let to = contest
            .get("to")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        if winner == attacker_side {
            let attacker = contest
                .get("attacker")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            if let Some(province) = self.province_state_mut(&to) {
                set(province, "owner", str_value(&attacker));
            }
            self.relocate(&army_id, &to);
        }
        let army_ids: Vec<String> = self
            .state
            .get("armies")
            .and_then(OrderedValue::as_object)
            .map(|armies| armies.keys().cloned().collect())
            .unwrap_or_default();
        for id in army_ids {
            self.disband_empty(&id);
        }
        self.note(format!(
            "Resolved {army_id} at {to} exactly once; winner side {winner}"
        ));
        self.pending = None;
        self.contest = empty_object();
        self.check_terminal();
        if self.phase() == "rival" && self.status() == "active" {
            return self.advance_rivals(hasher);
        }
        ok("Encounter applied to both rosters and control.")
    }

    fn resolve_province(
        &mut self,
        winner: i64,
        results: Vec<OrderedValue>,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        let contest = self.contest.clone();
        let destination = contest
            .get("to")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let prior = self
            .province_state(&destination)
            .and_then(|province| province.get("owner"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let participants: Vec<String> = if winner == 0 || winner == 1 {
            contest
                .get("participants")
                .and_then(OrderedValue::as_array)
                .and_then(|parts| parts.get(winner as usize))
                .and_then(OrderedValue::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let attacker = contest
            .get("attacker")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let attacker_side = contest.get("attacker_side").map(whole_value).unwrap_or(0);
        let attempt = self.state_int("serial");
        let kind = contest
            .get("kind")
            .and_then(OrderedValue::as_str)
            .map(str::to_string);
        if kind.as_deref() != Some("site") {
            let phase = self.phase();
            self.set_state("phase", str_value("player"));
            let result = self.resolve_base(winner, results, hasher);
            if result.get("ok").and_then(OrderedValue::as_bool) != Some(true) {
                self.set_state("phase", str_value(&phase));
                return result;
            }
            self.after_control(&destination, &prior);
            let outcome = object(vec![
                ("attempt", int_value(attempt)),
                ("to", str_value(&destination)),
                ("kind", str_value("travel")),
                (
                    "decision",
                    str_value(if winner == attacker_side {
                        "win"
                    } else {
                        "loss"
                    }),
                ),
                ("faction", str_value(&attacker)),
            ]);
            if let Some(outcomes) = self
                .state
                .get_mut("outcomes")
                .and_then(OrderedValue::as_array_mut)
            {
                outcomes.push(outcome);
            }
            self.award_xp(&participants);
            if self.status() == "active" {
                self.set_state("phase", str_value(&phase));
                if phase == "rival" {
                    return self.advance_rivals(hasher);
                }
            }
            return result;
        }
        for result in &results {
            let roster_id = result
                .get("roster_id")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            let life = result.get("life").map(whole_value).unwrap_or(0);
            if self.unit(&roster_id).is_some() {
                self.set_unit_field(&roster_id, "life", int_value(life));
                if life == 0 {
                    self.retire(&roster_id);
                }
            } else if let Some(site) = self
                .province_state_mut(&destination)
                .and_then(|province| province.get_mut("site"))
                .and_then(OrderedValue::as_object_mut)
                && let Some(guards) = site.get_mut("guards").and_then(OrderedValue::as_array_mut)
            {
                for guard in guards.iter_mut() {
                    if guard.get("id").and_then(OrderedValue::as_str) == Some(roster_id.as_str()) {
                        set(guard, "life", int_value(life));
                    }
                }
            }
        }
        let contest_army = contest
            .get("army")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        if self.army(&contest_army).is_some() {
            self.spend_move(&contest_army);
        }
        if winner == 0 {
            if let Some(site) = self
                .province_state_mut(&destination)
                .and_then(|province| province.get_mut("site"))
            {
                set(site, "status", str_value("cleared"));
                set(site, "resolved_by", str_value(&attacker));
            }
            let reward = self
                .content_province(&destination)
                .and_then(|province| province.get("site"))
                .and_then(|site| site.get("reward"))
                .cloned()
                .unwrap_or_else(empty_object);
            self.pay(&attacker, &reward, "site reward", 1);
            self.award_xp(&participants);
        }
        let contest_attempt = contest.get("attempt").map(whole_value).unwrap_or(attempt);
        let outcome = object(vec![
            ("attempt", int_value(contest_attempt)),
            ("to", str_value(&destination)),
            ("kind", str_value("site")),
            (
                "decision",
                str_value(if winner == 0 { "win" } else { "loss" }),
            ),
            ("faction", str_value(&attacker)),
        ]);
        if let Some(outcomes) = self
            .state
            .get_mut("outcomes")
            .and_then(OrderedValue::as_array_mut)
        {
            outcomes.push(outcome);
        }
        let army_ids: Vec<String> = self
            .state
            .get("armies")
            .and_then(OrderedValue::as_object)
            .map(|armies| armies.keys().cloned().collect())
            .unwrap_or_default();
        for id in army_ids {
            self.disband_empty(&id);
        }
        self.note(
            "Site result applied once; guard wounds persist; province control unchanged"
                .to_string(),
        );
        self.pending = None;
        self.contest = empty_object();
        if self.phase() == "rival" {
            return self.advance_rivals(hasher);
        }
        ok("Site outcome applied once.")
    }

    fn concede_base(&mut self, hasher: &dyn Sha256Provider) -> OrderedValue {
        if !self.in_battle()
            || self.contest.get("defense").and_then(OrderedValue::as_bool) != Some(true)
        {
            return refuse("No player defense to concede.");
        }
        let contest = self.contest.clone();
        let attacker_side = contest.get("attacker_side").map(whole_value).unwrap_or(0);
        let participants = contest
            .get("participants")
            .and_then(OrderedValue::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        let mut results: Vec<OrderedValue> = Vec::new();
        for (side, part) in participants.iter().enumerate() {
            let Some(items) = part.as_array() else {
                continue;
            };
            for item in items {
                let Some(id) = item.as_str() else {
                    continue;
                };
                let unit = self.unit(id).cloned().unwrap_or_else(empty_object);
                let def = unit.get("def").cloned().unwrap_or_else(|| str_value(""));
                let life = if side as i64 == attacker_side {
                    unit.get("life").map(whole_value).unwrap_or(0)
                } else {
                    0
                };
                results.push(object(vec![
                    ("roster_id", str_value(id)),
                    ("def", def),
                    ("life", int_value(life)),
                ]));
            }
        }
        self.note(
            "Defense conceded: all defending troops become casualties; attackers retain opening life"
                .to_string(),
        );
        self.resolve_result(attacker_side, results, hasher)
    }

    pub fn concede(&mut self, hasher: &dyn Sha256Provider) -> OrderedValue {
        let mut trial = self.clone();
        let result = trial.concede_inner(hasher);
        if result.get("ok").and_then(OrderedValue::as_bool) == Some(true) {
            *self = trial;
        }
        result
    }

    fn concede_inner(&mut self, hasher: &dyn Sha256Provider) -> OrderedValue {
        if self.province {
            self.depth += 1;
            let result = self.concede_base(hasher);
            self.depth -= 1;
            self.sync_memory();
            if result.get("ok").and_then(OrderedValue::as_bool) == Some(true) && self.depth == 0 {
                self.journal
                    .push(object(vec![("op", str_value("concede"))]));
            }
            result
        } else {
            self.concede_base(hasher)
        }
    }

    pub fn abandon(&mut self, token: &str, _hasher: &dyn Sha256Provider) -> OrderedValue {
        let mut trial = self.clone();
        let result = trial.abandon_inner(token);
        if result.get("ok").and_then(OrderedValue::as_bool) == Some(true) {
            *self = trial;
        }
        result
    }

    fn abandon_inner(&mut self, token: &str) -> OrderedValue {
        let matches = self
            .pending
            .as_ref()
            .is_some_and(|binding| binding.encounter_id == token);
        let defense = self.contest.get("defense").and_then(OrderedValue::as_bool) == Some(true);
        if !matches || defense || self.phase() != "player" {
            return refuse(
                "Only a player attack may be abandoned; defense must resolve or concede.",
            );
        }
        self.pending = None;
        self.contest = empty_object();
        self.note("Attack abandoned; no ownership, life, budget or round changes".to_string());
        let result = ok("Attack abandoned; map roster preserved.");
        if self.province && self.depth == 0 {
            self.journal
                .push(object(vec![("op", str_value("abandon"))]));
        }
        result
    }

    fn finish_with_outcome(
        &mut self,
        winner: i64,
        units: Vec<OrderedValue>,
        commands: Vec<OrderedValue>,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        if self.province {
            self.depth += 1;
            let result = self.resolve_result(winner, units, hasher);
            self.depth -= 1;
            self.sync_memory();
            if result.get("ok").and_then(OrderedValue::as_bool) == Some(true) && self.depth == 0 {
                self.journal.push(object(vec![
                    ("op", str_value("finish")),
                    ("commands", OrderedValue::Array(commands)),
                ]));
            }
            result
        } else {
            self.resolve_result(winner, units, hasher)
        }
    }

    pub fn finish(
        &mut self,
        token: &str,
        observation: &OrderedValue,
        initial_definitions: &OrderedValue,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        let mut trial = self.clone();
        let result = trial.finish_inner(token, observation, initial_definitions, hasher);
        if result.get("ok").and_then(OrderedValue::as_bool) == Some(true) {
            *self = trial;
        }
        result
    }

    fn finish_inner(
        &mut self,
        token: &str,
        observation: &OrderedValue,
        initial_definitions: &OrderedValue,
        hasher: &dyn Sha256Provider,
    ) -> OrderedValue {
        let Some(mut binding) = self.pending.clone() else {
            return refuse("No matching in-flight encounter.");
        };
        if binding.encounter_id != token {
            return refuse("No matching in-flight encounter.");
        }
        if let Some(defaults) = initial_definitions.as_object() {
            binding.initial_definitions = defaults.clone();
        }
        let (winner, units) = match collect_contest(&binding, observation) {
            Ok(outcome) => outcome,
            Err(reason) => return refuse(reason),
        };
        let commands = observation
            .get("commands")
            .and_then(OrderedValue::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        self.finish_with_outcome(winner, units, commands, hasher)
    }

    fn auto_contest(&mut self, hasher: &dyn Sha256Provider) -> OrderedValue {
        let Some(binding) = self.pending.clone() else {
            return refuse("No matching in-flight encounter.");
        };
        match crate::campaign::encounter::run_auto_contest(&binding) {
            Ok(outcome) => {
                self.finish_with_outcome(outcome.winner, outcome.units, outcome.commands, hasher)
            }
            Err(reason) => refuse(reason),
        }
    }

    fn advance_rivals(&mut self, hasher: &dyn Sha256Provider) -> OrderedValue {
        let order = self.rival_order();
        let command_bound = content_field_i64(
            &self
                .content
                .get("policy")
                .cloned()
                .unwrap_or_else(empty_object),
            "commands",
        );
        while (self.state_int("rival_index") as usize) < order.len() && self.status() == "active" {
            let index = self.state_int("rival_index") as usize;
            let faction = order[index].clone();
            if self.state_int("rival_commands") >= command_bound {
                self.note(format!(
                    "{faction} command bound reached; holds remaining actions"
                ));
                let next = self.state_int("rival_index") + 1;
                self.set_state("rival_index", int_value(next));
                self.set_state("rival_commands", int_value(0));
                continue;
            }
            let command = self.choose_policy(&faction, hasher);
            if command.as_object().is_none_or(OrderedMap::is_empty) {
                self.note(format!("{faction} holds"));
                let next = self.state_int("rival_index") + 1;
                self.set_state("rival_index", int_value(next));
                self.set_state("rival_commands", int_value(0));
                continue;
            }
            let commands = self.state_int("rival_commands") + 1;
            self.set_state("rival_commands", int_value(commands));
            let result = self.execute(&command, hasher);
            if result.get("ok").and_then(OrderedValue::as_bool) != Some(true) {
                return result;
            }
            if self.in_battle() {
                if self.contest.get("defense").and_then(OrderedValue::as_bool) == Some(true) {
                    return result;
                }
                return self.auto_contest(hasher);
            }
        }
        if self.status() == "active" {
            self.complete_round();
        }
        ok(format!("Rivals completed; {}.", self.status()))
    }

    fn complete_round(&mut self) {
        if self.province {
            self.complete_round_province();
        } else {
            self.complete_round_base();
        }
    }

    fn complete_round_base(&mut self) {
        let mut factions: Vec<String> = self
            .content_object("factions")
            .map(|factions| factions.keys().cloned().collect())
            .unwrap_or_default();
        factions.sort();
        let province_ids: Vec<String> = self
            .state
            .get("provinces")
            .and_then(OrderedValue::as_object)
            .map(|provinces| provinces.keys().cloned().collect())
            .unwrap_or_default();
        for faction in &factions {
            let mut income = 0i64;
            for id in &province_ids {
                let owner = self
                    .province_state(id)
                    .and_then(|province| province.get("owner"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                if owner == faction {
                    income += self.province_income(id, true);
                }
            }
            let gold = self
                .faction_state(faction)
                .and_then(|entry| entry.get("gold"))
                .map(whole_value)
                .unwrap_or(0);
            self.set_faction_field(faction, "gold", int_value(gold + income));
            let round = self.state_int("round");
            self.note(format!(
                "{faction} payout round {round}: +{income}g (prior-round facilities only)"
            ));
        }
        let completed = self.state_int("completed") + 1;
        self.set_state("completed", int_value(completed));
        self.check_terminal();
        self.set_state("rival_index", int_value(0));
        self.set_state("rival_commands", int_value(0));
        if self.status() != "active" {
            return;
        }
        let round = self.state_int("round") + 1;
        self.set_state("round", int_value(round));
        self.set_state("phase", str_value("player"));
        if let Some(armies) = self
            .state
            .get_mut("armies")
            .and_then(OrderedValue::as_object_mut)
        {
            for (_, army) in armies.iter_mut() {
                set(army, "moves", int_value(1));
            }
        }
        if let Some(units) = self
            .state
            .get_mut("units")
            .and_then(OrderedValue::as_object_mut)
        {
            for (_, unit) in units.iter_mut() {
                set(unit, "moved", bool_value(false));
            }
        }
        self.note(format!(
            "Player round {round}: all army and troop movement refreshed"
        ));
    }

    fn complete_round_province(&mut self) {
        let mut factions: Vec<String> = self
            .content_object("factions")
            .map(|factions| factions.keys().cloned().collect())
            .unwrap_or_default();
        factions.sort();
        let province_ids: Vec<String> = self
            .state
            .get("provinces")
            .and_then(OrderedValue::as_object)
            .map(|provinces| provinces.keys().cloned().collect())
            .unwrap_or_default();
        let recovery = self
            .content
            .get("province_rules")
            .and_then(|rules| rules.get("recovery"))
            .map(whole_value)
            .unwrap_or(0);
        for faction in &factions {
            let mut total_gold = 0i64;
            let mut total_crystals = 0i64;
            let round = self.state_int("round");
            for id in &province_ids {
                let owner = self
                    .province_state(id)
                    .and_then(|province| province.get("owner"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                if owner != *faction {
                    continue;
                }
                let (gold, crystals) = self.yields_value(id, true);
                total_gold += gold;
                total_crystals += crystals;
                let (captured, stability) = self
                    .province_state(id)
                    .map(|province| {
                        (
                            province.get("captured").map(whole_value).unwrap_or(0),
                            province.get("stability").map(whole_value).unwrap_or(0),
                        )
                    })
                    .unwrap_or((0, 0));
                if captured < round {
                    let next = std::cmp::min(100, stability + recovery);
                    if let Some(province) = self.province_state_mut(id) {
                        set(province, "stability", int_value(next));
                    }
                }
            }
            let amounts = object(vec![
                ("gold", int_value(total_gold)),
                ("crystals", int_value(total_crystals)),
            ]);
            self.pay(
                faction,
                &amounts,
                "end-round payout; prior-round facilities, then stability recovery",
                1,
            );
        }
        let completed = self.state_int("completed") + 1;
        self.set_state("completed", int_value(completed));
        self.check_terminal();
        self.set_state("rival_index", int_value(0));
        self.set_state("rival_commands", int_value(0));
        if self.status() != "active" {
            return;
        }
        let round = self.state_int("round") + 1;
        self.set_state("round", int_value(round));
        self.set_state("phase", str_value("player"));
        if let Some(armies) = self
            .state
            .get_mut("armies")
            .and_then(OrderedValue::as_object_mut)
        {
            for (_, army) in armies.iter_mut() {
                set(army, "moves", int_value(1));
            }
        }
        if let Some(units) = self
            .state
            .get_mut("units")
            .and_then(OrderedValue::as_object_mut)
        {
            for (_, unit) in units.iter_mut() {
                set(unit, "moved", bool_value(false));
            }
        }
        self.note(format!(
            "Player round {round}: army and troop movement refreshed"
        ));
    }

    pub fn checkpoint(&self) -> OrderedValue {
        let content_id = content_field_str(&self.content, "id").to_string();
        if self.province {
            if self.in_battle()
                || self.phase() == "rival"
                || self.decision.as_object().is_some_and(|map| !map.is_empty())
            {
                return refuse(
                    "Save at a quiescent player map boundary; close the encounter panel first.",
                );
            }
            let data = object(vec![
                ("version", int_value(4)),
                ("mode", str_value("province")),
                ("content", str_value(&content_id)),
                ("fingerprint", str_value(&self.fingerprint)),
                ("state", self.snapshot()),
                ("journal", OrderedValue::Array(self.journal.clone())),
            ]);
            if let Some(bounds) = replay_bounds_error(&data) {
                return refuse(bounds);
            }
            return object(vec![("ok", bool_value(true)), ("data", data)]);
        }
        if self.in_battle() || self.phase() == "rival" {
            return refuse("Save only at a quiescent player map boundary.");
        }
        let data = object(vec![
            ("version", int_value(SAVE_VERSION)),
            ("mode", str_value("contested")),
            ("content", str_value(&content_id)),
            ("fingerprint", str_value(&self.fingerprint)),
            ("state", self.snapshot()),
        ]);
        object(vec![("ok", bool_value(true)), ("data", data)])
    }

    pub fn from_checkpoint(
        definition: OrderedValue,
        data: &OrderedValue,
        hasher: &dyn Sha256Provider,
    ) -> Result<Self, String> {
        let model = match Self::create(definition.clone(), hasher) {
            Ok(model) => model,
            Err(_) => return Err("Invalid contested definition.".to_string()),
        };
        if model.province {
            return Self::restore_province(&definition, data, hasher);
        }
        let normalized = normalize(data);
        let content_id = content_field_str(&definition, "id");
        let fingerprint = checked_sha256(hasher, &canonical_json(&definition))?;
        let valid = normalized.as_object().map(OrderedMap::len) == Some(5)
            && normalized.get("version").and_then(OrderedValue::as_i64) == Some(SAVE_VERSION)
            && normalized.get("mode").and_then(OrderedValue::as_str) == Some("contested")
            && normalized.get("content").and_then(OrderedValue::as_str) == Some(content_id)
            && normalized.get("fingerprint").and_then(OrderedValue::as_str)
                == Some(fingerprint.as_str())
            && normalized
                .get("state")
                .and_then(OrderedValue::as_object)
                .is_some();
        if !valid {
            return Err("Wrong mode, version or content fingerprint.".to_string());
        }
        let state = normalized
            .get("state")
            .cloned()
            .unwrap_or_else(empty_object);
        if let Some(error) = contested_state_error(&definition, &state) {
            return Err(error.to_string());
        }
        let mut restored = model;
        restored.state = state;
        Ok(restored)
    }

    fn restore_province(
        definition: &OrderedValue,
        data: &OrderedValue,
        hasher: &dyn Sha256Provider,
    ) -> Result<Self, String> {
        let normalized = normalize(data);
        let content_id = content_field_str(definition, "id");
        let fingerprint = checked_sha256(hasher, &canonical_json(definition))?;
        let valid = normalized.as_object().map(OrderedMap::len) == Some(6)
            && normalized.get("version").and_then(OrderedValue::as_i64) == Some(4)
            && normalized.get("mode").and_then(OrderedValue::as_str) == Some("province")
            && normalized.get("content").and_then(OrderedValue::as_str) == Some(content_id)
            && normalized.get("fingerprint").and_then(OrderedValue::as_str)
                == Some(fingerprint.as_str())
            && normalized
                .get("state")
                .and_then(OrderedValue::as_object)
                .is_some()
            && normalized
                .get("journal")
                .and_then(OrderedValue::as_array)
                .is_some()
            && values_only(&normalized);
        if !valid {
            return Err("Malformed or cross-content province checkpoint.".to_string());
        }
        if let Some(bounds) = replay_bounds_error(&normalized) {
            return Err(bounds.to_string());
        }
        let mut model = match Self::create(definition.clone(), hasher) {
            Ok(model) => model,
            Err(_) => return Err("Invalid province definition.".to_string()),
        };
        let journal = normalized
            .get("journal")
            .and_then(OrderedValue::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        for event in &journal {
            let Some(op) = event.get("op").and_then(OrderedValue::as_str) else {
                return Err("Invalid checkpoint event.".to_string());
            };
            let mut result: Option<OrderedValue> = None;
            match op {
                "command" => {
                    if event.as_object().map(OrderedMap::len) == Some(2)
                        && event
                            .get("command")
                            .and_then(OrderedValue::as_object)
                            .is_some()
                    {
                        let command = event.get("command").cloned().unwrap_or_else(empty_object);
                        result = Some(model.execute(&command, hasher));
                    }
                }
                "finish" => {
                    let valid_event = event.as_object().map(OrderedMap::len) == Some(2)
                        && event
                            .get("commands")
                            .and_then(OrderedValue::as_array)
                            .is_some()
                        && model.in_battle();
                    if !valid_event {
                        return Err("Invalid tactical transcript.".to_string());
                    }
                    let binding = match model.pending.clone() {
                        Some(binding) => binding,
                        None => return Err("Invalid tactical transcript.".to_string()),
                    };
                    let commands = event
                        .get("commands")
                        .and_then(OrderedValue::as_array)
                        .map(|items| items.to_vec())
                        .unwrap_or_default();
                    match replay_contest(&binding, &commands) {
                        Ok(outcome) => {
                            result = Some(model.finish_with_outcome(
                                outcome.winner,
                                outcome.units,
                                outcome.commands,
                                hasher,
                            ));
                        }
                        Err(ReplayError::IllegalTranscript) => {
                            return Err("Illegal tactical transcript.".to_string());
                        }
                        Err(ReplayError::Transition(_)) => {
                            return Err("Checkpoint contains an illegal transition.".to_string());
                        }
                    }
                }
                "abandon" => {
                    if event.as_object().map(OrderedMap::len) == Some(1) {
                        let token = model
                            .pending
                            .as_ref()
                            .map(|binding| binding.encounter_id.clone())
                            .unwrap_or_default();
                        result = Some(model.abandon(&token, hasher));
                    }
                }
                "concede" if event.as_object().map(OrderedMap::len) == Some(1) => {
                    result = Some(model.concede(hasher));
                }
                _ => {}
            }
            let transition_ok = result
                .as_ref()
                .and_then(|value| value.get("ok"))
                .and_then(OrderedValue::as_bool)
                == Some(true);
            if !transition_ok {
                return Err("Checkpoint contains an illegal transition.".to_string());
            }
        }
        let exported = model.checkpoint();
        let exported_ok = exported.get("ok").and_then(OrderedValue::as_bool) == Some(true);
        let state_equal = model.snapshot()
            == normalized
                .get("state")
                .cloned()
                .unwrap_or(OrderedValue::Null);
        let journal_equal =
            exported.get("data").and_then(|data| data.get("journal")) == normalized.get("journal");
        if !exported_ok || !state_equal || !journal_equal {
            return Err("Checkpoint state disagrees with legal command replay.".to_string());
        }
        Ok(model)
    }
}

impl ContestedModel {
    fn initialize_provinces(&mut self) {
        set(&mut self.state, "knowledge", empty_object());
        set(&mut self.state, "heroes", empty_object());
        set(&mut self.state, "inventory", empty_object());
        set(&mut self.state, "formation", empty_object());
        set(&mut self.state, "outcomes", OrderedValue::Array(Vec::new()));
        set(
            &mut self.state,
            "money_log",
            OrderedValue::Array(Vec::new()),
        );
        let factions: Vec<(String, OrderedValue)> = self
            .content_object("factions")
            .map(|factions| {
                factions
                    .iter()
                    .map(|(id, faction)| (id.clone(), faction.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let province_ids: Vec<String> = self
            .content_object("provinces")
            .map(|provinces| provinces.keys().cloned().collect())
            .unwrap_or_default();
        for (faction, authored) in &factions {
            let crystals = authored.get("crystals").cloned().unwrap_or(int_value(0));
            if let Some(state) = self.faction_state_mut(faction) {
                set(state, "crystals", crystals);
            }
            let mut knowledge_map = OrderedMap::new();
            for id in &province_ids {
                knowledge_map.insert(
                    id.clone(),
                    object(vec![
                        ("level", str_value("unknown")),
                        ("progress", int_value(0)),
                        ("resource", bool_value(false)),
                        ("site", bool_value(false)),
                        ("memory", empty_object()),
                    ]),
                );
            }
            if let Some(knowledge) = self
                .state
                .get_mut("knowledge")
                .and_then(OrderedValue::as_object_mut)
            {
                knowledge.insert(faction.clone(), OrderedValue::Object(knowledge_map));
            }
        }
        for id in &province_ids {
            let authored = self
                .content_province(id)
                .cloned()
                .unwrap_or_else(empty_object);
            let site_authored = authored.get("site").cloned().unwrap_or_else(empty_object);
            let site_empty = site_authored.as_object().is_some_and(OrderedMap::is_empty);
            let guard_types: Vec<String> = site_authored
                .get("guards")
                .and_then(OrderedValue::as_array)
                .map(|guards| {
                    guards
                        .iter()
                        .filter_map(|guard| guard.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let mut guards: Vec<OrderedValue> = Vec::new();
            for (index, def) in guard_types.iter().enumerate() {
                let life = self.max_life_def(def);
                guards.push(object(vec![
                    ("id", str_value(format!("site:{id}:{index}"))),
                    ("def", str_value(def)),
                    ("life", int_value(life)),
                ]));
            }
            let stability = authored.get("stability").cloned().unwrap_or(int_value(0));
            let site = object(vec![
                (
                    "status",
                    str_value(if site_empty { "absent" } else { "guarded" }),
                ),
                ("guards", OrderedValue::Array(guards)),
                ("resolved_by", str_value("")),
            ]);
            if let Some(province) = self.province_state_mut(id) {
                set(province, "stability", stability);
                set(province, "captured", int_value(0));
                set(province, "site", site);
            }
            let owner = self
                .province_state(id)
                .and_then(|province| province.get("owner"))
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            if !owner.is_empty() {
                self.reveal(&owner, id);
            }
        }
        self.sync_memory();
    }

    fn reveal(&mut self, faction: &str, id: &str) {
        if let Some(knowledge) = self.knowledge_mut(faction, id) {
            set(knowledge, "level", str_value("known"));
        }
        let neighbors: Vec<String> = self
            .content_province(id)
            .and_then(|province| province.get("links"))
            .and_then(OrderedValue::as_array)
            .map(|links| {
                links
                    .iter()
                    .filter_map(|link| link.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        for neighbor in neighbors {
            let level = self
                .knowledge(faction, &neighbor)
                .and_then(|knowledge| knowledge.get("level"))
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            if level == "unknown"
                && let Some(knowledge) = self.knowledge_mut(faction, &neighbor)
            {
                set(knowledge, "level", str_value("frontier"));
            }
        }
    }

    fn visible(&self, faction: &str, id: &str) -> bool {
        let owner = self
            .province_state(id)
            .and_then(|province| province.get("owner"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        if owner == faction {
            return true;
        }
        self.state
            .get("armies")
            .and_then(OrderedValue::as_object)
            .is_some_and(|armies| {
                armies.values().any(|army| {
                    army.get("faction").and_then(OrderedValue::as_str) == Some(faction)
                        && army.get("province").and_then(OrderedValue::as_str) == Some(id)
                })
            })
    }

    fn sync_memory(&mut self) {
        let factions: Vec<String> = self
            .content_object("factions")
            .map(|factions| factions.keys().cloned().collect())
            .unwrap_or_default();
        let province_ids: Vec<String> = self
            .content_object("provinces")
            .map(|provinces| provinces.keys().cloned().collect())
            .unwrap_or_default();
        for faction in factions {
            for id in &province_ids {
                if self.visible(&faction, id) {
                    self.reveal(&faction, id);
                    let view = self.province_view_value(&faction, id);
                    if let Some(knowledge) = self.knowledge_mut(&faction, id) {
                        set(knowledge, "memory", view);
                    }
                }
            }
        }
    }

    fn province_view_value(&self, faction: &str, id: &str) -> OrderedValue {
        let knowledge = self
            .knowledge(faction, id)
            .cloned()
            .unwrap_or_else(empty_object);
        let province = self
            .province_state(id)
            .cloned()
            .unwrap_or_else(empty_object);
        let authored = self
            .content_province(id)
            .cloned()
            .unwrap_or_else(empty_object);
        let rules = self
            .content
            .get("province_rules")
            .cloned()
            .unwrap_or_else(empty_object);
        let resource = if knowledge.get("resource").and_then(OrderedValue::as_bool) == Some(true) {
            authored
                .get("resource")
                .cloned()
                .unwrap_or_else(empty_object)
        } else {
            empty_object()
        };
        let site = if knowledge.get("site").and_then(OrderedValue::as_bool) == Some(true) {
            province.get("site").cloned().unwrap_or_else(empty_object)
        } else {
            empty_object()
        };
        let site_name = if knowledge.get("site").and_then(OrderedValue::as_bool) == Some(true) {
            authored
                .get("site")
                .and_then(|site| site.get("name"))
                .cloned()
                .unwrap_or_else(|| str_value(""))
        } else {
            str_value("")
        };
        let owner = province
            .get("owner")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let captured = province.get("captured").map(whole_value).unwrap_or(0);
        let stability = province.get("stability").map(whole_value).unwrap_or(0);
        let (payout_gold, payout_crystals) = self.yields_value(id, true);
        let base = object(vec![
            (
                "gold",
                authored.get("income").cloned().unwrap_or(int_value(0)),
            ),
            (
                "crystals",
                authored.get("crystals").cloned().unwrap_or(int_value(0)),
            ),
        ]);
        object(vec![
            (
                "name",
                authored
                    .get("name")
                    .cloned()
                    .unwrap_or_else(|| str_value("")),
            ),
            (
                "terrain",
                authored
                    .get("terrain")
                    .cloned()
                    .unwrap_or_else(|| str_value("")),
            ),
            (
                "tier",
                authored
                    .get("tier")
                    .cloned()
                    .unwrap_or_else(|| str_value("")),
            ),
            (
                "owner",
                province
                    .get("owner")
                    .cloned()
                    .unwrap_or_else(|| str_value("")),
            ),
            (
                "stability",
                province.get("stability").cloned().unwrap_or(int_value(0)),
            ),
            (
                "recovery",
                rules.get("recovery").cloned().unwrap_or(int_value(0)),
            ),
            (
                "recovery_due",
                bool_value(!owner.is_empty() && captured < self.state_int("round")),
            ),
            ("income_scale", int_value(self.stability_scale(stability))),
            (
                "progress",
                knowledge.get("progress").cloned().unwrap_or(int_value(0)),
            ),
            ("base", base),
            (
                "payout",
                object(vec![
                    ("gold", int_value(payout_gold)),
                    ("crystals", int_value(payout_crystals)),
                ]),
            ),
            ("garrison", int_value(self.members_ids("", id).len() as i64)),
            ("resource", resource),
            ("site", site),
            ("site_name", site_name),
            (
                "buildings",
                province
                    .get("buildings")
                    .cloned()
                    .unwrap_or_else(empty_object),
            ),
        ])
    }

    pub fn faction_view_value(&self, faction: &str) -> OrderedValue {
        let mut provinces_out = OrderedMap::new();
        let province_ids: Vec<String> = self
            .content_object("provinces")
            .map(|provinces| provinces.keys().cloned().collect())
            .unwrap_or_default();
        for id in &province_ids {
            let knowledge = self
                .knowledge(faction, id)
                .cloned()
                .unwrap_or_else(empty_object);
            let visible = self.visible(faction, id);
            let mut view = if visible {
                self.province_view_value(faction, id)
            } else {
                knowledge
                    .get("memory")
                    .cloned()
                    .unwrap_or_else(empty_object)
            };
            let level = knowledge
                .get("level")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            set(&mut view, "knowledge", str_value(&level));
            let visibility = if visible {
                "current".to_string()
            } else if level == "known" {
                "remembered".to_string()
            } else {
                level.clone()
            };
            set(&mut view, "visibility", str_value(visibility));
            let authored = self
                .content_province(id)
                .cloned()
                .unwrap_or_else(empty_object);
            set(
                &mut view,
                "point",
                authored
                    .get("point")
                    .cloned()
                    .unwrap_or(OrderedValue::Array(Vec::new())),
            );
            let links: Vec<OrderedValue> = authored
                .get("links")
                .and_then(OrderedValue::as_array)
                .map(|links| {
                    links
                        .iter()
                        .filter(|link| {
                            let Some(other) = link.as_str() else {
                                return false;
                            };
                            level != "unknown"
                                && self
                                    .knowledge(faction, other)
                                    .and_then(|knowledge| knowledge.get("level"))
                                    .and_then(OrderedValue::as_str)
                                    .unwrap_or("unknown")
                                    != "unknown"
                        })
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            set(&mut view, "links", OrderedValue::Array(links));
            provinces_out.insert(id.clone(), view);
        }
        let mut armies_out = OrderedMap::new();
        if let Some(armies) = self.state.get("armies").and_then(OrderedValue::as_object) {
            for (id, army) in armies.iter() {
                if army.get("faction").and_then(OrderedValue::as_str) == Some(faction) {
                    armies_out.insert(id.clone(), army.clone());
                }
            }
        }
        let mut units_out = OrderedMap::new();
        if let Some(units) = self.state.get("units").and_then(OrderedValue::as_object) {
            for (id, unit) in units.iter() {
                if unit.get("faction").and_then(OrderedValue::as_str) == Some(faction) {
                    units_out.insert(id.clone(), unit.clone());
                }
            }
        }
        object(vec![
            ("provinces", OrderedValue::Object(provinces_out)),
            ("armies", OrderedValue::Object(armies_out)),
            ("units", OrderedValue::Object(units_out)),
            (
                "treasury",
                self.faction_state(faction)
                    .cloned()
                    .unwrap_or_else(empty_object),
            ),
        ])
    }

    fn retire(&mut self, id: &str) {
        let Some(mut unit) = self.unit(id).cloned() else {
            return;
        };
        set(&mut unit, "life", int_value(0));
        set(&mut unit, "army", str_value(""));
        set(&mut unit, "province", str_value(""));
        if let Some(casualties) = self
            .state
            .get_mut("casualties")
            .and_then(OrderedValue::as_object_mut)
        {
            casualties.insert(id.to_string(), unit);
        }
        if let Some(units) = self
            .state
            .get_mut("units")
            .and_then(OrderedValue::as_object_mut)
        {
            units.remove(&id.to_string());
        }
    }

    fn change_control(&mut self, id: &str, faction: &str) {
        let prior = self
            .province_state(id)
            .and_then(|province| province.get("owner"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        if let Some(province) = self.province_state_mut(id) {
            set(province, "owner", str_value(faction));
        }
        self.after_control(id, &prior);
    }

    fn after_control(&mut self, id: &str, prior: &str) {
        let owner = self
            .province_state(id)
            .and_then(|province| province.get("owner"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        if owner == prior {
            return;
        }
        let capture_loss = self
            .content
            .get("province_rules")
            .and_then(|rules| rules.get("capture_loss"))
            .map(whole_value)
            .unwrap_or(0);
        let stability = self
            .province_state(id)
            .and_then(|province| province.get("stability"))
            .map(whole_value)
            .unwrap_or(0);
        let new_stability = std::cmp::max(0, stability - capture_loss);
        let round = self.state_int("round");
        if let Some(province) = self.province_state_mut(id) {
            set(province, "stability", int_value(new_stability));
            set(province, "captured", int_value(round));
        }
        let hero_ids: Vec<String> = self
            .state
            .get("heroes")
            .and_then(OrderedValue::as_object)
            .map(|heroes| heroes.keys().cloned().collect())
            .unwrap_or_default();
        for hero in hero_ids {
            let captured_leader = self.unit(&hero).is_some_and(|unit| {
                unit.get("province").and_then(OrderedValue::as_str) == Some(id)
                    && unit.get("army").and_then(OrderedValue::as_str) == Some("")
                    && unit.get("faction").and_then(OrderedValue::as_str) != Some(owner.as_str())
            });
            if captured_leader {
                self.retire(&hero);
            }
        }
        if !owner.is_empty() {
            self.reveal(&owner, id);
        }
        self.note(format!(
            "Control {id}: {prior} -> {owner}; stability {new_stability}; recovery begins after capture round"
        ));
    }

    fn award_xp(&mut self, participants: &[String]) {
        let xp_gain = self
            .content
            .get("province_rules")
            .and_then(|rules| rules.get("xp"))
            .map(whole_value)
            .unwrap_or(0);
        let levels: Vec<i64> = self
            .content
            .get("province_rules")
            .and_then(|rules| rules.get("levels"))
            .and_then(OrderedValue::as_array)
            .map(|levels| levels.iter().skip(1).map(whole_value).collect())
            .unwrap_or_default();
        for id in participants {
            let has_hero = self
                .state
                .get("heroes")
                .and_then(OrderedValue::as_object)
                .is_some_and(|heroes| heroes.contains_key(id));
            if !has_hero || self.unit(id).is_none() {
                continue;
            }
            let xp = self
                .state
                .get("heroes")
                .and_then(OrderedValue::as_object)
                .and_then(|heroes| heroes.get(id))
                .and_then(|hero| hero.get("xp"))
                .map(whole_value)
                .unwrap_or(0)
                + xp_gain;
            let mut level = 1i64;
            for threshold in &levels {
                if xp >= *threshold {
                    level += 1;
                }
            }
            if let Some(heroes) = self
                .state
                .get_mut("heroes")
                .and_then(OrderedValue::as_object_mut)
                && let Some(hero) = heroes.get_mut(id)
            {
                set(hero, "xp", int_value(xp));
                set(hero, "level", int_value(level));
            }
            self.note(format!("Hero {id} XP {xp} level {level}; wounds preserved"));
        }
    }

    fn choose_policy(&self, faction: &str, hasher: &dyn Sha256Provider) -> OrderedValue {
        if self.province {
            return self.choose_province_action(faction, hasher);
        }
        self.choose_contested_action(faction, hasher)
    }

    fn distance(c: &OrderedValue, s: &OrderedValue, start: &str, faction: &str) -> i64 {
        let Some(provinces) = c.get("provinces").and_then(OrderedValue::as_object) else {
            return 0;
        };
        let count = provinces.len() as i64;
        let mut frontier: Vec<String> = vec![start.to_string()];
        let mut seen: Vec<String> = vec![start.to_string()];
        for distance in 0..count {
            let mut next: Vec<String> = Vec::new();
            for id in &frontier {
                let owner = s
                    .get("provinces")
                    .and_then(|provinces| provinces.get(id))
                    .and_then(|province| province.get("owner"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                if owner != faction {
                    return distance;
                }
                let links = c
                    .get("provinces")
                    .and_then(|provinces| provinces.get(id))
                    .and_then(|province| province.get("links"))
                    .and_then(OrderedValue::as_array)
                    .map(|items| items.to_vec())
                    .unwrap_or_default();
                for link in links {
                    let Some(link) = link.as_str() else {
                        continue;
                    };
                    if !seen.iter().any(|existing| existing == link) {
                        seen.push(link.to_string());
                        next.push(link.to_string());
                    }
                }
            }
            frontier = next;
        }
        count
    }

    fn choose_contested_action(&self, faction: &str, hasher: &dyn Sha256Provider) -> OrderedValue {
        let s = self.state.clone();
        let c = self.content.clone();
        let mut candidates: Vec<(OrderedValue, i64, String)> = Vec::new();
        let armies: Vec<String> = s
            .get("armies")
            .and_then(OrderedValue::as_object)
            .map(|armies| armies.keys().cloned().collect())
            .unwrap_or_default();
        let policy = c.get("policy").cloned().unwrap_or_else(empty_object);
        let neutral = policy.get("neutral").map(whole_value).unwrap_or(0);
        let enemy = policy.get("enemy").map(whole_value).unwrap_or(0);
        let objective_bonus = policy.get("objective").map(whole_value).unwrap_or(0);
        let advance = policy.get("advance").map(whole_value).unwrap_or(0);
        let hold = policy.get("hold").map(whole_value).unwrap_or(0);
        for army in &armies {
            let army_row = s
                .get("armies")
                .and_then(|armies| armies.get(army))
                .cloned()
                .unwrap_or_else(empty_object);
            if army_row.get("faction").and_then(OrderedValue::as_str) != Some(faction) {
                continue;
            }
            let origin = army_row
                .get("province")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            let links = c
                .get("provinces")
                .and_then(|provinces| provinces.get(&origin))
                .and_then(|province| province.get("links"))
                .and_then(OrderedValue::as_array)
                .map(|items| items.to_vec())
                .unwrap_or_default();
            for destination in links {
                let Some(destination) = destination.as_str() else {
                    continue;
                };
                let command = object(vec![
                    ("op", str_value("travel")),
                    ("army", str_value(army)),
                    ("to", str_value(destination)),
                ]);
                if self.query(&command, hasher).is_err() {
                    continue;
                }
                let owner = s
                    .get("provinces")
                    .and_then(|provinces| provinces.get(destination))
                    .and_then(|province| province.get("owner"))
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let mut score = if owner.is_empty() { neutral } else { enemy };
                if owner == faction {
                    let origin_distance = Self::distance(&c, &s, &origin, faction);
                    let destination_distance = Self::distance(&c, &s, destination, faction);
                    score = advance * (origin_distance - destination_distance);
                } else if let Some(factions) = c.get("factions").and_then(OrderedValue::as_object) {
                    for (other, row) in factions.iter() {
                        if other != faction
                            && row.get("home").and_then(OrderedValue::as_str) == Some(destination)
                        {
                            score += objective_bonus;
                        }
                    }
                }
                if score > hold {
                    candidates.push((command, score, format!("{army}:{destination}")));
                }
            }
        }
        candidates.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.2.cmp(&right.2)));
        if let Some((command, _, _)) = candidates.first() {
            return command.clone();
        }
        let mut provinces: Vec<String> = s
            .get("provinces")
            .and_then(OrderedValue::as_object)
            .map(|provinces| provinces.keys().cloned().collect())
            .unwrap_or_default();
        provinces.sort();
        for province in provinces {
            let owner = s
                .get("provinces")
                .and_then(|provinces| provinces.get(&province))
                .and_then(|row| row.get("owner"))
                .and_then(OrderedValue::as_str)
                .unwrap_or("");
            if owner != faction {
                continue;
            }
            let garrison = self.members_ids("", &province);
            let army = self.field_at(&province);
            if garrison.is_empty() {
                continue;
            }
            if !army.is_empty() {
                let transfer = object(vec![
                    ("op", str_value("transfer")),
                    ("unit", str_value(&garrison[0])),
                    ("army", str_value(&army)),
                ]);
                if self.query(&transfer, hasher).is_ok() {
                    return transfer;
                }
            } else {
                let cap = content_field_i64(&c, "army_cap") as usize;
                let units: Vec<OrderedValue> = garrison.iter().take(cap).map(str_value).collect();
                let form = object(vec![
                    ("op", str_value("form")),
                    ("province", str_value(&province)),
                    ("units", OrderedValue::Array(units)),
                ]);
                if self.query(&form, hasher).is_ok() {
                    return form;
                }
            }
        }
        let mut buildings: Vec<String> = c
            .get("buildings")
            .and_then(OrderedValue::as_object)
            .map(|buildings| buildings.keys().cloned().collect())
            .unwrap_or_default();
        buildings.sort();
        for id in buildings {
            let effect = c
                .get("buildings")
                .and_then(|buildings| buildings.get(&id))
                .and_then(|building| building.get("effect"))
                .and_then(OrderedValue::as_str)
                .unwrap_or("");
            if effect != "income" {
                continue;
            }
            let build = object(vec![("op", str_value("build")), ("id", str_value(&id))]);
            if self.query(&build, hasher).is_ok() {
                return build;
            }
        }
        let home = c
            .get("factions")
            .and_then(|factions| factions.get(faction))
            .and_then(|faction| faction.get("home"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let mut wounded: Vec<OrderedValue> = Vec::new();
        if let Some(units) = s.get("units").and_then(OrderedValue::as_object) {
            for (id, unit) in units.iter() {
                if unit.get("faction").and_then(OrderedValue::as_str) != Some(faction)
                    || unit.get("province").and_then(OrderedValue::as_str) != Some(&home)
                {
                    continue;
                }
                let def = unit.get("def").and_then(OrderedValue::as_str).unwrap_or("");
                let max_life = c
                    .get("definitions")
                    .and_then(|definitions| definitions.get(def))
                    .map(base_life)
                    .unwrap_or(0);
                let life = unit.get("life").map(whole_value).unwrap_or(0);
                if life < max_life {
                    wounded.push(str_value(id));
                }
            }
        }
        let recovery = object(vec![
            ("op", str_value("recover")),
            ("units", OrderedValue::Array(wounded)),
        ]);
        if self.query(&recovery, hasher).is_ok() {
            return recovery;
        }
        let recruit = object(vec![
            ("op", str_value("recruit")),
            (
                "id",
                c.get("recruit_def")
                    .cloned()
                    .unwrap_or_else(|| str_value("")),
            ),
        ]);
        if self.query(&recruit, hasher).is_ok() {
            recruit
        } else {
            empty_object()
        }
    }

    fn choose_province_action(&self, faction: &str, hasher: &dyn Sha256Provider) -> OrderedValue {
        if self.decision.as_object().is_some_and(|map| !map.is_empty()) {
            let token = self
                .decision
                .get("token")
                .cloned()
                .unwrap_or_else(|| str_value(""));
            let mut choice = object(vec![
                ("op", str_value("decide")),
                ("choice", str_value("negotiate")),
                ("token", token),
            ]);
            if self.query(&choice, hasher).is_ok() {
                return choice;
            }
            set(&mut choice, "choice", str_value("fight"));
            if self.query(&choice, hasher).is_ok() {
                return choice;
            }
            return empty_object();
        }
        let view = self.faction_view_value(faction);
        let weights = self
            .content
            .get("province_rules")
            .and_then(|rules| rules.get("policy"))
            .cloned()
            .unwrap_or_else(empty_object);
        let mut armies: Vec<String> = view
            .get("armies")
            .and_then(OrderedValue::as_object)
            .map(|armies| armies.keys().cloned().collect())
            .unwrap_or_default();
        armies.sort();
        let mut candidates: Vec<(OrderedValue, i64, String)> = Vec::new();
        for army in &armies {
            for op in ["site", "explore"] {
                let command = object(vec![("op", str_value(op)), ("army", str_value(army))]);
                if self.query(&command, hasher).is_ok() {
                    candidates.push((
                        command,
                        weights.get(op).map(whole_value).unwrap_or(0),
                        format!("{army}{op}"),
                    ));
                }
            }
            let origin = view
                .get("armies")
                .and_then(|armies| armies.get(army))
                .and_then(|army| army.get("province"))
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            let links = view
                .get("provinces")
                .and_then(|provinces| provinces.get(&origin))
                .and_then(|province| province.get("links"))
                .and_then(OrderedValue::as_array)
                .map(|items| items.to_vec())
                .unwrap_or_default();
            for to in links {
                let Some(to) = to.as_str() else {
                    continue;
                };
                let command = object(vec![
                    ("op", str_value("travel")),
                    ("army", str_value(army)),
                    ("to", str_value(to)),
                ]);
                if self.query(&command, hasher).is_err() {
                    continue;
                }
                let known = view
                    .get("provinces")
                    .and_then(|provinces| provinces.get(to))
                    .cloned()
                    .unwrap_or_else(empty_object);
                let mut score = weights.get("travel").map(whole_value).unwrap_or(0);
                if known.get("owner").and_then(OrderedValue::as_str) == Some(faction) {
                    score = 0;
                }
                candidates.push((command, score, format!("{army}{to}")));
            }
        }
        let provinces: Vec<String> = view
            .get("provinces")
            .and_then(OrderedValue::as_object)
            .map(|provinces| provinces.keys().cloned().collect())
            .unwrap_or_default();
        let building_ids: Vec<String> = self
            .content_object("buildings")
            .map(|buildings| buildings.keys().cloned().collect())
            .unwrap_or_default();
        for province in provinces {
            let owner = view
                .get("provinces")
                .and_then(|provinces| provinces.get(&province))
                .and_then(|row| row.get("owner"))
                .and_then(OrderedValue::as_str)
                .unwrap_or("");
            if owner != faction {
                continue;
            }
            for id in &building_ids {
                let command = object(vec![
                    ("op", str_value("build")),
                    ("id", str_value(id)),
                    ("province", str_value(&province)),
                ]);
                if self.query(&command, hasher).is_ok() {
                    candidates.push((
                        command,
                        weights.get("service").map(whole_value).unwrap_or(0),
                        format!("{province}{id}"),
                    ));
                }
            }
        }
        candidates.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.2.cmp(&right.2)));
        match candidates.first() {
            Some((command, score, _)) if *score != 0 => command.clone(),
            _ => empty_object(),
        }
    }
}
