use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::modifier::{Modifier, gd_bool, gd_int, gd_string};

pub const PERMANENT: i64 = -1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stacking {
    Cumulative = 0,
    Maximum = 1,
    Refresh = 2,
    Unique = 3,
}

impl Stacking {
    pub fn code(self) -> i64 {
        self as i64
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Cumulative => "CUMULATIVE",
            Self::Maximum => "MAXIMUM",
            Self::Refresh => "REFRESH",
            Self::Unique => "UNIQUE",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "CUMULATIVE" => Some(Self::Cumulative),
            "MAXIMUM" => Some(Self::Maximum),
            "REFRESH" => Some(Self::Refresh),
            "UNIQUE" => Some(Self::Unique),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability {
    Movement = 0,
    Melee = 1,
    Ranged = 2,
    Casting = 3,
    ActivatedAction = 4,
}

impl Capability {
    pub const ALL: [Self; 5] = [
        Self::Movement,
        Self::Melee,
        Self::Ranged,
        Self::Casting,
        Self::ActivatedAction,
    ];

    pub fn code(self) -> i64 {
        self as i64
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Movement => "movement",
            Self::Melee => "melee",
            Self::Ranged => "ranged",
            Self::Casting => "casting",
            Self::ActivatedAction => "activated_action",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "movement" => Some(Self::Movement),
            "melee" => Some(Self::Melee),
            "ranged" => Some(Self::Ranged),
            "casting" => Some(Self::Casting),
            "activated_action" => Some(Self::ActivatedAction),
            _ => None,
        }
    }

    pub fn from_code(value: i64) -> Option<Self> {
        match value {
            0 => Some(Self::Movement),
            1 => Some(Self::Melee),
            2 => Some(Self::Ranged),
            3 => Some(Self::Casting),
            4 => Some(Self::ActivatedAction),
            _ => None,
        }
    }
}

pub fn capability_name(value: i64) -> String {
    Capability::from_code(value).map_or_else(|| "unknown".to_string(), |cap| cap.name().to_string())
}

pub fn is_capability(value: i64) -> bool {
    Capability::from_code(value).is_some()
}

/// Strict address-free restriction parser. Unknown names fail closed.
pub fn parse_restrictions(value: &Value) -> Result<Vec<Capability>, String> {
    let Value::Array(items) = value else {
        return Err("status restrictions must be an array".into());
    };
    let mut parsed = Vec::new();
    for raw in items {
        let Value::String(text) = raw else {
            return Err("status restriction values must be capability names".into());
        };
        let normalized = text.trim().to_lowercase();
        let capability = Capability::from_name(&normalized)
            .ok_or_else(|| format!("unknown status capability '{normalized}'"))?;
        if !parsed.contains(&capability) {
            parsed.push(capability);
        }
    }
    Ok(parsed)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub id: String,
    pub name: String,
    pub source: String,
    pub duration: i64,
    pub power: i64,
    pub modifiers: Vec<Modifier>,
    pub tick: BTreeMap<String, i64>,
    pub decay_per: Vec<Value>,
    pub stacking: Stacking,
    pub restrictions: Vec<Capability>,
    pub hostile: bool,
    pub remove_on_damage: bool,
    pub tags: Vec<String>,
    /// Battle-local identity, never inferred from an authored ID or serialized.
    pub(crate) opening_instance: Option<usize>,
}

impl Default for Status {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            source: String::new(),
            duration: PERMANENT,
            power: 0,
            modifiers: Vec::new(),
            tick: BTreeMap::new(),
            decay_per: Vec::new(),
            stacking: Stacking::Refresh,
            restrictions: Vec::new(),
            hostile: false,
            remove_on_damage: false,
            tags: Vec::new(),
            opening_instance: None,
        }
    }
}

impl Status {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_dict(specification: &Value) -> Result<Self, String> {
        let Value::Object(map) = specification else {
            return Err("status must be an object".into());
        };
        if map.contains_key("prevents_action") {
            return Err("status uses removed field 'prevents_action'".into());
        }
        let id = map
            .get("id")
            .map(gd_string)
            .ok_or_else(|| "status requires an id".to_string())?;
        let name = map.get("name").map_or_else(String::new, gd_string);
        let source = map.get("source").map_or_else(String::new, gd_string);
        let duration = map
            .get("duration")
            .map_or(PERMANENT, |v| gd_int(v, PERMANENT));
        let power = map.get("power").map_or(0, |v| gd_int(v, 0));
        let tick = match map.get("tick") {
            None | Some(Value::Null) => BTreeMap::new(),
            Some(Value::Object(entries)) => entries
                .iter()
                .map(|(key, value)| (key.clone(), gd_int(value, 0)))
                .collect(),
            Some(_) => return Err("status tick must be an object".into()),
        };
        let decay_per = match map.get("decay_per") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(items)) => items.clone(),
            Some(_) => return Err("status decay_per must be an array".into()),
        };
        let stacking_name = map
            .get("stacking")
            .map_or_else(|| "REFRESH".to_string(), gd_string);
        let stacking = Stacking::from_name(&stacking_name)
            .ok_or_else(|| format!("unknown status stacking '{stacking_name}'"))?;
        let restrictions = match map.get("restrictions") {
            None => Vec::new(),
            Some(value) => parse_restrictions(value)?,
        };
        let hostile = map.get("hostile").is_some_and(|v| gd_bool(v, false));
        let remove_on_damage = map
            .get("remove_on_damage")
            .is_some_and(|v| gd_bool(v, false));
        let tags = match map.get("tags") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(items)) => items.iter().map(gd_string).collect(),
            Some(_) => return Err("status tags must be an array".into()),
        };
        let mut modifiers = Vec::new();
        match map.get("modifiers") {
            None | Some(Value::Null) => {}
            Some(Value::Array(items)) => {
                for item in items {
                    modifiers.push(Modifier::from_dict(item, 0, &name)?);
                }
            }
            Some(_) => return Err("status modifiers must be an array".into()),
        }
        Ok(Self {
            id,
            name,
            source,
            duration,
            power,
            modifiers,
            tick,
            decay_per,
            stacking,
            restrictions,
            hostile,
            remove_on_damage,
            tags,
            opening_instance: None,
        })
    }

    pub fn is_capability(value: i64) -> bool {
        is_capability(value)
    }

    pub fn capability_name(value: i64) -> String {
        capability_name(value)
    }

    pub fn describe(&self) -> String {
        let label = if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        };
        if self.duration == PERMANENT {
            label.clone()
        } else {
            format!("{label} ({})", self.duration)
        }
    }

    pub fn copy(&self) -> Self {
        self.clone()
    }

    pub fn serialized_restrictions(&self) -> Vec<String> {
        let mut ordered = self.restrictions.clone();
        ordered.sort_by_key(|capability| capability.code());
        ordered
            .into_iter()
            .map(|capability| capability.name().to_string())
            .collect()
    }

    pub fn to_dict(&self) -> Value {
        let mut out = Map::new();
        out.insert("id".into(), Value::String(self.id.clone()));
        out.insert("name".into(), Value::String(self.name.clone()));
        out.insert("source".into(), Value::String(self.source.clone()));
        out.insert("duration".into(), Value::from(self.duration));
        out.insert("power".into(), Value::from(self.power));
        out.insert(
            "tick".into(),
            Value::Object(
                self.tick
                    .iter()
                    .map(|(key, value)| (key.clone(), Value::from(*value)))
                    .collect(),
            ),
        );
        out.insert("decay_per".into(), Value::Array(self.decay_per.clone()));
        out.insert(
            "stacking".into(),
            Value::String(self.stacking.name().to_string()),
        );
        out.insert(
            "restrictions".into(),
            Value::Array(
                self.serialized_restrictions()
                    .into_iter()
                    .map(Value::String)
                    .collect(),
            ),
        );
        out.insert("hostile".into(), Value::Bool(self.hostile));
        out.insert(
            "tags".into(),
            Value::Array(
                self.tags
                    .iter()
                    .map(|tag| Value::String(tag.clone()))
                    .collect(),
            ),
        );
        out.insert(
            "modifiers".into(),
            Value::Array(self.modifiers.iter().map(Modifier::to_dict).collect()),
        );
        if self.remove_on_damage {
            out.insert("remove_on_damage".into(), Value::Bool(true));
        }
        Value::Object(out)
    }
}
