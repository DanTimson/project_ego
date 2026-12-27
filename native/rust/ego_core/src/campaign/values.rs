//! Helpers for ordered campaign value trees and tactical bridge conversion.

use crate::bridge::{ExactKey, ExactValue};
use crate::campaign::roster::values_only;
use crate::ordered::{OrderedMap, OrderedValue};

pub fn get<'a>(value: &'a OrderedValue, key: &str) -> Option<&'a OrderedValue> {
    value.get(key)
}

pub fn get_str<'a>(value: &'a OrderedValue, key: &str) -> Option<&'a str> {
    value.get(key).and_then(OrderedValue::as_str)
}

pub fn get_i64(value: &OrderedValue, key: &str) -> Option<i64> {
    value.get(key).and_then(OrderedValue::as_i64)
}

pub fn get_bool(value: &OrderedValue, key: &str) -> Option<bool> {
    value.get(key).and_then(OrderedValue::as_bool)
}

pub fn get_obj<'a>(
    value: &'a OrderedValue,
    key: &str,
) -> Option<&'a OrderedMap<String, OrderedValue>> {
    value.get(key).and_then(OrderedValue::as_object)
}

pub fn get_obj_mut<'a>(
    value: &'a mut OrderedValue,
    key: &str,
) -> Option<&'a mut OrderedMap<String, OrderedValue>> {
    value.get_mut(key).and_then(OrderedValue::as_object_mut)
}

pub fn get_arr<'a>(value: &'a OrderedValue, key: &str) -> Option<&'a [OrderedValue]> {
    value.get(key).and_then(OrderedValue::as_array)
}

pub fn get_arr_mut<'a>(
    value: &'a mut OrderedValue,
    key: &str,
) -> Option<&'a mut Vec<OrderedValue>> {
    value.get_mut(key).and_then(OrderedValue::as_array_mut)
}

pub fn set(value: &mut OrderedValue, key: &str, item: OrderedValue) {
    if let Some(map) = value.as_object_mut() {
        map.insert(key.to_string(), item);
    }
}

pub fn remove(value: &mut OrderedValue, key: &str) -> Option<OrderedValue> {
    value
        .as_object_mut()
        .and_then(|map| map.remove(&key.to_string()))
}

pub fn has(value: &OrderedValue, key: &str) -> bool {
    value.has_key(key)
}

pub fn is_object(value: &OrderedValue) -> bool {
    value.as_object().is_some()
}

pub fn is_array(value: &OrderedValue) -> bool {
    value.as_array().is_some()
}

pub fn is_string(value: &OrderedValue) -> bool {
    value.as_str().is_some()
}

pub fn whole_value(value: &OrderedValue) -> i64 {
    match value {
        OrderedValue::Int(number) => *number,
        OrderedValue::Float(number) => *number as i64,
        _ => 0,
    }
}

pub fn maybe_whole_i64(value: Option<&OrderedValue>) -> Option<i64> {
    let value = value?;
    match value {
        OrderedValue::Int(number) => Some(*number),
        OrderedValue::Float(number) if number.is_finite() && *number == number.floor() => {
            Some(*number as i64)
        }
        _ => None,
    }
}

pub fn content_field_i64(content: &OrderedValue, key: &str) -> i64 {
    content
        .get(key)
        .and_then(|value| match value {
            OrderedValue::Int(number) => Some(*number),
            OrderedValue::Float(number) if number.is_finite() && *number == number.floor() => {
                Some(*number as i64)
            }
            _ => None,
        })
        .unwrap_or(0)
}

pub fn content_field_str<'a>(content: &'a OrderedValue, key: &str) -> &'a str {
    content
        .get(key)
        .and_then(OrderedValue::as_str)
        .unwrap_or("")
}

pub fn object_value(pairs: Vec<(&str, OrderedValue)>) -> OrderedValue {
    OrderedValue::object_from(
        pairs
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

pub fn clone_object(map: &OrderedMap<String, OrderedValue>) -> OrderedMap<String, OrderedValue> {
    map.clone()
}

pub fn values_only_value(value: &OrderedValue) -> bool {
    values_only(value)
}

/// Convert an ordered campaign value to the tactical exact value tree.
pub fn to_exact(value: &OrderedValue) -> ExactValue {
    match value {
        OrderedValue::Null => ExactValue::Null,
        OrderedValue::Bool(flag) => ExactValue::Bool(*flag),
        OrderedValue::Int(number) => ExactValue::Int(*number),
        OrderedValue::Float(number) => ExactValue::Float(*number),
        OrderedValue::String(text) => ExactValue::String(text.clone()),
        OrderedValue::Array(items) => ExactValue::Array(items.iter().map(to_exact).collect()),
        OrderedValue::Object(map) => {
            let mut out = std::collections::BTreeMap::new();
            for (key, item) in map.iter() {
                out.insert(ExactKey::Str(key.clone()), to_exact(item));
            }
            ExactValue::Object(out)
        }
    }
}

/// Convert a tactical exact value tree back to an ordered campaign value.
pub fn from_exact(value: &ExactValue) -> OrderedValue {
    match value {
        ExactValue::Null => OrderedValue::Null,
        ExactValue::Bool(flag) => OrderedValue::Bool(*flag),
        ExactValue::Int(number) => OrderedValue::Int(*number),
        ExactValue::Float(number) => OrderedValue::Float(*number),
        ExactValue::String(text) => OrderedValue::String(text.clone()),
        ExactValue::Array(items) => OrderedValue::Array(items.iter().map(from_exact).collect()),
        ExactValue::Object(map) => {
            let mut out = OrderedMap::new();
            for (key, item) in map {
                let name = match key {
                    ExactKey::Str(text) => text.clone(),
                    ExactKey::Int(number) => number.to_string(),
                };
                out.insert(name, from_exact(item));
            }
            OrderedValue::Object(out)
        }
    }
}

pub fn base_life(definition: &OrderedValue) -> i64 {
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

pub fn int_v(value: &OrderedValue) -> i64 {
    match value {
        OrderedValue::Int(number) => *number,
        OrderedValue::Float(number) if number.is_finite() && *number == number.floor() => {
            *number as i64
        }
        _ => 0,
    }
}

pub fn membership_names(names: impl IntoIterator<Item = String>) -> OrderedValue {
    let map = names
        .into_iter()
        .map(|name| (name, OrderedValue::Bool(true)))
        .collect();
    OrderedValue::Object(map)
}
