use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::combatant::{Combatant, Definition};
use crate::modifier::{Hook, Modifier, Params, gd_int, gd_string};

pub const PROFILE_GENESIS: &str = "genesis";
pub const COMPATIBILITY_GENESIS: &str = "genesis";
pub const COMPATIBILITY_NEW_HORIZONS: &str = "new_horizons";
pub const COMPATIBILITY_UNSPECIFIED: &str = "unspecified";
pub const STRICT: &str = "strict";
pub const PERMISSIVE: &str = "permissive";
pub const GENESIS_REPLACEMENT_MARKER: i64 = 0x5B;

pub fn source_record_for_tier(tier: i64) -> i64 {
    match tier {
        1 => 21,
        2 => 37,
        3 => 56,
        4 => 65,
        _ => -1,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReplacementDecision {
    pub status: String,
    pub error: Option<String>,
    pub definition: Option<Definition>,
    pub definition_id: i64,
    pub tier: Option<i64>,
    pub source_record: Option<i64>,
}

impl Default for ReplacementDecision {
    fn default() -> Self {
        Self {
            status: "not_applicable".to_string(),
            error: None,
            definition: None,
            definition_id: -1,
            tier: None,
            source_record: None,
        }
    }
}

impl ReplacementDecision {
    pub fn not_applicable() -> Self {
        Self::default()
    }

    pub fn unresolved(error: impl Into<String>) -> Self {
        Self {
            status: "unresolved".to_string(),
            error: Some(error.into()),
            ..Self::default()
        }
    }

    pub fn unresolved_with_details(
        error: impl Into<String>,
        tier: i64,
        source_record: i64,
    ) -> Self {
        Self {
            status: "unresolved".to_string(),
            error: Some(error.into()),
            tier: Some(tier),
            source_record: Some(source_record),
            ..Self::default()
        }
    }

    pub fn resolved(definition: Definition, definition_id: i64, tier: i64) -> Self {
        Self {
            status: "resolved".to_string(),
            error: None,
            definition: Some(definition),
            definition_id,
            tier: Some(tier),
            source_record: None,
        }
    }

    /// Read an injected or bridged decision dictionary.
    pub fn from_json(value: &Value) -> Result<Self, String> {
        let Value::Object(map) = value else {
            return Err("replacement decision must be an object".into());
        };
        let status = map.get("status").map_or_else(String::new, gd_string);
        let error = map
            .get("error")
            .filter(|value| !value.is_null())
            .map(gd_string);
        let definition = match map.get("definition") {
            None | Some(Value::Null) => None,
            Some(Value::Object(object)) => {
                Some(Definition::from_json(&Value::Object(object.clone()))?)
            }
            Some(_) => None,
        };
        let definition_id = map
            .get("definition_id")
            .map_or(-1, |value| gd_int(value, -1));
        let tier = map
            .get("tier")
            .filter(|v| !v.is_null())
            .map(|v| gd_int(v, 0));
        let source_record = map
            .get("source_record")
            .filter(|v| !v.is_null())
            .map(|v| gd_int(v, 0));
        Ok(Self {
            status,
            error,
            definition,
            definition_id,
            tier,
            source_record,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub code: String,
    pub severity: String,
    pub message: String,
    pub details: Map<String, Value>,
}

impl Diagnostic {
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("code".into(), Value::String(self.code.clone()));
        out.insert("severity".into(), Value::String(self.severity.clone()));
        out.insert("message".into(), Value::String(self.message.clone()));
        for (key, value) in &self.details {
            out.insert(key.clone(), value.clone());
        }
        Value::Object(out)
    }
}

fn diagnostic(code: &str, message: String, details: &[(&str, Value)]) -> Diagnostic {
    Diagnostic {
        code: code.to_string(),
        severity: "error".to_string(),
        message,
        details: details
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.clone()))
            .collect(),
    }
}

#[derive(Clone, Debug)]
pub struct ResolverInput {
    pub profile: String,
    pub mode: String,
    pub compatibility_override: String,
    pub provider_can_resolve_sources: bool,
    /// Raw dictionary from `content_compatibility`, or None when unavailable/malformed.
    pub compatibility: Option<Map<String, Value>>,
    /// Resolved source definitions keyed by source record; None/non-dict is unresolved.
    pub sources: BTreeMap<i64, Option<Value>>,
}

impl ResolverInput {
    pub fn new(profile: &str) -> Self {
        Self {
            profile: profile.to_string(),
            mode: STRICT.to_string(),
            compatibility_override: String::new(),
            provider_can_resolve_sources: false,
            compatibility: None,
            sources: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct GenesisDeathReplacementResolver {
    pub profile: String,
    pub mode: String,
    pub diagnostics: Vec<Diagnostic>,
    pub compatibility: String,
    pub compatibility_source: String,
    pub compatibility_override: bool,
    pub configuration_error: String,
    resolved: BTreeMap<i64, Definition>,
}

impl GenesisDeathReplacementResolver {
    pub fn new(input: ResolverInput) -> Self {
        let mut resolver = Self {
            profile: input.profile.clone(),
            mode: input.mode.clone(),
            diagnostics: Vec::new(),
            compatibility: COMPATIBILITY_UNSPECIFIED.to_string(),
            compatibility_source: "unspecified".to_string(),
            compatibility_override: false,
            configuration_error: String::new(),
            resolved: BTreeMap::new(),
        };
        if input.mode != STRICT && input.mode != PERMISSIVE {
            resolver.configuration_error =
                format!("unknown death replacement load mode '{}'", input.mode);
            return resolver;
        }

        let normalized = input.compatibility_override.trim().to_lowercase();
        if !normalized.is_empty() {
            if normalized != COMPATIBILITY_GENESIS {
                resolver.configuration_error =
                    format!("unknown content compatibility override '{normalized}'");
            } else {
                resolver.compatibility = COMPATIBILITY_GENESIS.to_string();
                resolver.compatibility_source = "load_override".to_string();
                resolver.compatibility_override = true;
                resolver.diagnostics.push(Diagnostic {
                    code: "explicit_compatibility_override".to_string(),
                    severity: "info".to_string(),
                    message: "content compatibility explicitly overridden to genesis".to_string(),
                    details: [
                        (
                            "compatibility".to_string(),
                            Value::String(COMPATIBILITY_GENESIS.to_string()),
                        ),
                        (
                            "source".to_string(),
                            Value::String("load_override".to_string()),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                });
            }
        } else {
            let raw = input.compatibility.as_ref();
            let identity = raw
                .and_then(|map| map.get("identity"))
                .map_or_else(|| "unspecified".to_string(), gd_string);
            resolver.compatibility = identity.trim().to_lowercase();
            resolver.compatibility_source = raw
                .and_then(|map| map.get("source"))
                .map_or_else(|| "unspecified".to_string(), gd_string);
            if !matches!(
                resolver.compatibility.as_str(),
                COMPATIBILITY_GENESIS | COMPATIBILITY_NEW_HORIZONS | COMPATIBILITY_UNSPECIFIED
            ) {
                resolver.diagnostics.push(diagnostic(
                    "malformed_compatibility_contract",
                    format!(
                        "content compatibility identity '{}' is not supported",
                        resolver.compatibility
                    ),
                    &[
                        (
                            "compatibility",
                            Value::String(resolver.compatibility.clone()),
                        ),
                        (
                            "compatibility_source",
                            Value::String(resolver.compatibility_source.clone()),
                        ),
                    ],
                ));
                resolver.compatibility = COMPATIBILITY_UNSPECIFIED.to_string();
            }
        }

        if resolver.profile == PROFILE_GENESIS {
            resolver.validate_genesis(&input);
        }
        if resolver.mode == STRICT {
            let messages: Vec<String> = resolver
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.severity == "error")
                .map(|diagnostic| diagnostic.message.clone())
                .collect();
            if !messages.is_empty() {
                resolver.configuration_error = format!(
                    "death replacement composition failed: {}",
                    messages.join("; ")
                );
            }
        }
        resolver
    }

    fn validate_genesis(&mut self, input: &ResolverInput) {
        if self.compatibility != COMPATIBILITY_GENESIS {
            self.diagnostics.push(diagnostic(
                "genesis_content_compatibility_mismatch",
                format!(
                    "Genesis rules require Genesis-compatible content; got {}",
                    self.compatibility
                ),
                &[
                    ("compatibility", Value::String(self.compatibility.clone())),
                    (
                        "compatibility_source",
                        Value::String(self.compatibility_source.clone()),
                    ),
                ],
            ));
            return;
        }
        if !input.provider_can_resolve_sources {
            self.diagnostics.push(diagnostic(
                "missing_source_definition_provider",
                "Genesis-compatible content provider cannot resolve qualified source records"
                    .to_string(),
                &[],
            ));
            return;
        }
        for tier in 1..=4i64 {
            let source_record = source_record_for_tier(tier);
            let resolved = input
                .sources
                .get(&source_record)
                .and_then(|value| value.as_ref());
            let details = [
                ("tier", Value::from(tier)),
                ("source_record", Value::from(source_record)),
            ];
            let Some(Value::Object(resolved_map)) = resolved else {
                self.diagnostics.push(diagnostic(
                    "unresolved_genesis_replacement_target",
                    format!(
                        "Genesis replacement source record {source_record} (tier {tier}) did not resolve"
                    ),
                    &details,
                ));
                continue;
            };
            let canonical_id = match resolved_map.get("content_id") {
                Some(Value::String(text)) if !text.is_empty() => text.clone(),
                _ => {
                    self.diagnostics.push(diagnostic(
                        "malformed_genesis_replacement_target",
                        format!(
                            "Genesis replacement source record {source_record} (tier {tier}) resolved malformed data"
                        ),
                        &details,
                    ));
                    continue;
                }
            };
            let definition_value = match resolved_map.get("definition") {
                Some(Value::Object(map)) => Value::Object(map.clone()),
                _ => {
                    self.diagnostics.push(diagnostic(
                        "malformed_genesis_replacement_target",
                        format!(
                            "Genesis replacement source record {source_record} (tier {tier}) resolved malformed data"
                        ),
                        &details,
                    ));
                    continue;
                }
            };
            let Value::Object(definition_map) = &definition_value else {
                unreachable!()
            };
            match definition_map.get("name") {
                Some(Value::String(text)) if !text.is_empty() => {}
                _ => {
                    self.diagnostics.push(diagnostic(
                        "malformed_genesis_replacement_target",
                        format!(
                            "Genesis replacement source record {source_record} (tier {tier}) has no display name"
                        ),
                        &details,
                    ));
                    continue;
                }
            }
            let mut built_modifiers = Vec::new();
            let mut malformed = false;
            match definition_map.get("modifiers") {
                None | Some(Value::Null) => {}
                Some(Value::Array(items)) => {
                    for item in items {
                        let Value::Object(modifier) = item else {
                            malformed = true;
                            break;
                        };
                        if !modifier.contains_key("handler") {
                            malformed = true;
                            break;
                        }
                        let hook_name = modifier
                            .get("hook")
                            .map_or_else(|| "STAT_PASSIVE".to_string(), gd_string);
                        let Some(hook) = Hook::from_name(&hook_name) else {
                            malformed = true;
                            break;
                        };
                        let handler = modifier.get("handler").map_or_else(String::new, gd_string);
                        let ability = modifier.get("ability").map_or(0, |value| gd_int(value, 0));
                        let power = modifier.get("power").map_or(0, |value| gd_int(value, 0));
                        let params: Params = match modifier.get("params") {
                            None | Some(Value::Null) => Params::new(),
                            Some(Value::Object(map)) => map.clone(),
                            Some(_) => Params::new(),
                        };
                        let source = if modifier.contains_key("source") {
                            modifier.get("source").map_or_else(String::new, gd_string)
                        } else {
                            handler.clone()
                        };
                        built_modifiers.push(Modifier::make(
                            ability,
                            handler,
                            hook,
                            power,
                            params,
                            source,
                            Vec::new(),
                        ));
                    }
                }
                Some(_) => malformed = true,
            }
            if malformed {
                self.diagnostics.push(diagnostic(
                    "malformed_genesis_replacement_target",
                    format!(
                        "Genesis replacement source record {source_record} (tier {tier}) is malformed"
                    ),
                    &details,
                ));
                continue;
            }
            let mut definition = match Definition::parse_fields(definition_map) {
                Ok(definition) => definition,
                Err(_) => {
                    self.diagnostics.push(diagnostic(
                        "malformed_genesis_replacement_target",
                        format!(
                            "Genesis replacement source record {source_record} (tier {tier}) is malformed"
                        ),
                        &details,
                    ));
                    continue;
                }
            };
            definition.modifiers = Some(built_modifiers);
            definition.content_id = Some(canonical_id);
            definition.definition_id = Some(source_record);
            self.resolved.insert(tier, definition);
        }
    }

    pub fn normalized_state(&self) -> Value {
        let mut out = Map::new();
        out.insert("profile".into(), Value::String(self.profile.clone()));
        out.insert("mode".into(), Value::String(self.mode.clone()));
        out.insert(
            "content_compatibility".into(),
            Value::String(self.compatibility.clone()),
        );
        out.insert(
            "compatibility_source".into(),
            Value::String(self.compatibility_source.clone()),
        );
        out.insert(
            "compatibility_override".into(),
            Value::Bool(self.compatibility_override),
        );
        out.insert(
            "diagnostics".into(),
            Value::Array(self.diagnostics.iter().map(Diagnostic::to_json).collect()),
        );
        Value::Object(out)
    }

    pub fn decision_for(&self, unit: &Combatant) -> ReplacementDecision {
        if self.profile != PROFILE_GENESIS
            || unit
                .runtime_status_index(GENESIS_REPLACEMENT_MARKER)
                .is_none()
        {
            return ReplacementDecision::not_applicable();
        }
        let tier = unit.original_definition.tier.unwrap_or(unit.tier);
        let source_record = source_record_for_tier(tier);
        if source_record < 0 {
            return ReplacementDecision::unresolved(
                "Genesis death replacement requires original tier 1..4",
            );
        }
        match self.resolved.get(&tier) {
            Some(definition) => {
                ReplacementDecision::resolved(definition.clone(), source_record, tier)
            }
            None => ReplacementDecision::unresolved_with_details(
                format!(
                    "Genesis replacement source record {source_record} for tier {tier} is unresolved"
                ),
                tier,
                source_record,
            ),
        }
    }
}
