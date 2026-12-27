//! Order-preserving exact conversion between Godot Variants and campaign
//! ordered values. Godot Dictionaries preserve insertion order and the accepted
//! campaign mechanics depend on it; the tactical ExactValue bridge sorts keys
//! and is intentionally not reused here.

use ego_core::ordered::{OrderedMap, OrderedValue};
use godot::prelude::*;

pub(crate) fn from_variant(value: &Variant) -> Result<OrderedValue, String> {
    match value.get_type() {
        VariantType::NIL => Ok(OrderedValue::Null),
        VariantType::BOOL => value
            .try_to::<bool>()
            .map(OrderedValue::Bool)
            .map_err(|error| format!("invalid boolean: {error}")),
        VariantType::INT => value
            .try_to::<i64>()
            .map(OrderedValue::Int)
            .map_err(|error| format!("invalid integer: {error}")),
        VariantType::FLOAT => {
            let number = value
                .try_to::<f64>()
                .map_err(|error| format!("invalid float: {error}"))?;
            if !number.is_finite() {
                return Err("floating-point value must be finite".to_string());
            }
            Ok(OrderedValue::Float(number))
        }
        VariantType::STRING => value
            .try_to::<GString>()
            .map(|text| OrderedValue::String(text.to_string()))
            .map_err(|error| format!("invalid string: {error}")),
        VariantType::STRING_NAME => value
            .try_to::<StringName>()
            .map(|text| OrderedValue::String(text.to_string()))
            .map_err(|error| format!("invalid string name: {error}")),
        VariantType::ARRAY => {
            let array = value
                .try_to::<VarArray>()
                .map_err(|error| format!("invalid array: {error}"))?;
            let mut items = Vec::with_capacity(array.len());
            for index in 0..array.len() {
                let item = array.at(index);
                items.push(from_variant(&item)?);
            }
            Ok(OrderedValue::Array(items))
        }
        VariantType::PACKED_INT64_ARRAY => {
            let array = value
                .try_to::<PackedInt64Array>()
                .map_err(|error| format!("invalid packed int array: {error}"))?;
            Ok(OrderedValue::Array(
                array
                    .as_slice()
                    .iter()
                    .map(|item| OrderedValue::Int(*item))
                    .collect(),
            ))
        }
        VariantType::PACKED_STRING_ARRAY => {
            let array = value
                .try_to::<PackedStringArray>()
                .map_err(|error| format!("invalid packed string array: {error}"))?;
            Ok(OrderedValue::Array(
                array
                    .as_slice()
                    .iter()
                    .map(|item| OrderedValue::String(item.to_string()))
                    .collect(),
            ))
        }
        VariantType::DICTIONARY => {
            let dictionary = value
                .try_to::<VarDictionary>()
                .map_err(|error| format!("invalid dictionary: {error}"))?;
            let mut map: OrderedMap<String, OrderedValue> = OrderedMap::new();
            for (key, item) in dictionary.iter_shared() {
                let name = match key.get_type() {
                    VariantType::STRING => key
                        .try_to::<GString>()
                        .map(|text| text.to_string())
                        .map_err(|error| format!("invalid dictionary key: {error}"))?,
                    VariantType::STRING_NAME => key
                        .try_to::<StringName>()
                        .map(|text| text.to_string())
                        .map_err(|error| format!("invalid dictionary key: {error}"))?,
                    other => {
                        return Err(format!("dictionary keys must be strings, found {other:?}"));
                    }
                };
                map.insert(name, from_variant(&item)?);
            }
            Ok(OrderedValue::Object(map))
        }
        other => Err(format!("unsupported Variant type {other:?}")),
    }
}

pub(crate) fn to_variant(value: &OrderedValue) -> Variant {
    match value {
        OrderedValue::Null => Variant::nil(),
        OrderedValue::Bool(flag) => Variant::from(*flag),
        OrderedValue::Int(number) => Variant::from(*number),
        OrderedValue::Float(number) => Variant::from(*number),
        OrderedValue::String(text) => Variant::from(GString::from(text.as_str())),
        OrderedValue::Array(items) => {
            let mut array = VarArray::new();
            for item in items {
                array.push(&to_variant(item));
            }
            array.to_variant()
        }
        OrderedValue::Object(map) => {
            let mut dictionary = VarDictionary::new();
            for (key, item) in map.iter() {
                let key_variant = Variant::from(GString::from(key.as_str()));
                let value_variant = to_variant(item);
                dictionary.set(&key_variant, &value_variant);
            }
            dictionary.to_variant()
        }
    }
}
