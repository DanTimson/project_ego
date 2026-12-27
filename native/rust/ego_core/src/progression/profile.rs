//! Documented progression profile (CX-043 P0/P1).
//!
//! Profile defaults, configuration validation and identity live here.
//! Identity hashing remains delegated to the injected `Sha256Provider`.

use crate::canonical::{Sha256Provider, canonical_json, checked_sha256};
use crate::ordered::{OrderedMap, OrderedValue};

pub const VERSION: &str = "genesis-doc-1.05.1/floor-final-v1";

const WEIGHT_KEYS: [&str; 8] = [
    "melee_kills",
    "ranged_kills",
    "melee_damage",
    "ranged_damage",
    "damage_received",
    "casting_stamina",
    "healing",
    "stamina_spent",
];

const CONFIG_KEYS: [&str; 12] = [
    "version",
    "resolution",
    "unit_choice",
    "medal_preset",
    "weighting",
    "exhaustion",
    "per_battle",
    "lifetime",
    "direct_percent",
    "duration_percent",
    "weights",
    "base",
];

/// Genesis documented profile defaults for a medal/resolution policy.
pub fn defaults(policy: &str) -> OrderedValue {
    let weights = OrderedValue::object([
        ("melee_kills", OrderedValue::Int(20)),
        ("ranged_kills", OrderedValue::Int(10)),
        ("melee_damage", OrderedValue::Int(2)),
        ("ranged_damage", OrderedValue::Int(1)),
        ("damage_received", OrderedValue::Int(1)),
        ("casting_stamina", OrderedValue::Int(3)),
        ("healing", OrderedValue::Int(2)),
        ("stamina_spent", OrderedValue::Int(1)),
    ]);
    OrderedValue::object([
        ("version", OrderedValue::String(VERSION.to_string())),
        ("resolution", OrderedValue::String(policy.to_string())),
        ("unit_choice", OrderedValue::String("manual".to_string())),
        ("medal_preset", OrderedValue::String(policy.to_string())),
        ("weighting", OrderedValue::String("cumulative".to_string())),
        ("exhaustion", OrderedValue::String("defer".to_string())),
        (
            "per_battle",
            if policy == "strict" {
                OrderedValue::Int(1)
            } else {
                OrderedValue::Null
            },
        ),
        ("lifetime", OrderedValue::Int(3)),
        ("direct_percent", OrderedValue::Int(30)),
        ("duration_percent", OrderedValue::Int(40)),
        ("weights", weights),
        ("base", OrderedValue::Int(1)),
    ])
}

fn config_string<'a>(map: &'a OrderedMap<String, OrderedValue>, key: &str) -> Option<&'a str> {
    map.get(key).and_then(OrderedValue::as_str)
}

fn equals_int(value: Option<&OrderedValue>, expected: i64) -> bool {
    match value {
        Some(OrderedValue::Int(number)) => *number == expected,
        Some(OrderedValue::Float(number)) => *number == expected as f64,
        _ => false,
    }
}

/// Mirrors `DocumentedProfile.valid(config)` including check ordering.
pub fn valid(config: &OrderedValue) -> bool {
    let Some(map) = config.as_object() else {
        return false;
    };
    if !matches!(
        config_string(map, "resolution"),
        Some("enhanced" | "strict")
    ) || !matches!(
        config_string(map, "weighting"),
        Some("cumulative" | "latest")
    ) || !matches!(config_string(map, "exhaustion"), Some("advance" | "defer"))
        || !matches!(
            config_string(map, "medal_preset"),
            Some("enhanced" | "strict")
        )
    {
        return false;
    }
    if config_string(map, "medal_preset") == Some("strict")
        && (!equals_int(map.get("per_battle"), 1) || !equals_int(map.get("lifetime"), 3))
    {
        return false;
    }
    if map.len() != CONFIG_KEYS.len()
        || !CONFIG_KEYS
            .iter()
            .all(|key| map.contains_key(&key.to_string()))
    {
        return false;
    }
    if config_string(map, "version") != Some(VERSION)
        || !matches!(config_string(map, "unit_choice"), Some("manual" | "auto"))
    {
        return false;
    }
    for key in ["lifetime", "per_battle"] {
        match map.get(key) {
            Some(OrderedValue::Null) => {}
            Some(OrderedValue::Int(limit)) if *limit >= 0 => {}
            _ => return false,
        }
    }
    let Some(weights) = map.get("weights").and_then(OrderedValue::as_object) else {
        return false;
    };
    if weights.len() != WEIGHT_KEYS.len()
        || !WEIGHT_KEYS
            .iter()
            .all(|key| weights.contains_key(&key.to_string()))
    {
        return false;
    }
    let bounded = |value: Option<&OrderedValue>| matches!(value, Some(OrderedValue::Int(number)) if (0..=100).contains(number));
    weights.values().all(|value| bounded(Some(value)))
        && bounded(map.get("direct_percent"))
        && bounded(map.get("duration_percent"))
        && bounded(map.get("base"))
}

/// Canonical profile rules text used by `DocumentedProfile.identity()`:
/// `JSON.stringify(_rules, "", true)` (sorted keys, compact, default float
/// precision).
pub fn canonical_rules_text(rules: &OrderedValue) -> String {
    canonical_json(rules)
}

/// Documented profile identity. An unconfigured or empty rule set has the
/// empty identity; otherwise SHA-256 is delegated to the injected provider
/// over the canonical rules text.
pub fn identity(
    rules: Option<&OrderedValue>,
    digest: &dyn Sha256Provider,
) -> Result<String, String> {
    let Some(rules) = rules else {
        return Ok(String::new());
    };
    if rules.as_object().is_none_or(|map| map.is_empty()) {
        return Ok(String::new());
    }
    checked_sha256(digest, &canonical_rules_text(rules))
}

/// Configure-once profile state.
#[derive(Clone, Debug, Default)]
pub struct Profile {
    rules: Option<OrderedValue>,
}

impl Profile {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn configure(&mut self, config: &OrderedValue) -> bool {
        if self.rules.is_some() || !valid(config) {
            return false;
        }
        self.rules = Some(config.clone());
        true
    }

    pub fn rules(&self) -> OrderedValue {
        self.rules
            .clone()
            .unwrap_or_else(|| OrderedValue::Object(OrderedMap::new()))
    }

    pub fn rules_ref(&self) -> Option<&OrderedValue> {
        self.rules.as_ref()
    }

    pub fn is_configured(&self) -> bool {
        self.rules.is_some()
    }

    pub fn identity(&self, digest: &dyn Sha256Provider) -> Result<String, String> {
        identity(self.rules.as_ref(), digest)
    }
}
