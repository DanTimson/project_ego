use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::combatant::Combatant;
use crate::modifier::{Modifier, gd_int, gd_string};
use crate::spatial::Spatial;
use crate::trace::Trace;
use crate::{Error, Hex, Result};

use super::world::AuraWorld;
use crate::rules::statuses::{numeric_stat, set_numeric_stat};

const NO_POS: Hex = Hex(1 << 30, 1 << 30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Adjacent,
    Battlefield,
    SelfOnly,
}

impl Scope {
    pub fn name(self) -> &'static str {
        match self {
            Self::Adjacent => "ADJACENT",
            Self::Battlefield => "BATTLEFIELD",
            Self::SelfOnly => "SELF",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "ADJACENT" => Some(Self::Adjacent),
            "BATTLEFIELD" => Some(Self::Battlefield),
            "SELF" => Some(Self::SelfOnly),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Ally,
    Enemy,
    All,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ally => "ALLY",
            Self::Enemy => "ENEMY",
            Self::All => "ALL",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "ALLY" => Some(Self::Ally),
            "ENEMY" => Some(Self::Enemy),
            "ALL" => Some(Self::All),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stacking {
    Cumulative,
    Maximum,
}

impl Stacking {
    pub fn name(self) -> &'static str {
        match self {
            Self::Cumulative => "CUMULATIVE",
            Self::Maximum => "MAXIMUM",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "CUMULATIVE" => Some(Self::Cumulative),
            "MAXIMUM" => Some(Self::Maximum),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Aura {
    pub id: String,
    pub name: String,
    pub scope: Scope,
    pub affects: Side,
    pub stacking: Stacking,
    pub power: i64,
    pub modifiers: Vec<Modifier>,
    pub tick: BTreeMap<String, i64>,
    pub only_subtypes: Vec<String>,
    pub except_subtypes: Vec<String>,
    /// Stable battle-instance identity of the projecting unit.
    pub source: String,
}

impl Default for Aura {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            scope: Scope::Adjacent,
            affects: Side::Ally,
            stacking: Stacking::Maximum,
            power: 0,
            modifiers: Vec::new(),
            tick: BTreeMap::new(),
            only_subtypes: Vec::new(),
            except_subtypes: Vec::new(),
            source: String::new(),
        }
    }
}

impl Aura {
    pub fn from_dict(specification: &Value, source: &str) -> std::result::Result<Self, String> {
        let Value::Object(map) = specification else {
            return Err("aura must be an object".into());
        };
        let id = map
            .get("id")
            .map(gd_string)
            .ok_or_else(|| "aura requires an id".to_string())?;
        let name = map.get("name").map_or_else(|| id.clone(), gd_string);
        let scope_name = map
            .get("scope")
            .map_or_else(|| "ADJACENT".to_string(), gd_string);
        let scope = Scope::from_name(&scope_name)
            .ok_or_else(|| format!("unknown aura scope '{scope_name}'"))?;
        let affects_name = map
            .get("affects")
            .map_or_else(|| "ALLY".to_string(), gd_string);
        let affects = Side::from_name(&affects_name)
            .ok_or_else(|| format!("unknown aura affects '{affects_name}'"))?;
        let stacking_name = map
            .get("stacking")
            .map_or_else(|| "MAXIMUM".to_string(), gd_string);
        let stacking = Stacking::from_name(&stacking_name)
            .ok_or_else(|| format!("unknown aura stacking '{stacking_name}'"))?;
        let power = map.get("power").map_or(0, |value| gd_int(value, 0));
        let tick = match map.get("tick") {
            None | Some(Value::Null) => BTreeMap::new(),
            Some(Value::Object(entries)) => entries
                .iter()
                .map(|(key, value)| (key.clone(), gd_int(value, 0)))
                .collect(),
            Some(_) => return Err("aura tick must be an object".into()),
        };
        let string_list = |key: &str| -> std::result::Result<Vec<String>, String> {
            match map.get(key) {
                None | Some(Value::Null) => Ok(Vec::new()),
                Some(Value::Array(items)) => Ok(items.iter().map(gd_string).collect()),
                Some(_) => Err(format!("aura {key} must be an array")),
            }
        };
        let only_subtypes = string_list("only_subtypes")?;
        let except_subtypes = string_list("except_subtypes")?;
        let mut modifiers = Vec::new();
        match map.get("modifiers") {
            None | Some(Value::Null) => {}
            Some(Value::Array(items)) => {
                for item in items {
                    modifiers.push(Modifier::from_dict(item, power, &name)?);
                }
            }
            Some(_) => return Err("aura modifiers must be an array".into()),
        }
        Ok(Self {
            id,
            name,
            scope,
            affects,
            stacking,
            power,
            modifiers,
            tick,
            only_subtypes,
            except_subtypes,
            source: source.to_string(),
        })
    }

    pub fn to_dict(&self) -> Value {
        let mut out = Map::new();
        out.insert("id".into(), Value::String(self.id.clone()));
        out.insert("name".into(), Value::String(self.name.clone()));
        out.insert("scope".into(), Value::String(self.scope.name().to_string()));
        out.insert(
            "affects".into(),
            Value::String(self.affects.name().to_string()),
        );
        out.insert(
            "stacking".into(),
            Value::String(self.stacking.name().to_string()),
        );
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
        out.insert(
            "only_subtypes".into(),
            Value::Array(
                self.only_subtypes
                    .iter()
                    .cloned()
                    .map(Value::String)
                    .collect(),
            ),
        );
        out.insert(
            "except_subtypes".into(),
            Value::Array(
                self.except_subtypes
                    .iter()
                    .cloned()
                    .map(Value::String)
                    .collect(),
            ),
        );
        out.insert(
            "modifiers".into(),
            Value::Array(self.modifiers.iter().map(Modifier::to_dict).collect()),
        );
        Value::Object(out)
    }

    fn label(&self) -> String {
        if self.name.is_empty() {
            self.id.clone()
        } else {
            self.name.clone()
        }
    }

    fn reaches<W: AuraWorld + ?Sized>(
        &self,
        target: &Combatant,
        source_id: &str,
        source_hex: Hex,
        target_hex: Hex,
        world: &W,
    ) -> bool {
        if world.unit(source_id).is_some_and(|source| !source.alive) {
            return false;
        }
        let source_is_target = !source_id.is_empty() && target.instance_id == source_id;
        if source_is_target && self.scope != Scope::SelfOnly {
            return false;
        }
        if !self.only_subtypes.is_empty() {
            let matched = self
                .only_subtypes
                .iter()
                .any(|subtype| target.has_subtype(subtype));
            if !matched {
                return false;
            }
        }
        for subtype in &self.except_subtypes {
            if target.has_subtype(subtype) {
                return false;
            }
        }
        match self.scope {
            Scope::Battlefield => true,
            Scope::SelfOnly => source_is_target,
            Scope::Adjacent => {
                let field = world.field();
                if !field.contains(source_hex) || !field.contains(target_hex) {
                    return false;
                }
                Spatial::distance(source_hex, target_hex) == 1
            }
        }
    }
}

/// Ordered aura storage keyed by source unit identity (GDScript dictionary order).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AuraBook {
    pub sources: Vec<(String, Vec<Aura>)>,
}

impl AuraBook {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.sources.is_empty()
    }

    fn with_source(source: &str, mut aura: Aura) -> Aura {
        if aura.source.is_empty() {
            aura.source = source.to_string();
        }
        aura
    }

    pub fn set(&mut self, source: &str, auras: Vec<Aura>) {
        let auras = auras
            .into_iter()
            .map(|aura| Self::with_source(source, aura))
            .collect::<Vec<_>>();
        if let Some(entry) = self.sources.iter_mut().find(|(key, _)| key == source) {
            entry.1 = auras;
        } else {
            self.sources.push((source.to_string(), auras));
        }
    }

    pub fn push(&mut self, source: &str, aura: Aura) {
        let aura = Self::with_source(source, aura);
        if let Some(entry) = self.sources.iter_mut().find(|(key, _)| key == source) {
            entry.1.push(aura);
        } else {
            self.sources.push((source.to_string(), vec![aura]));
        }
    }

    pub fn get(&self, source: &str) -> Option<&[Aura]> {
        self.sources
            .iter()
            .find(|(key, _)| key == source)
            .map(|(_, auras)| auras.as_slice())
    }
}

fn side_matches(aura: &Aura, source_side: Option<i64>, target_side: Option<i64>) -> bool {
    if aura.affects == Side::All {
        return true;
    }
    let same = source_side.is_some() && source_side == target_side;
    if aura.affects == Side::Ally {
        same
    } else {
        !same
    }
}

pub fn collect<'a, W: AuraWorld + ?Sized>(
    unit: &Combatant,
    book: &'a AuraBook,
    world: &W,
    proposed_position: Option<Hex>,
) -> Vec<&'a Aura> {
    let target_hex = proposed_position
        .or_else(|| world.unit_position(&unit.instance_id))
        .unwrap_or(NO_POS);
    let target_side = world.side_of(&unit.instance_id);
    let mut out = Vec::new();
    for (source_key, auras) in &book.sources {
        let source_hex = if proposed_position.is_some() && source_key == &unit.instance_id {
            proposed_position.unwrap_or(NO_POS)
        } else {
            world.unit_position(source_key).unwrap_or(NO_POS)
        };
        let source_side = world.side_of(source_key);
        for aura in auras {
            let source_id = if aura.source.is_empty() {
                source_key.as_str()
            } else {
                aura.source.as_str()
            };
            if !side_matches(aura, source_side, target_side) {
                continue;
            }
            if aura.reaches(unit, source_id, source_hex, target_hex, world) {
                out.push(aura);
            }
        }
    }
    out
}

fn resolve_stacking(list: Vec<&Aura>) -> Vec<&Aura> {
    let mut groups: Vec<(&str, Vec<&Aura>)> = Vec::new();
    for aura in list {
        if let Some((_, group)) = groups.iter_mut().find(|(id, _)| *id == aura.id) {
            group.push(aura);
        } else {
            groups.push((aura.id.as_str(), vec![aura]));
        }
    }
    let mut out = Vec::new();
    for (_, group) in groups {
        if group[0].stacking == Stacking::Cumulative {
            out.extend(group);
        } else {
            let mut strongest = group[0];
            for aura in group.into_iter().skip(1) {
                if aura.power > strongest.power {
                    strongest = aura;
                }
            }
            out.push(strongest);
        }
    }
    out
}

pub fn active_for<'a, W: AuraWorld + ?Sized>(
    unit: &Combatant,
    book: &'a AuraBook,
    world: &W,
    proposed_position: Option<Hex>,
) -> Vec<&'a Aura> {
    resolve_stacking(collect(unit, book, world, proposed_position))
}

pub fn modifiers_for<W: AuraWorld + ?Sized>(
    unit: &Combatant,
    book: &AuraBook,
    world: &W,
    proposed_position: Option<Hex>,
) -> Vec<Modifier> {
    let mut out = Vec::new();
    for aura in active_for(unit, book, world, proposed_position) {
        out.extend(aura.modifiers.iter().cloned());
    }
    out
}

pub fn tick_for<W: AuraWorld + ?Sized>(
    unit: &Combatant,
    book: &AuraBook,
    world: &W,
) -> Result<(BTreeMap<String, i64>, Trace)> {
    let mut trace = Trace::new(format!("{}: auras", unit.name));
    let mut totals: BTreeMap<String, i64> = BTreeMap::new();
    for aura in active_for(unit, book, world, None) {
        for (stat, delta) in &aura.tick {
            let before = totals.get(stat).copied().unwrap_or(0);
            let after = before.checked_add(*delta).ok_or(Error::Overflow)?;
            totals.insert(stat.clone(), after);
            trace.step(
                format!("{}: {}", aura.label(), stat),
                before as f64,
                after as f64,
                "",
            );
        }
    }
    let mut sum = 0i64;
    for value in totals.values() {
        sum = sum.checked_add(*value).ok_or(Error::Overflow)?;
    }
    trace.result = sum as f64;
    Ok((totals, trace))
}

pub fn apply_tick(unit: &mut Combatant, totals: &BTreeMap<String, i64>) -> Result<Trace> {
    let mut trace = Trace::new(format!("{}: aura tick", unit.name));
    for (stat, delta) in totals {
        if *delta == 0 {
            continue;
        }
        let before = numeric_stat(unit, stat).unwrap_or(0);
        let mut after = before.checked_add(*delta).ok_or(Error::Overflow)?;
        match stat.as_str() {
            "life" => after = after.min(unit.life_base),
            "stamina" => after = after.max(0).min(unit.stamina_base),
            "morale" => after = after.max(0).min(unit.morale_base),
            _ => {}
        }
        set_numeric_stat(unit, stat, after);
        trace.step(stat.clone(), before as f64, after as f64, "");
    }
    if unit.life <= 0 && unit.alive {
        unit.alive = false;
        trace.step("died", 0.0, 0.0, "killed by an aura");
    }
    Ok(trace)
}
