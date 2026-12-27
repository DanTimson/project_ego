//! Native campaign roster values, validation and idempotent outcome apply.

use crate::campaign::identity::{ContentProvenance, is_campaign_unit_definition};
use crate::ordered::{OrderedMap, OrderedValue};

const DEFINITION_KEYS: [&str; 21] = [
    "name",
    "life",
    "life_base",
    "stamina",
    "stamina_base",
    "morale",
    "morale_base",
    "attack",
    "counter_attack",
    "ranged_attack",
    "shooting_range",
    "defence",
    "ranged_defence",
    "resist",
    "speed",
    "ammo",
    "ammo_base",
    "tier",
    "flags",
    "subtypes",
    "modifiers",
];

/// Detached values only: null/bool/int/string, finite floats, arrays and
/// string-keyed objects recursively.
pub fn values_only(value: &OrderedValue) -> bool {
    match value {
        OrderedValue::Null
        | OrderedValue::Bool(_)
        | OrderedValue::Int(_)
        | OrderedValue::String(_) => true,
        OrderedValue::Float(number) => number.is_finite(),
        OrderedValue::Array(items) => items.iter().all(values_only),
        OrderedValue::Object(map) => map.values().all(values_only),
    }
}

fn entry_field<'a>(entry: &'a OrderedValue, key: &str) -> Option<&'a OrderedValue> {
    entry.get(key)
}

fn base_life(definition: &OrderedValue) -> i64 {
    definition
        .get("life_base")
        .and_then(OrderedValue::as_i64)
        .unwrap_or_else(|| {
            definition
                .get("life")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0)
        })
}

fn validate_entry_definition(definition: &OrderedValue) -> Result<(), &'static str> {
    let Some(map) = definition.as_object() else {
        return Err("invalid or duplicate roster entry");
    };
    for (key, value) in map.iter() {
        if !DEFINITION_KEYS.contains(&key.as_str()) {
            return Err("unsupported authored definition field");
        }
        if key == "name" {
            if value.as_str().is_none_or(str::is_empty) {
                return Err("invalid definition name");
            }
        } else if matches!(key.as_str(), "flags" | "subtypes" | "modifiers") {
            let Some(items) = value.as_array() else {
                return Err("invalid definition collection");
            };
            for item in items {
                let valid = if key == "modifiers" {
                    item.as_object().is_some()
                } else {
                    item.as_str().is_some()
                };
                if !valid {
                    return Err("invalid definition item");
                }
            }
        } else if value.as_i64().is_none() {
            return Err("invalid definition number");
        }
    }
    let Some(life) = definition.get("life").and_then(OrderedValue::as_i64) else {
        return Err("invalid definition or life");
    };
    if life <= 0 || base_life(definition) < life {
        return Err("invalid definition or life");
    }
    Ok(())
}

/// Validate roster entries and build the ordered entry index. Used both by
/// roster creation and contested/province definition validation.
pub fn validate_entries(
    entries: &OrderedValue,
    rules_identity: &str,
) -> Result<OrderedMap<String, OrderedValue>, &'static str> {
    let Some(items) = entries.as_array() else {
        return Err("invalid roster values or rules pin");
    };
    if !values_only(entries) || items.is_empty() || rules_identity.is_empty() {
        return Err("invalid roster values or rules pin");
    }
    let mut indexed: OrderedMap<String, OrderedValue> = OrderedMap::new();
    let mut definitions: OrderedMap<String, OrderedValue> = OrderedMap::new();
    for entry in items {
        let Some(entry_map) = entry.as_object() else {
            return Err("invalid or duplicate roster entry");
        };
        if entry_map.len() != 4 {
            return Err("invalid or duplicate roster entry");
        }
        let Some(id) = entry_field(entry, "id").and_then(OrderedValue::as_str) else {
            return Err("invalid or duplicate roster entry");
        };
        if id.is_empty() || indexed.contains_key(&id.to_string()) {
            return Err("invalid or duplicate roster entry");
        }
        let Some(def) = entry_field(entry, "def").and_then(OrderedValue::as_str) else {
            return Err("invalid or duplicate roster entry");
        };
        if !is_campaign_unit_definition(def) {
            return Err("invalid or duplicate roster entry");
        }
        let Some(definition) = entry_field(entry, "definition") else {
            return Err("invalid or duplicate roster entry");
        };
        if definition.as_object().is_none() {
            return Err("invalid or duplicate roster entry");
        }
        let Some(life) = entry_field(entry, "life").and_then(OrderedValue::as_i64) else {
            return Err("invalid or duplicate roster entry");
        };
        validate_entry_definition(definition)?;
        if life < 0 || life > base_life(definition) {
            return Err("invalid definition or life");
        }
        if let Some(existing) = definitions.get(&def.to_string())
            && existing != definition
        {
            return Err("invalid definition or life");
        }
        definitions.insert(def.to_string(), definition.clone());
        indexed.insert(id.to_string(), entry.clone());
    }
    Ok(indexed)
}

/// Validate a single roster entry (used by contested/province design checks).
pub fn validate_single_entry(
    id: &str,
    def: &str,
    life: i64,
    definition: &OrderedValue,
) -> Result<(), &'static str> {
    let entry = OrderedValue::object([
        ("id", OrderedValue::String(id.to_string())),
        ("def", OrderedValue::String(def.to_string())),
        ("life", OrderedValue::Int(life)),
        ("definition", definition.clone()),
    ]);
    validate_entries(&OrderedValue::Array(vec![entry]), "validation").map(|_| ())
}

/// Persistent campaign roster with pins, revision and idempotent receipts.
#[derive(Clone, Debug, PartialEq)]
pub struct Roster {
    revision: i64,
    entries: OrderedMap<String, OrderedValue>,
    receipts: OrderedMap<String, OrderedValue>,
    pins: OrderedValue,
}

impl Roster {
    pub fn create(
        entries: &OrderedValue,
        rules_identity: &str,
        provenance: ContentProvenance,
    ) -> Result<Self, &'static str> {
        if provenance.pack() != "campaign" {
            return Err("invalid roster values or rules pin");
        }
        let indexed = validate_entries(entries, rules_identity)?;
        let pins = OrderedValue::object([
            ("profile", OrderedValue::String("native".to_string())),
            ("rules", OrderedValue::String(rules_identity.to_string())),
            ("content", provenance.into_value()),
        ]);
        Ok(Self {
            revision: 0,
            entries: indexed,
            receipts: OrderedMap::new(),
            pins,
        })
    }

    pub fn snapshot(&self) -> OrderedValue {
        OrderedValue::object([
            ("revision", OrderedValue::Int(self.revision)),
            ("entries", OrderedValue::Object(self.entries.clone())),
            ("receipts", OrderedValue::Object(self.receipts.clone())),
            ("pins", self.pins.clone()),
        ])
    }

    pub fn revision(&self) -> i64 {
        self.revision
    }

    pub fn pins(&self) -> &OrderedValue {
        &self.pins
    }

    pub fn apply(&mut self, outcome: &OrderedValue) -> Result<OrderedValue, &'static str> {
        if !values_only(outcome) || outcome.as_object().is_none_or(|map| map.len() != 6) {
            return Err("invalid outcome envelope");
        }
        let Some(encounter_id) = outcome
            .get("encounter_id")
            .and_then(OrderedValue::as_str)
            .filter(|id| !id.is_empty())
        else {
            return Err("invalid outcome envelope");
        };
        if let Some(prior) = self.receipts.get(&encounter_id.to_string()) {
            if prior.get("outcome") == Some(outcome) {
                return Ok(prior.clone());
            }
            return Err("conflicting encounter retry");
        }
        let valid_envelope = outcome
            .get("source_revision")
            .and_then(OrderedValue::as_i64)
            == Some(self.revision)
            && outcome.get("pins") == Some(&self.pins)
            && outcome.get("owner").and_then(OrderedValue::as_i64) == Some(0)
            && outcome
                .get("winner")
                .and_then(OrderedValue::as_i64)
                .is_some_and(|winner| (-1..=1).contains(&winner))
            && outcome
                .get("units")
                .and_then(OrderedValue::as_array)
                .is_some_and(|units| !units.is_empty());
        if !valid_envelope {
            return Err("stale revision, wrong pins or malformed outcome");
        }
        let units = outcome
            .get("units")
            .and_then(OrderedValue::as_array)
            .unwrap_or(&[]);
        self.validate_units(units)?;
        let mut next_entries = self.entries.clone();
        for unit in units {
            let roster_id = unit.get("roster_id").and_then(OrderedValue::as_str);
            let life = unit.get("life").and_then(OrderedValue::as_i64);
            if let (Some(roster_id), Some(life)) = (roster_id, life)
                && let Some(entry) = next_entries.get_mut(&roster_id.to_string())
                && let Some(field) = entry.get_mut("life")
            {
                *field = OrderedValue::Int(life);
            }
        }
        let revision = self.revision + 1;
        let receipt = OrderedValue::object([
            ("outcome", outcome.clone()),
            ("revision", OrderedValue::Int(revision)),
        ]);
        next_entries_commit(self, next_entries, encounter_id, receipt.clone(), revision);
        Ok(receipt)
    }

    fn validate_units(&self, units: &[OrderedValue]) -> Result<(), &'static str> {
        let mut seen: Vec<String> = Vec::new();
        let mut instances: Vec<String> = Vec::new();
        for unit in units {
            let Some(map) = unit.as_object() else {
                return Err("invalid mapped unit");
            };
            if map.len() != 4 {
                return Err("invalid mapped unit");
            }
            let Some(roster_id) = unit.get("roster_id").and_then(OrderedValue::as_str) else {
                return Err("invalid mapped unit");
            };
            if !self.entries.contains_key(&roster_id.to_string())
                || seen.iter().any(|id| id == roster_id)
            {
                return Err("invalid mapped unit");
            }
            let Some(instance_id) = unit.get("instance_id").and_then(OrderedValue::as_str) else {
                return Err("invalid mapped unit");
            };
            if instance_id.is_empty() || instances.iter().any(|id| id == instance_id) {
                return Err("invalid mapped unit");
            }
            let Some(life) = unit.get("life").and_then(OrderedValue::as_i64) else {
                return Err("invalid mapped unit");
            };
            let Some(entry) = self.entries.get(&roster_id.to_string()) else {
                return Err("invalid mapped unit");
            };
            let entry_life = entry
                .get("life")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0);
            let entry_def = entry.get("def");
            let definition = entry.get("definition");
            let valid_definition = entry_life != 0
                && unit.get("def").is_some_and(|def| Some(def) == entry_def)
                && definition.is_some_and(|value| {
                    life >= 0
                        && life
                            <= value
                                .get("life_base")
                                .and_then(OrderedValue::as_i64)
                                .unwrap_or_else(|| base_life(value))
                });
            if !valid_definition {
                return Err("invalid mapped definition or life");
            }
            seen.push(roster_id.to_string());
            instances.push(instance_id.to_string());
        }
        Ok(())
    }
}

fn next_entries_commit(
    roster: &mut Roster,
    entries: OrderedMap<String, OrderedValue>,
    encounter_id: &str,
    receipt: OrderedValue,
    revision: i64,
) {
    roster.entries = entries;
    roster.revision = revision;
    roster.receipts.insert(encounter_id.to_string(), receipt);
}
