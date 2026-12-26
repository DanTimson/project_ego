use serde_json::Value;

use crate::modifier::{Modifier, Params, gd_string};

use super::pipeline::HookContext;

fn has_handler(name: &str) -> bool {
    matches!(
        name,
        "stat_delta"
            | "stat_scale"
            | "armor_pierce"
            | "defence_ignore"
            | "bonus_vs_subtype"
            | "immunity"
            | "resistance"
            | "magic_immunity"
            | "grant_spell"
            | "grant_flag"
            | "terrain_knowledge"
            | "damage_type"
            | "strategic_only"
            | "regeneration"
    )
}

pub fn known(name: &str) -> bool {
    has_handler(name)
}

fn param_option(params: &Params, key: &str) -> Option<String> {
    match params.get(key) {
        None | Some(Value::Null) => None,
        Some(value) => Some(gd_string(value)),
    }
}

fn stat_matches(ctx: &HookContext, params: &Params) -> bool {
    param_option(params, "stat") == ctx.stat
}

pub fn resolve_value(
    name: &str,
    ctx: &mut HookContext,
    value: f64,
    params: &Params,
    power: i64,
) -> f64 {
    match name {
        "stat_delta" => {
            if stat_matches(ctx, params) {
                value + power as f64
            } else {
                value
            }
        }
        "stat_scale" => {
            if stat_matches(ctx, params) {
                value * (1.0 + power as f64 / 100.0)
            } else {
                value
            }
        }
        "armor_pierce" => value * 0.5,
        "defence_ignore" => (value as i64).saturating_sub(power).max(0) as f64,
        "bonus_vs_subtype" => {
            let Some(wanted) = param_option(params, "subtype") else {
                return value;
            };
            let Some(subtypes) = &ctx.target_subtypes else {
                return value;
            };
            if subtypes.iter().any(|subtype| subtype == &wanted) {
                value + power as f64
            } else {
                value
            }
        }
        "immunity" => bool_to_f64(param_option(params, "against") == ctx.against),
        "resistance" => {
            if param_option(params, "against") != ctx.against {
                value
            } else {
                value * (1.0 - power as f64 / 100.0).max(0.0)
            }
        }
        "magic_immunity" => bool_to_f64(ctx.school.is_some()),
        "grant_spell" => {
            if let (Some(known), Some(spell)) =
                (&mut ctx.known_spells, param_option(params, "spell"))
            {
                known.insert(spell);
            }
            value
        }
        "grant_flag" | "damage_type" | "strategic_only" | "regeneration" => value,
        "terrain_knowledge" => {
            let stat = ctx.stat.as_deref().unwrap_or("");
            if stat != "defence" && stat != "counter_attack" {
                return value;
            }
            value + (power - 1).max(0) as f64
        }
        _ => value,
    }
}

pub fn resolve_flag(name: &str, ctx: &HookContext, params: &Params, _power: i64) -> bool {
    match name {
        "immunity" => param_option(params, "against") == ctx.against,
        "magic_immunity" => ctx.school.is_some(),
        _ => false,
    }
}

fn bool_to_f64(value: bool) -> f64 {
    if value { 1.0 } else { 0.0 }
}

pub fn spells_granted(mods: &[Modifier]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for modifier in mods {
        if modifier.handler == "grant_spell"
            && let Some(spell) = param_option(&modifier.params, "spell")
            && !out.contains(&spell)
        {
            out.push(spell);
        }
    }
    out.sort();
    out
}

pub fn knows_terrain(mods: &[Modifier], terrain: &str) -> i64 {
    for modifier in mods {
        if modifier.handler == "terrain_knowledge"
            && param_option(&modifier.params, "terrain").as_deref() == Some(terrain)
        {
            return modifier.power;
        }
    }
    0
}

pub fn regeneration_rate(mods: &[Modifier]) -> i64 {
    let mut total = 0i64;
    for modifier in mods {
        if modifier.handler == "regeneration" {
            total = total.wrapping_add(modifier.power);
        }
    }
    total
}

pub fn defence_stat_for(mods: &[Modifier], kind_is_ranged: bool) -> String {
    let want = if kind_is_ranged { "ranged" } else { "melee" };
    for modifier in mods {
        if modifier.handler == "damage_type"
            && param_option(&modifier.params, "applies_to").as_deref() == Some(want)
            && param_option(&modifier.params, "type").as_deref() == Some("magic")
        {
            return "resist".to_string();
        }
    }
    if kind_is_ranged {
        "ranged_defence".to_string()
    } else {
        "defence".to_string()
    }
}
