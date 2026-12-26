use crate::combatant::{AttackKind, Combatant};
use crate::modifier::{Hook, Modifier, ModifierSemantic};
use crate::trace::Trace;
use crate::{Error, Result};

use super::death_lifecycle::LifecycleOutcome;
use super::pipeline::{HookContext, PIPELINE, Pipeline};
use super::{Environment, Roller};
use super::{morale, stamina, statuses, wounds};

pub const STREAM_ATTACK: &str = "attack";
pub const STREAM_CHIP: &str = "chip";

#[derive(Clone, Copy, Default)]
pub struct DamageContext<'a> {
    pub pipeline: Option<&'a Pipeline>,
    pub environment: Option<&'a dyn Environment>,
}

impl DamageContext<'static> {
    pub fn pipeline_only() -> Self {
        Self {
            pipeline: Some(&PIPELINE),
            environment: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatContributions {
    pub personal: i64,
    pub runtime: i64,
    pub commander: i64,
}

impl DamageContext<'_> {
    fn stat_delta(&self, modifiers: &[Modifier], stat: &str) -> i64 {
        let represented: Vec<Modifier> = modifiers
            .iter()
            .filter(|m| m.hook == Hook::StatPassive && m.handler == "stat_delta")
            .cloned()
            .collect();
        let Some(pipeline) = self.pipeline else {
            return 0;
        };
        let mut ctx = HookContext::for_stat(stat);
        let (value, _) = pipeline.resolve(0.0, &represented, Hook::StatPassive, &mut ctx, "");
        value as i64
    }

    pub fn stat_contributions(&self, unit: &Combatant, stat: &str) -> StatContributions {
        let personal = self.stat_delta(&unit.modifiers, stat);
        let mut runtime = 0i64;
        for effect in &unit.statuses {
            runtime = runtime.wrapping_add(self.stat_delta(&effect.modifiers, stat));
        }
        StatContributions {
            personal,
            runtime,
            commander: 0,
        }
    }

    pub fn speed_contribution(&self, unit: &Combatant) -> i64 {
        let terms = self.stat_contributions(unit, "speed");
        terms
            .personal
            .wrapping_add(terms.runtime)
            .wrapping_add(terms.commander)
    }
}

pub fn later_modifiers(unit: &Combatant, combat: Option<&DamageContext<'_>>) -> Vec<Modifier> {
    let mut out = statuses::active_modifiers(unit);
    if let Some(environment) = combat.and_then(|ctx| ctx.environment) {
        out.extend(environment.modifiers_for(unit));
    }
    out
}

pub fn effective_modifiers(unit: &Combatant, combat: Option<&DamageContext<'_>>) -> Vec<Modifier> {
    let mut out = unit.modifiers.clone();
    out.extend(later_modifiers(unit, combat));
    out
}

pub fn has_effective_modifier(
    unit: &Combatant,
    ability: i64,
    combat: Option<&DamageContext<'_>>,
) -> bool {
    effective_modifiers(unit, combat)
        .iter()
        .any(|modifier| modifier.ability == ability)
}

pub fn has_effective_modifier_semantic(
    unit: &Combatant,
    query: ModifierSemantic,
    combat: Option<&DamageContext<'_>>,
) -> bool {
    effective_modifiers(unit, combat)
        .iter()
        .any(|modifier| modifier.has_semantic(query))
}

pub fn effective_modifier_value(
    unit: &Combatant,
    ability: i64,
    combat: Option<&DamageContext<'_>>,
) -> Result<i64> {
    let mut total = 0i64;
    for modifier in effective_modifiers(unit, combat) {
        if modifier.ability == ability {
            total = total.checked_add(modifier.power).ok_or(Error::Overflow)?;
        }
    }
    Ok(total)
}

pub fn offensive_disabled(unit: &Combatant, combat: Option<&DamageContext<'_>>) -> bool {
    has_effective_modifier_semantic(unit, ModifierSemantic::MeleeExchangeSuppressed, combat)
        || unit.has_flag("Не сражается")
}

fn run_hook_for(
    base: f64,
    mods: &[Modifier],
    hook: Hook,
    ctx: &mut HookContext,
    label: &str,
    combat: Option<&DamageContext<'_>>,
) -> (f64, Option<Trace>) {
    let Some(pipeline) = combat.and_then(|ctx| ctx.pipeline) else {
        return (base, None);
    };
    if mods.is_empty() {
        return (base, None);
    }
    let (value, trace) = pipeline.resolve(base, mods, hook, ctx, label);
    (value, Some(trace))
}

fn run_hook(
    base: f64,
    unit: &Combatant,
    hook: Hook,
    ctx: &mut HookContext,
    label: &str,
    combat: Option<&DamageContext<'_>>,
) -> (f64, Option<Trace>) {
    let mods = effective_modifiers(unit, combat);
    run_hook_for(base, &mods, hook, ctx, label, combat)
}

fn append_hook_steps(trace: &mut Trace, resolved: (f64, Option<Trace>), before: f64) -> f64 {
    if resolved.0 != before
        && let Some(inner) = &resolved.1
    {
        trace.steps.extend(inner.steps.iter().cloned());
    }
    resolved.0
}

fn stat_for_kind(kind: AttackKind) -> &'static str {
    match kind {
        AttackKind::Melee => "attack",
        AttackKind::Counter => "counter_attack",
        AttackKind::Ranged => "ranged_attack",
    }
}

/// Returns `(value, trace)` for the effective attack of the requested kind.
pub fn current_attack(
    unit: &Combatant,
    kind: AttackKind,
    combat: Option<&DamageContext<'_>>,
) -> Result<(f64, Trace)> {
    let trace_stat = match kind {
        AttackKind::Ranged => "ranged_attack",
        AttackKind::Counter => "counter_attack",
        AttackKind::Melee => "melee_attack",
    };
    let mut trace = Trace::new(format!("{}.{trace_stat}", unit.name));
    let base = unit.base_attack_for(kind);
    trace.base = base as f64;
    let mut value = base as f64;

    if matches!(kind, AttackKind::Melee | AttackKind::Counter) && offensive_disabled(unit, combat) {
        trace.step(
            "combat.melee_exchange_suppressed",
            value,
            0.0,
            "cannot attack",
        );
        trace.result = 0.0;
        return Ok((0.0, trace));
    }

    let mut ctx = HookContext::for_stat(stat_for_kind(kind));
    if kind == AttackKind::Ranged {
        let early = run_hook_for(
            value,
            &unit.modifiers,
            Hook::StatPassive,
            &mut ctx,
            "early unit modifiers",
            combat,
        );
        value = append_hook_steps(&mut trace, early, value);
        trace.step(
            "ranged early provider total",
            base as f64,
            value,
            "definition plus unit modifiers; status/environment not consulted",
        );
        if value as i64 == 0 {
            trace.step(
                "ranged zero-sum early return",
                value,
                0.0,
                "before runtime/status/environment, state and clamp",
            );
            trace.result = 0.0;
            return Ok((0.0, trace));
        }
        if unit.attack_bonus != 0 {
            let later_value = value + unit.attack_bonus as f64;
            trace.step("later additive bonuses", value, later_value, "");
            value = later_value;
        }
        let later_mods = later_modifiers(unit, combat);
        let later = run_hook_for(
            value,
            &later_mods,
            Hook::StatPassive,
            &mut ctx,
            "status/environment modifiers",
            combat,
        );
        value = append_hook_steps(&mut trace, later, value);
    } else {
        if unit.attack_bonus != 0 {
            let next = value + unit.attack_bonus as f64;
            trace.step("additive bonuses", value, next, "");
            value = next;
        }
        let passive = run_hook(
            value,
            unit,
            Hook::StatPassive,
            &mut ctx,
            "modifiers",
            combat,
        );
        value = append_hook_steps(&mut trace, passive, value);
    }

    for (label, (multiplier, note)) in [
        ("StaminaMod", stamina::modifier(unit)),
        ("WoundMod", wounds::modifier(unit)),
    ] {
        if multiplier != 1.0 || !note.is_empty() {
            let next = value * multiplier;
            trace.step(format!("{label} x{multiplier:.2}"), value, next, note);
            value = next;
        }
    }

    let (pct, morale_note) = morale::percent(unit);
    let pre = value as i64;
    let product = pct.checked_mul(pre).ok_or(Error::Overflow)?;
    let bonus = (product as f64 / 100.0) as i64;
    let raw = pre.checked_add(bonus).ok_or(Error::Overflow)?;
    let next = raw.max(1) as f64;
    if pct != 0 || !morale_note.is_empty() || next != value {
        let mut label = if pct != 0 {
            format!("MoraleMod {pct:+}%")
        } else {
            "MoraleMod".to_string()
        };
        if raw < 1 {
            label.push_str(" (min-1 clamp)");
        }
        trace.step(label, value, next, morale_note);
    }
    value = next;
    trace.result = value;
    Ok((value, trace))
}

/// Effective defence. Returns `(value, trace)`.
pub fn current_defence(
    unit: &Combatant,
    kind: AttackKind,
    combat: Option<&DamageContext<'_>>,
) -> Result<(i64, Trace)> {
    let mut trace = Trace::new(format!("{}.defence", unit.name));
    let base = unit.base_defence_for(kind);
    trace.base = base as f64;
    let mut value = base as f64;

    if unit.defence_bonus != 0 {
        let next = value + unit.defence_bonus as f64;
        trace.step("additive bonuses", value, next, "");
        value = next;
    }

    let stat = if kind == AttackKind::Ranged {
        "ranged_defence"
    } else {
        "defence"
    };
    let mut ctx = HookContext::for_stat(stat);
    let (passive_value, passive_trace) = run_hook(
        value,
        unit,
        Hook::StatPassive,
        &mut ctx,
        "modifiers",
        combat,
    );
    if passive_value != value
        && let Some(inner) = passive_trace
    {
        trace.steps.extend(inner.steps);
        value = passive_value;
    }

    let path = if kind == AttackKind::Ranged {
        "ranged"
    } else {
        "ordinary"
    };
    trace.step(
        "defence provider total",
        value,
        value,
        format!("{path} providers complete before stamina handling"),
    );
    if unit.stamina() == 0 {
        let next = ((value / 2.0) as i64) as f64;
        trace.step(
            "zero-stamina defence halving",
            value,
            next,
            "signed truncation toward zero",
        );
        value = next;
    }
    let final_value = (value as i64).max(0);
    trace.step(
        "final defence clamp",
        value,
        final_value as f64,
        "minimum 0",
    );
    trace.result = final_value as f64;
    Ok((final_value, trace))
}

pub fn current_resistance(
    unit: &Combatant,
    combat: Option<&DamageContext<'_>>,
) -> Result<(i64, Trace)> {
    let mut trace = Trace::new(format!("{}.resistance", unit.name));
    trace.base = unit.resist as f64;
    let mut value = unit.resist as f64;
    let mut ctx = HookContext::for_stat("resist");
    let resolved = run_hook(
        value,
        unit,
        Hook::StatPassive,
        &mut ctx,
        "modifiers",
        combat,
    );
    value = append_hook_steps(&mut trace, resolved, value);
    let provider_total = value as i64;
    trace.step(
        "resistance provider total",
        value,
        provider_total as f64,
        "represented providers complete; signed integer truncation",
    );
    let final_value = provider_total.max(0);
    trace.step(
        "final resistance clamp",
        provider_total as f64,
        final_value as f64,
        "minimum 0",
    );
    trace.result = final_value as f64;
    Ok((final_value, trace))
}

pub fn roll_attack(attack: i64, rng: &mut dyn Roller, stream: &str) -> Result<(i64, String)> {
    let (rolled, note) = if attack >= 5 {
        let k = attack / 5;
        let bound = k
            .checked_mul(2)
            .and_then(|value| value.checked_add(1))
            .ok_or(Error::Overflow)?;
        let roll = rng.roll(bound, stream)?;
        let rolled = attack
            .checked_add(k)
            .and_then(|value| value.checked_sub(roll))
            .ok_or(Error::Overflow)?;
        (rolled, format!("uniform [{}, {}]", attack - k, attack + k))
    } else {
        let roll = rng.roll(3, stream)?;
        let rolled = attack
            .checked_add(1)
            .and_then(|value| value.checked_sub(roll))
            .ok_or(Error::Overflow)?;
        (rolled, format!("uniform [{}, {}]", attack - 1, attack + 1))
    };
    if rolled < 1 {
        Ok((1, format!("{note}, clamped to 1")))
    } else {
        Ok((rolled, note))
    }
}

pub fn negative_damage_hits(damage: i64, rng: &mut dyn Roller, stream: &str) -> Result<bool> {
    if damage <= -10 {
        return Ok(false);
    }
    Ok(rng.roll(20 + damage, stream)? >= 10)
}

pub fn trunc0_ratio(value: i64, numerator: i64, denominator: i64) -> Result<i64> {
    if denominator <= 0 {
        return Err(Error::InvalidRequest);
    }
    let product = value.checked_mul(numerator).ok_or(Error::Overflow)?;
    let magnitude = i128::from(product).abs() / i128::from(denominator);
    let signed = if product < 0 { -magnitude } else { magnitude };
    i64::try_from(signed).map_err(|_| Error::Overflow)
}

pub fn trunc0_half(value: i64) -> i64 {
    let half = value >> 1;
    if value < 0 && (value & 1) != 0 {
        half + 1
    } else {
        half
    }
}

pub fn attack_power_before_randomisation(
    attacker: &Combatant,
    kind: AttackKind,
    selected_ordinary_1_5x: bool,
    initiating_scale_numerator: i64,
    initiating_scale_denominator: i64,
    combat: Option<&DamageContext<'_>>,
) -> Result<(i64, Trace)> {
    let (mut attack_value, mut attack_trace) = current_attack(attacker, kind, combat)?;
    let mut numerator = initiating_scale_numerator;
    let mut denominator = initiating_scale_denominator;
    if kind == AttackKind::Melee && selected_ordinary_1_5x {
        numerator = 3;
        denominator = 2;
    }
    if denominator <= 0 {
        return Err(Error::InvalidRequest);
    }
    if kind == AttackKind::Melee && (numerator != 1 || denominator != 1) {
        let before = attack_value as i64;
        let scaled = trunc0_ratio(before, numerator, denominator)?;
        let source = if selected_ordinary_1_5x {
            "selected ordinary 1.5x branch".to_string()
        } else {
            format!("initiating attack scale {numerator}/{denominator}")
        };
        attack_trace.step(
            source,
            attack_value,
            scaled as f64,
            "after finalized effective attack; exact rational trunc0",
        );
        attack_value = scaled as f64;
    }
    if matches!(kind, AttackKind::Melee | AttackKind::Counter) && attacker.conditional_bonus != 0 {
        let next = attack_value + attacker.conditional_bonus as f64;
        attack_trace.step(
            "conditional attack contribution",
            attack_value,
            next,
            "already-applicable numeric input; after selected branch; before randomisation",
        );
        attack_value = next;
    }
    attack_trace.result = attack_value;
    Ok((attack_value as i64, attack_trace))
}

fn resolve_attack_against_defence(
    attack_int: i64,
    atk_trace: Trace,
    attacker_name: &str,
    defence_input: i64,
    defence_trace: Trace,
    rng: &mut dyn Roller,
    defence_note: &str,
) -> Result<(i64, Vec<Trace>)> {
    let (rolled, note) = roll_attack(attack_int, rng, STREAM_ATTACK)?;
    let mut roll_trace = Trace::new(format!("{attacker_name}.roll"));
    roll_trace.base = attack_int as f64;
    roll_trace.step(
        "attack randomisation",
        attack_int as f64,
        rolled as f64,
        note,
    );
    roll_trace.result = rolled as f64;

    let mut damage = rolled.checked_sub(defence_input).ok_or(Error::Overflow)?;
    let mut damage_trace = Trace::new("damage");
    damage_trace.base = rolled as f64;
    damage_trace.step(
        "defence subtraction",
        rolled as f64,
        damage as f64,
        format!("{defence_note} {defence_input}"),
    );
    if damage <= 0 {
        if negative_damage_hits(damage, rng, STREAM_CHIP)? {
            damage_trace.step(
                "chip roll",
                damage as f64,
                1.0,
                "negative-damage rule succeeded",
            );
            damage = 1;
        } else {
            damage_trace.step(
                "chip roll",
                damage as f64,
                0.0,
                "negative-damage rule failed",
            );
            damage = 0;
        }
    }
    damage_trace.result = damage as f64;
    Ok((
        damage,
        vec![atk_trace, roll_trace, defence_trace, damage_trace],
    ))
}

pub fn resolve_ranged_attack(
    attacker: &Combatant,
    defender: &Combatant,
    rng: &mut dyn Roller,
    combat: Option<&DamageContext<'_>>,
) -> Result<(i64, Vec<Trace>, i64)> {
    let (attack_int, atk_trace) =
        attack_power_before_randomisation(attacker, AttackKind::Ranged, false, 1, 1, combat)?;
    let modifier_0x1c = effective_modifier_value(attacker, 0x1C, combat)?;
    let channel = if modifier_0x1c != 0 { 2 } else { 1 };
    if attack_int == 0 {
        let mut channel_trace = Trace::new("ranged channel");
        channel_trace.step(
            "ranged received-damage channel",
            channel as f64,
            channel as f64,
            if channel == 2 {
                "modifier 0x1C nonzero"
            } else {
                "ordinary ranged branch"
            },
        );
        channel_trace.result = channel as f64;
        return Ok((0, vec![atk_trace, channel_trace], channel));
    }

    if modifier_0x1c != 0 {
        let (mut defence_input, mut defence_trace) = current_resistance(defender, combat)?;
        defence_trace.step(
            "ranged resistance branch",
            defence_input as f64,
            defence_input as f64,
            "effective modifier 0x1C is nonzero",
        );
        let modifier_0x5f = effective_modifier_value(attacker, 0x5F, combat)?;
        let reduced = defence_input
            .checked_sub(modifier_0x5f)
            .ok_or(Error::Overflow)?;
        defence_trace.step(
            "modifier 0x5F resistance subtraction",
            defence_input as f64,
            reduced as f64,
            "resistance branch before resolver",
        );
        defence_input = reduced;
        defence_trace.result = defence_input as f64;
        let (damage, mut traces) = resolve_attack_against_defence(
            attack_int,
            atk_trace,
            &attacker.name,
            defence_input,
            defence_trace,
            rng,
            "selected defensive input",
        )?;
        let mut channel_trace = Trace::new("ranged channel");
        channel_trace.step(
            "ranged received-damage channel",
            2.0,
            2.0,
            "0x1C resistance branch returns before non-resistance tail",
        );
        channel_trace.result = 2.0;
        traces.push(channel_trace);
        return Ok((damage, traces, 2));
    }

    let (mut defence_input, mut defence_trace) =
        current_defence(defender, AttackKind::Ranged, combat)?;
    defence_trace.step(
        "ordinary ranged-defence branch",
        defence_input as f64,
        defence_input as f64,
        "effective modifier 0x1C is zero",
    );
    let modifier_0x11 = effective_modifier_value(attacker, 0x11, combat)?;
    if modifier_0x11 != 0 {
        let halved = trunc0_half(defence_input);
        defence_trace.step(
            "modifier 0x11 ranged-defence halving",
            defence_input as f64,
            halved as f64,
            "signed truncation toward zero; before 0x4D",
        );
        defence_input = halved;
    }
    let modifier_0x4d = effective_modifier_value(attacker, 0x4D, combat)?;
    let reduced = defence_input
        .checked_sub(modifier_0x4d)
        .ok_or(Error::Overflow)?;
    defence_trace.step(
        "modifier 0x4D ranged-defence subtraction",
        defence_input as f64,
        reduced as f64,
        "non-resistance branch before resolver",
    );
    defence_input = reduced;
    defence_trace.result = defence_input as f64;
    let (mut damage, mut traces) = resolve_attack_against_defence(
        attack_int,
        atk_trace,
        &attacker.name,
        defence_input,
        defence_trace,
        rng,
        "selected defensive input",
    )?;
    let modifier_0x3c = effective_modifier_value(attacker, 0x3C, combat)?;
    let target_resistance = current_resistance(defender, combat)?.0;
    let excess = modifier_0x3c
        .checked_sub(target_resistance)
        .ok_or(Error::Overflow)?
        .max(0);
    let mut post_trace = Trace::new("ranged post-resolver");
    post_trace.base = damage as f64;
    let total = damage.checked_add(excess).ok_or(Error::Overflow)?;
    post_trace.step(
        "modifier 0x3C excess over resistance",
        damage as f64,
        total as f64,
        format!("max(0, {modifier_0x3c} - {target_resistance})"),
    );
    damage = total;
    post_trace.step(
        "ranged received-damage channel",
        1.0,
        1.0,
        "ordinary non-resistance branch",
    );
    post_trace.result = damage as f64;
    traces.push(post_trace);
    Ok((damage, traces, 1))
}

#[allow(clippy::too_many_arguments)] // mirrors Damage.resolve_attack's explicit inputs
pub fn resolve_attack(
    attacker: &Combatant,
    defender: &Combatant,
    kind: AttackKind,
    rng: &mut dyn Roller,
    selected_ordinary_1_5x: bool,
    initiating_scale_numerator: i64,
    initiating_scale_denominator: i64,
    combat: Option<&DamageContext<'_>>,
) -> Result<(i64, Vec<Trace>)> {
    if kind == AttackKind::Ranged {
        let (damage, traces, _) = resolve_ranged_attack(attacker, defender, rng, combat)?;
        return Ok((damage, traces));
    }
    let (attack_int, atk_trace) = attack_power_before_randomisation(
        attacker,
        kind,
        selected_ordinary_1_5x,
        initiating_scale_numerator,
        initiating_scale_denominator,
        combat,
    )?;
    if offensive_disabled(attacker, combat) {
        return Ok((0, vec![atk_trace]));
    }
    let (defence, defence_trace) = current_defence(defender, kind, combat)?;
    resolve_attack_against_defence(
        attack_int,
        atk_trace,
        &attacker.name,
        defence,
        defence_trace,
        rng,
        "effective defence",
    )
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DamageOutcome {
    pub fatal_event: bool,
    pub final_alive: bool,
    pub final_death: bool,
    pub error: Option<String>,
    pub lifecycle: Option<LifecycleOutcome>,
}

pub fn apply_morale_delta(unit: &mut Combatant, delta: i64, suppressed: bool) -> Result<bool> {
    if suppressed {
        return Ok(false);
    }
    let after = unit.morale.checked_add(delta).ok_or(Error::Overflow)?;
    let mut morale = after;
    if after < 0 {
        let step = after
            .checked_neg()
            .and_then(|value| value.checked_mul(10))
            .ok_or(Error::Overflow)?;
        unit.morale_break_accumulator = unit
            .morale_break_accumulator
            .checked_add(step)
            .ok_or(Error::Overflow)?;
        morale = 0;
    }
    unit.morale = morale;
    Ok(true)
}

pub fn adjust_morale(
    unit: &mut Combatant,
    delta: i64,
    combat: Option<&DamageContext<'_>>,
) -> Result<bool> {
    let suppressed =
        has_effective_modifier_semantic(unit, ModifierSemantic::MoraleUnderflowSuppressed, combat);
    apply_morale_delta(unit, delta, suppressed)
}

/// Accounting, remove-on-damage and life subtraction, before fatal resolution.
pub(crate) fn account_damage(unit: &mut Combatant, amount: i64, channel: usize) -> Result<bool> {
    if channel >= unit.damage_received.len() {
        return Err(Error::InvalidRequest);
    }
    let amount = amount.max(0);
    unit.damage_received[channel] = unit.damage_received[channel]
        .checked_add(amount)
        .ok_or(Error::Overflow)?;
    statuses::remove_on_damage(unit);
    let remaining = unit.life.checked_sub(amount).ok_or(Error::Overflow)?;
    unit.life = remaining.max(0);
    Ok(unit.alive && unit.life == 0)
}

pub fn apply_received_damage<F>(
    unit: &mut Combatant,
    amount: i64,
    channel: usize,
    mut death_resolver: Option<F>,
) -> Result<DamageOutcome>
where
    F: FnMut(&mut Combatant) -> std::result::Result<LifecycleOutcome, String>,
{
    let fatal_event = account_damage(unit, amount, channel)?;
    let mut lifecycle: Option<LifecycleOutcome> = None;
    if fatal_event {
        match death_resolver.as_mut() {
            Some(resolver) => match resolver(unit) {
                Ok(outcome) => lifecycle = Some(outcome),
                Err(message) => {
                    unit.alive = false;
                    lifecycle = Some(LifecycleOutcome::resolver_failure(message));
                }
            },
            None => unit.alive = false,
        }
    }
    let final_alive = unit.alive && unit.life > 0;
    let error = lifecycle.as_ref().and_then(|outcome| outcome.error.clone());
    Ok(DamageOutcome {
        fatal_event,
        final_alive,
        final_death: fatal_event && !final_alive,
        error,
        lifecycle,
    })
}

pub fn apply_received_damage_no_resolver(
    unit: &mut Combatant,
    amount: i64,
    channel: usize,
) -> Result<DamageOutcome> {
    apply_received_damage::<fn(&mut Combatant) -> std::result::Result<LifecycleOutcome, String>>(
        unit, amount, channel, None,
    )
}
