//! Detached presentation facts and optional ordinary-combat accounting.
//!
//! `BattleObservation` mirrors `core/battle/battle_observation.gd`; `Facts`
//! mirrors `core/battle/battle_facts.gd`. Both own no rules and touch no RNG.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObservationKind {
    Move = 0,
    Strike = 1,
    Impact = 2,
    Resource = 3,
    Effect = 4,
    Defeat = 5,
    Phase = 6,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservationUnitState {
    pub alive: bool,
    pub life: i64,
    pub stamina: i64,
    pub ammo: i64,
    pub action_spent: bool,
    pub movement_remaining: i64,
    pub steps_this_round: i64,
    pub position: [i64; 2],
}

impl ObservationUnitState {
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("alive".into(), Value::Bool(self.alive));
        out.insert("life".into(), Value::from(self.life));
        out.insert("stamina".into(), Value::from(self.stamina));
        out.insert("ammo".into(), Value::from(self.ammo));
        out.insert("action_spent".into(), Value::Bool(self.action_spent));
        out.insert(
            "movement_remaining".into(),
            Value::from(self.movement_remaining),
        );
        out.insert(
            "steps_this_round".into(),
            Value::from(self.steps_this_round),
        );
        out.insert(
            "position".into(),
            Value::Array(self.position.iter().map(|v| Value::from(*v)).collect()),
        );
        Value::Object(out)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservationState {
    pub round: i64,
    pub active_side: i64,
    pub units: BTreeMap<String, ObservationUnitState>,
}

impl ObservationState {
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("round".into(), Value::from(self.round));
        out.insert("active_side".into(), Value::from(self.active_side));
        out.insert(
            "units".into(),
            Value::Object(
                self.units
                    .iter()
                    .map(|(id, state)| (id.clone(), state.to_json()))
                    .collect(),
            ),
        );
        Value::Object(out)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleObservation {
    pub kind: ObservationKind,
    pub source: String,
    pub target: String,
    pub amount: i64,
    pub state: ObservationState,
}

impl BattleObservation {
    pub fn new(
        kind: ObservationKind,
        state: ObservationState,
        source: &str,
        target: &str,
        amount: i64,
    ) -> Self {
        Self {
            kind,
            state,
            source: source.to_string(),
            target: target.to_string(),
            amount,
        }
    }

    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("kind".into(), Value::from(self.kind as i64));
        out.insert("source".into(), Value::String(self.source.clone()));
        out.insert("target".into(), Value::String(self.target.clone()));
        out.insert("amount".into(), Value::from(self.amount));
        out.insert("state".into(), self.state.to_json());
        Value::Object(out)
    }
}

/// CX-036 ordinary-combat accounting (`core/battle/battle_facts.gd`).
/// Updated inline by the battle as exchanges resolve, reading live unit life.
#[derive(Clone, Debug)]
struct FactRow {
    id: String,
    side: i64,
    alive: bool,
    start_round: i64,
    end_round: i64,
    melee_damage: i64,
    melee_kills: i64,
    counter_damage: i64,
    counter_kills: i64,
    ranged_damage: i64,
    ranged_kills: i64,
    damage_received: i64,
    stamina_spent: i64,
    casting_stamina: i64,
    healing: i64,
}

#[derive(Clone, Debug)]
pub struct Facts {
    pub error: String,
    rows: BTreeMap<String, FactRow>,
    hp: BTreeMap<String, i64>,
}

impl Facts {
    /// `units` is `(instance_id, side, alive, life)` for each opening unit.
    pub fn new(units: &[(String, i64, bool, i64)]) -> Self {
        let mut facts = Self {
            error: String::new(),
            rows: BTreeMap::new(),
            hp: BTreeMap::new(),
        };
        for (id, side, alive, life) in units {
            if id.is_empty() || facts.rows.contains_key(id) || !alive || *life <= 0 {
                facts.refuse("invalid opening participant");
                return facts;
            }
            facts.hp.insert(id.clone(), *life);
            facts.rows.insert(
                id.clone(),
                FactRow {
                    id: id.clone(),
                    side: *side,
                    alive: true,
                    start_round: 1,
                    end_round: 0,
                    melee_damage: 0,
                    melee_kills: 0,
                    counter_damage: 0,
                    counter_kills: 0,
                    ranged_damage: 0,
                    ranged_kills: 0,
                    damage_received: 0,
                    stamina_spent: 0,
                    casting_stamina: 0,
                    healing: 0,
                },
            );
        }
        facts
    }

    pub fn refuse(&mut self, reason: &str) {
        if self.error.is_empty() {
            self.error = reason.to_string();
        }
    }

    pub fn side_of(&self, id: &str) -> Option<i64> {
        self.rows.get(id).map(|row| row.side)
    }

    /// Record stamina spent on a command; refuses when stamina rose.
    pub fn spend(&mut self, id: &str, before: i64, after: i64) {
        if !self.error.is_empty() {
            return;
        }
        if !self.rows.contains_key(id) || after > before {
            self.refuse("unsupported stamina source");
            return;
        }
        self.rows.get_mut(id).unwrap().stamina_spent += before - after;
    }

    /// Record one direction of an exchange against live victim life.
    pub fn loss(
        &mut self,
        source: &str,
        victim: &str,
        channel: &str,
        victim_alive_after: bool,
        victim_life_after: i64,
        round_number: i64,
    ) {
        if !self.error.is_empty() {
            return;
        }
        let (source_side, victim_side, victim_was_alive) =
            match (self.rows.get(source), self.rows.get(victim)) {
                (Some(s), Some(v)) => (s.side, v.side, v.alive),
                _ => {
                    self.refuse("unsupported target");
                    return;
                }
            };
        if source_side == victim_side {
            self.refuse("unsupported target");
            return;
        }
        let Some(previous) = self.hp.get(victim).copied() else {
            self.refuse("unsupported life change");
            return;
        };
        let delta = previous - victim_life_after;
        if delta < 0 || !victim_was_alive {
            self.refuse("unsupported life change");
            return;
        }
        self.hp.insert(victim.to_string(), victim_life_after);
        {
            let victim_row = self.rows.get_mut(victim).unwrap();
            victim_row.damage_received += delta;
            if !victim_alive_after {
                victim_row.alive = false;
                victim_row.end_round = round_number;
            }
        }
        let source_row = self.rows.get_mut(source).unwrap();
        match channel {
            "melee" => source_row.melee_damage += delta,
            "counter" => source_row.counter_damage += delta,
            "ranged" => source_row.ranged_damage += delta,
            _ => {}
        }
        if !victim_alive_after {
            match channel {
                "melee" => source_row.melee_kills += 1,
                "counter" => source_row.counter_kills += 1,
                "ranged" => source_row.ranged_kills += 1,
                _ => {}
            }
        }
    }

    /// Complete continuation encoding (ledger rows, high-water life and error)
    /// for the battle snapshot. Not a presentation shape.
    pub fn to_snapshot_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("error".into(), Value::String(self.error.clone()));
        out.insert(
            "hp".into(),
            Value::Object(
                self.hp
                    .iter()
                    .map(|(id, value)| (id.clone(), Value::from(*value)))
                    .collect(),
            ),
        );
        let mut rows = Map::new();
        for (id, row) in &self.rows {
            let mut m = Map::new();
            m.insert("id".into(), Value::String(row.id.clone()));
            m.insert("side".into(), Value::from(row.side));
            m.insert("alive".into(), Value::Bool(row.alive));
            m.insert("start_round".into(), Value::from(row.start_round));
            m.insert("end_round".into(), Value::from(row.end_round));
            m.insert("melee_damage".into(), Value::from(row.melee_damage));
            m.insert("melee_kills".into(), Value::from(row.melee_kills));
            m.insert("counter_damage".into(), Value::from(row.counter_damage));
            m.insert("counter_kills".into(), Value::from(row.counter_kills));
            m.insert("ranged_damage".into(), Value::from(row.ranged_damage));
            m.insert("ranged_kills".into(), Value::from(row.ranged_kills));
            m.insert("damage_received".into(), Value::from(row.damage_received));
            m.insert("stamina_spent".into(), Value::from(row.stamina_spent));
            m.insert("casting_stamina".into(), Value::from(row.casting_stamina));
            m.insert("healing".into(), Value::from(row.healing));
            rows.insert(id.clone(), Value::Object(m));
        }
        out.insert("rows".into(), Value::Object(rows));
        Value::Object(out)
    }

    pub fn from_snapshot_json(value: &Value) -> std::result::Result<Self, String> {
        let Value::Object(map) = value else {
            return Err("facts snapshot must be an object".into());
        };
        let error = map
            .get("error")
            .and_then(Value::as_str)
            .ok_or_else(|| "facts.error must be a string".to_string())?
            .to_string();
        let mut hp = BTreeMap::new();
        let hp_map = map
            .get("hp")
            .and_then(Value::as_object)
            .ok_or_else(|| "facts.hp must be an object".to_string())?;
        for (id, value) in hp_map {
            let number = value
                .as_i64()
                .ok_or_else(|| format!("facts.hp.{id} must be an integer"))?;
            hp.insert(id.clone(), number);
        }
        let mut rows = BTreeMap::new();
        let row_map = map
            .get("rows")
            .and_then(Value::as_object)
            .ok_or_else(|| "facts.rows must be an object".to_string())?;
        for (id, value) in row_map {
            let Some(row) = value.as_object() else {
                return Err(format!("facts.rows.{id} must be an object"));
            };
            let text = |key: &str| -> std::result::Result<String, String> {
                row.get(key)
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .ok_or_else(|| format!("facts.rows.{id}.{key} must be a string"))
            };
            let int = |key: &str| -> std::result::Result<i64, String> {
                row.get(key)
                    .and_then(Value::as_i64)
                    .ok_or_else(|| format!("facts.rows.{id}.{key} must be an integer"))
            };
            let boolean = |key: &str| -> std::result::Result<bool, String> {
                row.get(key)
                    .and_then(Value::as_bool)
                    .ok_or_else(|| format!("facts.rows.{id}.{key} must be a boolean"))
            };
            rows.insert(
                id.clone(),
                FactRow {
                    id: text("id")?,
                    side: int("side")?,
                    alive: boolean("alive")?,
                    start_round: int("start_round")?,
                    end_round: int("end_round")?,
                    melee_damage: int("melee_damage")?,
                    melee_kills: int("melee_kills")?,
                    counter_damage: int("counter_damage")?,
                    counter_kills: int("counter_kills")?,
                    ranged_damage: int("ranged_damage")?,
                    ranged_kills: int("ranged_kills")?,
                    damage_received: int("damage_received")?,
                    stamina_spent: int("stamina_spent")?,
                    casting_stamina: int("casting_stamina")?,
                    healing: int("healing")?,
                },
            );
        }
        Ok(Self { error, rows, hp })
    }

    /// Final snapshot; refuses when any participant changed unaccountably.
    pub fn snapshot(&self, round_number: i64, live: &[(String, bool, i64)]) -> Value {
        let mut rows = self.rows.clone();
        for (id, alive, life) in live {
            let Some(expected) = self.hp.get(id) else {
                return facts_fail("unaccounted participant change");
            };
            let Some(row) = rows.get_mut(id) else {
                return facts_fail("unaccounted participant change");
            };
            if *expected != *life || row.alive != *alive {
                return facts_fail("unaccounted participant change");
            }
            if row.alive {
                row.end_round = round_number;
            }
        }
        let mut out = Map::new();
        out.insert("ok".into(), Value::Bool(true));
        out.insert("error".into(), Value::String(String::new()));
        out.insert(
            "participants".into(),
            Value::Object(
                rows.iter()
                    .map(|(id, row)| {
                        let mut m = Map::new();
                        m.insert("id".into(), Value::String(row.id.clone()));
                        m.insert("side".into(), Value::from(row.side));
                        m.insert("alive".into(), Value::Bool(row.alive));
                        m.insert("start_round".into(), Value::from(row.start_round));
                        m.insert("end_round".into(), Value::from(row.end_round));
                        m.insert("melee_damage".into(), Value::from(row.melee_damage));
                        m.insert("melee_kills".into(), Value::from(row.melee_kills));
                        m.insert("counter_damage".into(), Value::from(row.counter_damage));
                        m.insert("counter_kills".into(), Value::from(row.counter_kills));
                        m.insert("ranged_damage".into(), Value::from(row.ranged_damage));
                        m.insert("ranged_kills".into(), Value::from(row.ranged_kills));
                        m.insert("damage_received".into(), Value::from(row.damage_received));
                        m.insert("stamina_spent".into(), Value::from(row.stamina_spent));
                        m.insert("casting_stamina".into(), Value::from(row.casting_stamina));
                        m.insert("healing".into(), Value::from(row.healing));
                        (id.clone(), Value::Object(m))
                    })
                    .collect(),
            ),
        );
        Value::Object(out)
    }
}

fn facts_fail(message: &str) -> Value {
    let mut m = Map::new();
    m.insert("ok".into(), Value::Bool(false));
    m.insert("error".into(), Value::String(message.to_string()));
    m.insert("participants".into(), Value::Object(Map::new()));
    Value::Object(m)
}
