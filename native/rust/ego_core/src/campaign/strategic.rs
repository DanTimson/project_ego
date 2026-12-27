//! Single-player strategic campaign authority (CX-043 C1).

use crate::campaign::checkpoint::is_whole_between;
use crate::campaign::design::strategic_definition_error;
use crate::campaign::encounter::{
    EncounterBinding, prepare_open, prepared_to_value, provider_provenance,
};
use crate::campaign::roster::Roster;
use crate::campaign::values::{
    base_life, content_field_i64, content_field_str, get_str, int_v, maybe_whole_i64, set,
    whole_value,
};
use crate::canonical::{Sha256Provider, canonical_json, checked_sha256};
use crate::ordered::{OrderedMap, OrderedValue};

pub const SAVE_VERSION: i64 = 2;
pub const MAX_GOLD: i64 = 1_000_000;
pub const MAX_SERIAL: i64 = 1_000_000;

#[derive(Clone, Debug)]
pub struct StrategicModel {
    pub content: OrderedValue,
    pub state: OrderedValue,
    pub roster: Roster,
    pub pending: Option<EncounterBinding>,
    pub destination: String,
    pub fingerprint: String,
}

fn refuse(reason: impl Into<String>) -> OrderedValue {
    OrderedValue::object([
        ("ok", OrderedValue::Bool(false)),
        ("reason", OrderedValue::String(reason.into())),
    ])
}

fn ok(reason: impl Into<String>) -> OrderedValue {
    OrderedValue::object([
        ("ok", OrderedValue::Bool(true)),
        ("reason", OrderedValue::String(reason.into())),
    ])
}

fn entries_definitions(entries: &[OrderedValue]) -> OrderedMap<String, OrderedValue> {
    let mut definitions = OrderedMap::new();
    for entry in entries {
        if let (Some(def), Some(definition)) = (
            entry.get("def").and_then(OrderedValue::as_str),
            entry.get("definition"),
        ) {
            definitions.insert(def.to_string(), definition.clone());
        }
    }
    definitions
}

fn create_roster(
    entries: Vec<OrderedValue>,
    rules: &str,
    hasher: &dyn Sha256Provider,
) -> Result<Roster, String> {
    let definitions = entries_definitions(&entries);
    let provenance = provider_provenance(&definitions, hasher)?;
    Roster::create(&OrderedValue::Array(entries), rules, provenance).map_err(str::to_string)
}

fn entry_value(content: &OrderedValue, id: &str, def: &str, life: i64) -> OrderedValue {
    let definition = content
        .get("definitions")
        .and_then(|definitions| definitions.get(def))
        .cloned()
        .unwrap_or(OrderedValue::Null);
    OrderedValue::object([
        ("id", OrderedValue::String(id.to_string())),
        ("def", OrderedValue::String(def.to_string())),
        ("life", OrderedValue::Int(life)),
        ("definition", definition),
    ])
}

fn roster_entries(roster: &Roster) -> Vec<OrderedValue> {
    roster
        .snapshot()
        .get("entries")
        .and_then(OrderedValue::as_object)
        .map(|entries| entries.values().cloned().collect())
        .unwrap_or_default()
}

fn state_i64(state: &OrderedValue, key: &str) -> i64 {
    state.get(key).map(whole_value).unwrap_or(0)
}

fn province_definition<'a>(content: &'a OrderedValue, id: &str) -> Option<&'a OrderedValue> {
    content
        .get("provinces")
        .and_then(OrderedValue::as_object)
        .and_then(|provinces| provinces.get(&id.to_string()))
}

fn definition_field(content: &OrderedValue, def: &str, field: &str) -> Option<OrderedValue> {
    content
        .get("definitions")
        .and_then(|definitions| definitions.get(def))
        .and_then(|definition| definition.get(field))
        .cloned()
}

impl StrategicModel {
    pub fn create(content: OrderedValue, hasher: &dyn Sha256Provider) -> Result<Self, String> {
        if let Some(error) = strategic_definition_error(&content) {
            return Err(error.to_string());
        }
        let fingerprint = checked_sha256(hasher, &canonical_json(&content))?;
        let mut entries: Vec<OrderedValue> = Vec::new();
        if let Some(opening) = content.get("opening").and_then(OrderedValue::as_array) {
            for member in opening {
                let id = member
                    .get("id")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let def = member
                    .get("def")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let life = definition_field(&content, def, "life")
                    .and_then(|value| value.as_i64())
                    .unwrap_or(0);
                entries.push(entry_value(&content, id, def, life));
            }
        }
        let rules = content_field_str(&content, "rules").to_string();
        let roster = create_roster(entries, &rules, hasher)?;
        let opening_gold = content
            .get("opening_gold")
            .cloned()
            .unwrap_or(OrderedValue::Int(0));
        let state = OrderedValue::object([
            ("position", OrderedValue::String("home".to_string())),
            (
                "owned",
                OrderedValue::Array(vec![OrderedValue::String("home".to_string())]),
            ),
            ("turn", OrderedValue::Int(0)),
            ("gold", opening_gold),
            ("status", OrderedValue::String("active".to_string())),
            ("next_recruit", OrderedValue::Int(1)),
            ("battle_serial", OrderedValue::Int(0)),
            ("buildings", OrderedValue::Array(Vec::new())),
            ("recruit_turns", OrderedValue::Array(Vec::new())),
        ]);
        Ok(Self {
            content,
            state,
            roster,
            pending: None,
            destination: String::new(),
            fingerprint,
        })
    }

    pub fn content(&self) -> &OrderedValue {
        &self.content
    }

    pub fn snapshot(&self) -> OrderedValue {
        let mut result = self.state.clone();
        set(&mut result, "roster", self.roster.snapshot());
        result
    }

    pub fn in_battle(&self) -> bool {
        self.pending.is_some()
    }

    fn turn_limit(&self) -> i64 {
        content_field_i64(&self.content, "turn_limit")
    }

    fn living_cap(&self) -> i64 {
        content_field_i64(&self.content, "living_cap")
    }

    fn recruit_def(&self) -> String {
        content_field_str(&self.content, "recruit_def").to_string()
    }

    pub fn has_building(&self, id: &str) -> bool {
        self.state
            .get("buildings")
            .and_then(OrderedValue::as_array)
            .is_some_and(|buildings| {
                buildings
                    .iter()
                    .any(|built| built.get("id").and_then(OrderedValue::as_str) == Some(id))
            })
    }

    pub fn recruit_options(&self) -> OrderedValue {
        if let Some(recruits) = self.content.get("recruits") {
            return recruits.clone();
        }
        let mut map = OrderedMap::new();
        map.insert(
            self.recruit_def(),
            OrderedValue::object([
                (
                    "cost",
                    self.content
                        .get("recruit_cost")
                        .cloned()
                        .unwrap_or(OrderedValue::Int(0)),
                ),
                ("requires", OrderedValue::String(String::new())),
            ]),
        );
        OrderedValue::Object(map)
    }

    fn bonus(&self, effect: &str) -> i64 {
        let mut total = 0;
        if let Some(buildings) = self.state.get("buildings").and_then(OrderedValue::as_array) {
            for built in buildings {
                let Some(id) = built.get("id").and_then(OrderedValue::as_str) else {
                    continue;
                };
                let Some(building) = self
                    .content
                    .get("buildings")
                    .and_then(|value| value.get(id))
                else {
                    continue;
                };
                if building.get("effect").and_then(OrderedValue::as_str) == Some(effect) {
                    total += building
                        .get("value")
                        .and_then(OrderedValue::as_i64)
                        .unwrap_or(0);
                }
            }
        }
        total
    }

    pub fn province_income(&self, id: &str) -> i64 {
        let base = province_definition(&self.content, id)
            .and_then(|province| province.get("income"))
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        base + if id == "home" {
            self.bonus("income")
        } else {
            0
        }
    }

    pub fn recovery_life(&self) -> i64 {
        content_field_i64(&self.content, "recovery_life") + self.bonus("recovery")
    }

    fn living_count(&self) -> i64 {
        roster_entries(&self.roster)
            .iter()
            .filter(|entry| {
                entry
                    .get("life")
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0)
                    > 0
            })
            .count() as i64
    }

    fn has_wounds(&self) -> bool {
        roster_entries(&self.roster).iter().any(|entry| {
            let life = entry
                .get("life")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0);
            let definition = entry
                .get("definition")
                .cloned()
                .unwrap_or(OrderedValue::Null);
            let max_life = base_life(&definition);
            life > 0 && life < max_life
        })
    }

    pub fn query(&self, command: &str, destination: &str) -> Result<(), String> {
        if self.state.get("status").and_then(OrderedValue::as_str) != Some("active") {
            return Err("Campaign complete. Start a new run to play again.".to_string());
        }
        if self.in_battle() {
            return Err("Return from the current encounter first.".to_string());
        }
        match command {
            "travel" => {
                let position = self
                    .state
                    .get("position")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let Some(current) = province_definition(&self.content, position) else {
                    return Err("Choose an adjacent province.".to_string());
                };
                let Some(provinces) = self.content.get("provinces") else {
                    return Err("Choose an adjacent province.".to_string());
                };
                let exists = provinces.get(destination).is_some();
                let linked = current
                    .get("links")
                    .and_then(OrderedValue::as_array)
                    .is_some_and(|links| {
                        links.iter().any(|link| link.as_str() == Some(destination))
                    });
                if !exists || !linked {
                    return Err("Choose an adjacent province.".to_string());
                }
                let owned = self
                    .state
                    .get("owned")
                    .and_then(OrderedValue::as_array)
                    .is_some_and(|owned| {
                        owned
                            .iter()
                            .any(|province| province.as_str() == Some(destination))
                    });
                if !owned && state_i64(&self.state, "battle_serial") >= MAX_SERIAL {
                    return Err("Encounter attempt limit reached. Start a new run.".to_string());
                }
            }
            "recover" | "recruit" | "build" => {
                let position = self
                    .state
                    .get("position")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                if position != "home" {
                    return Err(
                        "Construction, recovery and recruitment require the army at Home."
                            .to_string(),
                    );
                }
                let mut price = content_field_i64(&self.content, "recovery_cost");
                if command == "build" {
                    let building = self
                        .content
                        .get("buildings")
                        .and_then(|buildings| buildings.get(destination));
                    let Some(building) = building else {
                        return Err("Unknown building.".to_string());
                    };
                    if self.has_building(destination) {
                        return Err("Already built.".to_string());
                    }
                    if let Some(requires) =
                        building.get("requires").and_then(OrderedValue::as_array)
                    {
                        for prerequisite in requires {
                            let Some(prerequisite) = prerequisite.as_str() else {
                                continue;
                            };
                            if !self.has_building(prerequisite) {
                                let name = self
                                    .content
                                    .get("buildings")
                                    .and_then(|buildings| buildings.get(prerequisite))
                                    .and_then(|building| building.get("name"))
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
                } else if command == "recruit" {
                    let recruit_type = if destination.is_empty() {
                        self.recruit_def()
                    } else {
                        destination.to_string()
                    };
                    let options = self.recruit_options();
                    let Some(option) = options.get(&recruit_type) else {
                        return Err("Unknown recruit definition.".to_string());
                    };
                    let requires = option
                        .get("requires")
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("");
                    if !requires.is_empty() && !self.has_building(requires) {
                        let name = self
                            .content
                            .get("buildings")
                            .and_then(|buildings| buildings.get(requires))
                            .and_then(|building| building.get("name"))
                            .and_then(OrderedValue::as_str)
                            .unwrap_or("");
                        return Err(format!("Requires {name}."));
                    }
                    price = option
                        .get("cost")
                        .and_then(OrderedValue::as_i64)
                        .unwrap_or(0);
                    if self.living_count() >= self.living_cap() {
                        return Err("The army already has four living members.".to_string());
                    }
                }
                if state_i64(&self.state, "gold") < price {
                    return Err("Not enough gold before income.".to_string());
                }
                if command == "recover" && !self.has_wounds() {
                    return Err(
                        "No wounded survivors to heal. Casualties cannot recover.".to_string()
                    );
                }
            }
            _ => return Err("Unknown strategic command.".to_string()),
        }
        Ok(())
    }

    fn commit_turn(&mut self, reason: &str) -> OrderedValue {
        let turn = state_i64(&self.state, "turn") + 1;
        set(&mut self.state, "turn", OrderedValue::Int(turn));
        let mut income = 0i64;
        if let Some(owned) = self.state.get("owned").and_then(OrderedValue::as_array) {
            for province in owned {
                if let Some(id) = province.as_str() {
                    income += self.province_income(id);
                }
            }
        }
        let gold = state_i64(&self.state, "gold") + income;
        set(&mut self.state, "gold", OrderedValue::Int(gold));
        if self.state.get("status").and_then(OrderedValue::as_str) == Some("active")
            && turn >= self.turn_limit()
        {
            set(
                &mut self.state,
                "status",
                OrderedValue::String("defeat".to_string()),
            );
        }
        ok(format!("{reason}. Turn {turn}; income +{income}."))
    }

    fn encounter_request_open(
        &self,
        source: &OrderedValue,
        encounter_id: &str,
        seed: i64,
        mapping: &OrderedValue,
        battlefield: &OrderedValue,
        enemies: &OrderedValue,
    ) -> OrderedValue {
        OrderedValue::object([
            ("kind", OrderedValue::String("open".to_string())),
            ("source", source.clone()),
            (
                "encounter_id",
                OrderedValue::String(encounter_id.to_string()),
            ),
            ("seed", OrderedValue::Int(seed)),
            ("mapping", mapping.clone()),
            ("battlefield", battlefield.clone()),
            ("enemies", enemies.clone()),
            ("attacker_side", OrderedValue::Int(0)),
            (
                "side_names",
                OrderedValue::Array(vec![
                    OrderedValue::String("Azure".to_string()),
                    OrderedValue::String("Crimson".to_string()),
                ]),
            ),
        ])
    }

    pub fn travel(&mut self, destination: &str, hasher: &dyn Sha256Provider) -> OrderedValue {
        if let Err(reason) = self.query("travel", destination) {
            return refuse(reason);
        }
        let owned = self
            .state
            .get("owned")
            .and_then(OrderedValue::as_array)
            .is_some_and(|owned| {
                owned
                    .iter()
                    .any(|province| province.as_str() == Some(destination))
            });
        if owned {
            set(
                &mut self.state,
                "position",
                OrderedValue::String(destination.to_string()),
            );
            return self.commit_turn(&format!("Friendly travel to {destination}"));
        }
        let serial = state_i64(&self.state, "battle_serial") + 1;
        let encounter_id = format!("{destination}:attempt-{serial}");
        let source = self.roster.snapshot();
        let source_entries = source
            .get("entries")
            .and_then(OrderedValue::as_object)
            .cloned()
            .unwrap_or_default();
        let deployment = self
            .content
            .get("deployment")
            .and_then(OrderedValue::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        let mut mapping: OrderedMap<String, OrderedValue> = OrderedMap::new();
        for (roster_id, member) in source_entries.iter() {
            let life = member
                .get("life")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0);
            if life <= 0 {
                continue;
            }
            let Some(at) = deployment.get(mapping.len()).cloned() else {
                return refuse("invalid deployment mapping");
            };
            mapping.insert(
                roster_id.clone(),
                OrderedValue::object([
                    (
                        "instance_id",
                        OrderedValue::String(format!("{encounter_id}:{roster_id}")),
                    ),
                    ("at", at),
                ]),
            );
        }
        let mapping_value = OrderedValue::Object(mapping);
        let province = province_definition(&self.content, destination).cloned();
        let Some(province) = province else {
            return refuse("Choose an adjacent province.");
        };
        let seed = province
            .get("seed")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        let mut enemies = province
            .get("enemies")
            .and_then(OrderedValue::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        for enemy in enemies.iter_mut() {
            if let Some(id) = enemy.get("id").and_then(OrderedValue::as_str) {
                let new_id = format!("{encounter_id}:{id}");
                set(enemy, "id", OrderedValue::String(new_id));
            }
        }
        let enemies_value = OrderedValue::Array(enemies);
        let battlefield = self
            .content
            .get("battlefield")
            .cloned()
            .unwrap_or(OrderedValue::Object(OrderedMap::new()));
        let side_names = OrderedValue::Array(vec![
            OrderedValue::String("Azure".to_string()),
            OrderedValue::String("Crimson".to_string()),
        ]);
        let prepared = match prepare_open(
            &source,
            &encounter_id,
            seed,
            &mapping_value,
            &battlefield,
            &enemies_value,
            0,
            &side_names,
            hasher,
        ) {
            Ok(prepared) => prepared,
            Err(reason) => return refuse(reason),
        };
        set(&mut self.state, "battle_serial", OrderedValue::Int(serial));
        let mut request = self.encounter_request_open(
            &source,
            &encounter_id,
            seed,
            &mapping_value,
            &battlefield,
            &enemies_value,
        );
        set(&mut request, "prepared", prepared_to_value(&prepared));
        self.pending = Some(prepared.binding);
        self.destination = destination.to_string();
        OrderedValue::object([
            ("ok", OrderedValue::Bool(true)),
            (
                "reason",
                OrderedValue::String("Encounter opened; no turn spent.".to_string()),
            ),
            ("encounter_request", request),
        ])
    }

    pub fn finish(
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
        let outcome = match crate::campaign::encounter::collect(&binding, observation) {
            Ok(outcome) => outcome,
            Err(reason) => return refuse(reason),
        };
        if let Err(reason) = self.roster.apply(&outcome) {
            return refuse(reason);
        }
        let destination = std::mem::take(&mut self.destination);
        self.pending = None;
        if outcome.get("winner").and_then(OrderedValue::as_i64) == Some(0) {
            if let Some(owned) = self
                .state
                .get_mut("owned")
                .and_then(OrderedValue::as_array_mut)
            {
                owned.push(OrderedValue::String(destination.clone()));
                owned.sort_by(|left, right| {
                    left.as_str()
                        .unwrap_or("")
                        .cmp(right.as_str().unwrap_or(""))
                });
            }
            set(
                &mut self.state,
                "position",
                OrderedValue::String(destination.clone()),
            );
            if destination == "keep" {
                set(
                    &mut self.state,
                    "status",
                    OrderedValue::String("victory".to_string()),
                );
            }
        } else {
            set(
                &mut self.state,
                "status",
                OrderedValue::String("defeat".to_string()),
            );
        }
        let _ = hasher;
        self.commit_turn(&format!("Encounter resolved at {destination}"))
    }

    pub fn abandon(&mut self, token: &str) -> OrderedValue {
        let matches = self
            .pending
            .as_ref()
            .is_some_and(|binding| binding.encounter_id == token);
        if !matches {
            return refuse("No matching in-flight encounter.");
        }
        self.pending = None;
        self.destination.clear();
        ok("Encounter abandoned; no result or turn applied.")
    }

    fn replace_roster(
        &mut self,
        entries: Vec<OrderedValue>,
        hasher: &dyn Sha256Provider,
    ) -> Result<(), String> {
        let rules = content_field_str(&self.content, "rules").to_string();
        self.roster = create_roster(entries, &rules, hasher)?;
        Ok(())
    }

    pub fn recover(&mut self, hasher: &dyn Sha256Provider) -> OrderedValue {
        if let Err(reason) = self.query("recover", "") {
            return refuse(reason);
        }
        let mut entries = roster_entries(&self.roster);
        let heal = self.recovery_life();
        for member in entries.iter_mut() {
            let life = member
                .get("life")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0);
            if life <= 0 {
                continue;
            }
            let definition = member
                .get("definition")
                .cloned()
                .unwrap_or(OrderedValue::Null);
            let max_life = base_life(&definition);
            let healed = std::cmp::min(max_life, life + heal);
            set(member, "life", OrderedValue::Int(healed));
        }
        if let Err(reason) = self.replace_roster(entries, hasher) {
            return refuse(reason);
        }
        let cost = content_field_i64(&self.content, "recovery_cost");
        let gold = state_i64(&self.state, "gold") - cost;
        set(&mut self.state, "gold", OrderedValue::Int(gold));
        self.commit_turn("Paid recovery at Home")
    }

    pub fn recruit(&mut self, kind: &str, hasher: &dyn Sha256Provider) -> OrderedValue {
        let recruit_type = if kind.is_empty() {
            self.recruit_def()
        } else {
            kind.to_string()
        };
        if let Err(reason) = self.query("recruit", &recruit_type) {
            return refuse(reason);
        }
        let mut entries = roster_entries(&self.roster);
        let life = definition_field(&self.content, &recruit_type, "life")
            .and_then(|value| value.as_i64())
            .unwrap_or(0);
        let next = state_i64(&self.state, "next_recruit");
        entries.push(entry_value(
            &self.content,
            &format!("recruit-{next}"),
            &recruit_type,
            life,
        ));
        if let Err(reason) = self.replace_roster(entries, hasher) {
            return refuse(reason);
        }
        let serial = next;
        set(
            &mut self.state,
            "next_recruit",
            OrderedValue::Int(serial + 1),
        );
        let cost = self
            .recruit_options()
            .get(&recruit_type)
            .and_then(|option| option.get("cost"))
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        let gold = state_i64(&self.state, "gold") - cost;
        set(&mut self.state, "gold", OrderedValue::Int(gold));
        let turn = state_i64(&self.state, "turn") + 1;
        if let Some(turns) = self
            .state
            .get_mut("recruit_turns")
            .and_then(OrderedValue::as_array_mut)
        {
            turns.push(OrderedValue::Int(turn));
        }
        let name = definition_field(&self.content, &recruit_type, "name")
            .and_then(|value| value.as_str().map(str::to_string))
            .unwrap_or_default();
        self.commit_turn(&format!("Recruited {name}"))
    }

    pub fn build(&mut self, id: &str) -> OrderedValue {
        if let Err(reason) = self.query("build", id) {
            return refuse(reason);
        }
        let cost = self
            .content
            .get("buildings")
            .and_then(|buildings| buildings.get(id))
            .and_then(|building| building.get("cost"))
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        let gold = state_i64(&self.state, "gold") - cost;
        set(&mut self.state, "gold", OrderedValue::Int(gold));
        let name = self
            .content
            .get("buildings")
            .and_then(|buildings| buildings.get(id))
            .and_then(|building| building.get("name"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let result = self.commit_turn(&format!("Built {name}; benefit activates after income"));
        let turn = state_i64(&self.state, "turn");
        if let Some(buildings) = self
            .state
            .get_mut("buildings")
            .and_then(OrderedValue::as_array_mut)
        {
            buildings.push(OrderedValue::object([
                ("id", OrderedValue::String(id.to_string())),
                ("turn", OrderedValue::Int(turn)),
            ]));
        }
        result
    }

    pub fn catalogue(&self) -> OrderedValue {
        let mut rows = Vec::new();
        if let Some(buildings) = self
            .content
            .get("buildings")
            .and_then(OrderedValue::as_object)
        {
            for (id, definition) in buildings.iter() {
                let mut row = definition.clone();
                set(&mut row, "id", OrderedValue::String(id.clone()));
                let legality = match self.query("build", id) {
                    Ok(()) => ok(""),
                    Err(reason) => refuse(reason),
                };
                let legal = legality.get("ok").and_then(OrderedValue::as_bool) == Some(true);
                let state_text = if self.has_building(id) {
                    "Built"
                } else if legal {
                    "Available"
                } else {
                    "Locked"
                };
                set(&mut row, "legality", legality);
                set(
                    &mut row,
                    "state",
                    OrderedValue::String(state_text.to_string()),
                );
                rows.push(row);
            }
        }
        OrderedValue::Array(rows)
    }

    pub fn checkpoint(&self) -> OrderedValue {
        if self.in_battle() {
            return refuse("Checkpoint is available only on the strategic map.");
        }
        let mut members = Vec::new();
        if let Some(entries) = self
            .roster
            .snapshot()
            .get("entries")
            .and_then(OrderedValue::as_object)
            .cloned()
        {
            for (_, member) in entries.iter() {
                members.push(OrderedValue::object([
                    (
                        "id",
                        member.get("id").cloned().unwrap_or(OrderedValue::Null),
                    ),
                    (
                        "def",
                        member.get("def").cloned().unwrap_or(OrderedValue::Null),
                    ),
                    (
                        "life",
                        member.get("life").cloned().unwrap_or(OrderedValue::Null),
                    ),
                ]));
            }
        }
        let content_id = self
            .content
            .get("id")
            .cloned()
            .unwrap_or(OrderedValue::String(String::new()));
        let data = OrderedValue::object([
            ("version", OrderedValue::Int(SAVE_VERSION)),
            ("content", content_id),
            (
                "fingerprint",
                OrderedValue::String(self.fingerprint.clone()),
            ),
            ("state", self.state.clone()),
            ("members", OrderedValue::Array(members)),
        ]);
        OrderedValue::object([("ok", OrderedValue::Bool(true)), ("data", data)])
    }

    pub fn restore(
        content: OrderedValue,
        data: &OrderedValue,
        hasher: &dyn Sha256Provider,
    ) -> Result<Self, String> {
        let mut model = Self::create(content, hasher)
            .map_err(|_| "Invalid campaign definition.".to_string())?;
        let version_one = data
            .get("version")
            .is_some_and(|value| is_whole_between(value, 1, 1));
        if data.as_object().is_some() && version_one {
            let legacy = model
                .content
                .get("legacy_v1")
                .and_then(OrderedValue::as_object)
                .filter(|map| !map.is_empty())
                .and_then(|_| model.content.get("legacy_v1").cloned());
            let Some(legacy) = legacy else {
                return Err("Unsupported checkpoint version.".to_string());
            };
            let mut restored = Self::create(legacy, hasher)
                .map_err(|_| "Invalid legacy campaign definition.".to_string())?;
            restored.validate_checkpoint(data, true, hasher)?;
            model.state = restored.state.clone();
            let entries = roster_entries(&restored.roster);
            model.replace_roster(entries, hasher)?;
            return Ok(model);
        }
        model.validate_checkpoint(data, false, hasher)?;
        Ok(model)
    }

    fn validate_checkpoint(
        &mut self,
        data: &OrderedValue,
        legacy: bool,
        hasher: &dyn Sha256Provider,
    ) -> Result<(), String> {
        let Some(object) = data.as_object() else {
            return Err("Malformed checkpoint envelope.".to_string());
        };
        if object.len() != 5 {
            return Err("Malformed checkpoint envelope.".to_string());
        }
        let version = if legacy { 1 } else { SAVE_VERSION };
        if !data
            .get("version")
            .is_some_and(|value| is_whole_between(value, version, version))
        {
            return Err("Unsupported checkpoint version.".to_string());
        }
        let content_id = content_field_str(&self.content, "id");
        let content_matches = data.get("content").and_then(OrderedValue::as_str)
            == Some(content_id)
            && data.get("fingerprint").and_then(OrderedValue::as_str)
                == Some(self.fingerprint.as_str());
        if !content_matches
            || data
                .get("fingerprint")
                .and_then(OrderedValue::as_str)
                .is_none()
            || data.get("content").and_then(OrderedValue::as_str).is_none()
        {
            return Err("Checkpoint content does not match this authored campaign.".to_string());
        }
        let Some(state_value) = data.get("state").and_then(OrderedValue::as_object) else {
            return Err("Malformed strategic state or roster.".to_string());
        };
        let Some(members_value) = data.get("members").and_then(OrderedValue::as_array) else {
            return Err("Malformed strategic state or roster.".to_string());
        };
        let _ = state_value;
        let mut state = data.get("state").cloned().unwrap_or(OrderedValue::Null);
        let state_map = state.as_object().cloned().unwrap_or_default();
        let expected_state_size = if legacy { 7 } else { 9 };
        let valid_shape = state_map.len() == expected_state_size
            && state
                .get("position")
                .and_then(OrderedValue::as_str)
                .is_some()
            && province_definition(
                &self.content,
                state
                    .get("position")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or(""),
            )
            .is_some()
            && state
                .get("owned")
                .and_then(OrderedValue::as_array)
                .is_some()
            && state
                .get("status")
                .and_then(OrderedValue::as_str)
                .is_some_and(|status| matches!(status, "active" | "victory" | "defeat"));
        if !valid_shape {
            return Err("Invalid map position or campaign status.".to_string());
        }
        let turn_limit = self.turn_limit();
        let bounds: [(&str, i64, i64); 4] = [
            ("turn", 0, turn_limit),
            ("gold", 0, MAX_GOLD),
            ("next_recruit", 1, turn_limit + 1),
            ("battle_serial", 0, MAX_SERIAL),
        ];
        for (key, low, high) in bounds {
            if !state
                .get(key)
                .is_some_and(|value| is_whole_between(value, low, high))
            {
                return Err(format!("Invalid strategic number: {key}"));
            }
            let value = state.get(key).map(whole_value).unwrap_or(0);
            set(&mut state, key, OrderedValue::Int(value));
        }
        if legacy {
            set(&mut state, "buildings", OrderedValue::Array(Vec::new()));
            let next = state_i64(&state, "next_recruit");
            let turns: Vec<OrderedValue> = (1..next).map(OrderedValue::Int).collect();
            set(&mut state, "recruit_turns", OrderedValue::Array(turns));
        }
        let construction_reason = self.validate_actions(&state, members_value, legacy);
        if let Some(reason) = construction_reason {
            return Err(reason);
        }
        let mut total_income = 0i64;
        if let Some(provinces) = self
            .content
            .get("provinces")
            .and_then(OrderedValue::as_object)
        {
            for (_, province) in provinces.iter() {
                total_income += province
                    .get("income")
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0);
            }
        }
        let mut ceiling = content_field_i64(&self.content, "opening_gold")
            + state_i64(&state, "turn") * total_income;
        if let Some(buildings) = state.get("buildings").and_then(OrderedValue::as_array) {
            for built in buildings {
                let id = built.get("id").and_then(OrderedValue::as_str).unwrap_or("");
                let building = self
                    .content
                    .get("buildings")
                    .and_then(|buildings| buildings.get(id));
                if let Some(building) = building {
                    ceiling -= building
                        .get("cost")
                        .and_then(OrderedValue::as_i64)
                        .unwrap_or(0);
                    if building.get("effect").and_then(OrderedValue::as_str) == Some("income") {
                        let built_turn = built.get("turn").map(whole_value).unwrap_or(0);
                        ceiling += (state_i64(&state, "turn") - built_turn)
                            * building
                                .get("value")
                                .and_then(OrderedValue::as_i64)
                                .unwrap_or(0);
                    }
                }
            }
        }
        let options = self.recruit_options();
        for member in members_value {
            let Some(member_obj) = member.as_object() else {
                continue;
            };
            let id = member_obj
                .get(&"id".to_string())
                .and_then(OrderedValue::as_str);
            if let Some(id) = id
                && id.starts_with("recruit-")
            {
                let def = member
                    .get("def")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let cost = options
                    .get(def)
                    .and_then(|option| option.get("cost"))
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0);
                ceiling -= cost;
            }
        }
        if state_i64(&state, "gold") > ceiling {
            return Err("Gold exceeds the campaign income range.".to_string());
        }
        let owned = state
            .get("owned")
            .and_then(OrderedValue::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        let mut seen_owned: Vec<String> = Vec::new();
        for province in &owned {
            let Some(province) = province.as_str() else {
                return Err("Invalid or duplicate province ownership.".to_string());
            };
            if province_definition(&self.content, province).is_none()
                || seen_owned.iter().any(|item| item == province)
            {
                return Err("Invalid or duplicate province ownership.".to_string());
            }
            seen_owned.push(province.to_string());
        }
        let position = state
            .get("position")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        if !seen_owned.iter().any(|item| item == "home")
            || !seen_owned.iter().any(|item| item == &position)
        {
            return Err("Position must be friendly and Home must remain owned.".to_string());
        }
        let mut reachable: Vec<String> = vec!["home".to_string()];
        let mut index = 0usize;
        while index < reachable.len() {
            let current = reachable[index].clone();
            index += 1;
            let links = province_definition(&self.content, &current)
                .and_then(|province| province.get("links"))
                .and_then(OrderedValue::as_array)
                .map(|items| items.to_vec())
                .unwrap_or_default();
            for link in links {
                let Some(link) = link.as_str() else {
                    continue;
                };
                if seen_owned.iter().any(|item| item == link)
                    && !reachable.iter().any(|item| item == link)
                {
                    reachable.push(link.to_string());
                }
            }
        }
        let turn = state_i64(&state, "turn");
        let next_recruit = state_i64(&state, "next_recruit");
        let battle_serial = state_i64(&state, "battle_serial");
        let building_count = state
            .get("buildings")
            .and_then(OrderedValue::as_array)
            .map(|items| items.len() as i64)
            .unwrap_or(0);
        if reachable.len() as i64 != owned.len() as i64
            || owned.len() as i64 - 1 > turn
            || battle_serial < owned.len() as i64 - 1
            || owned.len() as i64 - 1 + next_recruit - 1 + building_count > turn
        {
            return Err("Ownership or action counters are inconsistent.".to_string());
        }
        let status = state
            .get("status")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let has_keep = seen_owned.iter().any(|item| item == "keep");
        let bad_terminal = (status == "victory") != has_keep
            || (status == "victory" && position != "keep")
            || (status == "active" && turn >= turn_limit)
            || (status == "defeat" && turn == 0);
        if bad_terminal {
            return Err("Terminal campaign state is inconsistent.".to_string());
        }
        let mut expected: OrderedMap<String, String> = OrderedMap::new();
        if let Some(opening) = self.content.get("opening").and_then(OrderedValue::as_array) {
            for member in opening {
                let id = member
                    .get("id")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                let def = member
                    .get("def")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("");
                expected.insert(id.to_string(), def.to_string());
            }
        }
        for index in 1..next_recruit {
            expected.insert(
                format!("recruit-{index}"),
                if legacy {
                    self.recruit_def()
                } else {
                    String::new()
                },
            );
        }
        if members_value.len() != expected.len() {
            return Err("Missing or extra roster members.".to_string());
        }
        let mut ids: Vec<String> = Vec::new();
        let mut living = 0i64;
        let mut entries: Vec<OrderedValue> = Vec::new();
        for member in members_value {
            let Some(member_obj) = member.as_object() else {
                return Err("Invalid roster identity or type.".to_string());
            };
            let valid_member = member_obj.len() == 3
                && member.get("id").and_then(OrderedValue::as_str).is_some()
                && member.get("def").and_then(OrderedValue::as_str).is_some()
                && member
                    .get("id")
                    .and_then(OrderedValue::as_str)
                    .is_some_and(|id| expected.get(&id.to_string()).is_some());
            if !valid_member {
                return Err("Invalid roster identity or type.".to_string());
            }
            let id = member
                .get("id")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            let def = member
                .get("def")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            let expected_def = expected.get(&id).cloned().unwrap_or_default();
            let type_ok = !ids.iter().any(|item| item == &id)
                && (expected_def.is_empty() || expected_def == def)
                && self
                    .content
                    .get("definitions")
                    .and_then(|definitions| definitions.get(&def))
                    .is_some()
                && (!expected_def.is_empty() || options.get(&def).is_some());
            if !type_ok {
                return Err("Invalid roster identity or type.".to_string());
            }
            let definition = self
                .content
                .get("definitions")
                .and_then(|definitions| definitions.get(&def))
                .cloned()
                .unwrap_or(OrderedValue::Null);
            let max_life = base_life(&definition);
            if !member
                .get("life")
                .is_some_and(|value| is_whole_between(value, 0, max_life))
            {
                return Err("Invalid roster life.".to_string());
            }
            let life = member.get("life").map(whole_value).unwrap_or(0);
            ids.push(id.clone());
            if life > 0 {
                living += 1;
            }
            entries.push(entry_value(&self.content, &id, &def, life));
        }
        if living > self.living_cap() || (living == 0 && status != "defeat") {
            return Err("Invalid living roster count.".to_string());
        }
        if status == "defeat" {
            if living == 0 {
                let recruit_turn_match = state
                    .get("recruit_turns")
                    .and_then(OrderedValue::as_array)
                    .is_some_and(|turns| turns.iter().any(|item| item.as_i64() == Some(turn)));
                let last_build_match = state
                    .get("buildings")
                    .and_then(OrderedValue::as_array)
                    .and_then(|buildings| buildings.last())
                    .and_then(|built| built.get("turn"))
                    .map(whole_value)
                    == Some(turn);
                if recruit_turn_match
                    || (state
                        .get("buildings")
                        .and_then(OrderedValue::as_array)
                        .is_some_and(|items| !items.is_empty())
                        && last_build_match)
                {
                    return Err("Battle defeat cannot share a Home action turn.".to_string());
                }
                let turns_before_loss = owned.len() as i64 - 1 + next_recruit - 1 + building_count;
                if turn <= turns_before_loss || battle_serial < owned.len() as i64 {
                    return Err(
                        "Battle defeat requires a separate turn and encounter attempt.".to_string(),
                    );
                }
            } else if turn < turn_limit {
                return Err("Defeat before the turn limit requires a lost battle.".to_string());
            }
        }
        let _ = maybe_whole_i64;
        let _ = hasher;
        self.state = state;
        self.replace_roster(entries, hasher)?;
        Ok(())
    }

    fn validate_actions(
        &self,
        state: &OrderedValue,
        members: &[OrderedValue],
        legacy: bool,
    ) -> Option<String> {
        if state
            .get("buildings")
            .and_then(OrderedValue::as_array)
            .is_none()
            || state
                .get("recruit_turns")
                .and_then(OrderedValue::as_array)
                .is_none()
        {
            return Some("Invalid construction or recruitment history.".to_string());
        }
        let buildings = state
            .get("buildings")
            .and_then(OrderedValue::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        let recruit_turns = state
            .get("recruit_turns")
            .and_then(OrderedValue::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        let next_recruit = state_i64(state, "next_recruit");
        if recruit_turns.len() as i64 != next_recruit - 1 {
            return Some("Recruitment counters are inconsistent.".to_string());
        }
        let turn = state_i64(state, "turn");
        let mut built_turns: OrderedMap<String, i64> = OrderedMap::new();
        let mut occupied: Vec<i64> = Vec::new();
        let mut previous = 0i64;
        for built in &buildings {
            let Some(built_obj) = built.as_object() else {
                return Some("Unknown, duplicate or inconsistent construction.".to_string());
            };
            let Some(id) = built.get("id").and_then(OrderedValue::as_str) else {
                return Some("Unknown, duplicate or inconsistent construction.".to_string());
            };
            let known = self
                .content
                .get("buildings")
                .and_then(|buildings| buildings.get(id))
                .is_some();
            let turn_ok = built
                .get("turn")
                .is_some_and(|value| is_whole_between(value, 1, turn));
            let built_turn = built.get("turn").map(whole_value).unwrap_or(0);
            if built_obj.len() != 2
                || !known
                || built_turns.contains_key(&id.to_string())
                || !turn_ok
                || built_turn <= previous
            {
                return Some("Unknown, duplicate or inconsistent construction.".to_string());
            }
            let prerequisites = self
                .content
                .get("buildings")
                .and_then(|buildings| buildings.get(id))
                .and_then(|building| building.get("requires"))
                .and_then(OrderedValue::as_array)
                .map(|items| items.to_vec())
                .unwrap_or_default();
            for prerequisite in prerequisites {
                let Some(prerequisite) = prerequisite.as_str() else {
                    continue;
                };
                if !built_turns.contains_key(&prerequisite.to_string()) {
                    return Some("Construction prerequisite order is inconsistent.".to_string());
                }
            }
            previous = built_turn;
            built_turns.insert(id.to_string(), previous);
            occupied.push(previous);
        }
        previous = 0;
        for entry in &recruit_turns {
            let value = entry
                .as_i64()
                .or_else(|| entry.as_f64().map(|number| number as i64));
            let Some(value) = value else {
                return Some("Recruitment turns are inconsistent.".to_string());
            };
            if !is_whole_between(entry, 1, turn) || value <= previous || occupied.contains(&value) {
                return Some("Recruitment turns are inconsistent.".to_string());
            }
            previous = value;
            occupied.push(previous);
        }
        let position = state
            .get("position")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        if !legacy && occupied.contains(&turn) && position != "home" {
            return Some("A Home action cannot finish at another province.".to_string());
        }
        if legacy {
            return None;
        }
        let options = self.recruit_options();
        for member in members {
            let Some(member_obj) = member.as_object() else {
                return Some("Invalid roster identity.".to_string());
            };
            let Some(id) = member_obj
                .get(&"id".to_string())
                .and_then(OrderedValue::as_str)
            else {
                return Some("Invalid roster identity.".to_string());
            };
            if !id.starts_with("recruit-") {
                continue;
            }
            let suffix = id.trim_start_matches("recruit-");
            if !is_valid_int(suffix) {
                return Some("Invalid recruit identity.".to_string());
            }
            let index = suffix.parse::<i64>().unwrap_or(0) - 1;
            let def = member.get("def").and_then(OrderedValue::as_str);
            if index < 0
                || index >= recruit_turns.len() as i64
                || def.is_none_or(|def| options.get(def).is_none())
            {
                return Some("Invalid recruit type or counter.".to_string());
            }
            let def = def.unwrap_or("");
            let required = options
                .get(def)
                .and_then(|option| option.get("requires"))
                .and_then(OrderedValue::as_str)
                .unwrap_or("");
            if !required.is_empty() {
                let recruit_turn = recruit_turns
                    .get(index as usize)
                    .map(whole_value)
                    .unwrap_or(0);
                if built_turns
                    .get(&required.to_string())
                    .is_none_or(|built_turn| *built_turn >= recruit_turn)
                {
                    return Some("Recruit requires an earlier building.".to_string());
                }
            }
        }
        None
    }
}

fn is_valid_int(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let digits = if bytes[0] == b'+' || bytes[0] == b'-' {
        &bytes[1..]
    } else {
        bytes
    };
    !digits.is_empty() && digits.iter().all(|byte| byte.is_ascii_digit())
}

#[allow(dead_code)]
fn _unused(value: &OrderedValue) {
    let _ = (get_str(value, "x"), int_v(value));
}
