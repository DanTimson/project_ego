//! Strict schema validation for the exact typed bridge and JSON CLI.
//!
//! Validation operates on `ExactValue` before any state is built or installed:
//! integers must be `Int` (never `Float`), ranges are checked, and snapshot
//! restoration requires every field emitted by `Battle::snapshot`.

use std::collections::BTreeMap;

use crate::bridge::{ExactKey, ExactValue, field};
use crate::{MAX_STREAMS, MAX_TEXT, MAX_TILES};

pub(crate) type Map = BTreeMap<ExactKey, ExactValue>;

pub(crate) fn str_object<'a>(value: &'a ExactValue, ctx: &str) -> Result<&'a Map, String> {
    let map = value
        .as_object()
        .ok_or_else(|| format!("{ctx} must be an object, found {}", value.type_name()))?;
    for key in map.keys() {
        if !matches!(key, ExactKey::Str(_)) {
            return Err(format!("{ctx} keys must be strings"));
        }
    }
    Ok(map)
}

pub(crate) fn allow_keys(map: &Map, allowed: &[&str], ctx: &str) -> Result<(), String> {
    for key in map.keys() {
        let name = key.as_str().unwrap_or("");
        if !allowed.contains(&name) {
            return Err(format!("{ctx} has unknown field '{name}'"));
        }
    }
    Ok(())
}

pub(crate) fn require_keys(map: &Map, required: &[&str], ctx: &str) -> Result<(), String> {
    for key in required {
        if field(map, key).is_none() {
            return Err(format!("{ctx} is missing required field '{key}'"));
        }
    }
    Ok(())
}

pub(crate) fn expect_int(value: &ExactValue, ctx: &str) -> Result<i64, String> {
    match value {
        ExactValue::Int(integer) => Ok(*integer),
        ExactValue::Float(_) => Err(format!("{ctx} must be an integer, found float")),
        other => Err(format!(
            "{ctx} must be an integer, found {}",
            other.type_name()
        )),
    }
}

pub(crate) fn expect_i32(value: &ExactValue, ctx: &str) -> Result<i32, String> {
    let integer = expect_int(value, ctx)?;
    i32::try_from(integer).map_err(|_| format!("{ctx} is outside the 32-bit integer range"))
}

pub(crate) fn expect_u32(value: &ExactValue, ctx: &str) -> Result<u32, String> {
    let integer = expect_int(value, ctx)?;
    u32::try_from(integer).map_err(|_| format!("{ctx} is outside the 32-bit unsigned range"))
}

pub(crate) fn expect_string(value: &ExactValue, ctx: &str) -> Result<String, String> {
    match value {
        ExactValue::String(text) => Ok(text.clone()),
        other => Err(format!(
            "{ctx} must be a string, found {}",
            other.type_name()
        )),
    }
}

pub(crate) fn expect_bool(value: &ExactValue, ctx: &str) -> Result<bool, String> {
    match value {
        ExactValue::Bool(flag) => Ok(*flag),
        other => Err(format!(
            "{ctx} must be a boolean, found {}",
            other.type_name()
        )),
    }
}

pub(crate) fn optional_int(map: &Map, key: &str, ctx: &str) -> Result<Option<i64>, String> {
    match field(map, key) {
        Some(value) => Ok(Some(expect_int(value, &format!("{ctx}.{key}"))?)),
        None => Ok(None),
    }
}

pub(crate) fn optional_string(map: &Map, key: &str, ctx: &str) -> Result<Option<String>, String> {
    match field(map, key) {
        Some(value) => Ok(Some(expect_string(value, &format!("{ctx}.{key}"))?)),
        None => Ok(None),
    }
}

pub(crate) fn string_array(value: &ExactValue, ctx: &str) -> Result<Vec<String>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| format!("{ctx} must be an array, found {}", value.type_name()))?;
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        out.push(expect_string(item, &format!("{ctx}[{index}]"))?);
    }
    Ok(out)
}

fn int_array(value: &ExactValue, ctx: &str) -> Result<Vec<i64>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| format!("{ctx} must be an array, found {}", value.type_name()))?;
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        out.push(expect_int(item, &format!("{ctx}[{index}]"))?);
    }
    Ok(out)
}

fn validate_opaque(value: &ExactValue, ctx: &str) -> Result<(), String> {
    match value {
        ExactValue::Null | ExactValue::Bool(_) | ExactValue::Int(_) | ExactValue::String(_) => {
            Ok(())
        }
        ExactValue::Float(float) => {
            if float.is_finite() {
                Ok(())
            } else {
                Err(format!("{ctx} must be finite"))
            }
        }
        ExactValue::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                validate_opaque(item, &format!("{ctx}[{index}]"))?;
            }
            Ok(())
        }
        ExactValue::Object(map) => {
            for (key, item) in map {
                let name = match key {
                    ExactKey::Str(text) => text.clone(),
                    ExactKey::Int(integer) => integer.to_string(),
                };
                validate_opaque(item, &format!("{ctx}.{name}"))?;
            }
            Ok(())
        }
    }
}

fn validate_modifier(value: &ExactValue, ctx: &str) -> Result<(), String> {
    let map = str_object(value, ctx)?;
    allow_keys(
        map,
        &[
            "ability",
            "handler",
            "hook",
            "power",
            "params",
            "source",
            "semantics",
            "duration",
            "outside_multipliers",
        ],
        ctx,
    )?;
    if let Some(value) = field(map, "ability") {
        expect_int(value, &format!("{ctx}.ability"))?;
    }
    if let Some(value) = field(map, "handler") {
        expect_string(value, &format!("{ctx}.handler"))?;
    }
    if let Some(value) = field(map, "hook") {
        expect_string(value, &format!("{ctx}.hook"))?;
    }
    if let Some(value) = field(map, "power") {
        expect_int(value, &format!("{ctx}.power"))?;
    }
    if let Some(value) = field(map, "source") {
        expect_string(value, &format!("{ctx}.source"))?;
    }
    if let Some(value) = field(map, "duration") {
        expect_int(value, &format!("{ctx}.duration"))?;
    }
    if let Some(value) = field(map, "outside_multipliers") {
        expect_bool(value, &format!("{ctx}.outside_multipliers"))?;
    }
    if let Some(value) = field(map, "params") {
        match value {
            ExactValue::Null => {}
            ExactValue::Object(params) => {
                for (key, item) in params {
                    let name = key.as_str().unwrap_or("");
                    validate_opaque(item, &format!("{ctx}.params.{name}"))?;
                }
            }
            other => {
                return Err(format!(
                    "{ctx}.params must be an object, found {}",
                    other.type_name()
                ));
            }
        }
    }
    if let Some(value) = field(map, "semantics") {
        string_array(value, &format!("{ctx}.semantics"))?;
    }
    Ok(())
}

fn validate_status(value: &ExactValue, ctx: &str) -> Result<(), String> {
    let map = str_object(value, ctx)?;
    allow_keys(
        map,
        &[
            "id",
            "name",
            "source",
            "duration",
            "power",
            "modifiers",
            "tick",
            "decay_per",
            "stacking",
            "restrictions",
            "hostile",
            "remove_on_damage",
            "tags",
            "prevents_action",
        ],
        ctx,
    )?;
    match field(map, "id") {
        Some(value) => {
            expect_string(value, &format!("{ctx}.id"))?;
        }
        None => return Err(format!("{ctx} requires an id")),
    }
    for key in ["name", "source"] {
        if let Some(value) = field(map, key) {
            expect_string(value, &format!("{ctx}.{key}"))?;
        }
    }
    for key in ["duration", "power"] {
        if let Some(value) = field(map, key) {
            expect_int(value, &format!("{ctx}.{key}"))?;
        }
    }
    for key in ["hostile", "remove_on_damage", "prevents_action"] {
        if let Some(value) = field(map, key) {
            expect_bool(value, &format!("{ctx}.{key}"))?;
        }
    }
    if let Some(value) = field(map, "tick") {
        match value {
            ExactValue::Null => {}
            ExactValue::Object(entries) => {
                for (key, item) in entries {
                    let name = key.as_str().unwrap_or("");
                    expect_int(item, &format!("{ctx}.tick.{name}"))?;
                }
            }
            other => {
                return Err(format!(
                    "{ctx}.tick must be an object, found {}",
                    other.type_name()
                ));
            }
        }
    }
    if let Some(value) = field(map, "decay_per") {
        match value {
            ExactValue::Null => {}
            ExactValue::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    validate_opaque(item, &format!("{ctx}.decay_per[{index}]"))?;
                }
            }
            other => {
                return Err(format!(
                    "{ctx}.decay_per must be an array, found {}",
                    other.type_name()
                ));
            }
        }
    }
    if let Some(value) = field(map, "stacking") {
        expect_string(value, &format!("{ctx}.stacking"))?;
    }
    if let Some(value) = field(map, "restrictions") {
        string_array(value, &format!("{ctx}.restrictions"))?;
    }
    if let Some(value) = field(map, "tags") {
        match value {
            ExactValue::Null => {}
            _ => {
                string_array(value, &format!("{ctx}.tags"))?;
            }
        }
    }
    if let Some(value) = field(map, "modifiers") {
        match value {
            ExactValue::Null => {}
            ExactValue::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    validate_modifier(item, &format!("{ctx}.modifiers[{index}]"))?;
                }
            }
            other => {
                return Err(format!(
                    "{ctx}.modifiers must be an array, found {}",
                    other.type_name()
                ));
            }
        }
    }
    Ok(())
}

fn validate_aura(value: &ExactValue, ctx: &str) -> Result<(), String> {
    let map = str_object(value, ctx)?;
    allow_keys(
        map,
        &[
            "id",
            "name",
            "scope",
            "affects",
            "stacking",
            "power",
            "tick",
            "only_subtypes",
            "except_subtypes",
            "modifiers",
        ],
        ctx,
    )?;
    match field(map, "id") {
        Some(value) => {
            expect_string(value, &format!("{ctx}.id"))?;
        }
        None => return Err(format!("{ctx} requires an id")),
    }
    for key in ["name", "scope", "affects", "stacking"] {
        if let Some(value) = field(map, key) {
            expect_string(value, &format!("{ctx}.{key}"))?;
        }
    }
    if let Some(value) = field(map, "power") {
        expect_int(value, &format!("{ctx}.power"))?;
    }
    if let Some(value) = field(map, "tick") {
        match value {
            ExactValue::Null => {}
            ExactValue::Object(entries) => {
                for (key, item) in entries {
                    let name = key.as_str().unwrap_or("");
                    expect_int(item, &format!("{ctx}.tick.{name}"))?;
                }
            }
            other => {
                return Err(format!(
                    "{ctx}.tick must be an object, found {}",
                    other.type_name()
                ));
            }
        }
    }
    for key in ["only_subtypes", "except_subtypes"] {
        if let Some(value) = field(map, key) {
            match value {
                ExactValue::Null => {}
                _ => {
                    string_array(value, &format!("{ctx}.{key}"))?;
                }
            }
        }
    }
    if let Some(value) = field(map, "modifiers") {
        match value {
            ExactValue::Null => {}
            ExactValue::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    validate_modifier(item, &format!("{ctx}.modifiers[{index}]"))?;
                }
            }
            other => {
                return Err(format!(
                    "{ctx}.modifiers must be an array, found {}",
                    other.type_name()
                ));
            }
        }
    }
    Ok(())
}

fn validate_definition(value: &ExactValue, ctx: &str) -> Result<(), String> {
    let map = str_object(value, ctx)?;
    for key in ["name", "content_id"] {
        if let Some(value) = field(map, key) {
            expect_string(value, &format!("{ctx}.{key}"))?;
        }
    }
    for key in [
        "definition_id",
        "tier",
        "attack",
        "counter_attack",
        "ranged_attack",
        "shooting_range",
        "defence",
        "ranged_defence",
        "resist",
        "life_base",
        "stamina_base",
        "morale_base",
        "speed",
        "ammo_base",
        "life",
        "stamina",
        "morale",
        "ammo",
    ] {
        if let Some(value) = field(map, key) {
            expect_int(value, &format!("{ctx}.{key}"))?;
        }
    }
    for key in ["flags", "subtypes"] {
        if let Some(value) = field(map, key) {
            match value {
                ExactValue::Array(_) => {
                    string_array(value, &format!("{ctx}.{key}"))?;
                }
                ExactValue::Object(members) => {
                    for (member, flag) in members {
                        if !matches!(member, ExactKey::Str(_)) {
                            return Err(format!("{ctx}.{key} keys must be strings"));
                        }
                        expect_bool(flag, &format!("{ctx}.{key} membership"))?;
                    }
                }
                other => {
                    return Err(format!(
                        "{ctx}.{key} must be an array or membership object, found {}",
                        other.type_name()
                    ));
                }
            }
        }
    }
    if let Some(value) = field(map, "modifiers") {
        match value {
            ExactValue::Null => {}
            ExactValue::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    validate_modifier(item, &format!("{ctx}.modifiers[{index}]"))?;
                }
            }
            other => {
                return Err(format!(
                    "{ctx}.modifiers must be an array, found {}",
                    other.type_name()
                ));
            }
        }
    }
    Ok(())
}

fn validate_action(value: &ExactValue, ctx: &str) -> Result<(), String> {
    let map = str_object(value, ctx)?;
    allow_keys(
        map,
        &[
            "id",
            "name",
            "source_id",
            "target",
            "cost_stamina",
            "cost_ammo",
            "consumes_action",
            "attack_surcharge",
            "free_action_for",
            "magnitude",
            "is_attack",
            "damage_scale",
            "suppresses",
            "scales",
            "excluded_targets",
            "grants",
            "notes",
            "__validated_declarative_recipe",
            "__declarative_recipe_error",
        ],
        ctx,
    )?;
    match field(map, "id") {
        Some(value) => {
            expect_string(value, &format!("{ctx}.id"))?;
        }
        None => return Err(format!("{ctx} requires an id")),
    }
    for key in ["name", "notes", "__declarative_recipe_error"] {
        if let Some(value) = field(map, key) {
            expect_string(value, &format!("{ctx}.{key}"))?;
        }
    }
    for key in ["source_id", "cost_stamina", "cost_ammo", "magnitude"] {
        if let Some(value) = field(map, key) {
            expect_int(value, &format!("{ctx}.{key}"))?;
        }
    }
    for key in ["consumes_action", "attack_surcharge", "is_attack"] {
        if let Some(value) = field(map, key) {
            expect_bool(value, &format!("{ctx}.{key}"))?;
        }
    }
    if let Some(value) = field(map, "target") {
        match value {
            ExactValue::String(text) => {
                let upper = text.to_uppercase();
                if ![
                    "SELF",
                    "ENEMY_MELEE",
                    "ENEMY_RANGED",
                    "ALL_ADJACENT_ENEMIES",
                    "ALLY_IN_SHOOTING_RANGE",
                    "CORPSE",
                    "NONE",
                ]
                .contains(&upper.as_str())
                {
                    return Err(format!("{ctx}.target has an invalid target"));
                }
            }
            ExactValue::Int(code) => {
                if !(0..=6).contains(code) {
                    return Err(format!("{ctx}.target code is out of range"));
                }
            }
            other => {
                return Err(format!(
                    "{ctx}.target must be a target name or code, found {}",
                    other.type_name()
                ));
            }
        }
    }
    if let Some(value) = field(map, "damage_scale") {
        match value {
            ExactValue::Int(_) => {}
            ExactValue::Float(float) => {
                if !float.is_finite() {
                    return Err(format!("{ctx}.damage_scale must be finite"));
                }
            }
            other => {
                return Err(format!(
                    "{ctx}.damage_scale must be numeric, found {}",
                    other.type_name()
                ));
            }
        }
    }
    for key in ["free_action_for", "suppresses", "excluded_targets"] {
        if let Some(value) = field(map, key) {
            string_array(value, &format!("{ctx}.{key}"))?;
        }
    }
    if let Some(value) = field(map, "scales") {
        let items = value
            .as_array()
            .ok_or_else(|| format!("{ctx}.scales must be an array"))?;
        for (index, item) in items.iter().enumerate() {
            let pair = item
                .as_array()
                .ok_or_else(|| format!("{ctx}.scales[{index}] must be [identity, factor]"))?;
            if pair.len() != 2 {
                return Err(format!("{ctx}.scales[{index}] must be [identity, factor]"));
            }
            expect_string(&pair[0], &format!("{ctx}.scales[{index}][0]"))?;
            match &pair[1] {
                ExactValue::Int(_) => {}
                ExactValue::Float(float) if float.is_finite() => {}
                other => {
                    return Err(format!(
                        "{ctx}.scales[{index}][1] must be numeric, found {}",
                        other.type_name()
                    ));
                }
            }
        }
    }
    if let Some(value) = field(map, "grants") {
        let items = value
            .as_array()
            .ok_or_else(|| format!("{ctx}.grants must be an array"))?;
        for (index, item) in items.iter().enumerate() {
            validate_opaque(item, &format!("{ctx}.grants[{index}]"))?;
        }
    }
    if let Some(value) = field(map, "__validated_declarative_recipe") {
        let recipe = str_object(value, &format!("{ctx}.__validated_declarative_recipe"))?;
        allow_keys(
            recipe,
            &["version", "operations"],
            &format!("{ctx}.__validated_declarative_recipe"),
        )?;
        require_keys(
            recipe,
            &["version", "operations"],
            &format!("{ctx}.__validated_declarative_recipe"),
        )?;
        expect_int(
            &field(recipe, "version").unwrap().clone(),
            &format!("{ctx}.__validated_declarative_recipe.version"),
        )?;
        let operations = field(recipe, "operations")
            .unwrap()
            .as_array()
            .ok_or_else(|| {
                format!("{ctx}.__validated_declarative_recipe.operations must be an array")
            })?;
        if operations.is_empty() {
            return Err(format!(
                "{ctx}.__validated_declarative_recipe.operations must not be empty"
            ));
        }
        for (index, operation) in operations.iter().enumerate() {
            let op_ctx = format!("{ctx}.__validated_declarative_recipe.operations[{index}]");
            let op = str_object(operation, &op_ctx)?;
            match field(op, "kind").and_then(|v| v.as_str()) {
                Some("attack") => {
                    allow_keys(op, &["kind", "numerator", "denominator"], &op_ctx)?;
                    require_keys(op, &["kind", "numerator", "denominator"], &op_ctx)?;
                    let numerator = expect_int(
                        field(op, "numerator").unwrap(),
                        &format!("{op_ctx}.numerator"),
                    )?;
                    let denominator = expect_int(
                        field(op, "denominator").unwrap(),
                        &format!("{op_ctx}.denominator"),
                    )?;
                    if numerator <= 0 || denominator <= 0 {
                        return Err(format!("{op_ctx} attack scale must be positive integers"));
                    }
                }
                Some("resource_delta") => match field(op, "amount_kind").and_then(|v| v.as_str()) {
                    Some("fixed") => {
                        allow_keys(op, &["kind", "amount_kind", "amount"], &op_ctx)?;
                        require_keys(op, &["kind", "amount_kind", "amount"], &op_ctx)?;
                        let amount =
                            expect_int(field(op, "amount").unwrap(), &format!("{op_ctx}.amount"))?;
                        if amount > 0 {
                            return Err(format!("{op_ctx}.amount must be non-positive"));
                        }
                    }
                    Some("negative_action_magnitude") => {
                        allow_keys(op, &["kind", "amount_kind"], &op_ctx)?;
                    }
                    _ => return Err(format!("{op_ctx} has an invalid amount_kind")),
                },
                _ => return Err(format!("{op_ctx} has an invalid operation kind")),
            }
        }
    }
    Ok(())
}

fn validate_action_complete(value: &ExactValue, ctx: &str) -> Result<(), String> {
    validate_action(value, ctx)?;
    let map = str_object(value, ctx)?;
    require_keys(
        map,
        &[
            "id",
            "name",
            "source_id",
            "target",
            "cost_stamina",
            "cost_ammo",
            "consumes_action",
            "attack_surcharge",
            "free_action_for",
            "magnitude",
            "is_attack",
            "damage_scale",
            "suppresses",
            "scales",
            "excluded_targets",
            "grants",
            "notes",
        ],
        ctx,
    )?;
    Ok(())
}

fn validate_diagnostic(value: &ExactValue, ctx: &str) -> Result<(), String> {
    let map = str_object(value, ctx)?;
    for key in ["code", "message"] {
        match field(map, key) {
            Some(value) => {
                expect_string(value, &format!("{ctx}.{key}"))?;
            }
            None => return Err(format!("{ctx} is missing required field '{key}'")),
        }
    }
    if let Some(value) = field(map, "source_id") {
        expect_int(value, &format!("{ctx}.source_id"))?;
    }
    if let Some(value) = field(map, "position") {
        expect_int(value, &format!("{ctx}.position"))?;
    }
    for key in ["unit", "canonical_id"] {
        if let Some(value) = field(map, key) {
            expect_string(value, &format!("{ctx}.{key}"))?;
        }
    }
    if let Some(value) = field(map, "fields") {
        string_array(value, &format!("{ctx}.fields"))?;
    }
    Ok(())
}

fn validate_text(value: &ExactValue, ctx: &str) -> Result<(), String> {
    let text = expect_string(value, ctx)?;
    if text.len() > MAX_TEXT {
        return Err(format!("{ctx} exceeds the text limit"));
    }
    Ok(())
}

fn validate_unit(value: &ExactValue, ctx: &str, complete: bool) -> Result<(), String> {
    let map = str_object(value, ctx)?;
    if let Some(id) = field(map, "id") {
        expect_string(id, &format!("{ctx}.id"))?;
    }
    if let Some(id) = field(map, "instance_id") {
        expect_string(id, &format!("{ctx}.instance_id"))?;
    }
    if let Some(name) = field(map, "name") {
        expect_string(name, &format!("{ctx}.name"))?;
    }
    if let Some(content_id) = field(map, "content_id") {
        expect_string(content_id, &format!("{ctx}.content_id"))?;
    }
    if let Some(content_id) = field(map, "__scenario_resolved_content_id") {
        expect_string(content_id, &format!("{ctx}.__scenario_resolved_content_id"))?;
    }
    if complete {
        require_keys(
            map,
            &[
                "content_id",
                "instance_id",
                "definition_id",
                "tier",
                "name",
                "original_definition",
                "battle_owned",
                "discarded",
                "last_position",
                "attack",
                "counter_attack",
                "ranged_attack",
                "shooting_range",
                "defence",
                "ranged_defence",
                "resist",
                "life_base",
                "life",
                "stamina_base",
                "morale_base",
                "morale",
                "speed",
                "attack_bonus",
                "defence_bonus",
                "conditional_bonus",
                "ammo_base",
                "morale_break_accumulator",
                "damage_received",
                "stamina_recovery",
                "alive",
                "flags",
                "subtypes",
                "modifiers",
                "statuses",
                "stamina",
                "ammo",
                "movement_remaining",
                "steps_this_round",
                "action_spent",
                "forced_rest",
                "resting",
                "once_per_round",
                "position",
            ],
            ctx,
        )?;
        allow_keys(
            map,
            &[
                "content_id",
                "instance_id",
                "definition_id",
                "tier",
                "name",
                "original_definition",
                "battle_owned",
                "discarded",
                "last_position",
                "attack",
                "counter_attack",
                "ranged_attack",
                "shooting_range",
                "defence",
                "ranged_defence",
                "resist",
                "life_base",
                "life",
                "stamina_base",
                "morale_base",
                "morale",
                "speed",
                "attack_bonus",
                "defence_bonus",
                "conditional_bonus",
                "ammo_base",
                "morale_break_accumulator",
                "damage_received",
                "stamina_recovery",
                "alive",
                "flags",
                "subtypes",
                "modifiers",
                "statuses",
                "stamina",
                "ammo",
                "movement_remaining",
                "steps_this_round",
                "action_spent",
                "forced_rest",
                "resting",
                "once_per_round",
                "position",
            ],
            ctx,
        )?;
    }
    for key in [
        "definition_id",
        "tier",
        "attack",
        "counter_attack",
        "ranged_attack",
        "shooting_range",
        "defence",
        "ranged_defence",
        "resist",
        "life_base",
        "life",
        "stamina_base",
        "stamina",
        "morale_base",
        "morale",
        "speed",
        "attack_bonus",
        "defence_bonus",
        "conditional_bonus",
        "ammo_base",
        "ammo",
        "stamina_recovery",
        "movement_remaining",
        "steps_this_round",
        "morale_break_accumulator",
    ] {
        if let Some(value) = field(map, key) {
            expect_int(value, &format!("{ctx}.{key}"))?;
        }
    }
    for key in [
        "action_spent",
        "forced_rest",
        "resting",
        "alive",
        "battle_owned",
        "discarded",
    ] {
        if let Some(value) = field(map, key) {
            expect_bool(value, &format!("{ctx}.{key}"))?;
        }
    }
    if complete {
        if field(map, "last_position").is_some() {
            validate_position(
                field(map, "last_position").unwrap(),
                &format!("{ctx}.last_position"),
            )?;
        }
        if field(map, "position").is_some() {
            validate_position(field(map, "position").unwrap(), &format!("{ctx}.position"))?;
        }
    }
    if let Some(value) = field(map, "at") {
        let items = value
            .as_array()
            .ok_or_else(|| format!("{ctx}.at must be an array"))?;
        if items.len() != 2 {
            return Err(format!("{ctx}.at must have two coordinates"));
        }
        let col = expect_int(&items[0], &format!("{ctx}.at[0]"))?;
        let row = expect_int(&items[1], &format!("{ctx}.at[1]"))?;
        let _ = crate::battle::offset_to_axial(col, row);
        // offset_to_axial also has to fit the axial 32-bit domain.
        let q = col - (row - (row & 1)) / 2;
        i32::try_from(q).map_err(|_| format!("{ctx}.at is outside the 32-bit coordinate range"))?;
        i32::try_from(row)
            .map_err(|_| format!("{ctx}.at is outside the 32-bit coordinate range"))?;
    }
    for key in ["flags", "subtypes", "once_per_round"] {
        if let Some(value) = field(map, key) {
            match key {
                "once_per_round" if complete => {
                    string_array(value, &format!("{ctx}.{key}"))?;
                }
                _ => {
                    string_array(value, &format!("{ctx}.{key}"))?;
                }
            }
        }
    }
    if let Some(value) = field(map, "damage_received") {
        let items = int_array(value, &format!("{ctx}.damage_received"))?;
        if items.len() > 4 {
            return Err(format!("{ctx}.damage_received has more than four channels"));
        }
        if complete && items.len() != 4 {
            return Err(format!("{ctx}.damage_received must have four channels"));
        }
    }
    if let Some(value) = field(map, "modifiers") {
        match value {
            ExactValue::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    validate_modifier(item, &format!("{ctx}.modifiers[{index}]"))?;
                }
            }
            other => {
                return Err(format!(
                    "{ctx}.modifiers must be an array, found {}",
                    other.type_name()
                ));
            }
        }
    }
    if let Some(value) = field(map, "statuses") {
        match value {
            ExactValue::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    validate_status(item, &format!("{ctx}.statuses[{index}]"))?;
                }
            }
            other => {
                return Err(format!(
                    "{ctx}.statuses must be an array, found {}",
                    other.type_name()
                ));
            }
        }
    }
    if let Some(value) = field(map, "auras") {
        match value {
            ExactValue::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    validate_aura(item, &format!("{ctx}.auras[{index}]"))?;
                }
            }
            other => {
                return Err(format!(
                    "{ctx}.auras must be an array, found {}",
                    other.type_name()
                ));
            }
        }
    }
    if let Some(value) = field(map, "original_definition") {
        validate_definition(value, &format!("{ctx}.original_definition"))?;
    }
    if let Some(value) = field(map, "__scenario_action_grants")
        && value.as_array().is_none()
    {
        return Err(format!(
            "{ctx}.__scenario_action_grants must be an array, found {}",
            value.type_name()
        ));
    }
    Ok(())
}

fn validate_position(value: &ExactValue, ctx: &str) -> Result<(), String> {
    match value {
        ExactValue::Null => Ok(()),
        ExactValue::Array(items) => {
            if items.len() != 2 {
                return Err(format!("{ctx} must be null or [q, r]"));
            }
            expect_i32(&items[0], &format!("{ctx}[0]"))?;
            expect_i32(&items[1], &format!("{ctx}[1]"))?;
            Ok(())
        }
        other => Err(format!(
            "{ctx} must be null or [q, r], found {}",
            other.type_name()
        )),
    }
}

fn validate_field(value: &ExactValue, ctx: &str, complete: bool) -> Result<(), String> {
    let map = str_object(value, ctx)?;
    if complete {
        require_keys(map, &["width", "height", "tiles"], ctx)?;
        allow_keys(map, &["width", "height", "tiles"], ctx)?;
    }
    let width = optional_int(map, "width", ctx)?;
    let height = optional_int(map, "height", ctx)?;
    let width = width.unwrap_or(7);
    let height = height.unwrap_or(7);
    if width < 1 || height < 1 {
        return Err(format!("{ctx} dimensions must be positive"));
    }
    if width
        .checked_mul(height)
        .is_none_or(|count| count > MAX_TILES as i64)
    {
        return Err(format!("{ctx} dimensions exceed the tile limit"));
    }
    if let Some(tiles) = field(map, "tiles") {
        let items = tiles
            .as_array()
            .ok_or_else(|| format!("{ctx}.tiles must be an array"))?;
        for (index, tile) in items.iter().enumerate() {
            let tile_ctx = format!("{ctx}.tiles[{index}]");
            let tile_map = str_object(tile, &tile_ctx)?;
            if complete {
                require_keys(
                    tile_map,
                    &["q", "r", "bf_object", "move_cost", "stam_cost"],
                    &tile_ctx,
                )?;
                allow_keys(
                    tile_map,
                    &["q", "r", "bf_object", "move_cost", "stam_cost"],
                    &tile_ctx,
                )?;
            }
            let q = match field(tile_map, "q") {
                Some(value) => expect_i32(value, &format!("{tile_ctx}.q"))?,
                None if complete => return Err(format!("{tile_ctx} is missing q")),
                None => 0,
            };
            let r = match field(tile_map, "r") {
                Some(value) => expect_i32(value, &format!("{tile_ctx}.r"))?,
                None if complete => return Err(format!("{tile_ctx} is missing r")),
                None => 0,
            };
            if complete {
                let (col, row) = crate::battle::axial_to_offset(crate::Hex(q, r));
                if col < 0 || col >= width || row < 0 || row >= height {
                    return Err(format!("{tile_ctx} lies outside the field"));
                }
            } else {
                let col = field(tile_map, "col")
                    .map(|v| expect_int(v, &format!("{tile_ctx}.col")))
                    .transpose()?;
                let row = field(tile_map, "row")
                    .map(|v| expect_int(v, &format!("{tile_ctx}.row")))
                    .transpose()?;
                if let (Some(col), Some(row)) = (col, row) {
                    let q2 = col - (row - (row & 1)) / 2;
                    i32::try_from(q2).map_err(|_| {
                        format!("{tile_ctx} is outside the 32-bit coordinate range")
                    })?;
                    i32::try_from(row).map_err(|_| {
                        format!("{tile_ctx} is outside the 32-bit coordinate range")
                    })?;
                }
            }
            for key in ["col", "row", "bf_object", "move_cost", "stam_cost"] {
                if field(tile_map, key).is_some() {
                    expect_int(field(tile_map, key).unwrap(), &format!("{tile_ctx}.{key}"))?;
                }
            }
        }
    }
    Ok(())
}

fn validate_source_map(value: &ExactValue, ctx: &str) -> Result<(), String> {
    let map = value
        .as_object()
        .ok_or_else(|| format!("{ctx} must be an object"))?;
    for (key, item) in map {
        let source_id = match key {
            ExactKey::Int(integer) => *integer,
            ExactKey::Str(text) => text
                .parse::<i64>()
                .map_err(|_| format!("{ctx} key '{text}' is not an integer"))?,
        };
        let _ = source_id;
        expect_string(item, &format!("{ctx}[source]"))?;
    }
    Ok(())
}

fn validate_action_composition(value: &ExactValue, ctx: &str, profile: &str) -> Result<(), String> {
    let map = str_object(value, ctx)?;
    allow_keys(
        map,
        &[
            "pack",
            "profile",
            "mode",
            "ok",
            "definitions",
            "source_map",
            "grants",
            "refusals",
            "diagnostics",
        ],
        ctx,
    )?;
    for key in ["pack", "profile", "mode"] {
        if let Some(item) = field(map, key) {
            expect_string(item, &format!("{ctx}.{key}"))?;
        }
    }
    if let Some(composed_profile) = optional_string(map, "profile", ctx)?
        && !composed_profile.is_empty()
        && composed_profile != profile
    {
        return Err(format!(
            "{ctx}.profile '{composed_profile}' does not match scenario profile '{profile}'"
        ));
    }
    if let Some(ok) = field(map, "ok") {
        expect_bool(ok, &format!("{ctx}.ok"))?;
    }
    if let Some(definitions) = field(map, "definitions") {
        match definitions {
            ExactValue::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    validate_action(item, &format!("{ctx}.definitions[{index}]"))?;
                }
            }
            ExactValue::Object(entries) => {
                for (key, item) in entries {
                    let name = key.as_str().ok_or_else(|| {
                        format!("{ctx}.definitions keys must be canonical action ids")
                    })?;
                    validate_action(item, &format!("{ctx}.definitions[{name}]"))?;
                    let action_id = field(
                        item.as_object().ok_or_else(|| {
                            format!("{ctx}.definitions[{name}] must be an object")
                        })?,
                        "id",
                    )
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                    if !action_id.is_empty() && action_id != name {
                        return Err(format!(
                            "{ctx}.definitions key '{name}' does not match action id '{action_id}'"
                        ));
                    }
                }
            }
            other => {
                return Err(format!(
                    "{ctx}.definitions must be an array or object, found {}",
                    other.type_name()
                ));
            }
        }
    }
    if let Some(source_map) = field(map, "source_map") {
        validate_source_map(source_map, &format!("{ctx}.source_map"))?;
    }
    if let Some(grants) = field(map, "grants") {
        let grant_map = str_object(grants, &format!("{ctx}.grants"))?;
        for (key, list) in grant_map {
            let unit_key = key.as_str().unwrap_or("");
            let items = list
                .as_array()
                .ok_or_else(|| format!("{ctx}.grants.{unit_key} must be an array"))?;
            for (index, item) in items.iter().enumerate() {
                let item_ctx = format!("{ctx}.grants.{unit_key}[{index}]");
                let grant = str_object(item, &item_ctx)?;
                allow_keys(grant, &["canonical_id", "overrides"], &item_ctx)?;
                require_keys(grant, &["canonical_id"], &item_ctx)?;
                expect_string(
                    field(grant, "canonical_id").unwrap(),
                    &format!("{item_ctx}.canonical_id"),
                )?;
                if let Some(overrides) = field(grant, "overrides") {
                    let override_map = str_object(overrides, &format!("{item_ctx}.overrides"))?;
                    allow_keys(
                        override_map,
                        &["magnitude"],
                        &format!("{item_ctx}.overrides"),
                    )?;
                    if let Some(value) = field(override_map, "magnitude") {
                        expect_int(value, &format!("{item_ctx}.overrides.magnitude"))?;
                    }
                }
            }
        }
    }
    if let Some(refusals) = field(map, "refusals") {
        let refusal_map = str_object(refusals, &format!("{ctx}.refusals"))?;
        for (key, entries) in refusal_map {
            let unit_key = key.as_str().unwrap_or("");
            let entry_map = str_object(entries, &format!("{ctx}.refusals.{unit_key}"))?;
            for (action_key, message) in entry_map {
                let name = action_key.as_str().unwrap_or("");
                expect_string(message, &format!("{ctx}.refusals.{unit_key}.{name}"))?;
            }
        }
    }
    if let Some(diagnostics) = field(map, "diagnostics") {
        let items = diagnostics
            .as_array()
            .ok_or_else(|| format!("{ctx}.diagnostics must be an array"))?;
        for (index, item) in items.iter().enumerate() {
            validate_diagnostic(item, &format!("{ctx}.diagnostics[{index}]"))?;
        }
    }
    Ok(())
}

pub fn validate_build(input: &ExactValue) -> Result<(), String> {
    let map = str_object(input, "scenario specification")?;
    for key in [
        "name",
        "profile",
        "death_replacement_load_mode",
        "content_compatibility_override",
        "action_load_mode",
    ] {
        if let Some(value) = field(map, key) {
            expect_string(value, &format!("scenario.{key}"))?;
        }
    }
    if let Some(value) = field(map, "seed") {
        expect_int(value, "scenario.seed")?;
    }
    if let Some(value) = field(map, "rng_override")
        && !matches!(value, ExactValue::Null)
    {
        validate_rng(value).map_err(|error| format!("scenario.rng_override: {error}"))?;
    }
    if let Some(value) = field(map, "provider_can_resolve_sources") {
        expect_bool(value, "scenario.provider_can_resolve_sources")?;
    }
    if let Some(value) = field(map, "content_compatibility")
        && !matches!(value, ExactValue::Null)
    {
        let compat = str_object(value, "scenario.content_compatibility")?;
        for key in ["identity", "source"] {
            if let Some(item) = field(compat, key) {
                expect_string(item, &format!("scenario.content_compatibility.{key}"))?;
            }
        }
    }
    if let Some(value) = field(map, "replacement_sources") {
        let sources = str_object(value, "scenario.replacement_sources")?;
        for (key, item) in sources {
            let name = match key {
                ExactKey::Str(text) => text.clone(),
                ExactKey::Int(integer) => integer.to_string(),
            };
            let record: i64 = name.parse().map_err(|_| {
                format!("scenario.replacement_sources key '{name}' is not an integer")
            })?;
            if record < 0 {
                return Err("scenario.replacement_sources keys must be non-negative".to_string());
            }
            if !matches!(item, ExactValue::Null) {
                let resolved = str_object(item, &format!("scenario.replacement_sources.{name}"))?;
                if let Some(content_id) = field(resolved, "content_id") {
                    expect_string(
                        content_id,
                        &format!("scenario.replacement_sources.{name}.content_id"),
                    )?;
                }
                if let Some(definition) = field(resolved, "definition") {
                    validate_definition(
                        definition,
                        &format!("scenario.replacement_sources.{name}.definition"),
                    )?;
                }
            }
        }
    }
    if let Some(field_value) = field(map, "battlefield") {
        validate_field(field_value, "scenario.battlefield", false)?;
    }
    let profile = optional_string(map, "profile", "scenario")?.unwrap_or_default();
    if let Some(actions) = field(map, "actions") {
        let items = actions
            .as_array()
            .ok_or_else(|| "scenario.actions must be an array".to_string())?;
        for (index, item) in items.iter().enumerate() {
            validate_action(item, &format!("scenario.actions[{index}]"))?;
        }
    }
    if let Some(composition) = field(map, "action_composition") {
        validate_action_composition(composition, "scenario.action_composition", &profile)?;
    }
    if let Some(sides) = field(map, "sides") {
        let items = sides
            .as_array()
            .ok_or_else(|| "scenario.sides must be an array".to_string())?;
        for (index, side) in items.iter().enumerate() {
            let side_ctx = format!("scenario.sides[{index}]");
            let side_map = str_object(side, &side_ctx)?;
            if let Some(id) = field(side_map, "id") {
                expect_int(id, &format!("{side_ctx}.id"))?;
            }
            if let Some(name) = field(side_map, "name") {
                expect_string(name, &format!("{side_ctx}.name"))?;
            }
            if let Some(initiative) = field(side_map, "leader_initiative") {
                expect_int(initiative, &format!("{side_ctx}.leader_initiative"))?;
            }
            if let Some(attacker) = field(side_map, "is_attacker") {
                expect_bool(attacker, &format!("{side_ctx}.is_attacker"))?;
            }
            if let Some(units) = field(side_map, "units") {
                let unit_items = units
                    .as_array()
                    .ok_or_else(|| format!("{side_ctx}.units must be an array"))?;
                for (unit_index, unit) in unit_items.iter().enumerate() {
                    validate_unit(unit, &format!("{side_ctx}.units[{unit_index}]"), false)?;
                }
            }
        }
    }
    Ok(())
}

pub fn validate_snapshot(input: &ExactValue) -> Result<(), String> {
    let map = str_object(input, "snapshot")?;
    let snapshot_keys = [
        "name",
        "seed",
        "profile",
        "construction_error",
        "runtime_error",
        "round",
        "active_side",
        "sides",
        "field",
        "units",
        "rng",
        "auras",
        "actions",
        "resolver",
        "unit_actions",
        "action_refusals",
        "action_provenance",
        "log",
        "facts",
        "opening_restrictions",
    ];
    require_keys(map, &snapshot_keys, "snapshot")?;
    allow_keys(map, &snapshot_keys, "snapshot")?;
    for key in ["name", "profile", "construction_error", "runtime_error"] {
        expect_string(field(map, key).unwrap(), &format!("snapshot.{key}"))?;
    }
    expect_int(field(map, "seed").unwrap(), "snapshot.seed")?;
    if expect_int(field(map, "round").unwrap(), "snapshot.round")? < 0 {
        return Err("snapshot.round must be non-negative".to_string());
    }
    expect_int(field(map, "active_side").unwrap(), "snapshot.active_side")?;
    validate_field(field(map, "field").unwrap(), "snapshot.field", true)?;

    let mut unit_ids: Vec<String> = Vec::new();
    let units = field(map, "units")
        .unwrap()
        .as_array()
        .ok_or_else(|| "snapshot.units must be an array".to_string())?;
    for (index, unit) in units.iter().enumerate() {
        let ctx = format!("snapshot.units[{index}]");
        validate_unit(unit, &ctx, true)?;
        let unit_map = str_object(unit, &ctx)?;
        let id = expect_string(
            field(unit_map, "instance_id").unwrap(),
            &format!("{ctx}.instance_id"),
        )?;
        if id.is_empty() {
            return Err(format!("{ctx}.instance_id must be non-empty"));
        }
        if unit_ids.contains(&id) {
            return Err(format!("snapshot has duplicate unit instance id '{id}'"));
        }
        unit_ids.push(id);
    }
    let mut memberships: Vec<String> = Vec::new();
    let sides = field(map, "sides")
        .unwrap()
        .as_array()
        .ok_or_else(|| "snapshot.sides must be an array".to_string())?;
    for (index, side) in sides.iter().enumerate() {
        let ctx = format!("snapshot.sides[{index}]");
        let side_map = str_object(side, &ctx)?;
        require_keys(
            side_map,
            &[
                "id",
                "name",
                "leader_initiative",
                "is_attacker",
                "passed",
                "units",
            ],
            &ctx,
        )?;
        allow_keys(
            side_map,
            &[
                "id",
                "name",
                "leader_initiative",
                "is_attacker",
                "passed",
                "units",
            ],
            &ctx,
        )?;
        expect_int(field(side_map, "id").unwrap(), &format!("{ctx}.id"))?;
        expect_string(field(side_map, "name").unwrap(), &format!("{ctx}.name"))?;
        expect_int(
            field(side_map, "leader_initiative").unwrap(),
            &format!("{ctx}.leader_initiative"),
        )?;
        expect_bool(
            field(side_map, "is_attacker").unwrap(),
            &format!("{ctx}.is_attacker"),
        )?;
        expect_bool(field(side_map, "passed").unwrap(), &format!("{ctx}.passed"))?;
        let side_units = string_array(field(side_map, "units").unwrap(), &format!("{ctx}.units"))?;
        for id in &side_units {
            if !unit_ids.contains(id) {
                return Err(format!("{ctx} references unknown unit '{id}'"));
            }
            if memberships.contains(id) {
                return Err(format!(
                    "snapshot roster contains unit '{id}' more than once"
                ));
            }
            memberships.push(id.clone());
        }
    }
    for (index, unit) in units.iter().enumerate() {
        let ctx = format!("snapshot.units[{index}]");
        let unit_map = str_object(unit, &ctx)?;
        let id = field(unit_map, "instance_id")
            .unwrap()
            .as_str()
            .unwrap_or("");
        let alive = field(unit_map, "alive")
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        let life = field(unit_map, "life")
            .and_then(|value| value.as_i64())
            .unwrap_or(0);
        if alive && life > 0 {
            if !memberships.iter().any(|entry| entry == id) {
                return Err(format!("{ctx} living unit '{id}' is not in a side roster"));
            }
            if matches!(field(unit_map, "position"), None | Some(ExactValue::Null)) {
                return Err(format!("{ctx} living unit '{id}' has no battle position"));
            }
        }
    }
    validate_rng(field(map, "rng").unwrap())?;
    let auras = field(map, "auras")
        .unwrap()
        .as_array()
        .ok_or_else(|| "snapshot.auras must be an array".to_string())?;
    for (index, entry) in auras.iter().enumerate() {
        let ctx = format!("snapshot.auras[{index}]");
        let entry_map = str_object(entry, &ctx)?;
        require_keys(entry_map, &["source", "auras"], &ctx)?;
        allow_keys(entry_map, &["source", "auras"], &ctx)?;
        expect_string(
            field(entry_map, "source").unwrap(),
            &format!("{ctx}.source"),
        )?;
        let list = field(entry_map, "auras")
            .unwrap()
            .as_array()
            .ok_or_else(|| format!("{ctx}.auras must be an array"))?;
        for (aura_index, aura) in list.iter().enumerate() {
            validate_aura(aura, &format!("{ctx}.auras[{aura_index}]"))?;
        }
    }
    let actions = field(map, "actions")
        .unwrap()
        .as_array()
        .ok_or_else(|| "snapshot.actions must be an array".to_string())?;
    for (index, action) in actions.iter().enumerate() {
        validate_action_complete(action, &format!("snapshot.actions[{index}]"))?;
    }
    validate_resolver(field(map, "resolver").unwrap())?;
    validate_unit_actions(field(map, "unit_actions").unwrap(), &unit_ids)?;
    validate_action_refusals(field(map, "action_refusals").unwrap(), &unit_ids)?;
    validate_action_provenance(field(map, "action_provenance").unwrap(), &unit_ids)?;
    let log = field(map, "log")
        .unwrap()
        .as_array()
        .ok_or_else(|| "snapshot.log must be an array".to_string())?;
    for (index, line) in log.iter().enumerate() {
        validate_text(line, &format!("snapshot.log[{index}]"))?;
    }
    validate_facts(field(map, "facts").unwrap())?;
    validate_opening_restrictions(field(map, "opening_restrictions").unwrap(), &unit_ids)?;
    Ok(())
}

fn validate_facts(value: &ExactValue) -> Result<(), String> {
    if matches!(value, ExactValue::Null) {
        return Ok(());
    }
    let map = str_object(value, "snapshot.facts")?;
    allow_keys(map, &["error", "hp", "rows"], "snapshot.facts")?;
    require_keys(map, &["error", "hp", "rows"], "snapshot.facts")?;
    expect_string(field(map, "error").unwrap(), "snapshot.facts.error")?;
    let hp = str_object(field(map, "hp").unwrap(), "snapshot.facts.hp")?;
    for (key, item) in hp {
        let name = key.as_str().unwrap_or("");
        expect_int(item, &format!("snapshot.facts.hp.{name}"))?;
    }
    let rows = str_object(field(map, "rows").unwrap(), "snapshot.facts.rows")?;
    let row_keys = [
        "id",
        "side",
        "alive",
        "start_round",
        "end_round",
        "melee_damage",
        "melee_kills",
        "counter_damage",
        "counter_kills",
        "ranged_damage",
        "ranged_kills",
        "damage_received",
        "stamina_spent",
        "casting_stamina",
        "healing",
    ];
    for (key, item) in rows {
        let name = key.as_str().unwrap_or("");
        let ctx = format!("snapshot.facts.rows.{name}");
        let row = str_object(item, &ctx)?;
        allow_keys(row, &row_keys, &ctx)?;
        require_keys(row, &row_keys, &ctx)?;
        expect_string(field(row, "id").unwrap(), &format!("{ctx}.id"))?;
        expect_bool(field(row, "alive").unwrap(), &format!("{ctx}.alive"))?;
        for field_name in [
            "side",
            "start_round",
            "end_round",
            "melee_damage",
            "melee_kills",
            "counter_damage",
            "counter_kills",
            "ranged_damage",
            "ranged_kills",
            "damage_received",
            "stamina_spent",
            "casting_stamina",
            "healing",
        ] {
            expect_int(
                field(row, field_name).unwrap(),
                &format!("{ctx}.{field_name}"),
            )?;
        }
    }
    Ok(())
}

fn validate_opening_restrictions(value: &ExactValue, unit_ids: &[String]) -> Result<(), String> {
    let items = value
        .as_array()
        .ok_or_else(|| "snapshot.opening_restrictions must be an array".to_string())?;
    let mut identities: Vec<i64> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let ctx = format!("snapshot.opening_restrictions[{index}]");
        let map = str_object(item, &ctx)?;
        allow_keys(map, &["unit", "side", "opening_instance", "effect"], &ctx)?;
        require_keys(map, &["unit", "side", "opening_instance", "effect"], &ctx)?;
        let unit = expect_string(field(map, "unit").unwrap(), &format!("{ctx}.unit"))?;
        if !unit_ids.iter().any(|id| id == &unit) {
            return Err(format!("{ctx} references unknown unit '{unit}'"));
        }
        expect_int(field(map, "side").unwrap(), &format!("{ctx}.side"))?;
        let identity = expect_int(
            field(map, "opening_instance").unwrap(),
            &format!("{ctx}.opening_instance"),
        )?;
        if identity < 0 {
            return Err(format!("{ctx}.opening_instance must be non-negative"));
        }
        if identities.contains(&identity) {
            return Err(format!(
                "{ctx}.opening_instance duplicates an installed identity"
            ));
        }
        identities.push(identity);
        validate_status(field(map, "effect").unwrap(), &format!("{ctx}.effect"))?;
    }
    Ok(())
}

fn validate_unit_actions(value: &ExactValue, unit_ids: &[String]) -> Result<(), String> {
    let map = str_object(value, "snapshot.unit_actions")?;
    for (key, actions) in map {
        let unit_id = key.as_str().unwrap_or("");
        if !unit_ids.iter().any(|id| id == unit_id) {
            return Err(format!(
                "snapshot.unit_actions references unknown unit '{unit_id}'"
            ));
        }
        let action_map = str_object(actions, &format!("snapshot.unit_actions.{unit_id}"))?;
        for (action_key, action) in action_map {
            let action_id = action_key.as_str().unwrap_or("");
            validate_action(
                action,
                &format!("snapshot.unit_actions.{unit_id}.{action_id}"),
            )?;
        }
    }
    Ok(())
}

fn validate_action_refusals(value: &ExactValue, unit_ids: &[String]) -> Result<(), String> {
    let map = str_object(value, "snapshot.action_refusals")?;
    for (key, refusals) in map {
        let unit_id = key.as_str().unwrap_or("");
        if !unit_ids.iter().any(|id| id == unit_id) {
            return Err(format!(
                "snapshot.action_refusals references unknown unit '{unit_id}'"
            ));
        }
        let refusal_map = str_object(refusals, &format!("snapshot.action_refusals.{unit_id}"))?;
        for (action_key, message) in refusal_map {
            let action_id = action_key.as_str().unwrap_or("");
            expect_string(
                message,
                &format!("snapshot.action_refusals.{unit_id}.{action_id}"),
            )?;
        }
    }
    Ok(())
}

fn validate_action_provenance(value: &ExactValue, unit_ids: &[String]) -> Result<(), String> {
    let map = str_object(value, "snapshot.action_provenance")?;
    require_keys(
        map,
        &[
            "pack",
            "profile",
            "mode",
            "source_map",
            "diagnostics",
            "inline_actions",
            "units",
        ],
        "snapshot.action_provenance",
    )?;
    allow_keys(
        map,
        &[
            "pack",
            "profile",
            "mode",
            "source_map",
            "diagnostics",
            "inline_actions",
            "units",
        ],
        "snapshot.action_provenance",
    )?;
    for key in ["pack", "profile", "mode"] {
        expect_string(
            field(map, key).unwrap(),
            &format!("snapshot.action_provenance.{key}"),
        )?;
    }
    validate_source_map(
        field(map, "source_map").unwrap(),
        "snapshot.action_provenance.source_map",
    )?;
    let diagnostics = field(map, "diagnostics")
        .unwrap()
        .as_array()
        .ok_or_else(|| "snapshot.action_provenance.diagnostics must be an array".to_string())?;
    for (index, item) in diagnostics.iter().enumerate() {
        validate_diagnostic(
            item,
            &format!("snapshot.action_provenance.diagnostics[{index}]"),
        )?;
    }
    string_array(
        field(map, "inline_actions").unwrap(),
        "snapshot.action_provenance.inline_actions",
    )?;
    let units_map = str_object(
        field(map, "units").unwrap(),
        "snapshot.action_provenance.units",
    )?;
    for (key, entries) in units_map {
        let unit_id = key.as_str().unwrap_or("");
        if !unit_ids.iter().any(|id| id == unit_id) {
            return Err(format!(
                "snapshot.action_provenance.units references unknown unit '{unit_id}'"
            ));
        }
        let entry_map = str_object(
            entries,
            &format!("snapshot.action_provenance.units.{unit_id}"),
        )?;
        for (action_key, entry) in entry_map {
            let action_id = action_key.as_str().unwrap_or("");
            let ctx = format!("snapshot.action_provenance.units.{unit_id}.{action_id}");
            let record = str_object(entry, &ctx)?;
            require_keys(
                record,
                &["canonical_id", "source_id", "origin", "overrides"],
                &ctx,
            )?;
            allow_keys(
                record,
                &["canonical_id", "source_id", "origin", "overrides"],
                &ctx,
            )?;
            expect_string(
                field(record, "canonical_id").unwrap(),
                &format!("{ctx}.canonical_id"),
            )?;
            expect_int(
                field(record, "source_id").unwrap(),
                &format!("{ctx}.source_id"),
            )?;
            expect_string(field(record, "origin").unwrap(), &format!("{ctx}.origin"))?;
            let overrides = str_object(
                field(record, "overrides").unwrap(),
                &format!("{ctx}.overrides"),
            )?;
            allow_keys(overrides, &["magnitude"], &format!("{ctx}.overrides"))?;
            if let Some(value) = field(overrides, "magnitude") {
                expect_int(value, &format!("{ctx}.overrides.magnitude"))?;
            }
        }
    }
    Ok(())
}

fn validate_rng(value: &ExactValue) -> Result<(), String> {
    let map = str_object(value, "snapshot.rng")?;
    let kind = expect_string(
        field(map, "kind")
            .ok_or_else(|| "snapshot.rng is missing required field 'kind'".to_string())?,
        "snapshot.rng.kind",
    )?;
    match kind.as_str() {
        "named" => {
            require_keys(map, &["kind", "seed", "streams", "calls"], "snapshot.rng")?;
            allow_keys(map, &["kind", "seed", "streams", "calls"], "snapshot.rng")?;
            let seed = expect_u32(field(map, "seed").unwrap(), "snapshot.rng.seed")?;
            let _ = seed;
            let streams = str_object(field(map, "streams").unwrap(), "snapshot.rng.streams")?;
            let calls = str_object(field(map, "calls").unwrap(), "snapshot.rng.calls")?;
            if streams.len() > MAX_STREAMS {
                return Err("snapshot.rng.streams exceeds the stream limit".to_string());
            }
            if streams.len() != calls.len() {
                return Err("snapshot.rng.calls must match snapshot.rng.streams".to_string());
            }
            for (key, state) in streams {
                let name = key.as_str().unwrap_or("");
                if name.len() > MAX_TEXT {
                    return Err("snapshot.rng stream name exceeds the text limit".to_string());
                }
                expect_u32(state, &format!("snapshot.rng.streams.{name}"))?;
                match calls.get(&ExactKey::Str(name.to_string())) {
                    Some(value) => {
                        let count = expect_int(value, &format!("snapshot.rng.calls.{name}"))?;
                        if count < 0 {
                            return Err(format!("snapshot.rng.calls.{name} must be non-negative"));
                        }
                    }
                    None => {
                        return Err(format!("snapshot.rng.calls is missing stream '{name}'"));
                    }
                }
            }
            for key in calls.keys() {
                let name = key.as_str().unwrap_or("");
                if !streams.contains_key(&ExactKey::Str(name.to_string())) {
                    return Err(format!("snapshot.rng.calls has unknown stream '{name}'"));
                }
            }
        }
        "legacy" => {
            require_keys(
                map,
                &["kind", "state", "calls", "epoch", "tracing", "trace"],
                "snapshot.rng",
            )?;
            allow_keys(
                map,
                &["kind", "state", "calls", "epoch", "tracing", "trace"],
                "snapshot.rng",
            )?;
            expect_u32(field(map, "state").unwrap(), "snapshot.rng.state")?;
            let calls = expect_int(field(map, "calls").unwrap(), "snapshot.rng.calls")?;
            if calls < 0 {
                return Err("snapshot.rng.calls must be non-negative".to_string());
            }
            validate_text(field(map, "epoch").unwrap(), "snapshot.rng.epoch")?;
            expect_bool(field(map, "tracing").unwrap(), "snapshot.rng.tracing")?;
            let trace = field(map, "trace")
                .unwrap()
                .as_array()
                .ok_or_else(|| "snapshot.rng.trace must be an array".to_string())?;
            for (index, entry) in trace.iter().enumerate() {
                let ctx = format!("snapshot.rng.trace[{index}]");
                let item = str_object(entry, &ctx)?;
                require_keys(
                    item,
                    &[
                        "consumer",
                        "bound",
                        "state_before",
                        "state_after",
                        "advances",
                        "value",
                        "epoch",
                    ],
                    &ctx,
                )?;
                allow_keys(
                    item,
                    &[
                        "consumer",
                        "bound",
                        "state_before",
                        "state_after",
                        "advances",
                        "value",
                        "epoch",
                    ],
                    &ctx,
                )?;
                validate_text(field(item, "consumer").unwrap(), &format!("{ctx}.consumer"))?;
                expect_int(field(item, "bound").unwrap(), &format!("{ctx}.bound"))?;
                expect_u32(
                    field(item, "state_before").unwrap(),
                    &format!("{ctx}.state_before"),
                )?;
                expect_u32(
                    field(item, "state_after").unwrap(),
                    &format!("{ctx}.state_after"),
                )?;
                let advances =
                    expect_int(field(item, "advances").unwrap(), &format!("{ctx}.advances"))?;
                if advances < 0 {
                    return Err(format!("{ctx}.advances must be non-negative"));
                }
                expect_int(field(item, "value").unwrap(), &format!("{ctx}.value"))?;
                validate_text(field(item, "epoch").unwrap(), &format!("{ctx}.epoch"))?;
            }
        }
        "max_roll" => {
            require_keys(map, &["kind"], "snapshot.rng")?;
            allow_keys(map, &["kind"], "snapshot.rng")?;
        }
        other => return Err(format!("snapshot.rng.kind '{other}' is invalid")),
    }
    Ok(())
}

fn validate_resolver(value: &ExactValue) -> Result<(), String> {
    let map = str_object(value, "snapshot.resolver")?;
    require_keys(
        map,
        &[
            "profile",
            "mode",
            "compatibility_override",
            "provider_can_resolve_sources",
            "compatibility",
            "sources",
        ],
        "snapshot.resolver",
    )?;
    allow_keys(
        map,
        &[
            "profile",
            "mode",
            "compatibility_override",
            "provider_can_resolve_sources",
            "compatibility",
            "sources",
        ],
        "snapshot.resolver",
    )?;
    for key in ["profile", "mode", "compatibility_override"] {
        expect_string(
            field(map, key).unwrap(),
            &format!("snapshot.resolver.{key}"),
        )?;
    }
    expect_bool(
        field(map, "provider_can_resolve_sources").unwrap(),
        "snapshot.resolver.provider_can_resolve_sources",
    )?;
    match field(map, "compatibility").unwrap() {
        ExactValue::Null => {}
        ExactValue::Object(compat) => {
            for (key, item) in compat {
                let name = key.as_str().unwrap_or("");
                validate_opaque(item, &format!("snapshot.resolver.compatibility.{name}"))?;
            }
        }
        other => {
            return Err(format!(
                "snapshot.resolver.compatibility must be null or object, found {}",
                other.type_name()
            ));
        }
    }
    let sources = str_object(field(map, "sources").unwrap(), "snapshot.resolver.sources")?;
    for (key, item) in sources {
        let name = match key {
            ExactKey::Str(text) => text.clone(),
            ExactKey::Int(integer) => integer.to_string(),
        };
        let record: i64 = name
            .parse()
            .map_err(|_| format!("snapshot.resolver.sources key '{name}' is not an integer"))?;
        let _ = record;
        if !matches!(item, ExactValue::Null) {
            let resolved = str_object(item, &format!("snapshot.resolver.sources.{name}"))?;
            if let Some(content_id) = field(resolved, "content_id") {
                expect_string(
                    content_id,
                    &format!("snapshot.resolver.sources.{name}.content_id"),
                )?;
            }
            if let Some(definition) = field(resolved, "definition") {
                validate_definition(
                    definition,
                    &format!("snapshot.resolver.sources.{name}.definition"),
                )?;
            }
        }
    }
    Ok(())
}
