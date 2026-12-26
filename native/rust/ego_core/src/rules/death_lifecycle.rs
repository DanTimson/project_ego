use serde_json::{Map, Value};

use crate::combatant::{Combatant, Definition};
use crate::modifier::ModifierSemantic;
use crate::{Error, Result};

use super::auras::{self, AuraBook};
use super::damage::{self, DamageContext, DamageOutcome};
use super::genesis_death_replacement::ReplacementDecision;
use super::world::BattleWorld;

pub const TRANSFER: i64 = 0x49;
pub const REVIVE: i64 = 0x4A;
pub const ROLLBACK: i64 = 0x5A;

#[derive(Clone, Debug, PartialEq)]
pub enum LifecycleEventKind {
    DeathStarted,
    DeathResolutionFailed {
        error: String,
    },
    DeathMorale {
        target: String,
        delta: i64,
        applied: bool,
        morale: i64,
    },
    TransformationReverted {
        definition_id: i64,
    },
    StatusesCleared {
        count: i64,
    },
    Revived {
        life: i64,
    },
    Replaced {
        definition_id: i64,
        tier: i64,
    },
    DeathFinalized {
        battle_owned: bool,
        discarded: bool,
    },
    SideTransferred {
        side: i64,
    },
}

impl LifecycleEventKind {
    pub fn event_name(&self) -> &'static str {
        match self {
            Self::DeathStarted => "death_started",
            Self::DeathResolutionFailed { .. } => "death_resolution_failed",
            Self::DeathMorale { .. } => "death_morale",
            Self::TransformationReverted { .. } => "transformation_reverted",
            Self::StatusesCleared { .. } => "statuses_cleared",
            Self::Revived { .. } => "revived",
            Self::Replaced { .. } => "replaced",
            Self::DeathFinalized { .. } => "death_finalized",
            Self::SideTransferred { .. } => "side_transferred",
        }
    }

    pub fn details(&self) -> Map<String, Value> {
        let mut out = Map::new();
        match self {
            Self::DeathStarted => {}
            Self::DeathResolutionFailed { error } => {
                out.insert("error".into(), Value::String(error.clone()));
            }
            Self::DeathMorale {
                target,
                delta,
                applied,
                morale,
            } => {
                out.insert("target".into(), Value::String(target.clone()));
                out.insert("delta".into(), Value::from(*delta));
                out.insert("applied".into(), Value::Bool(*applied));
                out.insert("morale".into(), Value::from(*morale));
            }
            Self::TransformationReverted { definition_id } => {
                out.insert("definition_id".into(), Value::from(*definition_id));
            }
            Self::StatusesCleared { count } => {
                out.insert("count".into(), Value::from(*count));
            }
            Self::Revived { life } => {
                out.insert("life".into(), Value::from(*life));
            }
            Self::Replaced {
                definition_id,
                tier,
            } => {
                out.insert("definition_id".into(), Value::from(*definition_id));
                out.insert("tier".into(), Value::from(*tier));
            }
            Self::DeathFinalized {
                battle_owned,
                discarded,
            } => {
                out.insert("battle_owned".into(), Value::Bool(*battle_owned));
                out.insert("discarded".into(), Value::Bool(*discarded));
            }
            Self::SideTransferred { side } => {
                out.insert("side".into(), Value::from(*side));
            }
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LifecycleEvent {
    pub unit: String,
    pub kind: LifecycleEventKind,
}

impl LifecycleEvent {
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert(
            "event".into(),
            Value::String(self.kind.event_name().to_string()),
        );
        out.insert("unit".into(), Value::String(self.unit.clone()));
        for (key, value) in self.kind.details() {
            out.insert(key, value);
        }
        Value::Object(out)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LifecycleOutcome {
    pub fatal_event: bool,
    pub final_alive: bool,
    pub branch: String,
    pub transferred: bool,
    pub error: Option<String>,
    pub events: Vec<LifecycleEvent>,
}

impl LifecycleOutcome {
    pub fn resolver_failure(message: String) -> Self {
        Self {
            fatal_event: false,
            final_alive: false,
            branch: String::new(),
            transferred: false,
            error: Some(message),
            events: Vec::new(),
        }
    }
}

/// Whether a fatal event runs the death lifecycle, and with which replacement policy.
#[derive(Clone, Copy)]
pub enum DeathResolver<'a> {
    Disabled,
    Lifecycle(&'a dyn Fn(&Combatant) -> ReplacementDecision),
}

pub fn no_replacement(_unit: &Combatant) -> ReplacementDecision {
    ReplacementDecision::not_applicable()
}

impl Default for DeathResolver<'_> {
    fn default() -> Self {
        Self::Lifecycle(&no_replacement)
    }
}

pub fn runtime_marker(unit: &Combatant, ability: i64) -> bool {
    unit.runtime_status_index(ability).is_some()
}

fn find_side<W: BattleWorld>(world: &W, unit_id: &str) -> Option<i64> {
    world
        .side_ids()
        .into_iter()
        .find(|&side| world.side_units(side).iter().any(|id| id == unit_id))
}

fn unit_event_id(unit: &Combatant) -> String {
    if unit.instance_id.is_empty() {
        unit.name.clone()
    } else {
        unit.instance_id.clone()
    }
}

pub fn transfer_to_opposite_side<W: BattleWorld>(world: &mut W, unit_id: &str) -> Result<bool> {
    let side_ids = world.side_ids();
    let mut source = None;
    for side in &side_ids {
        if world.side_units(*side).iter().any(|id| id == unit_id) {
            source = Some(*side);
            break;
        }
    }
    let Some(source) = source else {
        return Ok(false);
    };
    let Some(target) = side_ids.into_iter().find(|side| *side != source) else {
        return Ok(false);
    };
    world.remove_from_side(source, unit_id);
    if !world.side_units(target).iter().any(|id| id == unit_id) {
        world.add_to_side(target, unit_id);
    }
    Ok(true)
}

pub fn resolve<W: BattleWorld>(
    world: &mut W,
    unit_id: &str,
    replacement_resolver: Option<&dyn Fn(&Combatant) -> ReplacementDecision>,
) -> Result<LifecycleOutcome> {
    let mut events = Vec::new();
    let unit_snapshot = world.unit(unit_id).ok_or(Error::InvalidRequest)?.clone();
    let fatal_unit_id = unit_event_id(&unit_snapshot);
    events.push(LifecycleEvent {
        unit: fatal_unit_id.clone(),
        kind: LifecycleEventKind::DeathStarted,
    });
    let original_side = find_side(world, unit_id);
    let position = world.unit_position(unit_id);
    let position_contained = position.is_some_and(|hex| world.field().contains(hex));
    if position_contained {
        let position = position.unwrap();
        if let Some(unit) = world.unit_mut(unit_id) {
            unit.last_position = Some(position);
        }
    }

    let transfer_marker = runtime_marker(&unit_snapshot, TRANSFER);
    let revive_marker = runtime_marker(&unit_snapshot, REVIVE);
    let rollback_marker = runtime_marker(&unit_snapshot, ROLLBACK);
    let decision = match replacement_resolver {
        Some(resolver) => resolver(world.unit(unit_id).ok_or(Error::InvalidRequest)?),
        None => ReplacementDecision::not_applicable(),
    };
    let decision_status = decision.status.clone();
    let mut replacement_error = String::new();
    if !revive_marker {
        if !matches!(
            decision_status.as_str(),
            "not_applicable" | "resolved" | "unresolved"
        ) {
            replacement_error = "death replacement resolver returned an invalid decision".into();
        } else if decision_status == "unresolved" {
            replacement_error = decision
                .error
                .clone()
                .unwrap_or_else(|| "applicable death replacement was unresolved".into());
        } else if decision_status == "resolved" && decision.definition.is_none() {
            replacement_error = "resolved death replacement has no definition".into();
        }
    }
    if !replacement_error.is_empty() {
        if let Some(unit) = world.unit_mut(unit_id) {
            unit.life = 0;
            unit.alive = false;
        }
        if position_contained {
            world.remove_occupant(position.unwrap());
        }
        events.push(LifecycleEvent {
            unit: fatal_unit_id,
            kind: LifecycleEventKind::DeathResolutionFailed {
                error: replacement_error.clone(),
            },
        });
        return Ok(LifecycleOutcome {
            fatal_event: true,
            final_alive: false,
            branch: "invalid_replacement".to_string(),
            transferred: false,
            error: Some(replacement_error),
            events,
        });
    }

    // Morale reacts to a fatal event only after its lifecycle can complete.
    if position_contained && let Some(side_id) = original_side {
        let position = position.unwrap();
        for adjacent_id in world.adjacent_occupants(position) {
            if adjacent_id == unit_id {
                continue;
            }
            let Some(adjacent) = world.unit(&adjacent_id) else {
                continue;
            };
            if !adjacent.alive || adjacent.life <= 0 {
                continue;
            }
            let target_label = unit_event_id(adjacent);
            let delta = if world
                .side_units(side_id)
                .iter()
                .any(|id| id == &adjacent_id)
            {
                -1
            } else {
                1
            };
            let suppressed = {
                let adjacent = world.unit(&adjacent_id).ok_or(Error::InvalidRequest)?;
                let context = DamageContext {
                    pipeline: world.pipeline(),
                    environment: Some(&*world),
                };
                damage::has_effective_modifier_semantic(
                    adjacent,
                    ModifierSemantic::MoraleUnderflowSuppressed,
                    Some(&context),
                )
            };
            let applied = {
                let adjacent = world.unit_mut(&adjacent_id).ok_or(Error::InvalidRequest)?;
                damage::apply_morale_delta(adjacent, delta, suppressed)?
            };
            let morale = world
                .unit(&adjacent_id)
                .map(|unit| unit.morale)
                .unwrap_or(0);
            events.push(LifecycleEvent {
                unit: fatal_unit_id.clone(),
                kind: LifecycleEventKind::DeathMorale {
                    target: target_label,
                    delta,
                    applied,
                    morale,
                },
            });
        }
    }

    if rollback_marker {
        let original = world
            .unit(unit_id)
            .ok_or(Error::InvalidRequest)?
            .original_definition
            .clone();
        if !original.is_empty() {
            {
                let unit = world.unit_mut(unit_id).ok_or(Error::InvalidRequest)?;
                unit.restore_definition(&original);
                unit.original_definition = Definition::default();
            }
            let contribution = {
                let unit = world.unit(unit_id).ok_or(Error::InvalidRequest)?;
                world.speed_contribution(unit)
            };
            let restored_speed = {
                let unit = world.unit(unit_id).ok_or(Error::InvalidRequest)?;
                unit.activation
                    .effective_speed(unit.speed, contribution)?
                    .value
            };
            let definition_id = {
                let unit = world.unit_mut(unit_id).ok_or(Error::InvalidRequest)?;
                let movement = unit.movement_remaining().min(restored_speed);
                unit.set_movement_remaining(movement);
                let ammo = unit.ammo().min(unit.ammo_base);
                unit.set_ammo(ammo);
                unit.definition_id
            };
            events.push(LifecycleEvent {
                unit: fatal_unit_id.clone(),
                kind: LifecycleEventKind::TransformationReverted { definition_id },
            });
        }
    }

    let cleared = {
        let unit = world.unit_mut(unit_id).ok_or(Error::InvalidRequest)?;
        let count = unit.statuses.len() as i64;
        unit.statuses.clear();
        count
    };
    events.push(LifecycleEvent {
        unit: fatal_unit_id.clone(),
        kind: LifecycleEventKind::StatusesCleared { count: cleared },
    });

    let mut branch = "final";
    if revive_marker {
        branch = "revived";
        let life = {
            let unit = world.unit_mut(unit_id).ok_or(Error::InvalidRequest)?;
            unit.life = unit.life_base;
            unit.morale_break_accumulator = 0;
            unit.alive = true;
            unit.discarded = false;
            unit.life
        };
        events.push(LifecycleEvent {
            unit: fatal_unit_id.clone(),
            kind: LifecycleEventKind::Revived { life },
        });
    } else if decision_status == "resolved" {
        branch = "replaced";
        let definition = decision.definition.clone().ok_or(Error::InvalidRequest)?;
        let replacement_id = decision.definition_id;
        let original_tier = {
            let unit = world.unit(unit_id).ok_or(Error::InvalidRequest)?;
            decision.tier.unwrap_or(unit.tier)
        };
        let normalized = definition.normalize(replacement_id);
        {
            let unit = world.unit_mut(unit_id).ok_or(Error::InvalidRequest)?;
            unit.restore_definition(&normalized);
            unit.original_definition = Definition::default();
            unit.life = unit.life_base;
            unit.set_stamina(unit.stamina_base);
            unit.set_ammo(unit.ammo_base);
            unit.morale = unit.morale_base;
            unit.morale_break_accumulator = 0;
            unit.alive = true;
            unit.discarded = false;
        }
        events.push(LifecycleEvent {
            unit: fatal_unit_id.clone(),
            kind: LifecycleEventKind::Replaced {
                definition_id: replacement_id,
                tier: original_tier,
            },
        });
    } else {
        {
            let unit = world.unit_mut(unit_id).ok_or(Error::InvalidRequest)?;
            unit.life = 0;
            unit.alive = false;
        }
        if position_contained {
            world.remove_occupant(position.unwrap());
        }
        let battle_owned = world
            .unit(unit_id)
            .map(|unit| unit.battle_owned)
            .unwrap_or(false);
        if battle_owned {
            if let Some(unit) = world.unit_mut(unit_id) {
                unit.discarded = true;
            }
            if let Some(side) = original_side {
                world.remove_from_side(side, unit_id);
            }
        }
        let discarded = world
            .unit(unit_id)
            .map(|unit| unit.discarded)
            .unwrap_or(false);
        events.push(LifecycleEvent {
            unit: fatal_unit_id.clone(),
            kind: LifecycleEventKind::DeathFinalized {
                battle_owned,
                discarded,
            },
        });
    }

    let battle_owned = world
        .unit(unit_id)
        .map(|unit| unit.battle_owned)
        .unwrap_or(false);
    let mut transferred = false;
    if transfer_marker && !(branch == "final" && battle_owned) {
        transferred = transfer_to_opposite_side(world, unit_id)?;
        if transferred {
            let side = find_side(world, unit_id).ok_or(Error::InvalidRequest)?;
            events.push(LifecycleEvent {
                unit: fatal_unit_id.clone(),
                kind: LifecycleEventKind::SideTransferred { side },
            });
        }
    }

    let final_alive = world
        .unit(unit_id)
        .is_some_and(|unit| unit.alive && unit.life > 0);
    Ok(LifecycleOutcome {
        fatal_event: true,
        final_alive,
        branch: branch.to_string(),
        transferred,
        error: None,
        events,
    })
}

/// World-level central received-damage sink. Mirrors `Damage.apply_received_damage`
/// while resolving fatal events against the same world.
pub fn apply_damage_world<W: BattleWorld>(
    world: &mut W,
    unit_id: &str,
    amount: i64,
    channel: usize,
    death: DeathResolver<'_>,
) -> Result<DamageOutcome> {
    let fatal_event = {
        let unit = world.unit_mut(unit_id).ok_or(Error::InvalidRequest)?;
        damage::account_damage(unit, amount, channel)?
    };
    let mut lifecycle: Option<LifecycleOutcome> = None;
    if fatal_event {
        match death {
            DeathResolver::Disabled => {
                if let Some(unit) = world.unit_mut(unit_id) {
                    unit.alive = false;
                }
            }
            DeathResolver::Lifecycle(resolver) => {
                lifecycle = Some(resolve(world, unit_id, Some(resolver))?);
            }
        }
    }
    let (final_alive, error) = {
        let unit = world.unit(unit_id).ok_or(Error::InvalidRequest)?;
        let final_alive = unit.alive && unit.life > 0;
        let error = lifecycle.as_ref().and_then(|outcome| outcome.error.clone());
        (final_alive, error)
    };
    Ok(DamageOutcome {
        fatal_event,
        final_alive,
        final_death: fatal_event && !final_alive,
        error,
        lifecycle,
    })
}

pub fn has_scenario_final_details(unit: &Combatant) -> bool {
    unit.definition_id != 0
        || unit.tier != 1
        || unit.battle_owned
        || unit.discarded
        || unit.morale_break_accumulator != 0
        || unit.last_position.is_some()
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScenarioFinalDetails {
    pub side: Option<i64>,
    pub definition_id: i64,
    pub content_id: String,
    pub tier: i64,
    pub morale: i64,
    pub ammo: i64,
    pub morale_break_accumulator: i64,
    pub damage_received: [i64; 4],
    pub battle_owned: bool,
    pub discarded: bool,
}

impl ScenarioFinalDetails {
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert(
            "side".into(),
            self.side.map(Value::from).unwrap_or(Value::Null),
        );
        out.insert("definition_id".into(), Value::from(self.definition_id));
        out.insert("content_id".into(), Value::String(self.content_id.clone()));
        out.insert("tier".into(), Value::from(self.tier));
        out.insert("morale".into(), Value::from(self.morale));
        out.insert("ammo".into(), Value::from(self.ammo));
        out.insert(
            "morale_break_accumulator".into(),
            Value::from(self.morale_break_accumulator),
        );
        out.insert(
            "damage_received".into(),
            Value::Array(
                self.damage_received
                    .iter()
                    .map(|v| Value::from(*v))
                    .collect(),
            ),
        );
        out.insert("battle_owned".into(), Value::Bool(self.battle_owned));
        out.insert("discarded".into(), Value::Bool(self.discarded));
        Value::Object(out)
    }
}

pub fn scenario_final_details(unit: &Combatant, side: Option<i64>) -> ScenarioFinalDetails {
    ScenarioFinalDetails {
        side,
        definition_id: unit.definition_id,
        content_id: unit.content_id.clone(),
        tier: unit.tier,
        morale: unit.morale,
        ammo: unit.ammo(),
        morale_break_accumulator: unit.morale_break_accumulator,
        damage_received: unit.damage_received,
        battle_owned: unit.battle_owned,
        discarded: unit.discarded,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuraUpkeepOutcome {
    pub totals: std::collections::BTreeMap<String, i64>,
    pub lifecycle: Option<LifecycleOutcome>,
    pub fell: bool,
}

/// Existing aura upkeep. Status duration is intentionally absent.
pub fn apply_aura_upkeep<W: BattleWorld>(
    world: &mut W,
    unit_id: &str,
    book: &AuraBook,
    death: DeathResolver<'_>,
) -> Result<Option<AuraUpkeepOutcome>> {
    let was_alive = world.unit(unit_id).ok_or(Error::InvalidRequest)?.alive;
    if !was_alive {
        return Ok(None);
    }
    let (totals, _) = {
        let unit = world.unit(unit_id).ok_or(Error::InvalidRequest)?;
        auras::tick_for(unit, book, &*world)?
    };
    if totals.is_empty() {
        return Ok(None);
    }
    {
        let unit = world.unit_mut(unit_id).ok_or(Error::InvalidRequest)?;
        auras::apply_tick(unit, &totals)?;
    }
    let alive_now = world.unit(unit_id).ok_or(Error::InvalidRequest)?.alive;
    let mut lifecycle = None;
    let mut fell = false;
    if was_alive && !alive_now {
        match death {
            DeathResolver::Disabled => {
                fell = true;
            }
            DeathResolver::Lifecycle(resolver) => {
                let outcome = resolve(world, unit_id, Some(resolver))?;
                if !outcome.final_alive {
                    fell = true;
                }
                lifecycle = Some(outcome);
            }
        }
    }
    Ok(Some(AuraUpkeepOutcome {
        totals,
        lifecycle,
        fell,
    }))
}
