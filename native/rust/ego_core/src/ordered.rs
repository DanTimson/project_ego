//! Deterministic ordered values for campaign and progression state.
//!
//! Godot Dictionaries preserve insertion order and several accepted mechanics
//! depend on that order (authored content traversal, state snapshots, policy
//! tie-breaks and RNG streams). `OrderedMap` provides the same update-in-place
//! insertion semantics without relying on a hash map. `OrderedValue` is the
//! detached value tree used across the campaign/progression boundary; object
//! keys are always strings, matching `CampaignRoster.values_only`.

use std::borrow::Borrow;
use std::fmt;

/// Insertion-ordered map. Assigning an existing key replaces its value in
/// place without changing its position, and removes preserve the order of the
/// remaining entries (matching Godot Dictionary iteration for detached
/// values).
#[derive(Clone, Debug)]
pub struct OrderedMap<K, V> {
    entries: Vec<(K, V)>,
}

impl<K, V> Default for OrderedMap<K, V> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<K: Eq, V: Eq> Eq for OrderedMap<K, V> {}

impl<K: PartialEq, V> PartialEq for OrderedMap<K, V>
where
    V: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        if self.entries.len() != other.entries.len() {
            return false;
        }
        self.entries.iter().all(|(key, value)| {
            other
                .entries
                .iter()
                .find(|(other_key, _)| other_key == key)
                .is_some_and(|(_, other_value)| other_value == value)
        })
    }
}

impl<K, V> OrderedMap<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, (K, V)> {
        self.entries.iter()
    }

    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, (K, V)> {
        self.entries.iter_mut()
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.entries.iter().map(|(key, _)| key)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.entries.iter().map(|(_, value)| value)
    }

    pub fn into_entries(self) -> Vec<(K, V)> {
        self.entries
    }
}

impl<K: PartialEq, V> OrderedMap<K, V> {
    pub fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: PartialEq + ?Sized,
    {
        self.entries
            .iter()
            .find(|(candidate, _)| candidate.borrow() == key)
            .map(|(_, value)| value)
    }

    pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
        Q: PartialEq + ?Sized,
    {
        self.entries
            .iter_mut()
            .find(|(candidate, _)| candidate.borrow() == key)
            .map(|(_, value)| value)
    }

    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: PartialEq + ?Sized,
    {
        self.entries
            .iter()
            .any(|(candidate, _)| candidate.borrow() == key)
    }

    /// Insert a key or replace the existing value at its current position.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if let Some((_, existing)) = self
            .entries
            .iter_mut()
            .find(|(candidate, _)| candidate == &key)
        {
            return Some(std::mem::replace(existing, value));
        }
        self.entries.push((key, value));
        None
    }

    pub fn remove<Q>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: PartialEq + ?Sized,
    {
        let index = self
            .entries
            .iter()
            .position(|(candidate, _)| candidate.borrow() == key)?;
        Some(self.entries.remove(index).1)
    }
}

impl<K: PartialEq, V> FromIterator<(K, V)> for OrderedMap<K, V> {
    fn from_iter<T: IntoIterator<Item = (K, V)>>(iter: T) -> Self {
        let mut map = Self::new();
        for (key, value) in iter {
            map.insert(key, value);
        }
        map
    }
}

/// Detached value tree with ordered objects and type-strict equality.
#[derive(Clone, Debug)]
pub enum OrderedValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Array(Vec<OrderedValue>),
    Object(OrderedMap<String, OrderedValue>),
}

/// Dictionaries compare by keys/values regardless of insertion order, while
/// arrays compare positionally and scalars compare by exact runtime type,
/// matching Godot container equality.
impl PartialEq for OrderedValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(left), Self::Bool(right)) => left == right,
            (Self::Int(left), Self::Int(right)) => left == right,
            (Self::Float(left), Self::Float(right)) => left == right,
            (Self::String(left), Self::String(right)) => left == right,
            (Self::Array(left), Self::Array(right)) => left == right,
            (Self::Object(left), Self::Object(right)) => left == right,
            _ => false,
        }
    }
}

impl OrderedValue {
    pub fn object<const N: usize>(pairs: [(&str, OrderedValue); N]) -> Self {
        let map = pairs
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect();
        Self::Object(map)
    }

    pub fn object_from(entries: Vec<(String, OrderedValue)>) -> Self {
        Self::Object(entries.into_iter().collect())
    }

    pub fn array(items: Vec<OrderedValue>) -> Self {
        Self::Array(items)
    }

    pub fn string(text: impl Into<String>) -> Self {
        Self::String(text.into())
    }

    pub fn as_object(&self) -> Option<&OrderedMap<String, OrderedValue>> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }

    pub fn as_object_mut(&mut self) -> Option<&mut OrderedMap<String, OrderedValue>> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[OrderedValue]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_array_mut(&mut self) -> Option<&mut Vec<OrderedValue>> {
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

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Float(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    pub fn get(&self, key: &str) -> Option<&OrderedValue> {
        self.as_object()?.get(&key.to_string())
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut OrderedValue> {
        self.as_object_mut()?.get_mut(&key.to_string())
    }

    pub fn has_key(&self, key: &str) -> bool {
        self.get(key).is_some()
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

impl From<&str> for OrderedValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_string())
    }
}

impl From<String> for OrderedValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<bool> for OrderedValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for OrderedValue {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl fmt::Display for OrderedValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.type_name())
    }
}

/// True when `value` is an object with exactly the given key set.
pub fn has_exact_keys(value: &OrderedValue, keys: &[&str]) -> bool {
    let Some(map) = value.as_object() else {
        return false;
    };
    map.len() == keys.len() && keys.iter().all(|key| map.contains_key(&key.to_string()))
}

/// True when `value` is an object containing every given key (extra keys allowed).
pub fn has_all_keys(value: &OrderedValue, keys: &[&str]) -> bool {
    let Some(map) = value.as_object() else {
        return false;
    };
    keys.iter().all(|key| map.contains_key(&key.to_string()))
}
