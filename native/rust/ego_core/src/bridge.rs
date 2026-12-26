//! Exact typed value transport between GDExtension and the owned core.
//!
//! `ExactValue` is a bridge-neutral owned tree that keeps signed 64-bit
//! integers distinct from floating-point numbers. GDScript passes integers as
//! `int` (signed 64-bit Variant); `ego_gdext` refuses any Variant whose runtime
//! type does not match instead of coercing floats. `ego_core` remains free of
//! Godot dependencies; the JSON CLI converts `serde_json::Value` into the same
//! tree, preserving the integer/float distinction.

use std::collections::BTreeMap;

use serde_json::{Map, Number, Value};

/// Object key: either a string key or an exact signed integer key (for maps
/// such as action `source_map` that GDScript holds with integer keys).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExactKey {
    Str(String),
    Int(i64),
}

impl ExactKey {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(text) => Some(text),
            Self::Int(_) => None,
        }
    }
}

/// An exact, owned value with integers kept separate from floats.
#[derive(Clone, Debug, PartialEq)]
pub enum ExactValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Array(Vec<ExactValue>),
    Object(BTreeMap<ExactKey, ExactValue>),
}

impl ExactValue {
    /// Convert a JSON value without losing the integer/float distinction.
    pub fn from_json(value: &Value) -> Result<Self, String> {
        match value {
            Value::Null => Ok(Self::Null),
            Value::Bool(flag) => Ok(Self::Bool(*flag)),
            Value::Number(number) => {
                if let Some(integer) = number.as_i64() {
                    return Ok(Self::Int(integer));
                }
                if let Some(unsigned) = number.as_u64() {
                    return i64::try_from(unsigned).map(Self::Int).map_err(|_| {
                        format!("integer {unsigned} is outside the signed 64-bit range")
                    });
                }
                let float = number
                    .as_f64()
                    .ok_or_else(|| "malformed JSON number".to_string())?;
                if !float.is_finite() {
                    return Err("floating-point value must be finite".to_string());
                }
                Ok(Self::Float(float))
            }
            Value::String(text) => Ok(Self::String(text.clone())),
            Value::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(Self::from_json(item)?);
                }
                Ok(Self::Array(out))
            }
            Value::Object(map) => {
                let mut out = BTreeMap::new();
                for (key, item) in map {
                    out.insert(ExactKey::Str(key.clone()), Self::from_json(item)?);
                }
                Ok(Self::Object(out))
            }
        }
    }

    /// Convert back to a JSON value exactly (integers stay integers).
    pub fn to_json(&self) -> Result<Value, String> {
        match self {
            Self::Null => Ok(Value::Null),
            Self::Bool(flag) => Ok(Value::Bool(*flag)),
            Self::Int(integer) => Ok(Value::Number(Number::from(*integer))),
            Self::Float(float) => {
                if !float.is_finite() {
                    return Err("floating-point value must be finite".to_string());
                }
                Number::from_f64(*float)
                    .map(Value::Number)
                    .ok_or_else(|| "floating-point value is not representable".to_string())
            }
            Self::String(text) => Ok(Value::String(text.clone())),
            Self::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(item.to_json()?);
                }
                Ok(Value::Array(out))
            }
            Self::Object(map) => {
                let mut out = Map::new();
                for (key, item) in map {
                    let name = match key {
                        ExactKey::Str(text) => text.clone(),
                        ExactKey::Int(integer) => integer.to_string(),
                    };
                    if out.contains_key(&name) {
                        return Err(format!("duplicate object key '{name}'"));
                    }
                    out.insert(name, item.to_json()?);
                }
                Ok(Value::Object(out))
            }
        }
    }

    pub fn from_i64(value: i64) -> Self {
        Self::Int(value)
    }

    pub fn as_object(&self) -> Option<&BTreeMap<ExactKey, ExactValue>> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[ExactValue]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::Float(_) => "float",
            Self::String(_) => "string",
            Self::Array(_) => "array",
            Self::Object(_) => "object",
        }
    }
}

/// Field accessor for string-keyed objects.
pub fn field<'a>(map: &'a BTreeMap<ExactKey, ExactValue>, key: &str) -> Option<&'a ExactValue> {
    map.get(&ExactKey::Str(key.to_string()))
}

/// Build a string-keyed object from pairs.
pub fn object<const N: usize>(pairs: [(&str, ExactValue); N]) -> ExactValue {
    let mut map = BTreeMap::new();
    for (key, value) in pairs {
        map.insert(ExactKey::Str(key.to_string()), value);
    }
    ExactValue::Object(map)
}
