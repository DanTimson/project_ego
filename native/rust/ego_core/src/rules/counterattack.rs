use crate::combatant::{AttackKind, Combatant};
use crate::trace::Trace;
use crate::{Error, Result};

use super::Roller;
use super::damage::{self, DamageContext};
use super::death_lifecycle::{self, DeathResolver, LifecycleEvent};
use super::world::BattleWorld;
use crate::modifier::ModifierSemantic;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoCounter {
    None,
    Dead,
    Ranged,
    NoStat,
    Exhausted,
    Resting,
    CannotFight,
    Evaded,
}

impl NoCounter {
    pub fn code(self) -> i64 {
        self as i64
    }

    pub fn reason_text(self) -> &'static str {
        match self {
            Self::None => "counterattacked",
            Self::Dead => "defender is down",
            Self::Ranged => "ranged attacks are not answered",
            Self::NoStat => "no counterattack value",
            Self::Exhausted => "at 0 stamina a unit does not counterattack",
            Self::Resting => "resting forgoes counterattacks",
            Self::CannotFight => "Не сражается",
            Self::Evaded => "the attacker avoided it",
        }
    }
}

pub const EVASIVE: [&str; 2] = ["Ловкость", "Касание вампира"];
pub const COUNTER_SUPPRESSED_RIDERS: [&str; 1] = ["Смертельное касание"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderKind {
    Attack,
    Counter,
}

impl OrderKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Attack => "attack",
            Self::Counter => "counter",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitState {
    pub alive: bool,
    pub life: i64,
    pub stamina: i64,
    pub ammo: i64,
    pub action_spent: bool,
    pub movement_remaining: i64,
    pub steps_this_round: i64,
}

impl UnitState {
    pub fn of(unit: &Combatant) -> Self {
        Self {
            alive: unit.alive,
            life: unit.life,
            stamina: unit.stamina(),
            ammo: unit.ammo(),
            action_spent: unit.action_spent(),
            movement_remaining: unit.movement_remaining(),
            steps_this_round: unit.steps_this_round(),
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        let mut out = serde_json::Map::new();
        out.insert("alive".into(), serde_json::Value::Bool(self.alive));
        out.insert("life".into(), serde_json::Value::from(self.life));
        out.insert("stamina".into(), serde_json::Value::from(self.stamina));
        out.insert("ammo".into(), serde_json::Value::from(self.ammo));
        out.insert(
            "action_spent".into(),
            serde_json::Value::Bool(self.action_spent),
        );
        out.insert(
            "movement_remaining".into(),
            serde_json::Value::from(self.movement_remaining),
        );
        out.insert(
            "steps_this_round".into(),
            serde_json::Value::from(self.steps_this_round),
        );
        serde_json::Value::Object(out)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExchangeObservation {
    pub before: Vec<(String, UnitState)>,
    pub after: Vec<(String, UnitState)>,
}

impl ExchangeObservation {
    pub fn to_json(&self) -> serde_json::Value {
        let map = |entries: &[(String, UnitState)]| {
            let mut out = serde_json::Map::new();
            for (id, state) in entries {
                out.insert(id.clone(), state.to_json());
            }
            serde_json::Value::Object(out)
        };
        let mut out = serde_json::Map::new();
        out.insert("before".into(), map(&self.before));
        out.insert("after".into(), map(&self.after));
        serde_json::Value::Object(out)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Exchange {
    pub attack_damage: i64,
    pub ordinary_attack_damage: i64,
    pub primary_melee_charge: Option<i64>,
    pub counter_damage: i64,
    pub countered: bool,
    pub counter_first: bool,
    pub reason: NoCounter,
    pub attacker_fatal_event: bool,
    pub defender_fatal_event: bool,
    pub attacker_died: bool,
    pub defender_died: bool,
    pub runtime_error: String,
    pub traces: Vec<Trace>,
    pub observations: Vec<ExchangeObservation>,
    pub order: Vec<(OrderKind, i64)>,
    /// Structured lifecycle events, in resolution order (new ownership seam).
    pub events: Vec<LifecycleEvent>,
}

impl Default for Exchange {
    fn default() -> Self {
        Self {
            attack_damage: 0,
            ordinary_attack_damage: 0,
            primary_melee_charge: None,
            counter_damage: 0,
            countered: false,
            counter_first: false,
            reason: NoCounter::None,
            attacker_fatal_event: false,
            defender_fatal_event: false,
            attacker_died: false,
            defender_died: false,
            runtime_error: String::new(),
            traces: Vec::new(),
            observations: Vec::new(),
            order: Vec::new(),
            events: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExchangeAction {
    pub initiating_attack_scale_numerator: Option<i64>,
    pub initiating_attack_scale_denominator: Option<i64>,
}

pub fn why_no_counter(
    defender: &Combatant,
    attacker: &Combatant,
    kind: AttackKind,
    combat: Option<&DamageContext<'_>>,
) -> NoCounter {
    if kind != AttackKind::Melee {
        return NoCounter::Ranged;
    }
    if !defender.alive || defender.life <= 0 {
        return NoCounter::Dead;
    }
    if damage::has_effective_modifier_semantic(
        defender,
        ModifierSemantic::MeleeExchangeSuppressed,
        combat,
    ) || defender.has_flag("Не сражается")
    {
        return NoCounter::CannotFight;
    }
    if defender.counter_attack <= 0 {
        return NoCounter::NoStat;
    }
    if defender.stamina() <= 0 {
        return NoCounter::Exhausted;
    }
    if defender.resting() {
        return NoCounter::Resting;
    }
    for flag in EVASIVE {
        if attacker.has_flag(flag) {
            return NoCounter::Evaded;
        }
    }
    NoCounter::None
}

pub fn will_counter(
    defender: &Combatant,
    attacker: &Combatant,
    kind: AttackKind,
    combat: Option<&DamageContext<'_>>,
) -> bool {
    why_no_counter(defender, attacker, kind, combat) == NoCounter::None
}

pub fn strikes_first(defender: &Combatant, attacker: &Combatant) -> bool {
    defender.has_flag("Первый удар") && !attacker.has_flag("Первый удар")
}

pub fn morale_kill_share(kind: AttackKind) -> f64 {
    if kind == AttackKind::Melee { 1.0 } else { 0.5 }
}

pub fn rider_fires(ability_name: &str, kind: AttackKind) -> bool {
    !(kind == AttackKind::Counter && COUNTER_SUPPRESSED_RIDERS.contains(&ability_name))
}

fn observation(
    world: &impl BattleWorld,
    attacker_id: &str,
    defender_id: &str,
    before: (UnitState, UnitState),
) -> Result<ExchangeObservation> {
    let attacker = world.unit(attacker_id).ok_or(Error::InvalidRequest)?;
    let defender = world.unit(defender_id).ok_or(Error::InvalidRequest)?;
    let attacker_after = UnitState::of(attacker);
    let defender_after = UnitState::of(defender);
    Ok(ExchangeObservation {
        before: vec![
            (attacker.instance_id.clone(), before.0),
            (defender.instance_id.clone(), before.1),
        ],
        after: vec![
            (attacker.instance_id.clone(), attacker_after),
            (defender.instance_id.clone(), defender_after),
        ],
    })
}

#[allow(clippy::too_many_arguments)] // mirrors the reference exchange primitive
fn do_attack<W: BattleWorld>(
    world: &mut W,
    rng: &mut dyn Roller,
    attacker_id: &str,
    defender_id: &str,
    kind: AttackKind,
    action: Option<&ExchangeAction>,
    primary_melee_charge: Option<i64>,
    ex: &mut Exchange,
    death: DeathResolver<'_>,
) -> Result<()> {
    let before = {
        let attacker = world.unit(attacker_id).ok_or(Error::InvalidRequest)?;
        let defender = world.unit(defender_id).ok_or(Error::InvalidRequest)?;
        (UnitState::of(attacker), UnitState::of(defender))
    };
    let mut scale_numerator = 1;
    let mut scale_denominator = 1;
    if let Some(action) = action
        && let Some(numerator) = action.initiating_attack_scale_numerator
    {
        scale_numerator = numerator;
        scale_denominator = action.initiating_attack_scale_denominator.unwrap_or(0);
    }
    let (ordinary_damage, mut traces, ranged_channel) = if kind == AttackKind::Ranged {
        let result = {
            let attacker = world.unit(attacker_id).ok_or(Error::InvalidRequest)?;
            let defender = world.unit(defender_id).ok_or(Error::InvalidRequest)?;
            let context = DamageContext {
                pipeline: world.pipeline(),
                environment: Some(&*world),
            };
            damage::resolve_ranged_attack(attacker, defender, rng, Some(&context))?
        };
        (result.0, result.1, result.2)
    } else {
        let result = {
            let attacker = world.unit(attacker_id).ok_or(Error::InvalidRequest)?;
            let defender = world.unit(defender_id).ok_or(Error::InvalidRequest)?;
            let context = DamageContext {
                pipeline: world.pipeline(),
                environment: Some(&*world),
            };
            damage::resolve_attack(
                attacker,
                defender,
                kind,
                rng,
                false,
                scale_numerator,
                scale_denominator,
                Some(&context),
            )?
        };
        (result.0, result.1, 0)
    };
    ex.ordinary_attack_damage = ordinary_damage;
    let mut damage = ordinary_damage;
    if kind == AttackKind::Melee && primary_melee_charge.is_some() {
        let charge = primary_melee_charge.unwrap_or(0).max(0);
        ex.primary_melee_charge = Some(charge);
        let combined = ordinary_damage.checked_add(charge).ok_or(Error::Overflow)?;
        let defender_life = world
            .unit(defender_id)
            .ok_or(Error::InvalidRequest)?
            .life
            .max(0);
        damage = combined.min(defender_life);
        let mut combined_trace = Trace::new("primary melee combined damage");
        combined_trace.base = ordinary_damage as f64;
        combined_trace.step(
            "command-entry charge consumption",
            ordinary_damage as f64,
            combined as f64,
            "initiating primary melee; flat, unrandomized, undefended",
        );
        if damage != combined {
            combined_trace.step(
                "target-life cap",
                combined as f64,
                damage as f64,
                "current target life",
            );
        }
        combined_trace.result = damage as f64;
        traces.push(combined_trace);
    }
    ex.attack_damage = damage;
    ex.traces.extend(traces);
    ex.order.push((OrderKind::Attack, damage));
    let outcome = death_lifecycle::apply_damage_world(
        world,
        defender_id,
        damage,
        if kind == AttackKind::Ranged {
            ranged_channel as usize
        } else {
            0
        },
        death,
    )?;
    ex.defender_fatal_event = outcome.fatal_event;
    ex.defender_died = outcome.final_death;
    ex.runtime_error = outcome.error.clone().unwrap_or_default();
    if let Some(lifecycle) = outcome.lifecycle {
        ex.events.extend(lifecycle.events);
    }
    ex.observations
        .push(observation(world, attacker_id, defender_id, before)?);
    Ok(())
}

fn do_counter<W: BattleWorld>(
    world: &mut W,
    rng: &mut dyn Roller,
    attacker_id: &str,
    defender_id: &str,
    ex: &mut Exchange,
    death: DeathResolver<'_>,
) -> Result<()> {
    let before = {
        let attacker = world.unit(attacker_id).ok_or(Error::InvalidRequest)?;
        let defender = world.unit(defender_id).ok_or(Error::InvalidRequest)?;
        (UnitState::of(attacker), UnitState::of(defender))
    };
    let (counter_damage, traces) = {
        let attacker = world.unit(attacker_id).ok_or(Error::InvalidRequest)?;
        let defender = world.unit(defender_id).ok_or(Error::InvalidRequest)?;
        let context = DamageContext {
            pipeline: world.pipeline(),
            environment: Some(&*world),
        };
        damage::resolve_attack(
            defender,
            attacker,
            AttackKind::Counter,
            rng,
            false,
            1,
            1,
            Some(&context),
        )?
    };
    ex.counter_damage = counter_damage;
    ex.traces.extend(traces);
    ex.order.push((OrderKind::Counter, counter_damage));
    let outcome =
        death_lifecycle::apply_damage_world(world, attacker_id, counter_damage, 0, death)?;
    ex.attacker_fatal_event = outcome.fatal_event;
    ex.attacker_died = outcome.final_death;
    ex.runtime_error = outcome.error.clone().unwrap_or_default();
    if let Some(lifecycle) = outcome.lifecycle {
        ex.events.extend(lifecycle.events);
    }
    ex.observations
        .push(observation(world, attacker_id, defender_id, before)?);
    Ok(())
}

/// Resolve an attack and any retaliation, in the correct order.
#[allow(clippy::too_many_arguments)] // mirrors Counterattack.resolve's explicit inputs
pub fn resolve<W: BattleWorld>(
    world: &mut W,
    rng: &mut dyn Roller,
    attacker_id: &str,
    defender_id: &str,
    kind: AttackKind,
    action: Option<&ExchangeAction>,
    primary_melee_charge: Option<i64>,
    death: DeathResolver<'_>,
) -> Result<Exchange> {
    let (reason, counter_first) = {
        let attacker = world.unit(attacker_id).ok_or(Error::InvalidRequest)?;
        let defender = world.unit(defender_id).ok_or(Error::InvalidRequest)?;
        let context = DamageContext {
            pipeline: world.pipeline(),
            environment: Some(&*world),
        };
        let reason = why_no_counter(defender, attacker, kind, Some(&context));
        let counter_first = reason == NoCounter::None && strikes_first(defender, attacker);
        (reason, counter_first)
    };
    let mut exchange = Exchange {
        reason,
        countered: reason == NoCounter::None,
        counter_first,
        ..Exchange::default()
    };
    if exchange.counter_first {
        do_counter(world, rng, attacker_id, defender_id, &mut exchange, death)?;
        let attacker_alive = world
            .unit(attacker_id)
            .is_some_and(|unit| unit.alive && unit.life > 0);
        if attacker_alive {
            do_attack(
                world,
                rng,
                attacker_id,
                defender_id,
                kind,
                action,
                primary_melee_charge,
                &mut exchange,
                death,
            )?;
        }
    } else {
        do_attack(
            world,
            rng,
            attacker_id,
            defender_id,
            kind,
            action,
            primary_melee_charge,
            &mut exchange,
            death,
        )?;
        let defender_alive = world.unit(defender_id).is_some_and(|unit| unit.alive);
        if exchange.countered && !exchange.defender_fatal_event && defender_alive {
            do_counter(world, rng, attacker_id, defender_id, &mut exchange, death)?;
        } else if exchange.countered {
            exchange.countered = false;
            exchange.reason = NoCounter::Dead;
        }
    }
    Ok(exchange)
}
