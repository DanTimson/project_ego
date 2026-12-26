//! Strict conversion between Godot Variants and the exact owned value tree.
//!
//! Only exact type matches are accepted: an `int` Variant becomes `Int`, a
//! `float` Variant becomes `Float`, and nothing is rounded or coerced. Integer
//! fields are validated downstream against `Int`, so passing a float where an
//! integer is required fails instead of silently truncating.

use std::collections::BTreeMap;

use ego_core::bridge::{ExactKey, ExactValue};
use godot::prelude::*;

pub(crate) fn from_variant(value: &Variant) -> std::result::Result<ExactValue, String> {
    match value.get_type() {
        VariantType::NIL => Ok(ExactValue::Null),
        VariantType::BOOL => value
            .try_to::<bool>()
            .map(ExactValue::Bool)
            .map_err(|error| format!("invalid boolean: {error}")),
        VariantType::INT => value
            .try_to::<i64>()
            .map(ExactValue::Int)
            .map_err(|error| format!("invalid integer: {error}")),
        VariantType::FLOAT => {
            let float = value
                .try_to::<f64>()
                .map_err(|error| format!("invalid float: {error}"))?;
            if !float.is_finite() {
                return Err("floating-point value must be finite".to_string());
            }
            Ok(ExactValue::Float(float))
        }
        VariantType::STRING => value
            .try_to::<GString>()
            .map(|text| ExactValue::String(text.to_string()))
            .map_err(|error| format!("invalid string: {error}")),
        VariantType::STRING_NAME => value
            .try_to::<StringName>()
            .map(|text| ExactValue::String(text.to_string()))
            .map_err(|error| format!("invalid string name: {error}")),
        VariantType::ARRAY => {
            let array = value
                .try_to::<Array<Variant>>()
                .map_err(|error| format!("invalid array: {error}"))?;
            let mut items = Vec::with_capacity(array.len());
            for index in 0..array.len() {
                let item = array.at(index);
                items.push(from_variant(&item)?);
            }
            Ok(ExactValue::Array(items))
        }
        VariantType::PACKED_INT64_ARRAY => {
            let array = value
                .try_to::<PackedInt64Array>()
                .map_err(|error| format!("invalid packed int array: {error}"))?;
            Ok(ExactValue::Array(
                array
                    .as_slice()
                    .iter()
                    .map(|item| ExactValue::Int(*item))
                    .collect(),
            ))
        }
        VariantType::PACKED_STRING_ARRAY => {
            let array = value
                .try_to::<PackedStringArray>()
                .map_err(|error| format!("invalid packed string array: {error}"))?;
            Ok(ExactValue::Array(
                array
                    .as_slice()
                    .iter()
                    .map(|item| ExactValue::String(item.to_string()))
                    .collect(),
            ))
        }
        VariantType::DICTIONARY => {
            let dictionary = value
                .try_to::<VarDictionary>()
                .map_err(|error| format!("invalid dictionary: {error}"))?;
            let mut map = BTreeMap::new();
            for (key, item) in dictionary.iter_shared() {
                let exact_key = match key.get_type() {
                    VariantType::STRING | VariantType::STRING_NAME => {
                        let text = key
                            .try_to::<GString>()
                            .or_else(|_| {
                                key.try_to::<StringName>()
                                    .map(|name| GString::from(&name.to_string()))
                            })
                            .map_err(|error| format!("invalid dictionary key: {error}"))?;
                        ExactKey::Str(text.to_string())
                    }
                    VariantType::INT => ExactKey::Int(
                        key.try_to::<i64>()
                            .map_err(|error| format!("invalid integer dictionary key: {error}"))?,
                    ),
                    other => {
                        return Err(format!(
                            "dictionary keys must be strings or integers, found {other:?}"
                        ));
                    }
                };
                if map.contains_key(&exact_key) {
                    return Err("duplicate dictionary key".to_string());
                }
                map.insert(exact_key, from_variant(&item)?);
            }
            Ok(ExactValue::Object(map))
        }
        other => Err(format!("unsupported Variant type {other:?}")),
    }
}

pub(crate) fn to_variant(value: &ExactValue) -> Variant {
    match value {
        ExactValue::Null => Variant::nil(),
        ExactValue::Bool(flag) => Variant::from(*flag),
        ExactValue::Int(integer) => Variant::from(*integer),
        ExactValue::Float(float) => Variant::from(*float),
        ExactValue::String(text) => Variant::from(GString::from(text.as_str())),
        ExactValue::Array(items) => {
            let mut array = VarArray::new();
            for item in items {
                array.push(&to_variant(item));
            }
            array.to_variant()
        }
        ExactValue::Object(map) => {
            let mut dictionary = VarDictionary::new();
            for (key, item) in map {
                let key_variant = match key {
                    ExactKey::Str(text) => Variant::from(GString::from(text.as_str())),
                    ExactKey::Int(integer) => Variant::from(*integer),
                };
                let value_variant = to_variant(item);
                dictionary.set(&key_variant, &value_variant);
            }
            dictionary.to_variant()
        }
    }
}
