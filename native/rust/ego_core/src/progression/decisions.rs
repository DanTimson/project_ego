//! Pending decision registry with dependency-aware ordering (CX-043 P2).
//!
//! Ported from `decision_registry.gd`. Rows and journal events preserve
//! insertion order; restore replays journal events into a fresh registry.

use crate::ordered::{OrderedMap, OrderedValue, has_exact_keys};

pub const SCHEMA: &str = "decisions/1";
const FIELDS: [&str; 12] = [
    "id",
    "owner",
    "entity",
    "kind",
    "battle",
    "turn",
    "dependencies",
    "revision",
    "choices",
    "notification",
    "deadline",
    "restrictions",
];
const TEXT_FIELDS: [&str; 6] = ["id", "owner", "entity", "kind", "battle", "revision"];

fn fail(message: &str) -> OrderedValue {
    OrderedValue::object([
        ("ok", OrderedValue::Bool(false)),
        ("error", OrderedValue::String(message.to_string())),
    ])
}

fn ok_value() -> OrderedValue {
    OrderedValue::object([("ok", OrderedValue::Bool(true))])
}

fn is_ok(value: &OrderedValue) -> bool {
    matches!(value.get("ok"), Some(OrderedValue::Bool(true)))
}

fn is_text(value: Option<&OrderedValue>) -> bool {
    value
        .and_then(OrderedValue::as_str)
        .is_some_and(|text| !text.trim().is_empty())
}

fn valid_strings(value: Option<&OrderedValue>) -> bool {
    let Some(items) = value.and_then(OrderedValue::as_array) else {
        return false;
    };
    let mut seen: Vec<&str> = Vec::new();
    for item in items {
        let Some(text) = item.as_str() else {
            return false;
        };
        if text.trim().is_empty() || seen.contains(&text) {
            return false;
        }
        seen.push(text);
    }
    true
}

fn valid_turn(row: &OrderedValue) -> bool {
    match row.get("turn") {
        Some(OrderedValue::Int(number)) => (0..=9_007_199_254_740_991).contains(number),
        Some(OrderedValue::Float(number)) => {
            number.is_finite()
                && *number >= 0.0
                && *number <= 9_007_199_254_740_991.0
                && number.fract() == 0.0
        }
        _ => false,
    }
}

fn valid_row(row: &OrderedValue) -> bool {
    if !has_exact_keys(row, &FIELDS) {
        return false;
    }
    if !TEXT_FIELDS.iter().all(|key| is_text(row.get(key))) {
        return false;
    }
    if !valid_turn(row) {
        return false;
    }
    let notification = matches!(row.get("notification"), Some(OrderedValue::Bool(_)))
        && row.get("notification").and_then(OrderedValue::as_bool) == Some(true);
    if row
        .get("notification")
        .and_then(OrderedValue::as_bool)
        .is_none()
    {
        return false;
    }
    let deadline_ok = matches!(
        row.get("deadline").and_then(OrderedValue::as_str),
        Some("next_turn" | "none")
    );
    if !deadline_ok
        || !valid_strings(row.get("dependencies"))
        || !valid_strings(row.get("restrictions"))
    {
        return false;
    }
    if notification {
        return matches!(
            row.get("choices").and_then(OrderedValue::as_array),
            Some(items) if items.is_empty()
        );
    }
    match row.get("choices") {
        Some(OrderedValue::Null) => true,
        Some(OrderedValue::Array(items)) => !items.is_empty() && valid_strings(row.get("choices")),
        _ => false,
    }
}

fn string_field<'a>(row: &'a OrderedValue, key: &str) -> &'a str {
    row.get(key).and_then(OrderedValue::as_str).unwrap_or("")
}

fn null_selection(row: &OrderedValue) -> bool {
    matches!(row.get("selection"), Some(OrderedValue::Null) | None)
}

fn contains_string(array: &OrderedValue, needle: &str) -> bool {
    array
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item.as_str() == Some(needle)))
}

#[derive(Clone, Debug)]
pub struct Registry {
    config: String,
    source: String,
    policy: String,
    rows: OrderedMap<String, OrderedValue>,
    journal: Vec<OrderedValue>,
}

impl Registry {
    pub fn new(config: &str, source: &str, policy: &str) -> Self {
        Self {
            config: config.to_string(),
            source: source.to_string(),
            policy: policy.to_string(),
            rows: OrderedMap::new(),
            journal: Vec::new(),
        }
    }

    pub fn policy(&self) -> &str {
        &self.policy
    }

    fn valid_identity(&self) -> bool {
        !self.config.trim().is_empty()
            && !self.source.trim().is_empty()
            && matches!(self.policy.as_str(), "enhanced" | "strict")
    }

    pub fn submit(&mut self, batch: &OrderedValue) -> OrderedValue {
        let Some(batch_items) = batch.as_array() else {
            return fail("Invalid identity or empty batch");
        };
        if !self.valid_identity() || batch_items.is_empty() {
            return fail("Invalid identity or empty batch");
        }
        let mut staged: OrderedMap<String, OrderedValue> = OrderedMap::new();
        for row in batch_items {
            if !valid_row(row) {
                return fail("Malformed or duplicate row");
            }
            let id = string_field(row, "id").to_string();
            if self.rows.contains_key(&id) || staged.contains_key(&id) {
                return fail("Malformed or duplicate row");
            }
            let notification = row
                .get("notification")
                .and_then(OrderedValue::as_bool)
                .unwrap_or(false);
            let has_choices = !matches!(row.get("choices"), Some(OrderedValue::Null) | None);
            if let Some(dependencies) = row.get("dependencies").and_then(OrderedValue::as_array) {
                for dependency in dependencies {
                    let Some(dep) = dependency.as_str() else {
                        return fail("Malformed or duplicate row");
                    };
                    let in_staged = staged.contains_key(&dep.to_string());
                    if !in_staged && !self.rows.contains_key(&dep.to_string()) {
                        return fail(&format!("Unknown or forward dependency: {dep}"));
                    }
                    if !notification && has_choices {
                        let unresolved =
                            in_staged || self.rows.get(&dep.to_string()).is_none_or(null_selection);
                        if unresolved {
                            return fail(&format!("Defer choices until resolved: {dep}"));
                        }
                    }
                }
            }
            let Some(mut entry) = row.as_object().cloned() else {
                return fail("Malformed or duplicate row");
            };
            let turn = match entry.get(&"turn".to_string()) {
                Some(OrderedValue::Int(number)) => *number,
                Some(OrderedValue::Float(number)) => *number as i64,
                _ => 0,
            };
            entry.insert("turn".to_string(), OrderedValue::Int(turn));
            entry.insert("selection".to_string(), OrderedValue::Null);
            staged.insert(id, OrderedValue::Object(entry));
        }
        for (id, row) in staged.into_entries() {
            self.rows.insert(id, row);
        }
        self.journal.push(OrderedValue::Array(vec![
            OrderedValue::String("submit".to_string()),
            batch.clone(),
        ]));
        ok_value()
    }

    fn blocked(&self, row: &OrderedValue) -> String {
        if !null_selection(row) {
            return "Already resolved".to_string();
        }
        if let Some(dependencies) = row.get("dependencies").and_then(OrderedValue::as_array) {
            for dependency in dependencies {
                if let Some(dep) = dependency.as_str()
                    && self.rows.get(&dep.to_string()).is_none_or(null_selection)
                {
                    return format!("Waiting for dependency: {dep}");
                }
            }
        }
        if self.policy == "strict" {
            let id = string_field(row, "id");
            for (key, stored) in self.rows.iter() {
                if key == id {
                    break;
                }
                if null_selection(stored) {
                    return format!("Strict order: {key}");
                }
            }
        }
        String::new()
    }

    pub fn detail(&self, id: &str) -> OrderedValue {
        let Some(row) = self.rows.get(&id.to_string()) else {
            return OrderedValue::Object(OrderedMap::new());
        };
        let mut copy = row.as_object().cloned().unwrap_or_default();
        let blocked = self.blocked(row);
        copy.insert("blocked".to_string(), OrderedValue::String(blocked));
        OrderedValue::Object(copy)
    }

    pub fn pending(&self, owner: &str, kind: &str) -> OrderedValue {
        let mut result = Vec::new();
        for (id, row) in self.rows.iter() {
            if null_selection(row)
                && (owner.is_empty() || string_field(row, "owner") == owner)
                && (kind.is_empty() || string_field(row, "kind") == kind)
            {
                result.push(self.detail(id));
            }
        }
        OrderedValue::Array(result)
    }

    pub fn blockers(&self, command: &str, entity: &str, invalidates: bool) -> OrderedValue {
        let mut result = Vec::new();
        for (id, row) in self.rows.iter() {
            if !null_selection(row) {
                continue;
            }
            let mandatory = string_field(row, "deadline") == "next_turn";
            let affected = entity.is_empty() || string_field(row, "entity") == entity;
            let restricted = row
                .get("restrictions")
                .is_some_and(|value| contains_string(value, command))
                || (mandatory
                    && (invalidates || matches!(command, "deploy" | "transfer" | "dismiss")));
            if (mandatory && command == "next_turn") || (affected && restricted) {
                result.push(OrderedValue::String(id.clone()));
            }
        }
        OrderedValue::Array(result)
    }

    fn guard(&self, id: &str, owner: &str, revision: &str) -> Result<(), String> {
        let Some(row) = self.rows.get(&id.to_string()) else {
            return Err("Unknown decision".to_string());
        };
        if string_field(row, "owner") != owner || string_field(row, "revision") != revision {
            return Err("Wrong owner or stale revision".to_string());
        }
        let blocked = self.blocked(row);
        if blocked.is_empty() {
            Ok(())
        } else {
            Err(blocked)
        }
    }

    pub fn offer(
        &mut self,
        id: &str,
        owner: &str,
        revision: &str,
        choices: &OrderedValue,
        live: &OrderedValue,
    ) -> OrderedValue {
        if let Err(reason) = self.guard(id, owner, revision) {
            return fail(&reason);
        }
        let existing_choices = self
            .rows
            .get(&id.to_string())
            .and_then(|row| row.get("choices"))
            .cloned()
            .unwrap_or(OrderedValue::Null);
        let choices_valid = if matches!(existing_choices, OrderedValue::Null) {
            valid_strings(Some(choices))
                && choices.as_array().is_some_and(|items| !items.is_empty())
        } else {
            false
        };
        if !choices_valid {
            return fail("Already offered or invalid choices");
        }
        let live_empty = matches!(live, OrderedValue::String(text) if text.is_empty());
        if !live_empty && !is_text(Some(live)) {
            return fail("Invalid live revision");
        }
        let new_revision = if live_empty {
            revision.to_string()
        } else {
            live.as_str().unwrap_or(revision).to_string()
        };
        let Some(OrderedValue::Object(row)) = self.rows.get_mut(&id.to_string()) else {
            return fail("Unknown decision");
        };
        row.insert("choices".to_string(), choices.clone());
        row.insert("revision".to_string(), OrderedValue::String(new_revision));
        self.journal.push(OrderedValue::Array(vec![
            OrderedValue::String("offer".to_string()),
            OrderedValue::String(id.to_string()),
            OrderedValue::String(owner.to_string()),
            OrderedValue::String(revision.to_string()),
            choices.clone(),
            live.clone(),
        ]));
        ok_value()
    }

    pub fn resolve(&mut self, id: &str, owner: &str, revision: &str, choice: &str) -> OrderedValue {
        if let Err(reason) = self.guard(id, owner, revision) {
            return fail(&reason);
        }
        let Some(row) = self.rows.get(&id.to_string()).cloned() else {
            return fail("Unknown decision");
        };
        let notification = row
            .get("notification")
            .and_then(OrderedValue::as_bool)
            .unwrap_or(false);
        if notification {
            if !choice.is_empty() {
                return fail("Notification takes no choice");
            }
        } else {
            let choices = row.get("choices").cloned().unwrap_or(OrderedValue::Null);
            if matches!(choices, OrderedValue::Null) || !contains_string(&choices, choice) {
                return fail("Choice not offered");
            }
        }
        let Some(OrderedValue::Object(map)) = self.rows.get_mut(&id.to_string()) else {
            return fail("Unknown decision");
        };
        map.insert(
            "selection".to_string(),
            OrderedValue::String(choice.to_string()),
        );
        self.journal.push(OrderedValue::Array(vec![
            OrderedValue::String("resolve".to_string()),
            OrderedValue::String(id.to_string()),
            OrderedValue::String(owner.to_string()),
            OrderedValue::String(revision.to_string()),
            OrderedValue::String(choice.to_string()),
        ]));
        OrderedValue::object([
            ("ok", OrderedValue::Bool(true)),
            ("notification", OrderedValue::Bool(notification)),
        ])
    }

    pub fn snapshot(&self) -> OrderedValue {
        OrderedValue::object([
            ("schema", OrderedValue::String(SCHEMA.to_string())),
            ("config", OrderedValue::String(self.config.clone())),
            ("source", OrderedValue::String(self.source.clone())),
            ("policy", OrderedValue::String(self.policy.clone())),
            ("journal", OrderedValue::Array(self.journal.clone())),
        ])
    }

    fn replay_event(&mut self, event: &OrderedValue) -> OrderedValue {
        let Some(array) = event.as_array() else {
            return fail("Malformed event");
        };
        if array.is_empty() || array[0].as_str().is_none() {
            return fail("Malformed event");
        }
        let op = array[0].as_str().unwrap_or("");
        if op == "submit" && array.len() == 2 && array[1].as_array().is_some() {
            return self.submit(&array[1]);
        }
        if array.len() >= 5
            && is_text(Some(&array[1]))
            && is_text(Some(&array[2]))
            && is_text(Some(&array[3]))
        {
            if op == "resolve" && array.len() == 5 && array[4].as_str().is_some() {
                return self.resolve(
                    array[1].as_str().unwrap_or(""),
                    array[2].as_str().unwrap_or(""),
                    array[3].as_str().unwrap_or(""),
                    array[4].as_str().unwrap_or(""),
                );
            }
            if op == "offer"
                && array.len() == 6
                && array[4].as_array().is_some()
                && array[5].as_str().is_some()
            {
                return self.offer(
                    array[1].as_str().unwrap_or(""),
                    array[2].as_str().unwrap_or(""),
                    array[3].as_str().unwrap_or(""),
                    &array[4],
                    &array[5],
                );
            }
        }
        fail("Invalid registry command")
    }

    pub fn restore(&mut self, data: &OrderedValue) -> OrderedValue {
        let Some(data_map) = data.as_object() else {
            return fail("Malformed checkpoint");
        };
        let journal_value = data_map.get("journal");
        if !self.valid_identity()
            || data_map.len() != 5
            || !matches!(journal_value, Some(OrderedValue::Array(_)))
        {
            return fail("Malformed checkpoint");
        }
        let header = [
            ("schema", SCHEMA.to_string()),
            ("config", self.config.clone()),
            ("source", self.source.clone()),
            ("policy", self.policy.clone()),
        ];
        for (key, expected) in header {
            match data_map.get(key) {
                Some(OrderedValue::String(actual)) if *actual == expected => {}
                _ => return fail(&format!("Incompatible checkpoint: {key}")),
            }
        }
        let Some(journal) = journal_value.and_then(OrderedValue::as_array) else {
            return fail("Malformed checkpoint");
        };
        let mut staged = Registry::new(&self.config, &self.source, &self.policy);
        for event in journal {
            let result = staged.replay_event(event);
            if !is_ok(&result) {
                return result;
            }
        }
        self.rows = staged.rows;
        self.journal = staged.journal;
        ok_value()
    }
}
