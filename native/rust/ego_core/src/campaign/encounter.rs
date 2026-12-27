//! Campaign encounter preparation, validation, collection and replay.
//!
//! The live tactical state remains the single native `ego_core::battle::Battle`
//! (exposed to GDScript through the Scenario facade). This module owns the
//! campaign-side binding: normalized scenario request, participant identity,
//! detached collection rules and journal replay through the same Battle.

use crate::battle::{Battle, Command};
use crate::campaign::checkpoint::tactical_shape;
use crate::campaign::identity::ContentProvenance;
use crate::campaign::roster::{Roster, values_only};
use crate::campaign::values::{base_life, from_exact, membership_names, set, to_exact};
use crate::canonical::{Sha256Provider, content_fingerprint};
use crate::combatant::Combatant;
use crate::ordered::{OrderedMap, OrderedValue};

#[derive(Clone, Debug, PartialEq)]
pub struct EncounterMember {
    pub key: String,
    pub roster_id: Option<String>,
    pub instance_id: String,
    pub side: i64,
    pub def: String,
    pub base_life: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EncounterBinding {
    pub encounter_id: String,
    pub source: OrderedValue,
    pub entries: OrderedMap<String, OrderedValue>,
    pub definitions: OrderedMap<String, OrderedValue>,
    pub mapping: OrderedValue,
    pub opponent_mapping: OrderedValue,
    pub members: Vec<EncounterMember>,
    pub spec: OrderedValue,
    pub initial_definitions: OrderedMap<String, OrderedValue>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreparedEncounter {
    pub binding: EncounterBinding,
    pub spec: OrderedValue,
    pub definitions: OrderedValue,
}

fn empty_object() -> OrderedValue {
    OrderedValue::Object(OrderedMap::new())
}

fn member_of<'a>(members: &'a [EncounterMember], key: &str) -> Option<&'a EncounterMember> {
    members.iter().find(|member| member.key == key)
}

/// Injected campaign provider provenance for a roster definitions map.
/// Mirrors `ScenarioContentProvider.content_provenance()` for the `campaign`
/// pack with empty version/build, using the adapter-supplied SHA-256.
pub fn provider_provenance(
    definitions: &OrderedMap<String, OrderedValue>,
    hasher: &dyn Sha256Provider,
) -> Result<ContentProvenance, String> {
    let payload = OrderedValue::object([
        ("pack", OrderedValue::String("campaign".to_string())),
        ("version", OrderedValue::String(String::new())),
        ("build", OrderedValue::String(String::new())),
        ("definitions", OrderedValue::Object(definitions.clone())),
    ]);
    let fingerprint = content_fingerprint(&payload, hasher)?;
    ContentProvenance::from_value(OrderedValue::object([
        ("pack", OrderedValue::String("campaign".to_string())),
        ("fingerprint", OrderedValue::String(fingerprint)),
    ]))
    .map_err(|error| error.to_string())
}

fn definitions_from_entries(
    entries: Option<&OrderedMap<String, OrderedValue>>,
) -> OrderedMap<String, OrderedValue> {
    let mut definitions = OrderedMap::new();
    if let Some(entries) = entries {
        for (_, entry) in entries.iter() {
            let Some(def) = entry.get("def").and_then(OrderedValue::as_str) else {
                continue;
            };
            let Some(definition) = entry.get("definition") else {
                continue;
            };
            definitions.insert(def.to_string(), definition.clone());
        }
    }
    definitions
}

fn entries_definitions(entries_array: &OrderedValue) -> OrderedMap<String, OrderedValue> {
    let mut definitions = OrderedMap::new();
    if let Some(items) = entries_array.as_array() {
        for entry in items {
            let Some(def) = entry.get("def").and_then(OrderedValue::as_str) else {
                continue;
            };
            let Some(definition) = entry.get("definition") else {
                continue;
            };
            definitions.insert(def.to_string(), definition.clone());
        }
    }
    definitions
}

/// Validate and prepare a single-sided (or enemy-side inline) encounter from a
/// roster snapshot. Returns the normalized scenario request plus binding.
#[allow(clippy::too_many_arguments)]
pub fn prepare_open(
    source: &OrderedValue,
    encounter_id: &str,
    seed: i64,
    mapping: &OrderedValue,
    battlefield: &OrderedValue,
    enemies: &OrderedValue,
    attacker_side: i64,
    side_names: &OrderedValue,
    hasher: &dyn Sha256Provider,
) -> Result<PreparedEncounter, String> {
    let side_names_array = side_names.as_array();
    let invalid_inputs = !values_only(source)
        || !values_only(mapping)
        || (attacker_side != 0 && attacker_side != 1)
        || side_names_array.is_none_or(|names| names.len() != 2)
        || side_names_array
            .is_some_and(|names| names[0].as_str().is_none() || names[1].as_str().is_none())
        || !values_only(enemies)
        || !values_only(battlefield)
        || encounter_id.is_empty()
        || mapping.as_object().is_none_or(OrderedMap::is_empty)
        || source
            .get("pins")
            .and_then(OrderedValue::as_object)
            .is_none()
        || source
            .get("entries")
            .and_then(OrderedValue::as_object)
            .is_none()
        || source
            .get("revision")
            .and_then(OrderedValue::as_i64)
            .is_none_or(|revision| revision < 0)
        || source
            .get("pins")
            .and_then(|pins| pins.get("rules"))
            .and_then(OrderedValue::as_str)
            .is_none()
        || source
            .get("pins")
            .and_then(|pins| pins.get("profile"))
            .and_then(OrderedValue::as_str)
            != Some("native");
    if invalid_inputs {
        return Err("invalid encounter inputs".to_string());
    }
    let source_entries = source
        .get("entries")
        .and_then(OrderedValue::as_object)
        .ok_or_else(|| "invalid encounter inputs".to_string())?;
    let rules = source
        .get("pins")
        .and_then(|pins| pins.get("rules"))
        .and_then(OrderedValue::as_str)
        .unwrap_or("")
        .to_string();
    let definitions = definitions_from_entries(Some(source_entries));
    let entries_values: Vec<OrderedValue> = source_entries.values().cloned().collect();
    let provenance = provider_provenance(&definitions, hasher)?;
    let roster = Roster::create(&OrderedValue::Array(entries_values), &rules, provenance)
        .map_err(str::to_string)?;
    let snapshot = roster.snapshot();
    if snapshot.get("pins") != source.get("pins")
        || snapshot.get("entries") != source.get("entries")
    {
        return Err("invalid source snapshot or pins".to_string());
    }

    let mapping_obj = mapping
        .as_object()
        .ok_or_else(|| "invalid deployment mapping".to_string())?;
    let mut deployed: Vec<OrderedValue> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let mut members: Vec<EncounterMember> = Vec::new();
    for (roster_id, placement) in mapping_obj.iter() {
        let entry = source_entries
            .get(roster_id)
            .ok_or_else(|| "invalid deployment mapping".to_string())?;
        let entry_life = entry
            .get("life")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        let placement_obj = placement
            .as_object()
            .filter(|map| map.len() == 2)
            .ok_or_else(|| "invalid deployment mapping".to_string())?;
        if entry_life <= 0 {
            return Err("invalid deployment mapping".to_string());
        }
        let instance_id = placement_obj
            .get(&"instance_id".to_string())
            .and_then(OrderedValue::as_str)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| "invalid deployment mapping".to_string())?;
        if ids.iter().any(|existing| existing == instance_id) {
            return Err("invalid deployment mapping".to_string());
        }
        let at = placement
            .get("at")
            .and_then(OrderedValue::as_array)
            .ok_or_else(|| "invalid deployment mapping".to_string())?;
        ids.push(instance_id.to_string());
        let entry_def = entry
            .get("def")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let definition = entry
            .get("definition")
            .cloned()
            .unwrap_or(OrderedValue::Null);
        let life_base = base_life(&definition);
        deployed.push(OrderedValue::object([
            ("id", OrderedValue::String(instance_id.to_string())),
            ("def", OrderedValue::String(entry_def.clone())),
            ("at", OrderedValue::Array(at.to_vec())),
            (
                "overrides",
                OrderedValue::object([
                    ("life", OrderedValue::Int(entry_life)),
                    ("life_base", OrderedValue::Int(life_base)),
                ]),
            ),
        ]));
        members.push(EncounterMember {
            key: instance_id.to_string(),
            roster_id: Some(roster_id.clone()),
            instance_id: instance_id.to_string(),
            side: 0,
            def: entry_def,
            base_life: life_base,
        });
    }
    if let Some(items) = enemies.as_array() {
        for enemy in items {
            let Some(enemy_obj) = enemy.as_object() else {
                continue;
            };
            let key = enemy_obj
                .get(&"id".to_string())
                .and_then(OrderedValue::as_str)
                .filter(|id| !id.is_empty())
                .or_else(|| {
                    enemy_obj
                        .get(&"name".to_string())
                        .and_then(OrderedValue::as_str)
                        .filter(|name| !name.is_empty())
                });
            let Some(key) = key else {
                continue;
            };
            let def = enemy_obj
                .get(&"def".to_string())
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            members.push(EncounterMember {
                key: key.to_string(),
                roster_id: None,
                instance_id: key.to_string(),
                side: 1,
                def,
                base_life: 0,
            });
        }
    }

    let side_names = side_names_array.unwrap_or(&[]);
    let name0 = side_names[0].as_str().unwrap_or("");
    let name1 = side_names[1].as_str().unwrap_or("");
    let content_decl = source
        .get("pins")
        .and_then(|pins| pins.get("content"))
        .cloned()
        .unwrap_or_else(empty_object);
    let spec = OrderedValue::object([
        ("name", OrderedValue::String(encounter_id.to_string())),
        ("profile", OrderedValue::String("native".to_string())),
        ("seed", OrderedValue::Int(seed)),
        ("content", content_decl),
        ("battlefield", battlefield.clone()),
        (
            "sides",
            OrderedValue::Array(vec![
                OrderedValue::object([
                    ("id", OrderedValue::Int(0)),
                    ("name", OrderedValue::String(name0.to_string())),
                    ("is_attacker", OrderedValue::Bool(attacker_side == 0)),
                    ("units", OrderedValue::Array(deployed)),
                ]),
                OrderedValue::object([
                    ("id", OrderedValue::Int(1)),
                    ("name", OrderedValue::String(name1.to_string())),
                    ("is_attacker", OrderedValue::Bool(attacker_side == 1)),
                    (
                        "units",
                        OrderedValue::Array(
                            enemies
                                .as_array()
                                .map(|items| items.to_vec())
                                .unwrap_or_default(),
                        ),
                    ),
                ]),
            ]),
        ),
    ]);
    let definitions_value = OrderedValue::Object(definitions.clone());
    let binding = EncounterBinding {
        encounter_id: encounter_id.to_string(),
        source: source.clone(),
        entries: source_entries.clone(),
        definitions,
        mapping: mapping.clone(),
        opponent_mapping: empty_object(),
        members,
        spec: spec.clone(),
        initial_definitions: OrderedMap::new(),
    };
    Ok(PreparedEncounter {
        binding,
        spec,
        definitions: definitions_value,
    })
}

/// Validate and prepare a two-sided contest encounter from canonical entries.
#[allow(clippy::too_many_arguments)]
pub fn prepare_contest(
    entries: &OrderedValue,
    rules: &str,
    encounter_id: &str,
    seed: i64,
    mappings: &OrderedValue,
    battlefield: &OrderedValue,
    attacker_side: i64,
    side_names: &OrderedValue,
    hasher: &dyn Sha256Provider,
) -> Result<PreparedEncounter, String> {
    let mapping_array = mappings.as_array();
    let valid_mappings = mapping_array.is_some_and(|items| {
        items.len() == 2
            && values_only(mappings)
            && items[0].as_object().is_some_and(|map| !map.is_empty())
            && items[1].as_object().is_some_and(|map| !map.is_empty())
    });
    if !valid_mappings {
        return Err("invalid two-sided mapping".to_string());
    }
    let mapping_array = mapping_array.unwrap_or(&[]);
    let definitions = entries_definitions(entries);
    let provenance = provider_provenance(&definitions, hasher)?;
    let roster = Roster::create(entries, rules, provenance).map_err(str::to_string)?;
    let source = roster.snapshot();
    let source_entries = source
        .get("entries")
        .and_then(OrderedValue::as_object)
        .cloned()
        .unwrap_or_default();
    let mut seen: Vec<String> = Vec::new();
    let mut instances: Vec<String> = Vec::new();
    for mapping in mapping_array {
        let map = mapping
            .as_object()
            .ok_or_else(|| "invalid two-sided mapping".to_string())?;
        for (id, placement) in map.iter() {
            let placement_obj = placement.as_object().filter(|value| value.len() == 2);
            let instance_id = placement
                .get("instance_id")
                .and_then(OrderedValue::as_str)
                .filter(|text| !text.is_empty());
            let at_ok = placement
                .get("at")
                .and_then(OrderedValue::as_array)
                .is_some();
            let entry = source_entries.get(id);
            let entry_ok = entry.is_some_and(|entry| {
                entry
                    .get("life")
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(0)
                    > 0
            });
            if seen.iter().any(|existing| existing == id)
                || !entry_ok
                || placement_obj.is_none()
                || instance_id.is_none()
                || instance_id.is_some_and(|value| instances.iter().any(|item| item == value))
                || !at_ok
            {
                return Err("invalid two-sided participant".to_string());
            }
            seen.push(id.clone());
            instances.push(instance_id.unwrap_or("").to_string());
        }
    }
    if seen.len() != source_entries.len() {
        return Err("unmapped two-sided participant".to_string());
    }
    let second_mapping = mapping_array[1]
        .as_object()
        .ok_or_else(|| "invalid two-sided mapping".to_string())?;
    let mut enemies: Vec<OrderedValue> = Vec::new();
    for (id, placement) in second_mapping.iter() {
        let entry = source_entries
            .get(id)
            .ok_or_else(|| "invalid two-sided participant".to_string())?;
        let instance_id = placement
            .get("instance_id")
            .cloned()
            .unwrap_or(OrderedValue::String(String::new()));
        let at = placement
            .get("at")
            .cloned()
            .unwrap_or(OrderedValue::Array(Vec::new()));
        let entry_life = entry
            .get("life")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        let definition = entry
            .get("definition")
            .cloned()
            .unwrap_or(OrderedValue::Null);
        let life_base = base_life(&definition);
        enemies.push(OrderedValue::object([
            ("id", instance_id),
            (
                "def",
                OrderedValue::String(
                    entry
                        .get("def")
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("")
                        .to_string(),
                ),
            ),
            ("at", at),
            (
                "overrides",
                OrderedValue::object([
                    ("life", OrderedValue::Int(entry_life)),
                    ("life_base", OrderedValue::Int(life_base)),
                ]),
            ),
        ]));
    }
    let mut prepared = prepare_open(
        &source,
        encounter_id,
        seed,
        &mapping_array[0],
        battlefield,
        &OrderedValue::Array(enemies),
        attacker_side,
        side_names,
        hasher,
    )?;
    prepared.binding.opponent_mapping = mapping_array[1].clone();
    for member in prepared.binding.members.iter_mut() {
        if member.side != 1 {
            continue;
        }
        for (id, placement) in second_mapping.iter() {
            if placement.get("instance_id").and_then(OrderedValue::as_str)
                == Some(member.instance_id.as_str())
            {
                member.roster_id = Some(id.clone());
                break;
            }
        }
    }
    Ok(prepared)
}

fn binding_member_to_value(member: &EncounterMember) -> OrderedValue {
    OrderedValue::object([
        ("key", OrderedValue::String(member.key.clone())),
        (
            "roster_id",
            match &member.roster_id {
                Some(id) => OrderedValue::String(id.clone()),
                None => OrderedValue::Null,
            },
        ),
        (
            "instance_id",
            OrderedValue::String(member.instance_id.clone()),
        ),
        ("side", OrderedValue::Int(member.side)),
        ("def", OrderedValue::String(member.def.clone())),
        ("base_life", OrderedValue::Int(member.base_life)),
    ])
}

/// Serialize a prepared binding for adapter-owned facade adoption without
/// repeating encounter preparation or provider hashing.
pub fn binding_to_value(binding: &EncounterBinding) -> OrderedValue {
    OrderedValue::object([
        (
            "encounter_id",
            OrderedValue::String(binding.encounter_id.clone()),
        ),
        ("source", binding.source.clone()),
        ("entries", OrderedValue::Object(binding.entries.clone())),
        (
            "definitions",
            OrderedValue::Object(binding.definitions.clone()),
        ),
        ("mapping", binding.mapping.clone()),
        ("opponent_mapping", binding.opponent_mapping.clone()),
        (
            "members",
            OrderedValue::Array(
                binding
                    .members
                    .iter()
                    .map(binding_member_to_value)
                    .collect(),
            ),
        ),
        ("spec", binding.spec.clone()),
        (
            "initial_definitions",
            OrderedValue::Object(binding.initial_definitions.clone()),
        ),
    ])
}

/// Decode a serialized prepared binding. Rejects malformed packets without
/// repeating preparation or touching provider state.
pub fn binding_from_value(value: &OrderedValue) -> Result<EncounterBinding, String> {
    let error = || "invalid prepared encounter".to_string();
    let map = value.as_object().ok_or_else(error)?;
    let encounter_id = map
        .get(&"encounter_id".to_string())
        .and_then(OrderedValue::as_str)
        .filter(|id| !id.is_empty())
        .ok_or_else(error)?
        .to_string();
    let source = map.get(&"source".to_string()).cloned().ok_or_else(error)?;
    let entries = map
        .get(&"entries".to_string())
        .and_then(OrderedValue::as_object)
        .cloned()
        .ok_or_else(error)?;
    let definitions = map
        .get(&"definitions".to_string())
        .and_then(OrderedValue::as_object)
        .cloned()
        .ok_or_else(error)?;
    let mapping = map.get(&"mapping".to_string()).cloned().ok_or_else(error)?;
    let opponent_mapping = map
        .get(&"opponent_mapping".to_string())
        .cloned()
        .ok_or_else(error)?;
    let members_value = map
        .get(&"members".to_string())
        .and_then(OrderedValue::as_array)
        .map(|items| items.to_vec())
        .ok_or_else(error)?;
    let mut members = Vec::with_capacity(members_value.len());
    for item in &members_value {
        let row = item.as_object().ok_or_else(error)?;
        let text = |key: &str| -> Result<String, String> {
            row.get(&key.to_string())
                .and_then(OrderedValue::as_str)
                .map(str::to_string)
                .ok_or_else(error)
        };
        let roster_id = match row.get(&"roster_id".to_string()) {
            Some(OrderedValue::Null) | None => None,
            Some(OrderedValue::String(id)) => Some(id.clone()),
            _ => return Err(error()),
        };
        members.push(EncounterMember {
            key: text("key")?,
            roster_id,
            instance_id: text("instance_id")?,
            side: row
                .get(&"side".to_string())
                .and_then(OrderedValue::as_i64)
                .ok_or_else(error)?,
            def: text("def")?,
            base_life: row
                .get(&"base_life".to_string())
                .and_then(OrderedValue::as_i64)
                .ok_or_else(error)?,
        });
    }
    let spec = map.get(&"spec".to_string()).cloned().ok_or_else(error)?;
    let initial_definitions = map
        .get(&"initial_definitions".to_string())
        .and_then(OrderedValue::as_object)
        .cloned()
        .ok_or_else(error)?;
    Ok(EncounterBinding {
        encounter_id,
        source,
        entries,
        definitions,
        mapping,
        opponent_mapping,
        members,
        spec,
        initial_definitions,
    })
}

/// Serialize the complete prepared encounter packet returned to the facade.
pub fn prepared_to_value(prepared: &PreparedEncounter) -> OrderedValue {
    OrderedValue::object([
        ("spec", prepared.spec.clone()),
        ("definitions", prepared.definitions.clone()),
        ("binding", binding_to_value(&prepared.binding)),
    ])
}

/// Decode a prepared encounter packet for facade adoption.
pub fn prepared_from_value(value: &OrderedValue) -> Result<PreparedEncounter, String> {
    let map = value
        .as_object()
        .ok_or_else(|| "invalid prepared encounter".to_string())?;
    let spec = map
        .get(&"spec".to_string())
        .cloned()
        .ok_or_else(|| "invalid prepared encounter".to_string())?;
    let definitions = map
        .get(&"definitions".to_string())
        .cloned()
        .ok_or_else(|| "invalid prepared encounter".to_string())?;
    let binding = binding_from_value(
        map.get(&"binding".to_string())
            .ok_or_else(|| "invalid prepared encounter".to_string())?,
    )?;
    Ok(PreparedEncounter {
        binding,
        spec,
        definitions,
    })
}

#[derive(Clone, Debug)]
struct ObservedUnit {
    side: i64,
    member: String,
    instance_id: String,
    content_id: String,
    life: i64,
    alive: bool,
    discarded: bool,
    battle_owned: bool,
    original_definition_empty: bool,
    definition: OrderedValue,
    key_matches: bool,
}

impl Default for ObservedUnit {
    fn default() -> Self {
        Self {
            side: -1,
            member: String::new(),
            instance_id: String::new(),
            content_id: String::new(),
            life: 0,
            alive: false,
            discarded: false,
            battle_owned: false,
            original_definition_empty: false,
            definition: OrderedValue::Null,
            key_matches: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
struct ObservedBattle {
    started: bool,
    construction_error: String,
    runtime_error: String,
    battle_complete: bool,
    profile: String,
    spec_unchanged: bool,
    winning_side: i64,
    scenario_units_size: i64,
    units: Vec<ObservedUnit>,
}

fn parse_observation(observation: &OrderedValue) -> ObservedBattle {
    let mut units = Vec::new();
    if let Some(items) = observation.get("units").and_then(OrderedValue::as_array) {
        for item in items {
            units.push(ObservedUnit {
                side: item
                    .get("side")
                    .and_then(OrderedValue::as_i64)
                    .unwrap_or(-1),
                member: item
                    .get("member")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string(),
                instance_id: item
                    .get("instance_id")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string(),
                content_id: item
                    .get("content_id")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string(),
                life: item.get("life").and_then(OrderedValue::as_i64).unwrap_or(0),
                alive: item
                    .get("alive")
                    .and_then(OrderedValue::as_bool)
                    .unwrap_or(false),
                discarded: item
                    .get("discarded")
                    .and_then(OrderedValue::as_bool)
                    .unwrap_or(false),
                battle_owned: item
                    .get("battle_owned")
                    .and_then(OrderedValue::as_bool)
                    .unwrap_or(false),
                original_definition_empty: item
                    .get("original_definition_empty")
                    .and_then(OrderedValue::as_bool)
                    .unwrap_or(false),
                definition: item
                    .get("definition")
                    .cloned()
                    .unwrap_or(OrderedValue::Null),
                key_matches: item
                    .get("key_matches")
                    .and_then(OrderedValue::as_bool)
                    .unwrap_or(false),
            });
        }
    }
    ObservedBattle {
        started: observation
            .get("started")
            .and_then(OrderedValue::as_bool)
            .unwrap_or(false),
        construction_error: observation
            .get("construction_error")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string(),
        runtime_error: observation
            .get("runtime_error")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string(),
        battle_complete: observation
            .get("battle_complete")
            .and_then(OrderedValue::as_bool)
            .unwrap_or(false),
        profile: observation
            .get("profile")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string(),
        spec_unchanged: observation
            .get("spec_unchanged")
            .and_then(OrderedValue::as_bool)
            .unwrap_or(false),
        winning_side: observation
            .get("winning_side")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(-1),
        scenario_units_size: observation
            .get("scenario_units_size")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0),
        units,
    }
}

fn validate_global(binding: &EncounterBinding, obs: &ObservedBattle) -> Result<(), String> {
    if !obs.started
        || !obs.construction_error.is_empty()
        || !obs.runtime_error.is_empty()
        || !obs.battle_complete
        || obs.profile != "native"
        || !obs.spec_unchanged
    {
        return Err("encounter unfinished, halted or changed".to_string());
    }
    let mut seen: Vec<String> = Vec::new();
    for unit in &obs.units {
        let valid = !unit.member.is_empty()
            && !seen.iter().any(|key| key == &unit.member)
            && member_of(&binding.members, &unit.member).is_some_and(|member| {
                member.side == unit.side
                    && member.instance_id == unit.instance_id
                    && binding.initial_definitions.get(&unit.member) == Some(&unit.definition)
            })
            && !unit.discarded
            && !unit.battle_owned
            && unit.original_definition_empty
            && unit.key_matches;
        if !valid {
            return Err("unsupported ownership, identity or replacement".to_string());
        }
        seen.push(unit.member.clone());
    }
    if seen.len() != binding.members.len()
        || obs.scenario_units_size != binding.members.len() as i64
    {
        return Err("unsupported summon or removed unit".to_string());
    }
    Ok(())
}

fn mapped_unit_life(
    binding: &EncounterBinding,
    obs: &ObservedBattle,
    roster_id: &str,
    instance_id: &str,
) -> Result<i64, String> {
    let entry = binding
        .entries
        .get(&roster_id.to_string())
        .ok_or_else(|| "invalid mapped unit data".to_string())?;
    let entry_def = entry
        .get("def")
        .and_then(OrderedValue::as_str)
        .unwrap_or("");
    let definition = entry
        .get("definition")
        .cloned()
        .unwrap_or(OrderedValue::Null);
    let max_life = base_life(&definition);
    let unit = obs
        .units
        .iter()
        .find(|unit| unit.member == instance_id)
        .ok_or_else(|| "invalid mapped unit data".to_string())?;
    let valid = unit.side == 0
        && unit.content_id == entry_def
        && unit.life >= 0
        && unit.life <= max_life
        && unit.alive == (unit.life > 0);
    if !valid {
        return Err("invalid mapped unit data".to_string());
    }
    Ok(unit.life)
}

fn outcome_units(
    binding: &EncounterBinding,
    obs: &ObservedBattle,
) -> Result<Vec<OrderedValue>, String> {
    let mapping = binding
        .mapping
        .as_object()
        .ok_or_else(|| "invalid mapped unit data".to_string())?;
    let mut results = Vec::new();
    for (roster_id, placement) in mapping.iter() {
        let instance_id = placement
            .get("instance_id")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let life = mapped_unit_life(binding, obs, roster_id, &instance_id)?;
        let entry = binding.entries.get(roster_id);
        let def = entry
            .and_then(|entry| entry.get("def"))
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        results.push(OrderedValue::object([
            ("roster_id", OrderedValue::String(roster_id.clone())),
            ("instance_id", OrderedValue::String(instance_id)),
            ("def", OrderedValue::String(def)),
            ("life", OrderedValue::Int(life)),
        ]));
    }
    Ok(results)
}

fn build_outcome(
    binding: &EncounterBinding,
    obs: &ObservedBattle,
    units: Vec<OrderedValue>,
) -> OrderedValue {
    let source_revision = binding
        .source
        .get("revision")
        .cloned()
        .unwrap_or(OrderedValue::Int(0));
    let pins = binding
        .source
        .get("pins")
        .cloned()
        .unwrap_or_else(empty_object);
    OrderedValue::object([
        (
            "encounter_id",
            OrderedValue::String(binding.encounter_id.clone()),
        ),
        ("source_revision", source_revision),
        ("pins", pins),
        ("owner", OrderedValue::Int(0)),
        ("winner", OrderedValue::Int(obs.winning_side)),
        ("units", OrderedValue::Array(units)),
    ])
}

/// Validate a completed single-sided encounter observation and build the
/// detached roster outcome.
pub fn collect(
    binding: &EncounterBinding,
    observation: &OrderedValue,
) -> Result<OrderedValue, String> {
    let obs = parse_observation(observation);
    validate_global(binding, &obs)?;
    let units = outcome_units(binding, &obs)?;
    Ok(build_outcome(binding, &obs, units))
}

/// Validate a completed two-sided contest and build `(winner, units)`.
pub fn collect_contest(
    binding: &EncounterBinding,
    observation: &OrderedValue,
) -> Result<(i64, Vec<OrderedValue>), String> {
    let obs = parse_observation(observation);
    collect_contest_observed(binding, &obs)
}

fn collect_contest_observed(
    binding: &EncounterBinding,
    obs: &ObservedBattle,
) -> Result<(i64, Vec<OrderedValue>), String> {
    let opponent_mapping = binding
        .opponent_mapping
        .as_object()
        .filter(|map| !map.is_empty())
        .ok_or_else(|| "not a two-sided strategic encounter".to_string())?;
    validate_global(binding, obs)?;
    let outcome = build_outcome(binding, obs, outcome_units(binding, obs)?);
    let mut results = outcome
        .get("units")
        .and_then(OrderedValue::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    for (id, placement) in opponent_mapping.iter() {
        let instance_id = placement
            .get("instance_id")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let entry = binding
            .entries
            .get(id)
            .ok_or_else(|| "invalid opponent result".to_string())?;
        let entry_def = entry
            .get("def")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        let definition = entry
            .get("definition")
            .cloned()
            .unwrap_or(OrderedValue::Null);
        let max_life = base_life(&definition);
        let unit = obs
            .units
            .iter()
            .find(|unit| unit.member == instance_id)
            .ok_or_else(|| "invalid opponent result".to_string())?;
        let valid = member_of(&binding.members, &instance_id)
            .is_some_and(|member| member.side == 1)
            && unit.content_id == entry_def
            && unit.life >= 0
            && unit.life <= max_life
            && unit.alive == (unit.life > 0);
        if !valid {
            return Err("invalid opponent result".to_string());
        }
        results.push(OrderedValue::object([
            ("roster_id", OrderedValue::String(id.clone())),
            ("instance_id", OrderedValue::String(instance_id)),
            ("def", OrderedValue::String(entry_def.to_string())),
            ("life", OrderedValue::Int(unit.life)),
        ]));
    }
    let winner = obs.winning_side;
    Ok((winner, results))
}

/// Canonical structural definition observation matching the GDScript
/// `Combatant.definition_snapshot()` projection used for drift detection.
pub fn definition_observation(unit: &Combatant) -> OrderedValue {
    OrderedValue::object([
        ("name", OrderedValue::String(unit.name.clone())),
        ("content_id", OrderedValue::String(unit.content_id.clone())),
        ("definition_id", OrderedValue::Int(unit.definition_id)),
        ("tier", OrderedValue::Int(unit.tier)),
        ("attack", OrderedValue::Int(unit.attack)),
        ("counter_attack", OrderedValue::Int(unit.counter_attack)),
        ("ranged_attack", OrderedValue::Int(unit.ranged_attack)),
        ("shooting_range", OrderedValue::Int(unit.shooting_range)),
        ("defence", OrderedValue::Int(unit.defence)),
        ("ranged_defence", OrderedValue::Int(unit.ranged_defence)),
        ("resist", OrderedValue::Int(unit.resist)),
        ("life_base", OrderedValue::Int(unit.life_base)),
        ("stamina_base", OrderedValue::Int(unit.stamina_base)),
        ("morale_base", OrderedValue::Int(unit.morale_base)),
        ("speed", OrderedValue::Int(unit.speed)),
        ("ammo_base", OrderedValue::Int(unit.ammo_base)),
        ("flags", membership_names(unit.flags.iter().cloned())),
        ("subtypes", membership_names(unit.subtypes.iter().cloned())),
        ("modifiers", OrderedValue::Int(unit.modifiers.len() as i64)),
    ])
}

pub fn initial_definitions_from_battle(
    binding: &EncounterBinding,
    battle: &Battle,
) -> OrderedMap<String, OrderedValue> {
    let mut out = OrderedMap::new();
    for member in &binding.members {
        if let Some(unit) = battle
            .units
            .iter()
            .find(|unit| unit.instance_id == member.instance_id)
        {
            out.insert(member.key.clone(), definition_observation(unit));
        }
    }
    out
}

fn replay_native_spec(binding: &EncounterBinding) -> Result<OrderedValue, String> {
    let spec = &binding.spec;
    let sides = spec
        .get("sides")
        .and_then(OrderedValue::as_array)
        .ok_or_else(|| "scenario sides missing".to_string())?;
    let mut prepared_sides = Vec::new();
    for side in sides {
        let mut new_side = side.clone();
        let units = side
            .get("units")
            .and_then(OrderedValue::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        let mut prepared_units = Vec::new();
        for unit in units {
            let def_ref = unit.get("def").and_then(OrderedValue::as_str);
            let Some(def_ref) = def_ref else {
                prepared_units.push(unit);
                continue;
            };
            let definition = binding
                .definitions
                .get(&def_ref.to_string())
                .cloned()
                .ok_or_else(|| format!("canonical definition '{def_ref}' was not found"))?;
            let mut prepared = definition;
            if let Some(overrides) = unit.get("overrides").and_then(OrderedValue::as_object) {
                for (key, value) in overrides.iter() {
                    set(&mut prepared, key, value.clone());
                }
            }
            let instance_id = unit
                .get("id")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            if instance_id.is_empty() {
                return Err("canonical unit requires a battle-instance id".to_string());
            }
            let at = unit
                .get("at")
                .cloned()
                .ok_or_else(|| "canonical unit requires placement".to_string())?;
            set(&mut prepared, "id", OrderedValue::String(instance_id));
            set(&mut prepared, "at", at);
            set(
                &mut prepared,
                "__scenario_resolved_content_id",
                OrderedValue::String(def_ref.to_string()),
            );
            prepared_units.push(prepared);
        }
        set(&mut new_side, "units", OrderedValue::Array(prepared_units));
        prepared_sides.push(new_side);
    }
    let composition = OrderedValue::object([
        ("pack", OrderedValue::String("campaign".to_string())),
        ("profile", OrderedValue::String("native".to_string())),
        ("mode", OrderedValue::String("strict".to_string())),
        ("ok", OrderedValue::Bool(true)),
        ("definitions", empty_object()),
        ("source_map", empty_object()),
        ("grants", empty_object()),
        ("refusals", empty_object()),
        ("diagnostics", OrderedValue::Array(Vec::new())),
    ]);
    let mut out = OrderedValue::object([
        (
            "name",
            spec.get("name")
                .cloned()
                .unwrap_or(OrderedValue::String(binding.encounter_id.clone())),
        ),
        (
            "seed",
            spec.get("seed").cloned().unwrap_or(OrderedValue::Int(0)),
        ),
        ("profile", OrderedValue::String("native".to_string())),
        (
            "battlefield",
            spec.get("battlefield")
                .cloned()
                .unwrap_or_else(empty_object),
        ),
        ("sides", OrderedValue::Array(prepared_sides)),
        ("actions", OrderedValue::Array(Vec::new())),
        ("action_composition", composition),
        (
            "content_compatibility",
            OrderedValue::object([
                ("identity", OrderedValue::String("unspecified".to_string())),
                ("source", OrderedValue::String("explicit".to_string())),
            ]),
        ),
        ("replacement_sources", empty_object()),
        ("provider_can_resolve_sources", OrderedValue::Bool(true)),
        (
            "death_replacement_load_mode",
            OrderedValue::String("strict".to_string()),
        ),
        (
            "action_load_mode",
            OrderedValue::String("strict".to_string()),
        ),
    ]);
    if spec.get("name").is_none() {
        set(
            &mut out,
            "name",
            OrderedValue::String(binding.encounter_id.clone()),
        );
    }
    Ok(out)
}

#[derive(Clone, Debug)]
pub enum ReplayError {
    IllegalTranscript,
    Transition(String),
}

#[derive(Clone, Debug)]
pub struct ReplayOutcome {
    pub winner: i64,
    pub units: Vec<OrderedValue>,
    pub commands: Vec<OrderedValue>,
}

/// Replay a recorded tactical transcript through the pure-Rust Battle and
/// return the validated two-sided contest result.
pub fn replay_contest(
    binding: &EncounterBinding,
    commands: &[OrderedValue],
) -> Result<ReplayOutcome, ReplayError> {
    let native_spec = replay_native_spec(binding).map_err(ReplayError::Transition)?;
    let mut battle =
        Battle::build_from_exact(&to_exact(&native_spec)).map_err(ReplayError::Transition)?;
    let initial_definitions = initial_definitions_from_battle(binding, &battle);
    let mut replay_binding = binding.clone();
    replay_binding.initial_definitions = initial_definitions;
    let begun = battle.construction_error.is_empty() && battle.begin_battle_typed().is_ok();
    let mut accepted_commands: Vec<OrderedValue> = Vec::new();
    for command in commands {
        if !tactical_shape(command) || !begun {
            return Err(ReplayError::IllegalTranscript);
        }
        let exact = to_exact(command);
        let parsed = Command::from_exact(&exact).map_err(|_| ReplayError::IllegalTranscript)?;
        let reply = battle.execute_command(&parsed);
        if !reply.accepted {
            return Err(ReplayError::IllegalTranscript);
        }
        accepted_commands.push(command.clone());
    }
    let obs = observed_from_battle(&replay_binding, &battle, begun);
    let (winner, units) =
        collect_contest_observed(&replay_binding, &obs).map_err(ReplayError::Transition)?;
    Ok(ReplayOutcome {
        winner,
        units,
        commands: accepted_commands,
    })
}

fn observed_from_battle(
    binding: &EncounterBinding,
    battle: &Battle,
    started: bool,
) -> ObservedBattle {
    let mut units = Vec::new();
    for side in &battle.sides {
        for unit_id in &side.units {
            let Some(unit) = battle
                .units
                .iter()
                .find(|candidate| candidate.instance_id == *unit_id)
            else {
                continue;
            };
            let member_key = if binding
                .members
                .iter()
                .any(|member| member.instance_id == unit.instance_id)
            {
                unit.instance_id.clone()
            } else {
                String::new()
            };
            units.push(ObservedUnit {
                side: side.id,
                member: member_key,
                instance_id: unit.instance_id.clone(),
                content_id: unit.content_id.clone(),
                life: unit.life,
                alive: unit.alive,
                discarded: unit.discarded,
                battle_owned: unit.battle_owned,
                original_definition_empty: unit.original_definition.is_empty(),
                definition: definition_observation(unit),
                key_matches: unit.instance_id == *unit_id,
            });
        }
    }
    ObservedBattle {
        started,
        construction_error: battle.construction_error.clone(),
        runtime_error: battle.runtime_error.clone(),
        battle_complete: battle.battle_over(),
        profile: battle.profile.clone(),
        spec_unchanged: true,
        winning_side: battle.winning_side(),
        scenario_units_size: battle.units.len() as i64,
        units,
    }
}

/// Run a native automatic contest to completion with the tactical AI policy
/// and return the validated two-sided outcome plus accepted transcript.
pub fn run_auto_contest(binding: &EncounterBinding) -> Result<ReplayOutcome, String> {
    let native_spec = replay_native_spec(binding)?;
    let mut battle = Battle::build_from_exact(&to_exact(&native_spec))?;
    let initial_definitions = initial_definitions_from_battle(binding, &battle);
    let mut replay_binding = binding.clone();
    replay_binding.initial_definitions = initial_definitions;
    let begun = battle.construction_error.is_empty() && battle.begin_battle_typed().is_ok();
    let mut commands: Vec<OrderedValue> = Vec::new();
    for _ in 0..256 {
        if battle.battle_over() {
            let obs = observed_from_battle(&replay_binding, &battle, begun);
            let (winner, units) = collect_contest_observed(&replay_binding, &obs)?;
            return Ok(ReplayOutcome {
                winner,
                units,
                commands,
            });
        }
        let command = if begun {
            battle
                .ai_choose_command(battle.active_side())
                .unwrap_or_else(|| Command {
                    op: "end_phase".to_string(),
                    ..Command::default()
                })
        } else {
            Command {
                op: "end_phase".to_string(),
                ..Command::default()
            }
        };
        let reply = battle.execute_command(&command);
        if !reply.accepted {
            return Err(format!(
                "Rival tactical resolution halted: {}",
                reply.reason
            ));
        }
        let json = command.to_json();
        let exact = crate::bridge::ExactValue::from_json(&json)?;
        commands.push(from_exact(&exact));
    }
    Err("Rival tactical command bound reached.".to_string())
}
