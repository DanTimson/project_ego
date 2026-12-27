//! Shared checkpoint normalization, bounds and envelope predicates.

use crate::canonical::canonical_json;
use crate::ordered::{OrderedMap, OrderedValue};

pub const MAX_EVENTS: usize = 2000;
pub const MAX_BATTLE_COMMANDS: usize = 2048;
pub const MAX_TACTICAL_COMMANDS: usize = 32000;
pub const MAX_COMPACT_LENGTH: usize = 8_000_000;

/// Normalize finite integral floats below `1e12` to integers recursively,
/// preserving object insertion order (matching `contested_validation.normalize`).
pub fn normalize(value: &OrderedValue) -> OrderedValue {
    match value {
        OrderedValue::Float(number)
            if number.is_finite() && *number == number.floor() && number.abs() < 1e12 =>
        {
            OrderedValue::Int(*number as i64)
        }
        OrderedValue::Array(items) => OrderedValue::Array(items.iter().map(normalize).collect()),
        OrderedValue::Object(map) => {
            let mut out = OrderedMap::new();
            for (key, item) in map.iter() {
                out.insert(key.clone(), normalize(item));
            }
            OrderedValue::Object(out)
        }
        other => other.clone(),
    }
}

/// v4 replay journal/transcript/size bounds. The caller must already have
/// verified that the envelope is an object with a `journal` array.
pub fn replay_bounds_error(data: &OrderedValue) -> Option<&'static str> {
    let journal = data.get("journal").and_then(OrderedValue::as_array)?;
    if journal.len() > MAX_EVENTS {
        return Some("Checkpoint command journal bound exceeded.");
    }
    let mut tactical_count = 0usize;
    for event in journal {
        let is_finish = event
            .get("op")
            .and_then(OrderedValue::as_str)
            .is_some_and(|op| op == "finish");
        if !is_finish {
            continue;
        }
        let Some(commands) = event.get("commands").and_then(OrderedValue::as_array) else {
            return Some("Invalid or oversized tactical transcript.");
        };
        if commands.len() > MAX_BATTLE_COMMANDS {
            return Some("Invalid or oversized tactical transcript.");
        }
        tactical_count += commands.len();
        if tactical_count > MAX_TACTICAL_COMMANDS {
            return Some("Checkpoint transcript bound exceeded.");
        }
    }
    if canonical_json(data).chars().count() > MAX_COMPACT_LENGTH {
        return Some("Checkpoint size bound exceeded.");
    }
    None
}

/// Tactical command shape accepted in a v4 `finish` transcript.
pub fn tactical_shape(command: &OrderedValue) -> bool {
    let Some(map) = command.as_object() else {
        return false;
    };
    if map
        .get(&"op".to_string())
        .and_then(OrderedValue::as_str)
        .is_none()
    {
        return false;
    }
    for (key, value) in map.iter() {
        if key == "to" {
            let Some(coordinates) = value.as_array() else {
                return false;
            };
            if coordinates.len() != 2 || coordinates.iter().any(|item| item.as_i64().is_none()) {
                return false;
            }
        } else if !matches!(key.as_str(), "op" | "unit" | "target" | "action")
            || value.as_str().is_none()
        {
            return false;
        }
    }
    true
}

/// Envelope predicates shared by v1-v4 checkpoint readers.
pub fn envelope_key_count(data: &OrderedValue) -> Option<usize> {
    data.as_object().map(OrderedMap::len)
}

pub fn version_matches(data: &OrderedValue, version: i64) -> bool {
    data.get("version")
        .is_some_and(|value| is_whole_between(value, version, version))
}

pub fn content_matches(data: &OrderedValue, content_id: &str) -> bool {
    data.get("content").and_then(OrderedValue::as_str) == Some(content_id)
}

pub fn fingerprint_matches(data: &OrderedValue, fingerprint: &str) -> bool {
    data.get("fingerprint").and_then(OrderedValue::as_str) == Some(fingerprint)
}

pub fn mode_matches(data: &OrderedValue, mode: &str) -> bool {
    data.get("mode").and_then(OrderedValue::as_str) == Some(mode)
}

/// GDScript `_whole` predicate: an integer or finite integral float in bounds.
pub fn is_whole_between(value: &OrderedValue, low: i64, high: i64) -> bool {
    match value {
        OrderedValue::Int(number) => *number >= low && *number <= high,
        OrderedValue::Float(number) => {
            number.is_finite()
                && *number >= low as f64
                && *number <= high as f64
                && *number == number.floor()
        }
        _ => false,
    }
}

/// GDScript strict `_integer` predicate: an integer value in bounds.
pub fn is_integer_between(value: &OrderedValue, low: i64, high: i64) -> bool {
    value
        .as_i64()
        .is_some_and(|number| number >= low && number <= high)
}
