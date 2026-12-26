use serde_json::Value;

use crate::combatant::Combatant;
use crate::modifier::{Modifier, gd_int, gd_string};
use crate::status::{Capability, PERMANENT, Stacking, Status, capability_name};
use crate::trace::Trace;
use crate::{Error, Result};

pub fn effective_duration(
    base: i64,
    concentration: i64,
    duration_mod: i64,
    target_resist: i64,
    resist_duration: i64,
    thaumaturgy: i64,
) -> Result<i64> {
    let effective_resist = target_resist
        .checked_sub(thaumaturgy)
        .ok_or(Error::Overflow)?
        .max(0);
    let gain = concentration
        .checked_mul(duration_mod)
        .ok_or(Error::Overflow)?
        / 100;
    let loss = effective_resist
        .checked_mul(resist_duration)
        .ok_or(Error::Overflow)?
        / 100;
    base.checked_add(gain)
        .and_then(|value| value.checked_sub(loss))
        .map(|value| value.max(0))
        .ok_or(Error::Overflow)
}

pub fn find<'a>(unit: &'a Combatant, effect_id: &str) -> Vec<&'a Status> {
    unit.statuses
        .iter()
        .filter(|effect| effect.id == effect_id)
        .collect()
}

pub fn apply(unit: &mut Combatant, effect: Status) -> Trace {
    let mut trace = Trace::new(format!("{} <- {}", unit.name, effect.describe()));
    if effect.duration == 0 {
        trace.step("resisted", 0.0, 0.0, "effective duration is zero");
        return trace;
    }

    let existing: Vec<usize> = unit
        .statuses
        .iter()
        .enumerate()
        .filter_map(|(index, current)| (current.id == effect.id).then_some(index))
        .collect();
    if existing.is_empty() {
        let duration = effect.duration as f64;
        let stacking = effect.stacking.code().to_string();
        unit.statuses.push(effect);
        trace.step("applied", 0.0, duration, stacking);
        return trace;
    }

    match effect.stacking {
        Stacking::Cumulative => {
            let count = existing.len() as f64;
            unit.statuses.push(effect);
            trace.step("stacked", count, count + 1.0, "cumulative");
        }
        Stacking::Maximum => {
            let mut strongest_index = existing[0];
            for index in &existing[1..] {
                if unit.statuses[*index].power > unit.statuses[strongest_index].power {
                    strongest_index = *index;
                }
            }
            let strongest_power = unit.statuses[strongest_index].power;
            if effect.power > strongest_power {
                unit.statuses.remove(strongest_index);
                let power = effect.power as f64;
                unit.statuses.push(effect);
                trace.step("replaced", strongest_power as f64, power, "stronger");
            } else {
                trace.step(
                    "ignored",
                    strongest_power as f64,
                    strongest_power as f64,
                    "maximum already active",
                );
            }
        }
        Stacking::Refresh => {
            let index = existing[0];
            let current = &mut unit.statuses[index];
            let before = current.duration;
            current.duration = current.duration.max(effect.duration);
            current.power = current.power.max(effect.power);
            trace.step("refreshed", before as f64, current.duration as f64, "");
        }
        Stacking::Unique => {
            trace.step("ignored", 1.0, 1.0, "already present");
        }
    }
    trace
}

pub fn remove_on_damage(unit: &mut Combatant) -> Vec<Status> {
    let mut removed = Vec::new();
    let mut kept = Vec::with_capacity(unit.statuses.len());
    for effect in unit.statuses.drain(..) {
        if effect.remove_on_damage {
            removed.push(effect);
        } else {
            kept.push(effect);
        }
    }
    unit.statuses = kept;
    removed
}

pub fn remove(unit: &mut Combatant, effect_id: &str) -> i64 {
    let before = unit.statuses.len();
    unit.statuses.retain(|effect| effect.id != effect_id);
    (before - unit.statuses.len()) as i64
}

pub(crate) fn status_label(effect: &Status) -> String {
    if effect.name.is_empty() {
        effect.id.clone()
    } else {
        effect.name.clone()
    }
}

pub fn reduce_duration(
    unit: &mut Combatant,
    amount: i64,
    hostile_only: bool,
    tags: &[String],
) -> Trace {
    let mut trace = Trace::new(format!("{}: shorten effects", unit.name));
    let mut shortened = 0i64;
    let reduction = amount.max(0);
    let mut index = 0usize;
    while index < unit.statuses.len() {
        let effect = &unit.statuses[index];
        let qualifies = (!hostile_only || effect.hostile)
            && (tags.is_empty()
                || tags
                    .iter()
                    .any(|tag| effect.tags.iter().any(|own| own == tag)))
            && effect.duration != PERMANENT;
        if !qualifies {
            index += 1;
            continue;
        }
        let label = status_label(effect);
        let before = effect.duration;
        let duration = before.saturating_sub(reduction).max(0);
        unit.statuses[index].duration = duration;
        trace.step(&label, before as f64, duration as f64, "");
        shortened += 1;
        if duration == 0 {
            unit.statuses.remove(index);
            trace.step(&label, 0.0, 0.0, "removed");
        } else {
            index += 1;
        }
    }
    if shortened == 0 {
        trace.step("nothing to shorten", 0.0, 0.0, "");
    }
    trace
}

pub(crate) fn numeric_stat(unit: &Combatant, key: &str) -> Option<i64> {
    Some(match key {
        "attack" => unit.attack,
        "counter_attack" => unit.counter_attack,
        "ranged_attack" => unit.ranged_attack,
        "shooting_range" => unit.shooting_range,
        "defence" => unit.defence,
        "ranged_defence" => unit.ranged_defence,
        "resist" => unit.resist,
        "life_base" => unit.life_base,
        "life" => unit.life,
        "stamina_base" => unit.stamina_base,
        "stamina" => unit.stamina(),
        "morale_base" => unit.morale_base,
        "morale" => unit.morale,
        "speed" => unit.speed,
        "ammo_base" => unit.ammo_base,
        "ammo" => unit.ammo(),
        "stamina_recovery" => unit.stamina_recovery,
        "attack_bonus" => unit.attack_bonus,
        "defence_bonus" => unit.defence_bonus,
        "conditional_bonus" => unit.conditional_bonus,
        "movement_remaining" => unit.movement_remaining(),
        "steps_this_round" => unit.steps_this_round(),
        _ => return None,
    })
}

pub(crate) fn set_numeric_stat(unit: &mut Combatant, key: &str, value: i64) {
    match key {
        "life" => unit.life = value,
        "stamina" => unit.set_stamina(value),
        "morale" => unit.morale = value,
        "ammo" => unit.set_ammo(value),
        "attack" => unit.attack = value,
        "counter_attack" => unit.counter_attack = value,
        "ranged_attack" => unit.ranged_attack = value,
        "shooting_range" => unit.shooting_range = value,
        "defence" => unit.defence = value,
        "ranged_defence" => unit.ranged_defence = value,
        "resist" => unit.resist = value,
        "life_base" => unit.life_base = value,
        "stamina_base" => unit.stamina_base = value,
        "morale_base" => unit.morale_base = value,
        "ammo_base" => unit.ammo_base = value,
        "speed" => unit.speed = value,
        "stamina_recovery" => unit.stamina_recovery = value,
        "attack_bonus" => unit.attack_bonus = value,
        "defence_bonus" => unit.defence_bonus = value,
        "conditional_bonus" => unit.conditional_bonus = value,
        _ => {}
    }
}

pub fn decay_from_stats(effect: &Status, unit: &Combatant) -> i64 {
    if effect.decay_per.is_empty() {
        return 0;
    }
    let stat_name = gd_string(&effect.decay_per[0]);
    let per = effect.decay_per.get(1).map_or(0, |value| gd_int(value, 0));
    if per == 0 {
        return 0;
    }
    let value = if stat_name == "attack_group" {
        unit.attack.max(unit.counter_attack).max(unit.ranged_attack)
    } else {
        numeric_stat(unit, &stat_name).unwrap_or(0)
    };
    value.checked_div(per).unwrap_or(0)
}

/// Pre-existing explicit reference-model lifecycle step. It is intentionally
/// not called by Scenario, RoundLoop, selection, activation or extra-turn code.
/// Its event boundary and tick/expiry ordering remain provisional pending R13.
pub fn tick_round(unit: &mut Combatant) -> Result<Trace> {
    let mut trace = Trace::new(format!("{}: statuses", unit.name));
    for effect_index in 0..unit.statuses.len() {
        let label = status_label(&unit.statuses[effect_index]);
        let ticks: Vec<(String, i64)> = unit.statuses[effect_index]
            .tick
            .iter()
            .map(|(key, value)| (key.clone(), *value))
            .collect();
        for (key, delta) in ticks {
            let before = numeric_stat(unit, &key).unwrap_or(0);
            let mut after = before.checked_add(delta).ok_or(Error::Overflow)?;
            match key.as_str() {
                "life" => after = after.min(unit.life_base),
                "stamina" => after = after.max(0).min(unit.stamina_base),
                "morale" => after = after.max(0).min(unit.morale_base),
                _ => {}
            }
            set_numeric_stat(unit, &key, after);
            trace.step(format!("{label}: {key}"), before as f64, after as f64, "");
        }
        if unit.life <= 0 && unit.alive {
            unit.alive = false;
            trace.step("died", 0.0, 0.0, format!("killed by {label}"));
        }
    }

    let mut index = 0usize;
    while index < unit.statuses.len() {
        if unit.statuses[index].duration == PERMANENT {
            index += 1;
            continue;
        }
        let label = status_label(&unit.statuses[index]);
        let before = unit.statuses[index].duration;
        let decay = decay_from_stats(&unit.statuses[index], unit);
        let step = 1i64.checked_add(decay).ok_or(Error::Overflow)?;
        let duration = before.checked_sub(step).ok_or(Error::Overflow)?;
        unit.statuses[index].duration = duration;
        if duration != before.checked_sub(1).ok_or(Error::Overflow)? {
            trace.step(
                format!("{label} decays faster"),
                before as f64,
                duration.max(0) as f64,
                "eroded by the target's own stats",
            );
        }
        if duration <= 0 {
            unit.statuses.remove(index);
            trace.step(
                &label,
                before as f64,
                0.0,
                "expired in provisional explicit step",
            );
        } else {
            index += 1;
        }
    }
    Ok(trace)
}

pub fn describe_all(unit: &Combatant) -> String {
    unit.statuses
        .iter()
        .map(Status::describe)
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn serialize(unit: &Combatant) -> Vec<Value> {
    unit.statuses.iter().map(Status::to_dict).collect()
}

pub fn active_modifiers(unit: &Combatant) -> Vec<Modifier> {
    let mut out = Vec::new();
    for effect in &unit.statuses {
        out.extend(effect.modifiers.iter().cloned());
    }
    out
}

/// Returns `(allowed, blocking_status)`. Unknown capabilities fail closed.
pub fn can_perform(unit: &Combatant, capability: i64) -> (bool, String) {
    let Some(capability_value) = Capability::from_code(capability) else {
        return (false, "unknown capability".to_string());
    };
    for effect in &unit.statuses {
        if effect.restrictions.contains(&capability_value) {
            return (false, status_label(effect));
        }
    }
    (true, String::new())
}

pub fn can_perform_capability(unit: &Combatant, capability: Capability) -> (bool, String) {
    can_perform(unit, capability.code())
}

pub fn restriction_reason(unit: &Combatant, capability: i64) -> String {
    let (allowed, blocking) = can_perform(unit, capability);
    if allowed {
        String::new()
    } else {
        format!("{} restricted by {}", capability_name(capability), blocking)
    }
}

pub fn parse_restrictions(value: &Value) -> std::result::Result<Vec<Capability>, String> {
    crate::status::parse_restrictions(value)
}

pub fn is_capability(value: i64) -> bool {
    crate::status::is_capability(value)
}
