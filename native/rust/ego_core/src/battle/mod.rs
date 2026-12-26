//! Composed owned battle: scenario runtime, action-plan execution, upkeep,
//! outcome, facts, ordered events, replay snapshot/restore, and the tactical
//! surface the AI and CLI drive.
//!
//! `Battle` is the single native owned tactical state. GDScript retains content
//! normalization and presentation; the adapter (workstream I) formats the
//! ordered `log` and structured observations this type produces.

pub mod action;
pub mod ai;
pub mod event;
pub mod plan;
pub mod validate;

use std::collections::{BTreeMap, HashMap};

use serde_json::{Map, Value, json};

use crate::Snapshot as LegacySnapshot;
use crate::activation::{Activation, Report};
use crate::bridge::{ExactValue, field as exact_field};
use crate::combatant::{AttackKind, Combatant, Definition};
use crate::command::{self, Refusal, Request};
use crate::modifier::{Modifier, ModifierSemantic, gd_int, gd_string};
use crate::rules::auras::{self, Aura, AuraBook};
use crate::rules::charge;
use crate::rules::counterattack::{self, Exchange, ExchangeAction, NoCounter, OrderKind};
use crate::rules::damage::{self, DamageContext};
use crate::rules::death_lifecycle::{self, DeathResolver, LifecycleEvent};
use crate::rules::genesis_death_replacement::{GenesisDeathReplacementResolver, ResolverInput};
use crate::rules::pipeline::PIPELINE;
use crate::rules::statuses;
use crate::rules::world::{AuraWorld, BattleWorld};
use crate::rules::{Environment, RngRuntime, stamina};
use crate::schedule::{RoundInput, Schedule, SideState, SideView, UnitState};
use crate::spatial::Spatial;
use crate::status::{Capability, Status};
use crate::trace::Trace;
use crate::{Error, Hex, Result};

use self::action::{Action, ActionRefusal};
use self::event::{
    BattleObservation, Facts, ObservationKind, ObservationState, ObservationUnitState,
};
use self::plan::{Operation, resolve as resolve_recipe};

/// Trace sources surfaced in the ordered log (mirrors
/// `ScenarioNumericOrdering.TRACE_SOURCES`). Steps with any other source are
/// computed but not emitted; their numeric effect still applies.
const TRACE_SOURCES: &[&str] = &[
    "conditional attack contribution",
    "initiating attack scale 3/2",
    "attack randomisation",
    "ranged early provider total",
    "defence provider total",
    "zero-stamina defence halving",
    "final defence clamp",
    "defence subtraction",
    "resistance provider total",
    "final resistance clamp",
    "ranged resistance branch",
    "ordinary ranged-defence branch",
    "modifier 0x5F resistance subtraction",
    "modifier 0x11 ranged-defence halving",
    "modifier 0x4D ranged-defence subtraction",
    "modifier 0x3C excess over resistance",
    "ranged received-damage channel",
    "command-entry charge consumption",
    "live-capacity stamina discriminator",
    "attack stamina mutation",
    "tactical stamina mutation",
    "stamina.mutation_suppressed",
    "ranged activation capacity clear",
];

fn contains_source(source: &str) -> bool {
    TRACE_SOURCES.contains(&source)
}

/// `Trace.fmt`: integral floats render as ints, otherwise three decimals.
pub fn fmt(value: f64) -> String {
    if value.is_finite() && value == value.round() && value.abs() <= i64::MAX as f64 {
        format!("{}", value as i64)
    } else {
        format!("{value:.3}")
    }
}

/// Ordered log line for one trace, honoring the source filter.
pub fn append_traces(log: &mut Vec<String>, traces: &[Trace]) {
    for trace in traces {
        for step in &trace.steps {
            if !contains_source(&step.source) {
                continue;
            }
            let note = if step.note.is_empty() {
                String::new()
            } else {
                format!(" # {}", step.note)
            };
            log.push(format!(
                "  [trace] {} | {}: {} -> {}{}",
                trace.label,
                step.source,
                fmt(step.before),
                fmt(step.after),
                note
            ));
        }
    }
}

/// Convert an `Activation` report into a trace, mirroring
/// `ActionPoints._trace_from_packet` and `_fill_trace_fact`.
pub fn report_to_trace(unit_name: &str, report: &Report, source: &str) -> Trace {
    use crate::activation::{
        LABEL_ATTACK_COST, LABEL_BEGIN_ROUND, LABEL_EXTRA_TURN, LABEL_EXTRA_TURN_DEAD, LABEL_MOVE,
        LABEL_RANGED_ATTACK_COST, LABEL_REST, LABEL_SPEED,
    };
    let label = match report.label {
        LABEL_SPEED => format!("{unit_name}.speed"),
        LABEL_BEGIN_ROUND => format!("{unit_name}.begin_round"),
        LABEL_EXTRA_TURN => format!("{unit_name}.extra_turn"),
        LABEL_EXTRA_TURN_DEAD => format!("{unit_name}.extra_turn refused: dead"),
        LABEL_MOVE => format!("{unit_name}.move"),
        LABEL_ATTACK_COST => format!("{unit_name}.attack_cost"),
        LABEL_RANGED_ATTACK_COST => format!("{unit_name}.ranged_attack_cost"),
        LABEL_REST => format!("{unit_name}.rest"),
        _ => unit_name.to_string(),
    };
    let mut trace = Trace::new(label);
    trace.base = report.base as f64;
    for fact in &report.facts {
        fill_trace_fact(
            &mut trace, fact.kind, fact.a, fact.b, fact.c, fact.d, source,
        );
    }
    trace.result = report.value as f64;
    trace
}

fn fill_trace_fact(trace: &mut Trace, kind: u8, a: i64, b: i64, c: i64, d: i64, source: &str) {
    use crate::activation::{
        FACT_ATTACK_DISCRIMINATOR, FACT_ATTACK_EXHAUSTED, FACT_ATTACK_RANGED_CLEAR,
        FACT_ATTACK_STAMINA, FACT_ATTACK_SUPPRESSED, FACT_BEGIN_FORCED_REST, FACT_BEGIN_REFRESH,
        FACT_EXTRA_FORCED_REST, FACT_EXTRA_REFRESH, FACT_EXTRA_STEPS_RESET, FACT_GRANT_REFUSED,
        FACT_MOVE_STAMINA, FACT_MOVE_STEPS, FACT_MOVE_SUPPRESSED, FACT_MOVE_TILES, FACT_REST_GAIN,
        FACT_REST_GAIN_ZUD, FACT_SPEED_FLOOR, FACT_SPEED_PROVIDER, FACT_SPEED_STAMINA3,
        FACT_SPEED_STAMINA5,
    };
    match kind {
        FACT_SPEED_PROVIDER => trace.step(
            "speed provider contribution",
            a as f64,
            b as f64,
            "signed personal/runtime total before guarded stamina decrements",
        ),
        FACT_SPEED_STAMINA5 => trace.step(format!("stamina {c} < 5"), a as f64, b as f64, ""),
        FACT_SPEED_STAMINA3 => trace.step(format!("stamina {c} < 3"), a as f64, b as f64, ""),
        FACT_SPEED_FLOOR => trace.step("floor", a as f64, b as f64, "speed never drops below 1"),
        FACT_BEGIN_REFRESH => trace.step(
            "refresh",
            a as f64,
            b as f64,
            "movement, steps, action, limiters",
        ),
        FACT_BEGIN_FORCED_REST => trace.step("forced rest", a as f64, b as f64, "round consumed"),
        FACT_GRANT_REFUSED => trace.step(
            "refused",
            a as f64,
            b as f64,
            format!("{source} already triggered this round"),
        ),
        FACT_EXTRA_STEPS_RESET => trace.step("steps reset", a as f64, b as f64, ""),
        FACT_EXTRA_REFRESH => trace.step(
            "refresh",
            a as f64,
            b as f64,
            if c != 0 {
                "with round-start effects"
            } else {
                "movement and action only"
            },
        ),
        FACT_EXTRA_FORCED_REST => trace.step(
            "forced rest served",
            a as f64,
            b as f64,
            "round-start effects fired",
        ),
        FACT_MOVE_TILES => trace.step(format!("-{c} tiles"), a as f64, b as f64, ""),
        FACT_MOVE_STEPS => trace.step(
            "steps_this_round",
            a as f64,
            b as f64,
            "cumulative path length",
        ),
        FACT_MOVE_SUPPRESSED => trace.step(
            "stamina.mutation_suppressed",
            a as f64,
            b as f64,
            format!("movement requested stamina cost {c}"),
        ),
        FACT_MOVE_STAMINA => trace.step("movement stamina mutation", a as f64, b as f64, "terrain"),
        FACT_ATTACK_DISCRIMINATOR => trace.step(
            "live-capacity stamina discriminator",
            a as f64,
            b as f64,
            format!(
                "effective speed {c}; strict capacity < speed is {}; selected base cost {b}",
                a < c
            ),
        ),
        FACT_ATTACK_SUPPRESSED => trace.step(
            "stamina.mutation_suppressed",
            a as f64,
            b as f64,
            format!("requested attack stamina cost {c}"),
        ),
        FACT_ATTACK_STAMINA => trace.step(
            "attack stamina mutation",
            a as f64,
            b as f64,
            format!("selected base cost {c}"),
        ),
        FACT_ATTACK_RANGED_CLEAR => trace.step(
            "ranged activation capacity clear",
            a as f64,
            b as f64,
            "ranged executor ends activation",
        ),
        FACT_ATTACK_EXHAUSTED => {
            trace.step("exhausted", a as f64, b as f64, "forced Rest next round")
        }
        FACT_REST_GAIN => trace.step(
            format!("+{c}"),
            a as f64,
            b as f64,
            format!("2 + {d} recovery"),
        ),
        FACT_REST_GAIN_ZUD => trace.step(
            format!("+{c}"),
            a as f64,
            b as f64,
            "Зуд suppresses the recovery bonus",
        ),
        _ => {}
    }
}

/// Axial <-> rectangular offset conversions (mirrors `Battlefield`).
pub fn offset_to_axial(col: i64, row: i64) -> Hex {
    Hex(
        i32::try_from(col - (row - (row & 1)) / 2).unwrap_or(0),
        i32::try_from(row).unwrap_or(0),
    )
}

pub fn axial_to_offset(h: Hex) -> (i64, i64) {
    (
        i64::from(h.0) + (i64::from(h.1) - (i64::from(h.1) & 1)) / 2,
        i64::from(h.1),
    )
}

#[derive(Clone, Debug, Default)]
struct CompGrant {
    canonical_id: String,
    overrides: BTreeMap<String, i64>,
}

#[derive(Clone, Debug, Default)]
struct ParsedComposition {
    pack: String,
    profile: String,
    mode: Option<String>,
    ok: bool,
    definitions: BTreeMap<String, Action>,
    source_map: BTreeMap<i64, String>,
    grants: BTreeMap<String, Vec<CompGrant>>,
    refusals: BTreeMap<String, BTreeMap<String, String>>,
    diagnostics: Vec<Value>,
}

impl ParsedComposition {
    fn parse(spec: &Value) -> std::result::Result<Self, String> {
        let mut parsed = Self {
            ok: true,
            ..Self::default()
        };
        let Some(composition) = spec.get("action_composition") else {
            return Ok(parsed);
        };
        let Some(map) = composition.as_object() else {
            return Err("action_composition must be an object".to_string());
        };
        if let Some(pack) = map.get("pack") {
            parsed.pack = exact_string(pack, "action_composition.pack")?;
        }
        if let Some(profile) = map.get("profile") {
            parsed.profile = exact_string(profile, "action_composition.profile")?;
        }
        if let Some(mode) = map.get("mode") {
            parsed.mode = Some(exact_string(mode, "action_composition.mode")?);
        }
        if let Some(ok) = map.get("ok") {
            parsed.ok = ok
                .as_bool()
                .ok_or_else(|| "action_composition.ok must be a boolean".to_string())?;
        }
        if let Some(definitions) = map.get("definitions") {
            match definitions {
                Value::Array(items) => {
                    for item in items {
                        let action = Action::from_dict(item)?;
                        if action.id.is_empty() {
                            return Err("action definition requires a canonical id".to_string());
                        }
                        if parsed.definitions.contains_key(&action.id) {
                            return Err(format!("duplicate action definition '{}'", action.id));
                        }
                        parsed.definitions.insert(action.id.clone(), action);
                    }
                }
                Value::Object(entries) => {
                    for (key, item) in entries {
                        let action = Action::from_dict(item)?;
                        let id = if action.id.is_empty() {
                            key.clone()
                        } else {
                            action.id.clone()
                        };
                        if parsed.definitions.contains_key(&id) {
                            return Err(format!("duplicate action definition '{id}'"));
                        }
                        parsed.definitions.insert(id, action);
                    }
                }
                _ => {
                    return Err(
                        "action_composition.definitions must be a list or object".to_string()
                    );
                }
            }
        }
        if let Some(source_map) = map.get("source_map").and_then(Value::as_object) {
            for (key, value) in source_map {
                let source_id: i64 = key.parse().map_err(|_| {
                    format!("action_composition.source_map key '{key}' is not an integer")
                })?;
                parsed.source_map.insert(
                    source_id,
                    exact_string(value, "action_composition.source_map value")?,
                );
            }
        }
        if let Some(grants) = map.get("grants").and_then(Value::as_object) {
            for (unit_id, list) in grants {
                let Some(items) = list.as_array() else {
                    return Err(format!(
                        "action_composition.grants.{unit_id} must be a list"
                    ));
                };
                let mut entries = Vec::with_capacity(items.len());
                for item in items {
                    let Some(grant) = item.as_object() else {
                        return Err(format!(
                            "action_composition.grants.{unit_id} entry must be an object"
                        ));
                    };
                    let canonical_id = grant
                        .get("canonical_id")
                        .ok_or_else(|| "action grant requires canonical_id".to_string())
                        .and_then(|value| exact_string(value, "action grant canonical_id"))?;
                    let overrides = parse_overrides(grant.get("overrides"))?;
                    entries.push(CompGrant {
                        canonical_id,
                        overrides,
                    });
                }
                parsed.grants.insert(unit_id.clone(), entries);
            }
        }
        if let Some(refusals) = map.get("refusals").and_then(Value::as_object) {
            for (unit_id, entries) in refusals {
                let Some(entry_map) = entries.as_object() else {
                    return Err(format!(
                        "action_composition.refusals.{unit_id} must be an object"
                    ));
                };
                let mut records = BTreeMap::new();
                for (action_id, message) in entry_map {
                    records.insert(
                        action_id.clone(),
                        exact_string(message, "action refusal message")?,
                    );
                }
                parsed.refusals.insert(unit_id.clone(), records);
            }
        }
        if let Some(diagnostics) = map.get("diagnostics").and_then(Value::as_array) {
            parsed.diagnostics = diagnostics.clone();
        }
        Ok(parsed)
    }
}

#[derive(Clone, Debug)]
struct RawGrant {
    canonical_id: String,
    overrides: BTreeMap<String, i64>,
    origin: String,
}

fn exact_string(value: &Value, ctx: &str) -> std::result::Result<String, String> {
    value
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("{ctx} must be a string"))
}

fn parse_overrides(value: Option<&Value>) -> std::result::Result<BTreeMap<String, i64>, String> {
    let mut out = BTreeMap::new();
    let Some(value) = value else {
        return Ok(out);
    };
    let Some(map) = value.as_object() else {
        return Err("action grant overrides must be an object".to_string());
    };
    if let Some(magnitude) = map.get("magnitude") {
        let integer = magnitude
            .as_i64()
            .ok_or_else(|| "action grant magnitude must be an integer".to_string())?;
        out.insert("magnitude".to_string(), integer);
    }
    Ok(out)
}

fn namespace_action(pack: &str, source_id: i64) -> String {
    format!("{pack}:action/{source_id}")
}

fn diagnostic_messages(diagnostics: &[Value]) -> String {
    diagnostics
        .iter()
        .map(|entry| {
            entry
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("action composition error")
                .to_string()
        })
        .collect::<Vec<String>>()
        .join("; ")
}

fn unit_instance_id(map: &Map<String, Value>) -> String {
    let name = map
        .get("name")
        .map_or_else(|| "unit".to_string(), gd_string);
    let mut id = map.get("id").map_or_else(|| name.clone(), gd_string);
    if let Some(instance_id) = map.get("instance_id") {
        id = gd_string(instance_id);
    }
    if id.is_empty() {
        id = name;
    }
    id
}

fn failed_battle(mut battle: Battle, message: String) -> Battle {
    battle.construction_error = message;
    battle.field = Spatial::empty();
    battle.sides.clear();
    battle.units.clear();
    battle.unit_index.clear();
    battle.tokens.clear();
    battle.token_units.clear();
    battle.actions.clear();
    battle.unit_actions.clear();
    battle.action_refusals.clear();
    battle.action_provenance = ActionCompositionProvenance::default();
    battle.aura_book = AuraBook::new();
    battle.observations.clear();
    battle.log.clear();
    battle
}

/// One side's owned roster.
#[derive(Clone, Debug)]
pub struct Side {
    pub id: i64,
    pub name: String,
    pub leader_initiative: i64,
    pub is_attacker: bool,
    pub passed: bool,
    pub units: Vec<String>,
}

/// A normalized battle command.
#[derive(Clone, Debug, Default)]
pub struct Command {
    pub op: String,
    pub unit: Option<String>,
    pub target: Option<String>,
    pub to: Option<[i64; 2]>,
    pub action: Option<String>,
    pub source: Option<String>,
    pub once_per_round: Option<bool>,
    pub fire_round_start: Option<bool>,
}

impl Command {
    /// Strict typed parse of one normalized command. Invalid types and ranges
    /// are rejected before any command can run.
    pub fn from_exact(value: &ExactValue) -> std::result::Result<Command, String> {
        let map = validate::str_object(value, "command")?;
        validate::allow_keys(
            map,
            &[
                "op",
                "unit",
                "target",
                "to",
                "action",
                "source",
                "once_per_round",
                "fire_round_start",
            ],
            "command",
        )?;
        let mut command = Command::default();
        match exact_field(map, "op") {
            Some(value) => command.op = validate::expect_string(value, "command.op")?,
            None => return Err("command is missing required field 'op'".to_string()),
        }
        for (key, slot) in [
            ("unit", &mut command.unit),
            ("target", &mut command.target),
            ("action", &mut command.action),
            ("source", &mut command.source),
        ] {
            if let Some(value) = exact_field(map, key) {
                let text = validate::expect_string(value, &format!("command.{key}"))?;
                if !text.is_empty() {
                    *slot = Some(text);
                }
            }
        }
        if let Some(value) = exact_field(map, "once_per_round") {
            command.once_per_round = Some(validate::expect_bool(value, "command.once_per_round")?);
        }
        if let Some(value) = exact_field(map, "fire_round_start") {
            command.fire_round_start =
                Some(validate::expect_bool(value, "command.fire_round_start")?);
        }
        if let Some(value) = exact_field(map, "to") {
            let items = value
                .as_array()
                .ok_or_else(|| "command.to must be an array of two integers".to_string())?;
            if items.len() != 2 {
                return Err("command.to must be an array of two integers".to_string());
            }
            let col = validate::expect_int(&items[0], "command.to[0]")?;
            let row = validate::expect_int(&items[1], "command.to[1]")?;
            let q = col - (row - (row & 1)) / 2;
            i32::try_from(q)
                .map_err(|_| "command.to is outside the 32-bit coordinate range".to_string())?;
            i32::try_from(row)
                .map_err(|_| "command.to is outside the 32-bit coordinate range".to_string())?;
            command.to = Some([col, row]);
        }
        Ok(command)
    }

    /// Compatibility wrapper for callers holding JSON values; malformed input
    /// falls back to the default command (CLI paths use `from_exact`).
    pub fn from_json(value: &Value) -> Command {
        ExactValue::from_json(value)
            .ok()
            .and_then(|exact| Self::from_exact(&exact).ok())
            .unwrap_or_default()
    }

    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("op".into(), Value::String(self.op.clone()));
        if let Some(unit) = &self.unit {
            out.insert("unit".into(), Value::String(unit.clone()));
        }
        if let Some(target) = &self.target {
            out.insert("target".into(), Value::String(target.clone()));
        }
        if let Some(action) = &self.action {
            out.insert("action".into(), Value::String(action.clone()));
        }
        if let Some(source) = &self.source {
            out.insert("source".into(), Value::String(source.clone()));
        }
        if let Some(to) = self.to {
            out.insert(
                "to".into(),
                Value::Array(to.iter().map(|v| Value::from(*v)).collect()),
            );
        }
        if let Some(flag) = self.once_per_round {
            out.insert("once_per_round".into(), Value::Bool(flag));
        }
        if let Some(flag) = self.fire_round_start {
            out.insert("fire_round_start".into(), Value::Bool(flag));
        }
        Value::Object(out)
    }
}

/// Structured command result.
#[derive(Clone, Debug, Default)]
pub struct CommandReply {
    pub accepted: bool,
    pub command: String,
    pub reason: String,
    pub refusal_code: i64,
    pub events: Vec<String>,
    pub observations: Vec<BattleObservation>,
    pub state_changed: bool,
    pub errored: bool,
    pub runtime_error: String,
    pub battle_over: bool,
    pub winner: i64,
}

impl CommandReply {
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("accepted".into(), Value::Bool(self.accepted));
        out.insert("command".into(), Value::String(self.command.clone()));
        out.insert("reason".into(), Value::String(self.reason.clone()));
        out.insert("refusal_code".into(), Value::from(self.refusal_code));
        out.insert(
            "events".into(),
            Value::Array(self.events.iter().cloned().map(Value::String).collect()),
        );
        out.insert(
            "observations".into(),
            Value::Array(
                self.observations
                    .iter()
                    .map(BattleObservation::to_json)
                    .collect(),
            ),
        );
        out.insert("state_changed".into(), Value::Bool(self.state_changed));
        out.insert("errored".into(), Value::Bool(self.errored));
        out.insert(
            "runtime_error".into(),
            Value::String(self.runtime_error.clone()),
        );
        out.insert("battle_over".into(), Value::Bool(self.battle_over));
        out.insert("winner".into(), Value::from(self.winner));
        Value::Object(out)
    }
}

/// Installed opening restriction (native profile only).
#[derive(Clone, Debug)]
struct OpeningRestriction {
    unit: String,
    effect: Status,
    side: i64,
}

/// Per-unit grant provenance for one resolved action definition.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnitActionProvenance {
    pub canonical_id: String,
    pub source_id: i64,
    /// "composition" for a grant supplied by content composition, "grant" for
    /// a unit-level raw source grant, or "inline" for a legacy inline fixture.
    pub origin: String,
    pub overrides: BTreeMap<String, i64>,
}

/// Action-composition provenance retained for replay diagnostics and the
/// content boundary: composition profile/mode, source map, durable diagnostics,
/// inline catalogue identities and per-unit grant provenance.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActionCompositionProvenance {
    pub pack: String,
    pub profile: String,
    pub mode: String,
    pub source_map: BTreeMap<i64, String>,
    pub diagnostics: Vec<Value>,
    pub inline_actions: Vec<String>,
    pub units: BTreeMap<String, BTreeMap<String, UnitActionProvenance>>,
}

/// Legacy RNG capture with trace state, matching `RngSnapshot::Legacy`.
#[derive(Clone, Debug)]
pub struct LegacyCapture {
    pub state: u32,
    pub calls: i64,
    pub epoch: String,
    pub tracing: bool,
    pub trace: Vec<crate::rng::LegacyTraceEntry>,
}

/// Detached RNG capture across the two existing generators.
#[derive(Clone, Debug)]
pub enum RngSnapshot {
    Named(crate::rng::NamedSnapshot),
    Legacy(LegacyCapture),
    MaxRoll,
}

impl RngSnapshot {
    pub fn of(rng: &RngRuntime) -> Self {
        match rng {
            RngRuntime::Named(named) => Self::Named(named.snapshot()),
            RngRuntime::Legacy(legacy) => {
                let snapshot = legacy.snapshot();
                Self::Legacy(LegacyCapture {
                    state: snapshot.state,
                    calls: snapshot.calls,
                    epoch: snapshot.epoch,
                    tracing: legacy.tracing(),
                    trace: legacy.trace().to_vec(),
                })
            }
            RngRuntime::MaxRoll => Self::MaxRoll,
        }
    }

    pub fn apply(&self, rng: &mut RngRuntime) -> Result<()> {
        match (self, rng) {
            (Self::Named(snapshot), RngRuntime::Named(named)) => named.restore(snapshot.clone()),
            (Self::Legacy(capture), RngRuntime::Legacy(legacy)) => legacy.restore_capture(
                LegacySnapshot {
                    state: capture.state,
                    calls: capture.calls,
                    epoch: capture.epoch.clone(),
                },
                capture.tracing,
                capture.trace.clone(),
            ),
            (Self::MaxRoll, RngRuntime::MaxRoll) => Ok(()),
            _ => Err(Error::InvalidSnapshot),
        }
    }

    pub fn to_json(&self) -> Value {
        self.to_result_json()
    }

    /// Run-result shape: named retains its existing fields; legacy keeps the
    /// existing `{state, calls, epoch}` fields and adds the recorded trace.
    pub fn to_result_json(&self) -> Value {
        match self {
            Self::MaxRoll => {
                let mut out = Map::new();
                out.insert("kind".into(), Value::String("max_roll".into()));
                Value::Object(out)
            }
            Self::Named(named) => {
                let mut streams = Map::new();
                let mut calls = Map::new();
                for stream in &named.streams {
                    streams.insert(stream.name.clone(), Value::from(stream.state));
                    calls.insert(stream.name.clone(), Value::from(stream.calls));
                }
                let mut out = Map::new();
                out.insert("kind".into(), Value::String("named".into()));
                out.insert("seed".into(), Value::from(named.seed));
                out.insert("streams".into(), Value::Object(streams));
                out.insert("calls".into(), Value::Object(calls));
                Value::Object(out)
            }
            Self::Legacy(capture) => {
                let mut out = Map::new();
                out.insert("kind".into(), Value::String("legacy".into()));
                out.insert("state".into(), Value::from(capture.state));
                out.insert("calls".into(), Value::from(capture.calls));
                out.insert("epoch".into(), Value::String(capture.epoch.clone()));
                out.insert("trace".into(), legacy_trace_json(&capture.trace));
                Value::Object(out)
            }
        }
    }

    /// Snapshot shape: complete state for restore, including legacy tracing
    /// flag and accumulated trace.
    pub fn to_snapshot_json(&self) -> Value {
        match self {
            Self::Named(_) => self.to_json(),
            Self::MaxRoll => self.to_json(),
            Self::Legacy(capture) => {
                let mut out = Map::new();
                out.insert("kind".into(), Value::String("legacy".into()));
                out.insert("state".into(), Value::from(capture.state));
                out.insert("calls".into(), Value::from(capture.calls));
                out.insert("epoch".into(), Value::String(capture.epoch.clone()));
                out.insert("tracing".into(), Value::Bool(capture.tracing));
                out.insert("trace".into(), legacy_trace_json(&capture.trace));
                Value::Object(out)
            }
        }
    }
}

fn legacy_trace_json(entries: &[crate::rng::LegacyTraceEntry]) -> Value {
    Value::Array(
        entries
            .iter()
            .map(|entry| {
                let mut out = Map::new();
                out.insert("consumer".into(), Value::String(entry.consumer.clone()));
                out.insert("bound".into(), Value::from(entry.bound));
                out.insert("state_before".into(), Value::from(entry.state_before));
                out.insert("state_after".into(), Value::from(entry.state_after));
                out.insert("advances".into(), Value::from(entry.advances));
                out.insert("value".into(), Value::from(entry.value));
                out.insert("epoch".into(), Value::String(entry.epoch.clone()));
                Value::Object(out)
            })
            .collect(),
    )
}

/// Result of a full scripted run.
#[derive(Clone, Debug)]
pub struct RunResult {
    pub name: String,
    pub seed: i64,
    pub profile: String,
    pub construction_error: String,
    pub runtime_error: String,
    pub log: Vec<String>,
    pub final_state: Value,
    pub rng: RngSnapshot,
    pub facts: Option<Value>,
}

impl RunResult {
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("name".into(), Value::String(self.name.clone()));
        out.insert("seed".into(), Value::from(self.seed));
        out.insert("profile".into(), Value::String(self.profile.clone()));
        out.insert(
            "construction_error".into(),
            Value::String(self.construction_error.clone()),
        );
        out.insert(
            "runtime_error".into(),
            Value::String(self.runtime_error.clone()),
        );
        out.insert(
            "log".into(),
            Value::Array(self.log.iter().cloned().map(Value::String).collect()),
        );
        out.insert("final".into(), self.final_state.clone());
        out.insert("rng".into(), self.rng.to_json());
        if let Some(facts) = &self.facts {
            out.insert("facts".into(), facts.clone());
        }
        Value::Object(out)
    }
}

/// The single native owned tactical state.
#[derive(Clone)]
pub struct Battle {
    pub name: String,
    pub seed: i64,
    pub profile: String,
    pub construction_error: String,
    pub runtime_error: String,
    pub field: Spatial,
    pub sides: Vec<Side>,
    pub units: Vec<Combatant>,
    unit_index: HashMap<String, usize>,
    tokens: HashMap<String, i64>,
    token_units: HashMap<i64, String>,
    pub schedule: Schedule,
    pub rng: RngRuntime,
    pub aura_book: AuraBook,
    pub actions: BTreeMap<String, Action>,
    pub unit_actions: BTreeMap<String, BTreeMap<String, Action>>,
    pub action_refusals: BTreeMap<String, BTreeMap<String, String>>,
    pub action_provenance: ActionCompositionProvenance,
    death_resolver: GenesisDeathReplacementResolver,
    resolver_input: ResolverInput,
    pub observations: Vec<BattleObservation>,
    pub log: Vec<String>,
    facts: Option<Facts>,
    facts_enabled: bool,
    opening_restrictions: Vec<OpeningRestriction>,
}

impl Default for Battle {
    fn default() -> Self {
        Self {
            name: "unnamed".to_string(),
            seed: 0,
            profile: String::new(),
            construction_error: String::new(),
            runtime_error: String::new(),
            field: Spatial::empty(),
            sides: Vec::new(),
            units: Vec::new(),
            unit_index: HashMap::new(),
            tokens: HashMap::new(),
            token_units: HashMap::new(),
            schedule: Schedule::new(),
            rng: RngRuntime::named(0),
            aura_book: AuraBook::new(),
            actions: BTreeMap::new(),
            unit_actions: BTreeMap::new(),
            action_refusals: BTreeMap::new(),
            action_provenance: ActionCompositionProvenance::default(),
            death_resolver: GenesisDeathReplacementResolver::new(ResolverInput::new("native")),
            resolver_input: ResolverInput::new("native"),
            observations: Vec::new(),
            log: Vec::new(),
            facts: None,
            facts_enabled: false,
            opening_restrictions: Vec::new(),
        }
    }
}

pub const PROFILE_REQUIRED: &str = "scenario configuration requires explicit \"profile\"; the omitted-profile native fallback was removed";
pub const RNG_REMOVED: &str = "scenario configuration key \"rng\" was removed; use explicit \"profile\" (\"genesis\" for LegacyRng or \"native\" for named streams)";
pub const NEW_HORIZONS_INCOMPLETE: &str =
    "scenario profile \"new_horizons\" is incomplete: minimum rules assignment is not defined";

impl Battle {
    /// Build from an already-normalized scenario specification. Content
    /// normalization (canonical `def` resolution) stays in GDScript; `build`
    /// receives resolved inline units and normalized action composition.
    #[allow(clippy::field_reassign_with_default)]
    fn build_unchecked(spec: &Value) -> Battle {
        let mut battle = Battle::default();
        battle.name = spec
            .get("name")
            .map_or_else(|| "unnamed".to_string(), gd_string);
        battle.seed = spec.get("seed").map_or(0, |v| gd_int(v, 0));

        if spec.get("rng").is_some() {
            battle.construction_error = RNG_REMOVED.to_string();
            return battle;
        }
        let Some(profile_value) = spec.get("profile") else {
            battle.construction_error = PROFILE_REQUIRED.to_string();
            return battle;
        };
        let profile = gd_string(profile_value).trim().to_lowercase();
        if profile == "new_horizons" {
            battle.construction_error = NEW_HORIZONS_INCOMPLETE.to_string();
            return battle;
        }
        if profile != "genesis" && profile != "native" {
            battle.construction_error = format!("unknown scenario profile \"{profile}\"");
            return battle;
        }
        battle.profile = profile.clone();
        battle.rng = if profile == "genesis" {
            RngRuntime::legacy(battle.seed)
        } else {
            RngRuntime::named(battle.seed)
        };
        if let Some(override_value) = spec.get("rng_override")
            && !override_value.is_null()
        {
            match Self::rng_from_snapshot_value(override_value) {
                Ok(rng) => battle.rng = rng,
                Err(_) => {
                    return failed_battle(battle, "invalid rng_override".to_string());
                }
            }
        }

        let resolver_input = Self::resolver_input_from_spec(spec, &profile);
        battle.death_resolver = GenesisDeathReplacementResolver::new(resolver_input.clone());
        battle.resolver_input = resolver_input;
        if !battle.death_resolver.configuration_error.is_empty() {
            let error = battle.death_resolver.configuration_error.clone();
            return failed_battle(battle, error);
        }

        let composition = match ParsedComposition::parse(spec) {
            Ok(parsed) => parsed,
            Err(message) => return failed_battle(battle, message),
        };
        let requested_mode = spec.get("action_load_mode").map(gd_string);
        let mode = match requested_mode {
            Some(mode) => mode,
            None => composition
                .mode
                .clone()
                .unwrap_or_else(|| "strict".to_string()),
        };
        if mode != "strict" && mode != "permissive" {
            return failed_battle(battle, format!("unknown action load mode '{mode}'"));
        }
        if !composition.ok || (mode == "strict" && !composition.diagnostics.is_empty()) {
            return failed_battle(
                battle,
                format!(
                    "action composition failed: {}",
                    diagnostic_messages(&composition.diagnostics)
                ),
            );
        }

        battle.field = Self::build_field(spec.get("battlefield"));
        if let Err(message) = battle.build_sides(spec) {
            return failed_battle(battle, message);
        }
        if let Err(message) = battle.build_auras(spec) {
            return failed_battle(battle, message);
        }
        let diagnostics = match battle.resolve_actions(spec, &composition, &mode) {
            Ok(diagnostics) => diagnostics,
            Err(message) => return failed_battle(battle, message),
        };
        if mode == "strict" {
            let malformed: Vec<Value> = diagnostics
                .iter()
                .filter(|entry| {
                    entry.get("code").and_then(Value::as_str) == Some("malformed_grant")
                })
                .cloned()
                .collect();
            if !malformed.is_empty() {
                return failed_battle(
                    battle,
                    format!(
                        "action composition failed: {}",
                        diagnostic_messages(&malformed)
                    ),
                );
            }
        }
        battle.action_provenance.diagnostics = diagnostics;
        battle.action_provenance.mode = mode;
        battle
    }

    /// Resolve per-unit normalized action definitions, grants, refusals and
    /// provenance. Returns the complete diagnostic list (composition + unit).
    #[allow(clippy::collapsible_if)]
    fn resolve_actions(
        &mut self,
        spec: &Value,
        composition: &ParsedComposition,
        mode: &str,
    ) -> std::result::Result<Vec<Value>, String> {
        let mut catalogue = composition.definitions.clone();
        let mut inline_actions: Vec<String> = Vec::new();
        if let Some(actions) = spec.get("actions").and_then(Value::as_array) {
            for entry in actions {
                let action = Action::from_dict(entry)?;
                if action.id.is_empty() {
                    continue;
                }
                if !inline_actions.contains(&action.id) {
                    inline_actions.push(action.id.clone());
                }
                catalogue.insert(action.id.clone(), action);
            }
        }
        let pack = composition.pack.clone();
        let source_map = &composition.source_map;
        let mut diagnostics = composition.diagnostics.clone();
        let mut unit_specs: HashMap<String, &Map<String, Value>> = HashMap::new();
        if let Some(sides) = spec.get("sides").and_then(Value::as_array) {
            for side in sides {
                if let Some(units) = side.get("units").and_then(Value::as_array) {
                    for unit_spec in units {
                        if let Some(map) = unit_spec.as_object() {
                            unit_specs.insert(unit_instance_id(map), map);
                        }
                    }
                }
            }
        }
        let mut unit_actions = BTreeMap::new();
        let mut action_refusals = BTreeMap::new();
        let mut provenance_units = BTreeMap::new();
        for side in &self.sides {
            for instance_id in &side.units {
                let Some(unit) = self.unit(instance_id) else {
                    continue;
                };
                let content_id = unit.content_id.clone();
                let unit_display = if content_id.is_empty() {
                    instance_id.clone()
                } else {
                    content_id.clone()
                };
                let mut raw_grants: Vec<RawGrant> = Vec::new();
                if let Some(grants) = composition.grants.get(&content_id) {
                    for grant in grants {
                        raw_grants.push(RawGrant {
                            canonical_id: grant.canonical_id.clone(),
                            overrides: grant.overrides.clone(),
                            origin: "composition".to_string(),
                        });
                    }
                }
                let mut refusals: BTreeMap<String, String> = BTreeMap::new();
                if let Some(unit_spec) = unit_specs.get(instance_id) {
                    if let Some(raw) = unit_spec
                        .get("__scenario_action_grants")
                        .and_then(Value::as_array)
                    {
                        for entry in raw {
                            let Some(entry_map) = entry.as_object() else {
                                let message =
                                    format!("action grant for '{unit_display}' must be an object");
                                let candidate = namespace_action(&pack, -1);
                                refusals.insert(candidate.clone(), message.clone());
                                diagnostics.push(json!({
                                    "code": "malformed_grant",
                                    "message": message,
                                    "unit": unit_display,
                                    "source_id": -1,
                                    "canonical_id": candidate,
                                }));
                                continue;
                            };
                            let source_id = match entry_map.get("source_id") {
                                Some(Value::Number(number)) => number.as_i64(),
                                _ => None,
                            };
                            let Some(source_id) = source_id else {
                                let message = format!(
                                    "action grant for '{unit_display}' requires an integer source_id"
                                );
                                let candidate = namespace_action(&pack, -1);
                                refusals.insert(candidate.clone(), message.clone());
                                diagnostics.push(json!({
                                    "code": "malformed_grant",
                                    "message": message,
                                    "unit": unit_display,
                                    "source_id": -1,
                                    "canonical_id": candidate,
                                }));
                                continue;
                            };
                            let candidate = source_map
                                .get(&source_id)
                                .cloned()
                                .unwrap_or_else(|| namespace_action(&pack, source_id));
                            if let Some(error) = entry_map.get("error") {
                                let message = match error {
                                    Value::String(text) => text.clone(),
                                    _ => format!(
                                        "action grant for '{unit_display}' source {source_id} has a malformed error"
                                    ),
                                };
                                refusals.insert(candidate.clone(), message.clone());
                                diagnostics.push(json!({
                                    "code": "malformed_grant",
                                    "message": message,
                                    "unit": unit_display,
                                    "source_id": source_id,
                                    "canonical_id": candidate,
                                }));
                                continue;
                            }
                            let mut overrides: BTreeMap<String, i64> = BTreeMap::new();
                            let mut override_error: Option<String> = None;
                            if let Some(overrides_value) = entry_map.get("overrides") {
                                match overrides_value {
                                    Value::Object(override_map) => {
                                        let mut forbidden: Vec<String> = override_map
                                            .keys()
                                            .filter(|key| key.as_str() != "magnitude")
                                            .cloned()
                                            .collect();
                                        forbidden.sort();
                                        if !forbidden.is_empty() {
                                            override_error = Some(format!(
                                                "action grant for '{unit_display}' source {source_id} overrides forbidden fields: {}",
                                                forbidden.join(", ")
                                            ));
                                        } else if let Some(value) = override_map.get("magnitude") {
                                            match value.as_i64() {
                                                Some(magnitude) => {
                                                    overrides
                                                        .insert("magnitude".to_string(), magnitude);
                                                }
                                                None => {
                                                    override_error = Some(format!(
                                                        "action grant magnitude for '{unit_display}' source {source_id} must be an integer"
                                                    ));
                                                }
                                            }
                                        }
                                    }
                                    _ => {
                                        override_error = Some(format!(
                                            "action grant for '{unit_display}' source {source_id} has malformed overrides"
                                        ));
                                    }
                                }
                            }
                            if let Some(message) = override_error {
                                refusals.insert(candidate.clone(), message.clone());
                                diagnostics.push(json!({
                                    "code": "malformed_grant",
                                    "message": message,
                                    "unit": unit_display,
                                    "source_id": source_id,
                                    "canonical_id": candidate,
                                }));
                                continue;
                            }
                            let Some(resolved) = source_map.get(&source_id) else {
                                let message = format!(
                                    "unit '{unit_display}' has unresolved required action grant source {source_id}"
                                );
                                refusals.insert(candidate, message);
                                continue;
                            };
                            raw_grants.push(RawGrant {
                                canonical_id: resolved.clone(),
                                overrides,
                                origin: "grant".to_string(),
                            });
                        }
                    }
                }
                let mut available: BTreeMap<String, Action> = BTreeMap::new();
                let mut provenance: BTreeMap<String, UnitActionProvenance> = BTreeMap::new();
                // Inline fixture actions are granted to every battle unit, matching
                // the GDScript composition (available[action_id] = catalogue[action_id]).
                for action_id in &inline_actions {
                    if let Some(action) = catalogue.get(action_id) {
                        available.insert(action_id.clone(), action.clone());
                        provenance.insert(
                            action_id.clone(),
                            UnitActionProvenance {
                                canonical_id: action_id.clone(),
                                source_id: action.source_id,
                                origin: "inline".to_string(),
                                overrides: BTreeMap::new(),
                            },
                        );
                    }
                }
                for grant in raw_grants {
                    let Some(definition) = catalogue.get(&grant.canonical_id) else {
                        continue;
                    };
                    let resolved = definition
                        .with_magnitude_override(grant.overrides.get("magnitude").copied());
                    provenance.insert(
                        grant.canonical_id.clone(),
                        UnitActionProvenance {
                            canonical_id: grant.canonical_id.clone(),
                            source_id: definition.source_id,
                            origin: grant.origin,
                            overrides: grant.overrides.clone(),
                        },
                    );
                    available.insert(grant.canonical_id, resolved);
                }
                if let Some(composed_refusals) = composition.refusals.get(&content_id) {
                    for (action_id, message) in composed_refusals {
                        refusals.insert(action_id.clone(), message.clone());
                    }
                }
                if !refusals.is_empty() {
                    action_refusals.insert(instance_id.clone(), refusals);
                }
                unit_actions.insert(instance_id.clone(), available);
                provenance_units.insert(instance_id.clone(), provenance);
            }
        }
        self.actions = catalogue;
        self.unit_actions = unit_actions;
        self.action_refusals = action_refusals;
        self.action_provenance = ActionCompositionProvenance {
            pack,
            profile: self.profile.clone(),
            mode: mode.to_string(),
            source_map: composition.source_map.clone(),
            diagnostics: Vec::new(),
            inline_actions,
            units: provenance_units,
        };
        Ok(diagnostics)
    }

    fn resolver_input_from_spec(spec: &Value, profile: &str) -> ResolverInput {
        let mut input = ResolverInput::new(profile);
        input.mode = spec
            .get("death_replacement_load_mode")
            .map_or_else(|| "strict".to_string(), gd_string);
        input.compatibility_override = spec
            .get("content_compatibility_override")
            .map_or_else(String::new, gd_string);
        input.provider_can_resolve_sources = spec
            .get("provider_can_resolve_sources")
            .is_some_and(|v| v.as_bool().unwrap_or(false));
        input.compatibility = spec
            .get("content_compatibility")
            .and_then(|v| v.as_object().cloned());
        if let Some(sources) = spec.get("replacement_sources").and_then(|v| v.as_object()) {
            for (key, value) in sources {
                let record: i64 = key.parse().unwrap_or(-1);
                if value.is_null() {
                    input.sources.insert(record, None);
                } else {
                    input.sources.insert(record, Some(value.clone()));
                }
            }
        }
        input
    }

    fn build_field(spec: Option<&Value>) -> Spatial {
        let width = spec
            .and_then(|v| v.get("width"))
            .map_or(7, |v| gd_int(v, 7))
            .max(1);
        let height = spec
            .and_then(|v| v.get("height"))
            .map_or(7, |v| gd_int(v, 7))
            .max(1);
        let Ok(mut field) = Spatial::new(width, height) else {
            return Spatial::empty();
        };
        if let Some(tiles) = spec.and_then(|v| v.get("tiles")).and_then(|v| v.as_array()) {
            for tile in tiles {
                let col = gd_int(&tile["col"], 0);
                let row = gd_int(&tile["row"], 0);
                let hex = offset_to_axial(col, row);
                if tile.get("bf_object").is_some() {
                    let _ = field.set_bf_object(hex, gd_int(&tile["bf_object"], 0));
                }
                if tile.get("move_cost").is_some() {
                    let _ = field.set_move_cost(hex, gd_int(&tile["move_cost"], 0));
                }
                if tile.get("stam_cost").is_some() {
                    let _ = field.set_stam_cost(hex, gd_int(&tile["stam_cost"], 0));
                }
            }
        }
        field
    }

    fn set_unit_stat(
        unit: &mut Combatant,
        key: &str,
        value: &Value,
    ) -> std::result::Result<(), String> {
        let int = gd_int(value, 0);
        match key {
            "name" => unit.name = gd_string(value),
            "content_id" => unit.content_id = gd_string(value),
            "instance_id" => unit.instance_id = gd_string(value),
            "definition_id" => unit.definition_id = int,
            "tier" => unit.tier = int,
            "attack" => unit.attack = int,
            "counter_attack" => unit.counter_attack = int,
            "ranged_attack" => unit.ranged_attack = int,
            "shooting_range" => unit.shooting_range = int,
            "defence" => unit.defence = int,
            "ranged_defence" => unit.ranged_defence = int,
            "resist" => unit.resist = int,
            "life_base" => unit.life_base = int,
            "life" => unit.life = int,
            "stamina_base" => unit.stamina_base = int,
            "stamina" => unit.set_stamina(int),
            "morale_base" => unit.morale_base = int,
            "morale" => unit.morale = int,
            "speed" => unit.speed = int,
            "attack_bonus" => unit.attack_bonus = int,
            "defence_bonus" => unit.defence_bonus = int,
            "conditional_bonus" => unit.conditional_bonus = int,
            "ammo_base" => unit.ammo_base = int,
            "ammo" => unit.set_ammo(int),
            "stamina_recovery" => unit.stamina_recovery = int,
            "movement_remaining" => unit.set_movement_remaining(int),
            "steps_this_round" => unit.set_steps_this_round(int),
            "action_spent" => unit.set_action_spent(value.as_bool().unwrap_or(false)),
            "forced_rest" => unit.set_forced_rest(value.as_bool().unwrap_or(false)),
            "resting" => unit.set_resting(value.as_bool().unwrap_or(false)),
            "alive" => unit.alive = value.as_bool().unwrap_or(true),
            "battle_owned" => unit.battle_owned = value.as_bool().unwrap_or(false),
            "discarded" => unit.discarded = value.as_bool().unwrap_or(false),
            "morale_break_accumulator" => unit.morale_break_accumulator = int,
            "flags" => {
                for flag in value.as_array().cloned().unwrap_or_default() {
                    unit.set_flag(gd_string(&flag));
                }
            }
            "subtypes" => {
                for subtype in value.as_array().cloned().unwrap_or_default() {
                    unit.add_subtype(gd_string(&subtype));
                }
            }
            "modifiers" => {
                for spec in value.as_array().cloned().unwrap_or_default() {
                    {
                        let modifier = Modifier::from_dict(&spec, 0, "")?;
                        unit.modifiers.push(modifier)
                    }
                }
            }
            "statuses" => {
                for spec in value.as_array().cloned().unwrap_or_default() {
                    if spec.get("prevents_action").is_some() {
                        return Err(format!(
                            "status '{}' uses removed field 'prevents_action'",
                            spec.get("id").map_or_else(|| "?".to_string(), gd_string)
                        ));
                    }
                    let status = Status::from_dict(&spec).map_err(|e| {
                        format!(
                            "status '{}': {}",
                            spec.get("id").map_or_else(|| "?".to_string(), gd_string),
                            e
                        )
                    })?;
                    statuses::apply(unit, status);
                }
            }
            "damage_received" => {
                for (index, item) in value
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .take(4)
                    .enumerate()
                {
                    unit.damage_received[index] = gd_int(item, 0);
                }
            }
            "once_per_round" => {
                let sources = value
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(gd_string)
                    .collect();
                unit.activation.replace_limiters(sources);
            }
            "original_definition" => {
                let definition = Definition::from_json(value).map_err(|e| e.to_string())?;
                unit.original_definition = definition.normalize(-1);
            }
            "__scenario_resolved_content_id" => {
                if let Some(text) = value.as_str() {
                    unit.content_id = text.to_string();
                } else {
                    return Err("__scenario_resolved_content_id must be a string".to_string());
                }
            }
            "id" | "at" | "auras" | "__scenario_action_grants" => {}
            _ => return Err(format!("unknown construction field '{key}'")),
        }
        Ok(())
    }

    fn build_sides(&mut self, spec: &Value) -> std::result::Result<(), String> {
        let Some(sides) = spec.get("sides").and_then(|v| v.as_array()) else {
            return Ok(());
        };
        for side_spec in sides {
            let id = gd_int(side_spec.get("id").unwrap_or(&Value::Null), 0);
            let name = side_spec
                .get("name")
                .map_or_else(|| id.to_string(), gd_string);
            let initiative = side_spec
                .get("leader_initiative")
                .map_or(0, |v| gd_int(v, 0));
            let is_attacker = side_spec
                .get("is_attacker")
                .is_some_and(|v| v.as_bool().unwrap_or(false));
            let mut side = Side {
                id,
                name,
                leader_initiative: initiative,
                is_attacker,
                passed: false,
                units: Vec::new(),
            };
            for unit_spec in side_spec
                .get("units")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default()
            {
                let mut unit = Combatant::new();
                if let Value::Object(map) = &unit_spec {
                    unit.name = map
                        .get("name")
                        .map_or_else(|| "unit".to_string(), gd_string);
                    unit.instance_id = map.get("id").map_or_else(|| unit.name.clone(), gd_string);
                    for (key, value) in map {
                        Self::set_unit_stat(&mut unit, key, value)?;
                    }
                    if !map.contains_key("life_base") {
                        unit.life_base = unit.life;
                    }
                    if !map.contains_key("stamina_base") {
                        unit.stamina_base = unit.stamina();
                    }
                    if !map.contains_key("morale_base") {
                        unit.morale_base = unit.morale;
                    }
                    if !map.contains_key("ammo_base") {
                        unit.ammo_base = unit.ammo();
                    }
                    if let Some(resolved) = map.get("__scenario_resolved_content_id") {
                        unit.content_id = gd_string(resolved);
                    }
                }
                if !unit.original_definition.is_empty() {
                    unit.original_definition = unit.original_definition.normalize(-1);
                }
                if unit.instance_id.is_empty() {
                    unit.instance_id = unit.name.clone();
                }
                if self.unit_index.contains_key(&unit.instance_id) {
                    return Err(format!(
                        "duplicate unit instance id '{}' — give each unit an explicit \"id\" when several share a display name",
                        unit.instance_id
                    ));
                }
                let Some(at) = unit_spec.get("at").and_then(|v| v.as_array()) else {
                    return Err(format!(
                        "unit '{}' requires battle placement \"at\"",
                        unit.instance_id
                    ));
                };
                if at.len() != 2 {
                    return Err(format!(
                        "unit '{}' has a malformed placement",
                        unit.instance_id
                    ));
                }
                let hex = offset_to_axial(gd_int(&at[0], 0), gd_int(&at[1], 0));
                match self.field.place(hex) {
                    Ok(token) => {
                        self.tokens.insert(unit.instance_id.clone(), token);
                        self.token_units.insert(token, unit.instance_id.clone());
                    }
                    Err(_) => {
                        return Err(format!(
                            "cannot place unit '{}' at [{},{}]",
                            unit.instance_id,
                            gd_int(&at[0], 0),
                            gd_int(&at[1], 0)
                        ));
                    }
                }
                let instance_id = unit.instance_id.clone();
                let index = self.units.len();
                self.units.push(unit);
                self.unit_index.insert(instance_id.clone(), index);
                side.units.push(instance_id);
            }
            self.sides.push(side);
        }
        Ok(())
    }

    fn build_auras(&mut self, spec: &Value) -> std::result::Result<(), String> {
        let Some(sides) = spec.get("sides").and_then(|v| v.as_array()) else {
            return Ok(());
        };
        for side_spec in sides {
            for unit_spec in side_spec
                .get("units")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default()
            {
                let Some(declared) = unit_spec.get("auras").and_then(|v| v.as_array()) else {
                    continue;
                };
                if declared.is_empty() {
                    continue;
                }
                let source = if let Some(id) = unit_spec.get("id") {
                    gd_string(id)
                } else {
                    unit_spec.get("name").map_or_else(String::new, gd_string)
                };
                let source = if source.is_empty() {
                    unit_spec.get("name").map_or_else(String::new, gd_string)
                } else {
                    source
                };
                for aura_spec in declared {
                    let aura = Aura::from_dict(aura_spec, &source)
                        .map_err(|e| format!("invalid aura: {e}"))?;
                    self.aura_book.push(&source, aura);
                }
            }
        }
        Ok(())
    }

    // -- world / identity ---------------------------------------------------

    pub fn unit(&self, id: &str) -> Option<&Combatant> {
        self.unit_index.get(id).map(|index| &self.units[*index])
    }

    fn index_of(&self, id: &str) -> Option<usize> {
        self.unit_index.get(id).copied()
    }

    pub fn unit_mut(&mut self, id: &str) -> Option<&mut Combatant> {
        let index = *self.unit_index.get(id)?;
        Some(&mut self.units[index])
    }

    pub fn unit_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.unit_index.keys().cloned().collect();
        ids.sort();
        ids
    }

    pub fn side_of(&self, id: &str) -> Option<i64> {
        self.sides
            .iter()
            .find(|side| side.units.iter().any(|entry| entry == id))
            .map(|side| side.id)
    }

    pub fn unit_position(&self, id: &str) -> Option<Hex> {
        let token = *self.tokens.get(id)?;
        if token == 0 {
            return None;
        }
        self.field.first_token_location(&[token])
    }

    pub fn living(&self, side: i64) -> Vec<String> {
        self.sides
            .iter()
            .find(|s| s.id == side)
            .map(|s| {
                s.units
                    .iter()
                    .filter(|id| self.unit(id).is_some_and(|u| u.alive && u.life > 0))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn battle_over(&self) -> bool {
        self.sides
            .iter()
            .any(|side| self.living(side.id).is_empty())
    }

    pub fn winning_side(&self) -> i64 {
        if !self.battle_over() {
            return -1;
        }
        for side in &self.sides {
            if !self.living(side.id).is_empty() {
                return side.id;
            }
        }
        -1
    }

    pub fn round_number(&self) -> i64 {
        self.schedule.round_number()
    }

    pub fn active_side(&self) -> i64 {
        self.schedule.active_side()
    }

    fn speed_contribution(&self, unit: &Combatant) -> i64 {
        let context = DamageContext {
            pipeline: Some(&PIPELINE),
            environment: None,
        };
        context.speed_contribution(unit)
    }

    fn round_input(&self, unit: &Combatant) -> RoundInput {
        RoundInput {
            speed: unit.speed,
            contribution: self.speed_contribution(unit),
            stamina_base: unit.stamina_base,
            stamina_recovery: unit.stamina_recovery,
            zud: unit.has_flag("Зуд"),
        }
    }

    fn side_views(&self) -> Result<Vec<SideView>> {
        let mut views = Vec::with_capacity(self.sides.len());
        for side in &self.sides {
            let mut units = Vec::with_capacity(side.units.len());
            for id in &side.units {
                let unit = self.unit(id).ok_or(Error::InvalidRequest)?;
                units.push(UnitState::new(
                    unit.alive,
                    unit.alive && unit.life > 0,
                    self.round_input(unit),
                    unit.activation.clone(),
                ));
            }
            views.push(SideView::new(
                SideState::new(
                    side.id,
                    side.leader_initiative,
                    side.is_attacker,
                    side.passed,
                ),
                units,
            ));
        }
        Ok(views)
    }

    fn apply_side_views(&mut self, views: &[SideView]) {
        for (side_index, view) in views.iter().enumerate() {
            if side_index >= self.sides.len() {
                continue;
            }
            self.sides[side_index].passed = view.state.passed;
            for (unit_index, unit_state) in view.units.iter().enumerate() {
                let Some(id) = self.sides[side_index].units.get(unit_index).cloned() else {
                    continue;
                };
                if let Some(index) = self.unit_index.get(&id).copied() {
                    self.units[index].activation = unit_state.activation.clone();
                }
            }
        }
    }

    pub fn begin_battle(&mut self) -> Result<()> {
        let mut views = self.side_views()?;
        self.schedule.begin_battle(&mut views)?;
        self.apply_side_views(&views);
        self.log
            .push(format!("== {} (seed {}) ==", self.name, self.seed));
        self.log.push(format!(
            "-- round {}, side {} first --",
            self.round_number(),
            self.active_side()
        ));
        Ok(())
    }

    pub fn end_phase(&mut self) -> Result<bool> {
        let mut views = self.side_views()?;
        let outcome = self.schedule.end_phase(&mut views)?;
        self.apply_side_views(&views);
        Ok(outcome.new_round)
    }

    pub fn phase_done(&self, side: i64) -> bool {
        let mut activations = Vec::new();
        let mut flags = Vec::new();
        if let Some(side_entry) = self.sides.iter().find(|s| s.id == side) {
            for id in &side_entry.units {
                if let Some(unit) = self.unit(id) {
                    activations.push(unit.activation.clone());
                    flags.push(unit.alive);
                    flags.push(unit.alive && unit.life > 0);
                }
            }
        }
        let states: Vec<UnitState> = activations
            .into_iter()
            .zip(flags.chunks(2))
            .map(|(activation, chunk)| {
                UnitState::new(chunk[0], chunk[1], RoundInput::default(), activation)
            })
            .collect();
        crate::schedule::phase_done(&states)
    }

    pub fn activatable(&self, side: i64) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(side_entry) = self.sides.iter().find(|s| s.id == side) {
            for id in &side_entry.units {
                if let Some(unit) = self.unit(id)
                    && unit.alive
                    && unit.life > 0
                    && unit.activation.has_resources(unit.alive)
                {
                    out.push(id.clone());
                }
            }
        }
        out
    }
}

impl AuraWorld for Battle {
    fn unit(&self, id: &str) -> Option<&Combatant> {
        Battle::unit(self, id)
    }
    fn field(&self) -> &Spatial {
        &self.field
    }
    fn unit_position(&self, id: &str) -> Option<Hex> {
        Battle::unit_position(self, id)
    }
    fn side_of(&self, id: &str) -> Option<i64> {
        Battle::side_of(self, id)
    }
}

impl Environment for Battle {
    fn modifiers_for(&self, unit: &Combatant) -> Vec<Modifier> {
        auras::modifiers_for(unit, &self.aura_book, self, None)
    }
}

impl BattleWorld for Battle {
    fn unit_mut(&mut self, id: &str) -> Option<&mut Combatant> {
        Battle::unit_mut(self, id)
    }
    fn occupant_at(&self, at: Hex) -> Option<String> {
        let token = self.field.occupant_token(at);
        if token == 0 {
            None
        } else {
            self.token_units.get(&token).cloned()
        }
    }
    fn remove_occupant(&mut self, at: Hex) {
        let old = self.field.remove_occupant(at);
        if old != 0 {
            self.token_units.remove(&old);
            self.tokens.retain(|_, token| *token != old);
        }
    }
    fn side_ids(&self) -> Vec<i64> {
        self.sides.iter().map(|side| side.id).collect()
    }
    fn side_units(&self, side: i64) -> Vec<String> {
        self.sides
            .iter()
            .find(|entry| entry.id == side)
            .map(|entry| entry.units.clone())
            .unwrap_or_default()
    }
    fn remove_from_side(&mut self, side: i64, id: &str) {
        if let Some(entry) = self.sides.iter_mut().find(|entry| entry.id == side) {
            entry.units.retain(|unit| unit != id);
        }
    }
    fn add_to_side(&mut self, side: i64, id: &str) {
        if let Some(entry) = self.sides.iter_mut().find(|entry| entry.id == side)
            && !entry.units.iter().any(|unit| unit == id)
        {
            entry.units.push(id.to_string());
        }
    }
}

fn format_lifecycle_value(value: &Value) -> String {
    match value {
        Value::Bool(flag) => flag.to_string(),
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Null => "null".to_string(),
        other => other.to_string(),
    }
}

pub fn format_lifecycle(event: &LifecycleEvent) -> String {
    let mut details: Vec<(String, String)> = event
        .kind
        .details()
        .into_iter()
        .map(|(key, value)| (key, format_lifecycle_value(&value)))
        .collect();
    details.sort_by(|a, b| a.0.cmp(&b.0));
    let suffix = if details.is_empty() {
        String::new()
    } else {
        format!(
            " {}",
            details
                .iter()
                .map(|(key, value)| format!("{key}={value}"))
                .collect::<Vec<_>>()
                .join(",")
        )
    };
    format!(
        "  [lifecycle] {} {}{}",
        event.unit,
        event.kind.event_name(),
        suffix
    )
}

struct QueryContext {
    command_name: String,
    unit_label: String,
    target_label: String,
    restriction: String,
    action_reason: String,
    col: i64,
    row: i64,
}

/// Action command resolution (`Scenario._resolve_action_command`).
struct PreparedAction {
    reason: String,
    refusal: String,
    action: Option<Action>,
    plan: Vec<Operation>,
}

impl PreparedAction {
    fn refused(reason: String, refusal: &str) -> Self {
        Self {
            reason,
            refusal: refusal.to_string(),
            action: None,
            plan: Vec::new(),
        }
    }

    fn ok(action: Action, plan: Vec<Operation>) -> Self {
        Self {
            reason: String::new(),
            refusal: String::new(),
            action: Some(action),
            plan,
        }
    }
}

impl Battle {
    pub fn label(&self, id: &str) -> String {
        self.unit(id).map_or_else(|| id.to_string(), |u| u.label())
    }

    fn command_name(op: &str) -> String {
        match op {
            "attack" => "melee".to_string(),
            "shoot" => "ranged".to_string(),
            "end_phase" => "pass".to_string(),
            other => other.to_string(),
        }
    }

    fn command_capability(op: &str) -> Option<i64> {
        match op {
            "move" => Some(Capability::Movement.code()),
            "attack" => Some(Capability::Melee.code()),
            "shoot" => Some(Capability::Ranged.code()),
            _ => None,
        }
    }

    fn restriction_reason_for(&self, unit: &Combatant, capability: i64) -> String {
        statuses::restriction_reason(unit, capability)
    }

    fn resolve_action_command(
        &self,
        unit_id: &str,
        action_id: &str,
        target_id: Option<&str>,
    ) -> PreparedAction {
        if let Some(refusals) = self.action_refusals.get(unit_id)
            && let Some(message) = refusals.get(action_id)
        {
            return PreparedAction::refused(
                format!("unresolved action grant: {message}"),
                "validation",
            );
        }
        let available = self.unit_actions.get(unit_id);
        let action = match available.and_then(|map| map.get(action_id)) {
            Some(action) => action.clone(),
            None => {
                if self.actions.contains_key(action_id) {
                    return PreparedAction::refused(
                        "action is not granted".to_string(),
                        "validation",
                    );
                }
                return PreparedAction::refused(format!("unknown action '{action_id}'"), "unknown");
            }
        };
        let resolution = resolve_recipe(&action);
        if !resolution.supported {
            if resolution.reason.starts_with("invalid declarative recipe") {
                return PreparedAction::refused(
                    format!("action {} refuses: {}", action.id, resolution.reason),
                    "unsupported",
                );
            }
            return PreparedAction::refused(resolution.reason, "unsupported");
        }
        let Some(unit) = self.unit(unit_id) else {
            return PreparedAction::refused(format!("unknown action '{action_id}'"), "unknown");
        };
        let restriction = self.restriction_reason_for(unit, Capability::ActivatedAction.code());
        if !restriction.is_empty() {
            return PreparedAction::refused(restriction, "restriction");
        }
        let suppressed = {
            let context = DamageContext {
                pipeline: Some(&PIPELINE),
                environment: Some(self),
            };
            damage::has_effective_modifier_semantic(
                unit,
                ModifierSemantic::StaminaMutationSuppressed,
                Some(&context),
            )
        };
        let refusal = action.availability(unit, suppressed);
        if refusal != ActionRefusal::Ok {
            return PreparedAction::refused(refusal.text().to_string(), "validation");
        }
        let Some(target_id) = target_id else {
            return PreparedAction::refused(
                "requires an existing target".to_string(),
                "validation",
            );
        };
        let Some(target) = self.unit(target_id) else {
            return PreparedAction::refused(
                "requires an existing target".to_string(),
                "validation",
            );
        };
        if !target.alive || target.life <= 0 {
            return PreparedAction::refused(
                format!("{} is down and cannot be targeted", target.label()),
                "validation",
            );
        }
        if self.side_of(target_id) == self.side_of(unit_id) {
            return PreparedAction::refused(
                format!("{} is on the same side as {}", target.label(), unit.label()),
                "validation",
            );
        }
        let unit_pos = self.unit_position(unit_id);
        let target_pos = self.unit_position(target_id);
        if let (Some(unit_pos), Some(target_pos)) = (unit_pos, target_pos)
            && Spatial::distance(unit_pos, target_pos) != 1
        {
            return PreparedAction::refused(
                format!("{} is not adjacent to {}", target.label(), unit.label()),
                "validation",
            );
        }
        for excluded in &action.excluded_targets {
            if target.has_flag(excluded) || target.has_subtype(excluded) {
                return PreparedAction::refused(
                    format!("{} is excluded by {}", target.label(), action.id),
                    "validation",
                );
            }
        }
        PreparedAction::ok(action, resolution.plan)
    }

    fn refusal_text(&self, refusal: Refusal, ctx: &QueryContext, command: &Command) -> String {
        use command::Refusal as R;
        match refusal {
            R::ConstructionFailed => {
                format!("scenario construction failed: {}", self.construction_error)
            }
            R::Halted => {
                format!(
                    "battle halted after fatal resolution failure: {}",
                    self.runtime_error
                )
            }
            R::UnknownCommand => format!("unknown command '{}'", command.op),
            R::UnknownUnit => {
                format!("unknown unit '{}'", command.unit.as_deref().unwrap_or(""))
            }
            R::ActorDown => format!("{} is down and cannot act", ctx.unit_label),
            R::NotActiveSide => {
                format!("{} is not in the active side's phase", ctx.unit_label)
            }
            R::AlreadyActed => format!("{} has already acted", ctx.unit_label),
            R::NoResources => {
                format!("{} has no resources left this activation", ctx.unit_label)
            }
            R::RestrictedMoveCommand => format!(
                "{} cannot perform {}: {}",
                ctx.unit_label, ctx.command_name, ctx.restriction
            ),
            R::RestrictedMelee => format!(
                "{} cannot perform {}: {}",
                ctx.unit_label, ctx.command_name, ctx.restriction
            ),
            R::RestrictedRanged => format!(
                "{} cannot perform {}: {}",
                ctx.unit_label, ctx.command_name, ctx.restriction
            ),
            R::ActionRejected => ctx.action_reason.clone(),
            R::MalformedDestination => "movement destination is malformed".to_string(),
            R::MoveRestricted => format!("{} cannot move: {}", ctx.unit_label, ctx.restriction),
            R::CannotReach => format!("{} cannot reach {},{}", ctx.unit_label, ctx.col, ctx.row),
            R::LacksMovement => {
                format!(
                    "{} lacks movement for {},{}",
                    ctx.unit_label, ctx.col, ctx.row
                )
            }
            R::UnknownTarget => {
                format!(
                    "unknown target '{}'",
                    command.target.as_deref().unwrap_or("")
                )
            }
            R::TargetDown => format!("{} is down and cannot be targeted", ctx.target_label),
            R::SameSideTarget => {
                format!(
                    "{} is on the same side as {}",
                    ctx.target_label, ctx.unit_label
                )
            }
            R::TargetUnreachable => format!("{} cannot reach {}", ctx.unit_label, ctx.target_label),
            R::OutOfAmmo => format!("{} is out of ammunition", ctx.unit_label),
            R::NoRangedAttack => format!("{} cannot make ranged attacks", ctx.unit_label),
            R::RangedAdjacent => format!(
                "{} is adjacent to {}; choose a non-adjacent ranged target",
                ctx.target_label, ctx.unit_label
            ),
            R::RangedOutOfRange { distance, range } => format!(
                "{} is out of range of {} ({} > {})",
                ctx.target_label, ctx.unit_label, distance, range
            ),
        }
    }

    /// Advisory preflight: the same gate `execute_command` trusts.
    pub fn query_command(&self, command: &Command) -> CommandReply {
        let mut reply = CommandReply {
            accepted: false,
            command: Self::command_name(&command.op),
            ..CommandReply::default()
        };
        let op = command.op.clone();
        let unit_id = command.unit.clone().unwrap_or_default();
        let target_id = command.target.clone().unwrap_or_default();
        let unit = self.unit(&unit_id);
        let target = self.unit(&target_id);
        let side = unit.and_then(|u| self.side_of(&u.instance_id));

        let mut ctx = QueryContext {
            command_name: Self::command_name(&op),
            unit_label: unit.map_or_else(|| unit_id.clone(), |u| u.label()),
            target_label: self
                .unit(&target_id)
                .map_or_else(|| target_id.clone(), |t| t.label()),
            restriction: String::new(),
            action_reason: String::new(),
            col: 0,
            row: 0,
        };

        let mut req = Request::new(&op);
        req.construction_failed = !self.construction_error.is_empty();
        req.halted = !self.runtime_error.is_empty();
        req.actor_present = unit.is_some();
        req.actor_alive = unit.is_some_and(|u| u.alive);
        req.actor_active_side =
            unit.is_some_and(|_| side.is_some_and(|s| self.schedule.active_side() == s));
        req.target_present = target.is_some();
        req.target_alive = target.is_some_and(|t| t.alive);
        req.target_same_side =
            side.is_some() && target.is_some() && self.side_of(&target_id) == side;
        if let Some(u) = unit
            && let Some(capability) = Self::command_capability(&op)
        {
            let restriction = self.restriction_reason_for(u, capability);
            ctx.restriction = restriction.clone();
            match op.as_str() {
                "move" => req.move_restricted = !restriction.is_empty(),
                "attack" => req.melee_restricted = !restriction.is_empty(),
                "shoot" => req.ranged_restricted = !restriction.is_empty(),
                _ => {}
            }
        }
        let mut prepared_action: Option<PreparedAction> = None;
        if op == "action" {
            let action_id = command.action.clone().unwrap_or_default();
            let target = if target_id.is_empty() {
                None
            } else {
                Some(target_id.as_str())
            };
            let prepared = self.resolve_action_command(&unit_id, &action_id, target);
            ctx.action_reason = prepared.reason.clone();
            req.action_ok = prepared.reason.is_empty();
            prepared_action = Some(prepared);
        }
        if op == "move" {
            if let Some(to) = &command.to {
                ctx.col = to[0];
                ctx.row = to[1];
            }
            req.destination = command.to.map(|to| offset_to_axial(to[0], to[1]));
        }
        req.actor_pos = self.unit_position(&unit_id).unwrap_or(command::NO_POS);
        req.target_pos = self.unit_position(&target_id).unwrap_or(command::NO_POS);
        req.shooting_range = unit.map_or(0, |u| u.shooting_range);

        let dummy = Activation::new();
        let activation = unit.map_or(&dummy, |u| &u.activation);
        match command::preflight(&self.field, activation, &req) {
            Ok(command::Decision::Accepted { .. }) => {
                reply.accepted = true;
                reply.command = Self::command_name(&op);
            }
            Ok(command::Decision::Refused { reason, .. }) => {
                reply.refusal_code = reason.code();
                reply.reason = self.refusal_text(reason, &ctx, command);
            }
            Err(_) => {
                reply.refusal_code = command::REASON_CONSTRUCTION_FAILED;
                reply.reason = "movement destination is malformed".to_string();
            }
        }
        let _ = prepared_action;
        reply
    }

    fn observation_state(&self) -> ObservationState {
        let units = self
            .unit_ids()
            .iter()
            .map(|id| {
                let unit = self.unit(id).unwrap();
                let position = self
                    .unit_position(id)
                    .map(|h| {
                        let (col, row) = axial_to_offset(h);
                        [col, row]
                    })
                    .unwrap_or([-1, -1]);
                (
                    id.clone(),
                    ObservationUnitState {
                        alive: unit.alive,
                        life: unit.life,
                        stamina: unit.stamina(),
                        ammo: unit.ammo(),
                        action_spent: unit.action_spent(),
                        movement_remaining: unit.movement_remaining(),
                        steps_this_round: unit.steps_this_round(),
                        position,
                    },
                )
            })
            .collect();
        ObservationState {
            round: self.round_number(),
            active_side: self.active_side(),
            units,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn merge_observation_unit(
        state: &mut ObservationState,
        id: &str,
        alive: bool,
        life: i64,
        stamina: i64,
        ammo: i64,
        action_spent: bool,
        movement_remaining: i64,
        steps_this_round: i64,
    ) {
        if let Some(unit) = state.units.get_mut(id) {
            unit.alive = alive;
            unit.life = life;
            unit.stamina = stamina;
            unit.ammo = ammo;
            unit.action_spent = action_spent;
            unit.movement_remaining = movement_remaining;
            unit.steps_this_round = steps_this_round;
        }
    }

    fn observe(&mut self, kind: ObservationKind, source: &str, target: &str, amount: i64) {
        let state = self.observation_state();
        self.observations
            .push(BattleObservation::new(kind, state, source, target, amount));
    }

    fn stamina_suppressed(&self, unit: &Combatant) -> bool {
        let context = DamageContext {
            pipeline: Some(&PIPELINE),
            environment: Some(self),
        };
        damage::has_effective_modifier_semantic(
            unit,
            ModifierSemantic::StaminaMutationSuppressed,
            Some(&context),
        ) || unit.has_flag("Неутомимый")
    }

    fn fell(&mut self, unit_id: &str) {
        let position = self.unit_position(unit_id);
        if let Some(position) = position
            && self.field.contains(position)
        {
            self.remove_occupant(position);
        }
        self.log.push(format!("{} falls", self.label(unit_id)));
    }

    /// The attack stamina cost charged after an exchange resolves.
    fn charge_attack_stamina(&mut self, unit_id: &str, kind: AttackKind) -> Result<Trace> {
        let suppressed = {
            let unit = self.unit(unit_id).ok_or(Error::InvalidRequest)?;
            self.stamina_suppressed(unit)
        };
        let (speed, contribution, ranged) = {
            let unit = self.unit(unit_id).ok_or(Error::InvalidRequest)?;
            let contribution = if kind == AttackKind::Ranged {
                self.speed_contribution(unit)
            } else {
                0
            };
            (unit.speed, contribution, kind == AttackKind::Ranged)
        };
        let unit = self.unit_mut(unit_id).ok_or(Error::InvalidRequest)?;
        let name = unit.name.clone();
        let report = unit
            .activation
            .spend_attack(speed, contribution, ranged, suppressed)?;
        Ok(report_to_trace(&name, &report, ""))
    }

    fn primary_melee_charge(
        &mut self,
        unit_id: &str,
        target_id: &str,
        movement_requested: bool,
    ) -> Result<Option<i64>> {
        if self.profile != "genesis" {
            return Ok(None);
        }
        let unit = self.unit(unit_id).ok_or(Error::InvalidRequest)?;
        let attacker = self.unit_position(unit_id).unwrap_or(Hex(0, 0));
        let target = self.unit_position(target_id).unwrap_or(Hex(0, 0));
        let (attacker_col, attacker_row) = axial_to_offset(attacker);
        let (target_col, target_row) = axial_to_offset(target);
        let attacker_offset = Hex(
            i32::try_from(attacker_col).unwrap_or(0),
            i32::try_from(attacker_row).unwrap_or(0),
        );
        let target_offset = Hex(
            i32::try_from(target_col).unwrap_or(0),
            i32::try_from(target_row).unwrap_or(0),
        );
        let context = DamageContext {
            pipeline: Some(&PIPELINE),
            environment: Some(self),
        };
        let decision = charge::genesis_charge(
            unit,
            attacker_offset,
            target_offset,
            movement_requested,
            Some(&context),
        )?;
        self.log.push(format!(
            "  [trace] command-entry charge | modifier 0x25 applicable {}; movement requested {}; attacker {},{}; target {},{}; value {}",
            decision.applicable,
            movement_requested,
            attacker_col,
            attacker_row,
            target_col,
            target_row,
            decision.value
        ));
        if decision.applicable {
            Ok(Some(decision.value))
        } else {
            Ok(None)
        }
    }
}

struct PositionEnv<'a> {
    battle: &'a Battle,
    position: Hex,
}

impl Environment for PositionEnv<'_> {
    fn modifiers_for(&self, unit: &Combatant) -> Vec<Modifier> {
        auras::modifiers_for(
            unit,
            &self.battle.aura_book,
            self.battle,
            Some(self.position),
        )
    }
}

impl Battle {
    fn stamina_suppressed_at(&self, unit: &Combatant, position: Hex) -> bool {
        let environment = PositionEnv {
            battle: self,
            position,
        };
        let context = DamageContext {
            pipeline: Some(&PIPELINE),
            environment: Some(&environment),
        };
        damage::has_effective_modifier_semantic(
            unit,
            ModifierSemantic::StaminaMutationSuppressed,
            Some(&context),
        ) || unit.has_flag("Неутомимый")
    }

    fn scenario_position(&self, id: &str) -> String {
        let mut position = self.unit_position(id);
        if let Some(pos) = position
            && !self.field.contains(pos)
        {
            position = None;
        }
        if position.is_none() {
            position = self.unit(id).and_then(|unit| unit.last_position);
        }
        match position {
            Some(hex) if self.field.contains(hex) => {
                let (col, row) = axial_to_offset(hex);
                format!("{col},{row}")
            }
            _ => "-".to_string(),
        }
    }

    fn cmd_move(&mut self, unit_id: &str, col: i64, row: i64) {
        let Some(index) = self.index_of(unit_id) else {
            return;
        };
        let Some(start) = self.unit_position(unit_id) else {
            return;
        };
        let goal = offset_to_axial(col, row);
        let token = self.field.occupant_token(start);
        let restriction = {
            let unit = &self.units[index];
            self.restriction_reason_for(unit, Capability::Movement.code())
        };
        let restricted = !restriction.is_empty();
        let stamina_before = self.units[index].stamina();
        let plan = match command::plan_move(
            &self.field,
            &self.units[index].activation,
            start,
            goal,
            restricted,
        ) {
            Ok(plan) => plan,
            Err(_) => return,
        };
        let suppressed = match &plan {
            command::MovePlanResult::Planned(plan) => {
                let destination = plan.destination;
                self.stamina_suppressed_at(&self.units[index], destination)
            }
            command::MovePlanResult::Refused(_) => false,
        };
        let result = command::execute_move(
            &mut self.field,
            &mut self.units[index].activation,
            start,
            goal,
            token,
            restricted,
            suppressed,
        );
        match result {
            Ok(command::MoveResult::Committed { plan, report }) => {
                if self.facts_enabled {
                    let after = self.units[index].stamina();
                    if let Some(facts) = self.facts.as_mut() {
                        facts.spend(unit_id, stamina_before, after);
                    }
                }
                let name = self.units[index].name.clone();
                let trace = report_to_trace(&name, &report, "");
                append_traces(&mut self.log, &[trace]);
                let label = self.units[index].label();
                let position = self.scenario_position(unit_id);
                let steps = plan.path.len();
                let total = self.units[index].steps_this_round();
                self.observe(ObservationKind::Move, unit_id, unit_id, 0);
                self.log.push(format!(
                    "{label} moves to {position} ({steps} steps, {total} total this round)"
                ));
            }
            Ok(command::MoveResult::Refused(refusal)) => {
                let label = self.units[index].label();
                match refusal {
                    command::MoveRefusal::Restricted => {
                        self.log.push(format!("{label} cannot move: {restriction}"))
                    }
                    command::MoveRefusal::LacksMovement => self
                        .log
                        .push(format!("{label} lacks movement for {col},{row}")),
                    command::MoveRefusal::CannotReach => {
                        self.log.push(format!("{label} cannot reach {col},{row}"))
                    }
                }
            }
            Err(_) => {}
        }
    }

    fn approach(&mut self, unit_id: &str, target_id: &str) -> bool {
        let Some(index) = self.index_of(unit_id) else {
            return false;
        };
        let Some(here) = self.unit_position(unit_id) else {
            return false;
        };
        let Some(target) = self.unit_position(target_id) else {
            return false;
        };
        let token = self.field.occupant_token(here);
        let stamina_before = self.units[index].stamina();
        let plan = match command::plan_approach(
            &self.field,
            &self.units[index].activation,
            here,
            target,
        ) {
            Ok(plan) => plan,
            Err(_) => return false,
        };
        let suppressed = if plan.as_ref().is_some_and(|p| !p.already_adjacent) {
            let destination = plan.as_ref().unwrap().destination;
            self.stamina_suppressed_at(&self.units[index], destination)
        } else {
            false
        };
        let result = command::execute_approach(
            &mut self.field,
            &mut self.units[index].activation,
            here,
            target,
            token,
            suppressed,
        );
        match result {
            Ok(command::ApproachResult::Committed { plan, report }) => {
                if self.facts_enabled {
                    let after = self.units[index].stamina();
                    if let Some(facts) = self.facts.as_mut() {
                        facts.spend(unit_id, stamina_before, after);
                    }
                }
                let name = self.units[index].name.clone();
                let trace = report_to_trace(&name, &report, "");
                append_traces(&mut self.log, &[trace]);
                let label = self.units[index].label();
                let position = self.scenario_position(unit_id);
                let steps = plan.path.len();
                self.observe(ObservationKind::Move, unit_id, unit_id, 0);
                self.log
                    .push(format!("{label} closes to {position} ({steps} steps)"));
                true
            }
            Ok(command::ApproachResult::AlreadyAdjacent) => true,
            Ok(command::ApproachResult::Refused) => false,
            Err(_) => false,
        }
    }

    fn cmd_attack(&mut self, unit_id: &str, target_id: &str) {
        let Some(target) = self.unit(target_id) else {
            self.log.push(format!(
                "{} has no target: {} is down",
                self.label(unit_id),
                target_id
            ));
            return;
        };
        if !target.alive {
            self.log.push(format!(
                "{} has no target: {} is down",
                self.label(unit_id),
                target.label()
            ));
            return;
        }
        if let Some(unit) = self.unit(unit_id)
            && unit.action_spent()
        {
            self.log.push(format!("{} has already acted", unit.label()));
            return;
        }
        if let Some(unit) = self.unit(unit_id) {
            let restriction = self.restriction_reason_for(unit, Capability::Melee.code());
            if !restriction.is_empty() {
                self.log.push(format!(
                    "{} cannot perform melee: {}",
                    unit.label(),
                    restriction
                ));
                return;
            }
        }
        let attacker = self.unit_position(unit_id);
        let target_pos = self.unit_position(target_id);
        let movement_requested = match (attacker, target_pos) {
            (Some(a), Some(t)) => Spatial::distance(a, t) != 1,
            _ => false,
        };
        let charge = self
            .primary_melee_charge(unit_id, target_id, movement_requested)
            .unwrap_or_default();
        if !self.approach(unit_id, target_id) {
            self.log.push(format!(
                "{} cannot reach {}",
                self.label(unit_id),
                self.label(target_id)
            ));
            return;
        }
        let _ = self.strike(unit_id, target_id, AttackKind::Melee, None, charge, true);
    }

    fn cmd_shoot(&mut self, unit_id: &str, target_id: &str) {
        let Some(target) = self.unit(target_id) else {
            self.log.push(format!(
                "{} has no target: {} is down",
                self.label(unit_id),
                target_id
            ));
            return;
        };
        if !target.alive {
            self.log.push(format!(
                "{} has no target: {} is down",
                self.label(unit_id),
                target.label()
            ));
            return;
        }
        if let Some(unit) = self.unit(unit_id)
            && unit.action_spent()
        {
            self.log.push(format!("{} has already acted", unit.label()));
            return;
        }
        let (unit, restriction) = match self.unit(unit_id) {
            Some(unit) => {
                let restriction = self.restriction_reason_for(unit, Capability::Ranged.code());
                (unit, restriction)
            }
            None => return,
        };
        if !restriction.is_empty() {
            self.log.push(format!(
                "{} cannot perform ranged: {}",
                unit.label(),
                restriction
            ));
            return;
        }
        let actor_pos = self.unit_position(unit_id).unwrap_or(command::NO_POS);
        let target_pos = self.unit_position(target_id).unwrap_or(command::NO_POS);
        let check = command::ranged_check(
            &self.field,
            &unit.activation,
            actor_pos,
            target_pos,
            unit.shooting_range,
            true,
            false,
        );
        match check {
            command::RangedCheck::OutOfAmmo => {
                self.log
                    .push(format!("{} is out of ammunition", unit.label()));
                return;
            }
            command::RangedCheck::Adjacent => {
                self.log.push(format!(
                    "{} is adjacent to {}; choose a non-adjacent ranged target",
                    target.label(),
                    unit.label()
                ));
                return;
            }
            command::RangedCheck::OutOfRange { distance, range } => {
                self.log.push(format!(
                    "{} is out of range of {} ({} > {})",
                    target.label(),
                    unit.label(),
                    distance,
                    range
                ));
                return;
            }
            _ => {}
        }
        if let Some(unit) = self.unit_mut(unit_id) {
            let ammo = unit.ammo() - 1;
            unit.set_ammo(ammo);
        }
        let _ = self.strike(unit_id, target_id, AttackKind::Ranged, None, None, true);
    }

    fn cmd_rest(&mut self, unit_id: &str) {
        let Some(index) = self.index_of(unit_id) else {
            return;
        };
        let (stamina_base, stamina_recovery, zud) = {
            let unit = &self.units[index];
            (
                unit.stamina_base,
                unit.stamina_recovery,
                unit.has_flag("Зуд"),
            )
        };
        match command::execute_rest(
            &mut self.units[index].activation,
            stamina_base,
            stamina_recovery,
            zud,
        ) {
            Ok(command::RestResult::Committed(_)) => {
                let label = self.units[index].label();
                let stamina = self.units[index].stamina();
                self.log.push(format!("{label} rests (stamina {stamina})"));
            }
            Ok(command::RestResult::Refused) => {
                let label = self.units[index].label();
                self.log.push(format!("{label} has already acted"));
            }
            Err(_) => {}
        }
    }

    fn cmd_extra_turn(&mut self, unit_id: &str, command: &Command) {
        let source = command.source.clone().unwrap_or_default();
        let once_per_round = command.once_per_round.unwrap_or(false);
        let fire_round_start = command.fire_round_start.unwrap_or(false);
        let (alive, contribution, speed, stamina_base, stamina_recovery, zud) =
            match self.unit(unit_id) {
                Some(unit) => (
                    unit.alive,
                    self.speed_contribution(unit),
                    unit.speed,
                    unit.stamina_base,
                    unit.stamina_recovery,
                    unit.has_flag("Зуд"),
                ),
                None => return,
            };
        let Some(unit) = self.unit_mut(unit_id) else {
            return;
        };
        let report = unit.activation.grant_extra_turn(
            alive,
            &source,
            once_per_round,
            fire_round_start,
            false,
            crate::activation::RefreshInput {
                speed,
                contribution,
                stamina_base,
                stamina_recovery,
                zud,
            },
        );
        if let Ok(report) = report {
            let label = unit.label();
            let movement = unit.movement_remaining();
            let steps = unit.steps_this_round();
            let received = if report.flag != 0 {
                "receives"
            } else {
                "is refused"
            };
            self.log.push(format!(
                "{label} {received} an extra turn (movement {movement}, steps {steps})"
            ));
        }
    }

    fn cmd_action(&mut self, unit_id: &str, action_id: &str, target_id: &str) {
        if self.facts_enabled
            && let Some(facts) = self.facts.as_mut()
        {
            facts.refuse(&format!("unsupported action activity: {action_id}"));
        }
        let target = if target_id.is_empty() {
            None
        } else {
            Some(target_id)
        };
        let prepared = self.resolve_action_command(unit_id, action_id, target);
        if !prepared.reason.is_empty() {
            let label = self.label(unit_id);
            match prepared.refusal.as_str() {
                "unknown" => self.log.push(prepared.reason),
                "unsupported" => self.log.push(format!("{label}: {}", prepared.reason)),
                _ => self.log.push(format!(
                    "{label} cannot use {action_id}: {}",
                    prepared.reason
                )),
            }
            return;
        }
        let action = prepared.action.unwrap();
        let plan = prepared.plan;
        let operation_names: Vec<String> = plan.iter().map(|op| op.kind().to_string()).collect();
        let unit = self.unit(unit_id).unwrap();
        let before_stamina = unit.stamina();
        let suppressed = {
            let context = DamageContext {
                pipeline: Some(&PIPELINE),
                environment: Some(self),
            };
            damage::has_effective_modifier_semantic(
                unit,
                ModifierSemantic::StaminaMutationSuppressed,
                Some(&context),
            )
        };
        let label = unit.label();
        self.log
            .push(format!("{label} requests action {}", action.id));
        self.log.push(format!(
            "  [action] {} resolved plan [{}]",
            action.id,
            operation_names.join(", ")
        ));
        let unit = self.unit_mut(unit_id).unwrap();
        let cost_trace = action.pay(unit, suppressed);
        let after_stamina = unit.stamina();
        let spent = unit.action_spent().to_string();
        append_traces(&mut self.log, &[cost_trace]);
        self.observe(ObservationKind::Resource, unit_id, unit_id, 0);
        self.log.push(format!(
            "  [action] {} payment stamina {} -> {}; spent {}",
            action.id, before_stamina, after_stamina, spent
        ));

        for operation in plan {
            match operation {
                Operation::Attack(op) => {
                    self.log.push(format!(
                        "  [action] operation AttackOp melee scale {}/{}",
                        op.scale_numerator, op.scale_denominator
                    ));
                    let charge = self
                        .primary_melee_charge(unit_id, target_id, false)
                        .unwrap_or(None);
                    let exchange_action = ExchangeAction {
                        initiating_attack_scale_numerator: Some(op.scale_numerator),
                        initiating_attack_scale_denominator: Some(op.scale_denominator),
                    };
                    let _ = self.strike(
                        unit_id,
                        target_id,
                        AttackKind::Melee,
                        Some(exchange_action),
                        charge,
                        false,
                    );
                }
                Operation::ResourceDelta(op) => {
                    let before = self.unit(target_id).map_or(0, |u| u.stamina());
                    self.log.push(format!(
                        "  [action] operation ResourceDeltaOp selected_enemy stamina {:+}",
                        op.amount
                    ));
                    let suppressed = match self.unit(target_id) {
                        Some(unit) => {
                            let context = DamageContext {
                                pipeline: Some(&PIPELINE),
                                environment: Some(self),
                            };
                            damage::has_effective_modifier_semantic(
                                unit,
                                ModifierSemantic::StaminaMutationSuppressed,
                                Some(&context),
                            )
                        }
                        None => false,
                    };
                    let trace = match self.unit_mut(target_id) {
                        Some(target) => {
                            match stamina::apply_tactical_drain(target, op.amount, suppressed) {
                                Ok(trace) => trace,
                                Err(_) => continue,
                            }
                        }
                        None => continue,
                    };
                    append_traces(&mut self.log, &[trace]);
                    self.observe(ObservationKind::Effect, "", target_id, 0);
                    let after = self.unit(target_id).map_or(0, |u| u.stamina());
                    let target_label = self.label(target_id);
                    self.log.push(format!(
                        "  [action] resource result {target_label} stamina {before} -> {after}"
                    ));
                }
            }
        }
        let target_life = self.unit(target_id).map_or(0, |u| u.life.max(0));
        let target_stamina = self.unit(target_id).map_or(0, |u| u.stamina());
        let spent = self
            .unit(unit_id)
            .is_some_and(|u| u.action_spent())
            .to_string();
        self.log.push(format!(
            "  [action] {} result target life {} stamina {}",
            action.id, target_life, target_stamina
        ));
        self.log.push(format!(
            "  [action] {} terminal actor spent {}",
            action.id, spent
        ));
    }

    fn strike(
        &mut self,
        attacker_id: &str,
        defender_id: &str,
        kind: AttackKind,
        action: Option<ExchangeAction>,
        charge: Option<i64>,
        spend_cost: bool,
    ) -> Result<Exchange> {
        let visual_state = self.observation_state();
        let stamina_before = self.unit(attacker_id).map_or(0, |u| u.stamina());
        let resolver = self.death_resolver.clone();
        let death = DeathResolver::Lifecycle(&|unit| resolver.decision_for(unit));
        // Move the RNG aside without cloning its accumulated legacy trace; a
        // cheap scalar/stream checkpoint restores it if resolution errors.
        let checkpoint = self.rng.rollback_checkpoint();
        let mut rng = std::mem::replace(&mut self.rng, RngRuntime::max_roll());
        let resolved = counterattack::resolve(
            self,
            &mut rng,
            attacker_id,
            defender_id,
            kind,
            action.as_ref(),
            charge,
            death,
        );
        self.rng = rng;
        let exchange = match resolved {
            Ok(exchange) => exchange,
            Err(error) => {
                self.rng.restore_rollback(checkpoint);
                return Err(error);
            }
        };
        if !exchange.runtime_error.is_empty() {
            self.runtime_error = exchange.runtime_error.clone();
        }

        for event in &exchange.events {
            self.log.push(format_lifecycle(event));
        }
        append_traces(&mut self.log, &exchange.traces);
        if spend_cost {
            let trace = self.charge_attack_stamina(attacker_id, kind)?;
            append_traces(&mut self.log, std::slice::from_ref(&trace));
        }
        if self.facts_enabled {
            let after_stamina = self
                .unit(attacker_id)
                .map_or(stamina_before, |u| u.stamina());
            let defender = self.unit(defender_id).map(|u| (u.alive, u.life));
            let attacker = self.unit(attacker_id).map(|u| (u.alive, u.life));
            let round = self.round_number();
            if (exchange.attacker_fatal_event && !exchange.attacker_died)
                || (exchange.defender_fatal_event && !exchange.defender_died)
            {
                if let Some(facts) = self.facts.as_mut() {
                    facts.refuse("unsupported survival after fatal damage");
                }
            } else if let Some(facts) = self.facts.as_mut() {
                facts.spend(attacker_id, stamina_before, after_stamina);
                let channel = if kind == AttackKind::Ranged {
                    "ranged"
                } else {
                    "melee"
                };
                if let (
                    Some((defender_alive, defender_life)),
                    Some((attacker_alive, attacker_life)),
                ) = (defender, attacker)
                {
                    facts.loss(
                        attacker_id,
                        defender_id,
                        channel,
                        defender_alive && defender_life > 0,
                        defender_life,
                        round,
                    );
                    facts.loss(
                        defender_id,
                        attacker_id,
                        "counter",
                        attacker_alive && attacker_life > 0,
                        attacker_life,
                        round,
                    );
                }
            }
        }

        let mut vs = visual_state.clone();
        for (index, (order_kind, damage)) in exchange.order.iter().enumerate() {
            let source = if *order_kind == OrderKind::Attack {
                attacker_id
            } else {
                defender_id
            };
            let recipient = if *order_kind == OrderKind::Attack {
                defender_id
            } else {
                attacker_id
            };
            if let Some(observation) = exchange.observations.get(index) {
                for (id, state) in &observation.before {
                    Self::merge_observation_unit(
                        &mut vs,
                        id,
                        state.alive,
                        state.life,
                        state.stamina,
                        state.ammo,
                        state.action_spent,
                        state.movement_remaining,
                        state.steps_this_round,
                    );
                }
                self.observations.push(BattleObservation::new(
                    ObservationKind::Strike,
                    vs.clone(),
                    source,
                    recipient,
                    0,
                ));
                if *damage > 0 {
                    self.observations.push(BattleObservation::new(
                        ObservationKind::Impact,
                        vs.clone(),
                        source,
                        recipient,
                        *damage,
                    ));
                }
                for (id, state) in &observation.after {
                    Self::merge_observation_unit(
                        &mut vs,
                        id,
                        state.alive,
                        state.life,
                        state.stamina,
                        state.ammo,
                        state.action_spent,
                        state.movement_remaining,
                        state.steps_this_round,
                    );
                }
                self.observations.push(BattleObservation::new(
                    ObservationKind::Resource,
                    vs.clone(),
                    source,
                    recipient,
                    0,
                ));
                for (id, state) in &observation.after {
                    let before_alive = observation
                        .before
                        .iter()
                        .find(|(bid, _)| bid == id)
                        .is_some_and(|(_, s)| s.alive);
                    if before_alive && !state.alive {
                        self.observations.push(BattleObservation::new(
                            ObservationKind::Defeat,
                            vs.clone(),
                            source,
                            id,
                            0,
                        ));
                    }
                }
            }
            if *order_kind == OrderKind::Attack {
                let attacker_stamina = self.unit(attacker_id).map_or(0, |u| u.stamina());
                let (defender_life, defender_base) = self
                    .unit(defender_id)
                    .map_or((0, 0), |u| (u.life.max(0), u.life_base));
                self.log.push(format!(
                    "{} hits {} for {} ({} at {}/{}, stamina {})",
                    self.label(attacker_id),
                    self.label(defender_id),
                    damage,
                    self.label(defender_id),
                    defender_life,
                    defender_base,
                    attacker_stamina
                ));
            } else {
                let (attacker_life, attacker_base) = self
                    .unit(attacker_id)
                    .map_or((0, 0), |u| (u.life.max(0), u.life_base));
                self.log.push(format!(
                    "{} counters{} for {} ({} at {}/{})",
                    self.label(defender_id),
                    if exchange.counter_first { " first" } else { "" },
                    damage,
                    self.label(attacker_id),
                    attacker_life,
                    attacker_base
                ));
            }
        }
        if exchange.defender_died {
            self.fell(defender_id);
        }
        if exchange.attacker_died {
            self.fell(attacker_id);
        }
        if !exchange.countered
            && exchange.reason != NoCounter::Ranged
            && exchange.reason != NoCounter::Dead
        {
            self.log.push(format!(
                "  ({} does not counter: {})",
                self.label(defender_id),
                exchange.reason.reason_text()
            ));
        }
        self.observe(ObservationKind::Resource, attacker_id, attacker_id, 0);
        Ok(exchange)
    }

    fn expire_opening_restrictions(&mut self) {
        if self.profile != "native" {
            return;
        }
        let active = self.active_side();
        let mut kept = Vec::new();
        for entry in self.opening_restrictions.clone() {
            let still_has = self.unit(&entry.unit).is_some_and(|u| {
                u.statuses
                    .iter()
                    .any(|status| status.opening_instance == entry.effect.opening_instance)
            });
            if !still_has {
                continue;
            }
            if entry.side != active {
                kept.push(entry);
                continue;
            }
            if let Some(unit) = self.unit_mut(&entry.unit) {
                unit.statuses
                    .retain(|status| status.opening_instance != entry.effect.opening_instance);
            }
            let label = self.label(&entry.unit);
            self.log.push(format!(
                "{label}: {} expires at end of side {active}'s opening phase",
                entry.effect.describe()
            ));
        }
        self.opening_restrictions = kept;
    }

    fn round_upkeep(&mut self) {
        if self.facts_enabled
            && !self.aura_book.is_empty()
            && let Some(facts) = self.facts.as_mut()
        {
            facts.refuse("unsupported aura upkeep");
        }
        let mut roster: Vec<String> = Vec::new();
        for side in &self.sides {
            for id in &side.units {
                if !roster.iter().any(|entry| entry == id) {
                    roster.push(id.clone());
                }
            }
        }
        for unit_id in roster {
            let resolver = self.death_resolver.clone();
            let death = DeathResolver::Lifecycle(&|unit| resolver.decision_for(unit));
            let book = self.aura_book.clone();
            let outcome = death_lifecycle::apply_aura_upkeep(self, &unit_id, &book, death);
            let Ok(Some(outcome)) = outcome else {
                if !self.runtime_error.is_empty() {
                    return;
                }
                continue;
            };
            let mut parts: Vec<String> = outcome
                .totals
                .iter()
                .map(|(key, value)| format!("{key} {value:+}"))
                .collect();
            parts.sort();
            self.log.push(format!(
                "  {}: auras ({})",
                self.label(&unit_id),
                parts.join(", ")
            ));
            if let Some(lifecycle) = &outcome.lifecycle {
                for event in &lifecycle.events {
                    self.log.push(format_lifecycle(event));
                }
                if let Some(error) = &lifecycle.error {
                    self.runtime_error = error.clone();
                }
            }
            if outcome.fell {
                self.fell(&unit_id);
            }
            if !self.runtime_error.is_empty() {
                return;
            }
        }
    }

    fn cmd_end_phase(&mut self) {
        self.expire_opening_restrictions();
        match self.end_phase() {
            Ok(true) => {
                self.log.push(format!(
                    "-- round {}, side {} first --",
                    self.round_number(),
                    self.active_side()
                ));
                self.round_upkeep();
            }
            Ok(false) => {
                self.log.push(format!("-- side {} --", self.active_side()));
            }
            Err(_) => {}
        }
    }

    fn auto_end_phase(&mut self) {
        while self.runtime_error.is_empty()
            && !self.battle_over()
            && self.phase_done(self.active_side())
        {
            let before = self.round_number();
            self.expire_opening_restrictions();
            let new_round = self.end_phase().unwrap_or(false);
            if new_round {
                self.log.push(format!(
                    "-- round {}, side {} first (both sides exhausted) --",
                    self.round_number(),
                    self.active_side()
                ));
                self.round_upkeep();
            } else {
                self.log.push(format!(
                    "-- side {} takes over (no units left to act) --",
                    self.active_side()
                ));
            }
            if self.round_number() == before && !new_round && !self.phase_done(self.active_side()) {
                break;
            }
        }
    }
}

fn combatant_to_json(unit: &Combatant, include_definition: bool) -> Value {
    let mut out = Map::new();
    out.insert("content_id".into(), Value::String(unit.content_id.clone()));
    out.insert(
        "instance_id".into(),
        Value::String(unit.instance_id.clone()),
    );
    out.insert("definition_id".into(), Value::from(unit.definition_id));
    out.insert("tier".into(), Value::from(unit.tier));
    out.insert("name".into(), Value::String(unit.name.clone()));
    if include_definition {
        out.insert(
            "original_definition".into(),
            unit.original_definition.to_json(),
        );
    }
    out.insert("battle_owned".into(), Value::Bool(unit.battle_owned));
    out.insert("discarded".into(), Value::Bool(unit.discarded));
    out.insert(
        "last_position".into(),
        match unit.last_position {
            Some(hex) => Value::Array(vec![Value::from(hex.0), Value::from(hex.1)]),
            None => Value::Null,
        },
    );
    out.insert("attack".into(), Value::from(unit.attack));
    out.insert("counter_attack".into(), Value::from(unit.counter_attack));
    out.insert("ranged_attack".into(), Value::from(unit.ranged_attack));
    out.insert("shooting_range".into(), Value::from(unit.shooting_range));
    out.insert("defence".into(), Value::from(unit.defence));
    out.insert("ranged_defence".into(), Value::from(unit.ranged_defence));
    out.insert("resist".into(), Value::from(unit.resist));
    out.insert("life_base".into(), Value::from(unit.life_base));
    out.insert("life".into(), Value::from(unit.life));
    out.insert("stamina_base".into(), Value::from(unit.stamina_base));
    out.insert("morale_base".into(), Value::from(unit.morale_base));
    out.insert("morale".into(), Value::from(unit.morale));
    out.insert("speed".into(), Value::from(unit.speed));
    out.insert("attack_bonus".into(), Value::from(unit.attack_bonus));
    out.insert("defence_bonus".into(), Value::from(unit.defence_bonus));
    out.insert(
        "conditional_bonus".into(),
        Value::from(unit.conditional_bonus),
    );
    out.insert("ammo_base".into(), Value::from(unit.ammo_base));
    out.insert(
        "morale_break_accumulator".into(),
        Value::from(unit.morale_break_accumulator),
    );
    out.insert(
        "damage_received".into(),
        Value::Array(
            unit.damage_received
                .iter()
                .map(|v| Value::from(*v))
                .collect(),
        ),
    );
    out.insert(
        "stamina_recovery".into(),
        Value::from(unit.stamina_recovery),
    );
    out.insert("alive".into(), Value::Bool(unit.alive));
    out.insert(
        "flags".into(),
        Value::Array(unit.flags.iter().cloned().map(Value::String).collect()),
    );
    out.insert(
        "subtypes".into(),
        Value::Array(unit.subtypes.iter().cloned().map(Value::String).collect()),
    );
    out.insert(
        "modifiers".into(),
        Value::Array(unit.modifiers.iter().map(Modifier::to_dict).collect()),
    );
    out.insert(
        "statuses".into(),
        Value::Array(unit.statuses.iter().map(Status::to_dict).collect()),
    );
    out.insert("stamina".into(), Value::from(unit.stamina()));
    out.insert("ammo".into(), Value::from(unit.ammo()));
    out.insert(
        "movement_remaining".into(),
        Value::from(unit.movement_remaining()),
    );
    out.insert(
        "steps_this_round".into(),
        Value::from(unit.steps_this_round()),
    );
    out.insert("action_spent".into(), Value::Bool(unit.action_spent()));
    out.insert("forced_rest".into(), Value::Bool(unit.forced_rest()));
    out.insert("resting".into(), Value::Bool(unit.resting()));
    out.insert(
        "once_per_round".into(),
        Value::Array(
            unit.activation
                .limiters()
                .iter()
                .cloned()
                .map(Value::String)
                .collect(),
        ),
    );
    Value::Object(out)
}

fn combatant_from_json(value: &Value) -> std::result::Result<Combatant, String> {
    let Value::Object(map) = value else {
        return Err("unit snapshot must be an object".into());
    };
    let mut unit = Combatant::new();
    let mut flags = Vec::new();
    let mut subtypes = Vec::new();
    let mut modifiers = Vec::new();
    let mut statuses = Vec::new();
    for (key, value) in map {
        match key.as_str() {
            "content_id" => unit.content_id = gd_string(value),
            "instance_id" => unit.instance_id = gd_string(value),
            "definition_id" => unit.definition_id = gd_int(value, 0),
            "tier" => unit.tier = gd_int(value, 1),
            "name" => unit.name = gd_string(value),
            "original_definition" => {
                unit.original_definition =
                    Definition::from_json(value).map_err(|e| e.to_string())?
            }
            "battle_owned" => unit.battle_owned = value.as_bool().unwrap_or(false),
            "discarded" => unit.discarded = value.as_bool().unwrap_or(false),
            "last_position" => {
                unit.last_position = match value {
                    Value::Array(items) if items.len() == 2 => Some(Hex(
                        gd_int(&items[0], 0) as i32,
                        gd_int(&items[1], 0) as i32,
                    )),
                    _ => None,
                }
            }
            "attack" => unit.attack = gd_int(value, 0),
            "counter_attack" => unit.counter_attack = gd_int(value, 0),
            "ranged_attack" => unit.ranged_attack = gd_int(value, 0),
            "shooting_range" => unit.shooting_range = gd_int(value, 0),
            "defence" => unit.defence = gd_int(value, 0),
            "ranged_defence" => unit.ranged_defence = gd_int(value, 0),
            "resist" => unit.resist = gd_int(value, 0),
            "life_base" => unit.life_base = gd_int(value, 1),
            "life" => unit.life = gd_int(value, 1),
            "stamina_base" => unit.stamina_base = gd_int(value, 10),
            "morale_base" => unit.morale_base = gd_int(value, 10),
            "morale" => unit.morale = gd_int(value, 10),
            "speed" => unit.speed = gd_int(value, 1),
            "attack_bonus" => unit.attack_bonus = gd_int(value, 0),
            "defence_bonus" => unit.defence_bonus = gd_int(value, 0),
            "conditional_bonus" => unit.conditional_bonus = gd_int(value, 0),
            "ammo_base" => unit.ammo_base = gd_int(value, 0),
            "morale_break_accumulator" => unit.morale_break_accumulator = gd_int(value, 0),
            "damage_received" => {
                for (index, item) in value
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .take(4)
                    .enumerate()
                {
                    unit.damage_received[index] = gd_int(item, 0);
                }
            }
            "stamina_recovery" => unit.stamina_recovery = gd_int(value, 0),
            "alive" => unit.alive = value.as_bool().unwrap_or(true),
            "flags" => flags = value.as_array().cloned().unwrap_or_default(),
            "subtypes" => subtypes = value.as_array().cloned().unwrap_or_default(),
            "modifiers" => modifiers = value.as_array().cloned().unwrap_or_default(),
            "statuses" => statuses = value.as_array().cloned().unwrap_or_default(),
            "stamina" => unit.set_stamina(gd_int(value, 10)),
            "ammo" => unit.set_ammo(gd_int(value, 0)),
            "movement_remaining" => unit.set_movement_remaining(gd_int(value, 0)),
            "steps_this_round" => unit.set_steps_this_round(gd_int(value, 0)),
            "action_spent" => unit.set_action_spent(value.as_bool().unwrap_or(false)),
            "forced_rest" => unit.set_forced_rest(value.as_bool().unwrap_or(false)),
            "resting" => unit.set_resting(value.as_bool().unwrap_or(false)),
            "once_per_round" => {
                let sources = value
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(gd_string)
                    .collect();
                unit.activation.replace_limiters(sources);
            }
            _ => {}
        }
    }
    for flag in flags {
        unit.set_flag(gd_string(&flag));
    }
    for subtype in subtypes {
        unit.add_subtype(gd_string(&subtype));
    }
    for spec in modifiers {
        unit.modifiers
            .push(Modifier::from_dict(&spec, 0, "").map_err(|e| e.to_string())?);
    }
    for spec in statuses {
        let status = Status::from_dict(&spec).map_err(|e| e.to_string())?;
        unit.statuses.push(status);
    }
    Ok(unit)
}

fn unit_actions_to_json(unit_actions: &BTreeMap<String, BTreeMap<String, Action>>) -> Value {
    let mut out = Map::new();
    for (unit_id, actions) in unit_actions {
        let mut action_map = Map::new();
        for (action_id, action) in actions {
            action_map.insert(action_id.clone(), action.to_dict());
        }
        out.insert(unit_id.clone(), Value::Object(action_map));
    }
    Value::Object(out)
}

fn action_refusals_to_json(refusals: &BTreeMap<String, BTreeMap<String, String>>) -> Value {
    let mut out = Map::new();
    for (unit_id, entries) in refusals {
        let mut refusal_map = Map::new();
        for (action_id, message) in entries {
            refusal_map.insert(action_id.clone(), Value::String(message.clone()));
        }
        out.insert(unit_id.clone(), Value::Object(refusal_map));
    }
    Value::Object(out)
}

fn action_provenance_to_json(provenance: &ActionCompositionProvenance) -> Value {
    let mut out = Map::new();
    out.insert("pack".into(), Value::String(provenance.pack.clone()));
    out.insert("profile".into(), Value::String(provenance.profile.clone()));
    out.insert("mode".into(), Value::String(provenance.mode.clone()));
    let mut source_map = Map::new();
    for (source_id, canonical_id) in &provenance.source_map {
        source_map.insert(source_id.to_string(), Value::String(canonical_id.clone()));
    }
    out.insert("source_map".into(), Value::Object(source_map));
    out.insert(
        "diagnostics".into(),
        Value::Array(provenance.diagnostics.clone()),
    );
    out.insert(
        "inline_actions".into(),
        Value::Array(
            provenance
                .inline_actions
                .iter()
                .cloned()
                .map(Value::String)
                .collect(),
        ),
    );
    let mut units = Map::new();
    for (unit_id, entries) in &provenance.units {
        let mut entry_map = Map::new();
        for (action_id, entry) in entries {
            let mut record = Map::new();
            record.insert(
                "canonical_id".into(),
                Value::String(entry.canonical_id.clone()),
            );
            record.insert("source_id".into(), Value::from(entry.source_id));
            record.insert("origin".into(), Value::String(entry.origin.clone()));
            let mut overrides = Map::new();
            for (key, value) in &entry.overrides {
                overrides.insert(key.clone(), Value::from(*value));
            }
            record.insert("overrides".into(), Value::Object(overrides));
            entry_map.insert(action_id.clone(), Value::Object(record));
        }
        units.insert(unit_id.clone(), Value::Object(entry_map));
    }
    out.insert("units".into(), Value::Object(units));
    Value::Object(out)
}

fn parse_unit_actions(
    value: &Value,
    unit_index: &HashMap<String, usize>,
) -> Result<BTreeMap<String, BTreeMap<String, Action>>> {
    let Value::Object(units) = value else {
        return Err(Error::InvalidSnapshot);
    };
    let mut out = BTreeMap::new();
    for (unit_id, actions) in units {
        if !unit_index.contains_key(unit_id) {
            return Err(Error::InvalidSnapshot);
        }
        let Value::Object(action_map) = actions else {
            return Err(Error::InvalidSnapshot);
        };
        let mut entries = BTreeMap::new();
        for (action_id, action_value) in action_map {
            let action = Action::from_dict(action_value).map_err(|_| Error::InvalidSnapshot)?;
            if action.id != *action_id {
                return Err(Error::InvalidSnapshot);
            }
            entries.insert(action_id.clone(), action);
        }
        out.insert(unit_id.clone(), entries);
    }
    Ok(out)
}

fn parse_action_refusals(
    value: &Value,
    unit_index: &HashMap<String, usize>,
) -> Result<BTreeMap<String, BTreeMap<String, String>>> {
    let Value::Object(units) = value else {
        return Err(Error::InvalidSnapshot);
    };
    let mut out = BTreeMap::new();
    for (unit_id, refusals) in units {
        if !unit_index.contains_key(unit_id) {
            return Err(Error::InvalidSnapshot);
        }
        let Value::Object(refusal_map) = refusals else {
            return Err(Error::InvalidSnapshot);
        };
        let mut entries = BTreeMap::new();
        for (action_id, message) in refusal_map {
            let Value::String(text) = message else {
                return Err(Error::InvalidSnapshot);
            };
            entries.insert(action_id.clone(), text.clone());
        }
        out.insert(unit_id.clone(), entries);
    }
    Ok(out)
}

fn parse_action_provenance(
    value: &Value,
    unit_index: &HashMap<String, usize>,
) -> Result<ActionCompositionProvenance> {
    let Value::Object(map) = value else {
        return Err(Error::InvalidSnapshot);
    };
    let string = |key: &str| -> Result<String> {
        map.get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or(Error::InvalidSnapshot)
    };
    let mut source_map = BTreeMap::new();
    let Some(entries) = map.get("source_map").and_then(Value::as_object) else {
        return Err(Error::InvalidSnapshot);
    };
    for (key, canonical) in entries {
        let source_id: i64 = key.parse().map_err(|_| Error::InvalidSnapshot)?;
        let Value::String(text) = canonical else {
            return Err(Error::InvalidSnapshot);
        };
        source_map.insert(source_id, text.clone());
    }
    let diagnostics = map
        .get("diagnostics")
        .and_then(Value::as_array)
        .cloned()
        .ok_or(Error::InvalidSnapshot)?;
    let inline_actions = map
        .get("inline_actions")
        .and_then(Value::as_array)
        .ok_or(Error::InvalidSnapshot)?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or(Error::InvalidSnapshot)
        })
        .collect::<Result<Vec<String>>>()?;
    let mut units = BTreeMap::new();
    let Some(unit_map) = map.get("units").and_then(Value::as_object) else {
        return Err(Error::InvalidSnapshot);
    };
    for (unit_id, records) in unit_map {
        if !unit_index.contains_key(unit_id) {
            return Err(Error::InvalidSnapshot);
        }
        let Value::Object(record_map) = records else {
            return Err(Error::InvalidSnapshot);
        };
        let mut entries = BTreeMap::new();
        for (action_id, record) in record_map {
            let Value::Object(fields) = record else {
                return Err(Error::InvalidSnapshot);
            };
            let canonical_id = fields
                .get("canonical_id")
                .and_then(Value::as_str)
                .ok_or(Error::InvalidSnapshot)?
                .to_string();
            let source_id = fields
                .get("source_id")
                .and_then(Value::as_i64)
                .ok_or(Error::InvalidSnapshot)?;
            let origin = fields
                .get("origin")
                .and_then(Value::as_str)
                .ok_or(Error::InvalidSnapshot)?
                .to_string();
            let mut overrides = BTreeMap::new();
            let Some(override_map) = fields.get("overrides").and_then(Value::as_object) else {
                return Err(Error::InvalidSnapshot);
            };
            for (key, value) in override_map {
                let integer = value.as_i64().ok_or(Error::InvalidSnapshot)?;
                overrides.insert(key.clone(), integer);
            }
            entries.insert(
                action_id.clone(),
                UnitActionProvenance {
                    canonical_id,
                    source_id,
                    origin,
                    overrides,
                },
            );
        }
        units.insert(unit_id.clone(), entries);
    }
    Ok(ActionCompositionProvenance {
        pack: string("pack")?,
        profile: string("profile")?,
        mode: string("mode")?,
        source_map,
        diagnostics,
        inline_actions,
        units,
    })
}

fn resolver_input_to_json(input: &ResolverInput) -> Value {
    let mut out = Map::new();
    out.insert("profile".into(), Value::String(input.profile.clone()));
    out.insert("mode".into(), Value::String(input.mode.clone()));
    out.insert(
        "compatibility_override".into(),
        Value::String(input.compatibility_override.clone()),
    );
    out.insert(
        "provider_can_resolve_sources".into(),
        Value::Bool(input.provider_can_resolve_sources),
    );
    out.insert(
        "compatibility".into(),
        input
            .compatibility
            .as_ref()
            .map_or(Value::Null, |map| Value::Object(map.clone())),
    );
    let mut sources = Map::new();
    for (record, value) in &input.sources {
        sources.insert(record.to_string(), value.clone().unwrap_or(Value::Null));
    }
    out.insert("sources".into(), Value::Object(sources));
    Value::Object(out)
}

fn resolver_input_from_json(value: &Value) -> ResolverInput {
    let Value::Object(map) = value else {
        return ResolverInput::new("native");
    };
    let profile = map.get("profile").map_or_else(String::new, gd_string);
    let mut input = ResolverInput::new(&profile);
    input.mode = map
        .get("mode")
        .map_or_else(|| "strict".to_string(), gd_string);
    input.compatibility_override = map
        .get("compatibility_override")
        .map_or_else(String::new, gd_string);
    input.provider_can_resolve_sources = map
        .get("provider_can_resolve_sources")
        .is_some_and(|v| v.as_bool().unwrap_or(false));
    input.compatibility = map
        .get("compatibility")
        .and_then(|v| v.as_object().cloned());
    if let Some(sources) = map.get("sources").and_then(|v| v.as_object()) {
        for (key, value) in sources {
            let record: i64 = key.parse().unwrap_or(-1);
            input.sources.insert(
                record,
                if value.is_null() {
                    None
                } else {
                    Some(value.clone())
                },
            );
        }
    }
    input
}

impl Battle {
    /// Authoritative execution. Rechecks the live gate and applies one command.
    pub fn execute_command(&mut self, command: &Command) -> CommandReply {
        self.observations.clear();
        let before_log = self.log.len();
        let query = self.query_command(command);
        if !query.accepted {
            return CommandReply {
                accepted: false,
                command: query.command,
                reason: query.reason,
                refusal_code: query.refusal_code,
                errored: !self.runtime_error.is_empty(),
                runtime_error: self.runtime_error.clone(),
                battle_over: self.battle_over(),
                winner: self.winning_side(),
                ..CommandReply::default()
            };
        }
        let before_state = self.observation_state();
        let op = command.op.clone();
        let unit_id = command.unit.clone().unwrap_or_default();
        let target_id = command.target.clone().unwrap_or_default();
        if op == "end_phase" {
            self.cmd_end_phase();
        } else {
            match op.as_str() {
                "move" => {
                    let to = command.to.unwrap_or([0, 0]);
                    self.cmd_move(&unit_id, to[0], to[1]);
                }
                "attack" => self.cmd_attack(&unit_id, &target_id),
                "shoot" => self.cmd_shoot(&unit_id, &target_id),
                "action" => {
                    let action_id = command.action.clone().unwrap_or_default();
                    self.cmd_action(&unit_id, &action_id, &target_id);
                }
                "rest" => self.cmd_rest(&unit_id),
                "extra_turn" => self.cmd_extra_turn(&unit_id, command),
                _ => {}
            }
        }
        if self.runtime_error.is_empty() {
            if self.battle_over() {
                self.log.push("== battle over ==".to_string());
            } else if op != "end_phase" {
                self.auto_end_phase();
            }
        }
        self.observe(ObservationKind::Phase, "", "", 0);
        let events = self.log[before_log..].to_vec();
        let state_changed = before_state != self.observation_state();
        CommandReply {
            accepted: true,
            command: query.command,
            reason: String::new(),
            refusal_code: 0,
            events,
            observations: self.observations.clone(),
            state_changed,
            errored: !self.runtime_error.is_empty(),
            runtime_error: self.runtime_error.clone(),
            battle_over: self.battle_over(),
            winner: self.winning_side(),
        }
    }

    fn run_scripted_command(&mut self, command: &Command) -> bool {
        if command.op == "end_phase" {
            self.cmd_end_phase();
            return false;
        }
        let unit_id = command.unit.clone().unwrap_or_default();
        if self.unit(&unit_id).is_none() {
            self.log.push(format!("unknown unit '{}'", unit_id));
            return false;
        }
        if !self.unit(&unit_id).is_some_and(|u| u.alive) {
            self.log
                .push(format!("{} is down and cannot act", self.label(&unit_id)));
            return false;
        }
        if let Some(side) = self.side_of(&unit_id)
            && side != self.active_side()
        {
            self.log.push(format!(
                "{} is not in the active side's phase",
                self.label(&unit_id)
            ));
            return false;
        }
        let target_id = command.target.clone().unwrap_or_default();
        match command.op.as_str() {
            "move" => {
                let to = command.to.unwrap_or([0, 0]);
                self.cmd_move(&unit_id, to[0], to[1]);
            }
            "attack" => self.cmd_attack(&unit_id, &target_id),
            "shoot" => self.cmd_shoot(&unit_id, &target_id),
            "rest" => self.cmd_rest(&unit_id),
            "action" => {
                let action_id = command.action.clone().unwrap_or_default();
                self.cmd_action(&unit_id, &action_id, &target_id);
            }
            "extra_turn" => self.cmd_extra_turn(&unit_id, command),
            _ => self.log.push(format!("unknown command '{}'", command.op)),
        }
        if !self.runtime_error.is_empty() {
            return true;
        }
        if self.battle_over() {
            self.log.push("== battle over ==".to_string());
            return true;
        }
        self.auto_end_phase();
        false
    }

    /// Run the scripted command list to completion.
    pub fn run(&mut self, commands: &[Command]) -> RunResult {
        if !self.construction_error.is_empty() {
            return RunResult {
                name: self.name.clone(),
                seed: self.seed,
                profile: self.profile.clone(),
                construction_error: self.construction_error.clone(),
                runtime_error: String::new(),
                log: Vec::new(),
                final_state: Value::Object(Map::new()),
                rng: RngSnapshot::of(&self.rng),
                facts: None,
            };
        }
        if self.begin_battle().is_err() {
            return RunResult {
                name: self.name.clone(),
                seed: self.seed,
                profile: self.profile.clone(),
                construction_error: self.construction_error.clone(),
                runtime_error: "battle construction failed".to_string(),
                log: Vec::new(),
                final_state: Value::Object(Map::new()),
                rng: RngSnapshot::of(&self.rng),
                facts: None,
            };
        }
        let ids = self.unit_ids();
        for id in &ids {
            let unit = self.unit(id).unwrap();
            if !unit.statuses.is_empty() {
                let line = format!(
                    "  {}: statuses [{}]",
                    unit.label(),
                    statuses::describe_all(unit)
                );
                self.log.push(line);
            }
        }
        for command in commands {
            if self.run_scripted_command(command) {
                break;
            }
        }
        let rng = RngSnapshot::of(&self.rng);
        let final_state = self.final_state();
        let facts = if self.facts_enabled {
            Some(self.battle_facts())
        } else {
            None
        };
        RunResult {
            name: self.name.clone(),
            seed: self.seed,
            profile: self.profile.clone(),
            construction_error: self.construction_error.clone(),
            runtime_error: self.runtime_error.clone(),
            log: self.log.clone(),
            final_state,
            rng,
            facts,
        }
    }

    pub fn final_state(&self) -> Value {
        let mut out = Map::new();
        for id in self.unit_ids() {
            let unit = self.unit(&id).unwrap();
            let mut unit_state = Map::new();
            unit_state.insert("alive".into(), Value::Bool(unit.alive));
            unit_state.insert("life".into(), Value::from(unit.life.max(0)));
            unit_state.insert("stamina".into(), Value::from(unit.stamina()));
            unit_state.insert("at".into(), Value::String(self.scenario_position(&id)));
            unit_state.insert(
                "steps_this_round".into(),
                Value::from(unit.steps_this_round()),
            );
            unit_state.insert("action_spent".into(), Value::Bool(unit.action_spent()));
            unit_state.insert(
                "movement_remaining".into(),
                Value::from(unit.movement_remaining()),
            );
            unit_state.insert("ammo".into(), Value::from(unit.ammo()));
            unit_state.insert(
                "damage_received".into(),
                Value::Array(
                    unit.damage_received
                        .iter()
                        .map(|v| Value::from(*v))
                        .collect(),
                ),
            );
            if !unit.statuses.is_empty() {
                unit_state.insert(
                    "statuses".into(),
                    Value::Array(unit.statuses.iter().map(Status::to_dict).collect()),
                );
            }
            if death_lifecycle::has_scenario_final_details(unit) {
                let details = death_lifecycle::scenario_final_details(unit, self.side_of(&id));
                if let Value::Object(map) = details.to_json() {
                    for (key, value) in map {
                        unit_state.insert(key, value);
                    }
                }
            }
            out.insert(id, Value::Object(unit_state));
        }
        Value::Object(out)
    }

    pub fn enable_battle_facts(&mut self) -> bool {
        if self.round_number() != 0 || self.facts.is_some() {
            return false;
        }
        let participants: Vec<(String, i64, bool, i64)> = self
            .sides
            .iter()
            .flat_map(|side| {
                side.units.iter().filter_map(|id| {
                    self.unit(id)
                        .map(|unit| (unit.instance_id.clone(), side.id, unit.alive, unit.life))
                })
            })
            .collect();
        let facts = Facts::new(&participants);
        let ok = facts.error.is_empty();
        self.facts = Some(facts);
        self.facts_enabled = true;
        ok
    }

    pub fn battle_facts(&self) -> Value {
        let mut error = "battle facts disabled".to_string();
        if let Some(facts) = &self.facts {
            error = facts.error.clone();
            if error.is_empty() {
                if self.runtime_error.is_empty() && self.round_number() > 0 {
                    let live: Vec<(String, bool, i64)> = self
                        .unit_ids()
                        .iter()
                        .map(|id| {
                            let unit = self.unit(id).unwrap();
                            (id.clone(), unit.alive, unit.life)
                        })
                        .collect();
                    return facts.snapshot(self.round_number(), &live);
                }
                error = "battle not started or halted".to_string();
            }
        }
        let mut out = Map::new();
        out.insert("ok".into(), Value::Bool(false));
        out.insert("error".into(), Value::String(error));
        out.insert("participants".into(), Value::Object(Map::new()));
        Value::Object(out)
    }

    pub fn setup_opening_restriction(&mut self, unit_id: &str, effect: Status) -> String {
        if !self.construction_error.is_empty()
            || !self.runtime_error.is_empty()
            || self.round_number() != 0
        {
            return "opening restriction requires a valid battle".to_string();
        }
        if self.profile != "native" {
            return "opening restriction requires the native profile".to_string();
        }
        let Some(unit) = self.unit(unit_id) else {
            return "opening restriction requires a living battle instance".to_string();
        };
        if !unit.alive || unit.life <= 0 || self.side_of(unit_id).is_none() {
            return "opening restriction requires a living battle instance".to_string();
        }
        if effect.id.is_empty() || effect.duration == 0 || effect.restrictions.is_empty() {
            return "opening restriction requires a nonzero-duration typed restriction".to_string();
        }
        for capability in &effect.restrictions {
            if !crate::status::is_capability(capability.code()) {
                return "opening restriction contains an unknown capability".to_string();
            }
        }
        let mut installed = effect.clone();
        installed.opening_instance = Some(self.opening_restrictions.len());
        installed.stacking = crate::status::Stacking::Cumulative;
        let side = self.side_of(unit_id).unwrap_or(0);
        if let Some(unit) = self.unit_mut(unit_id) {
            statuses::apply(unit, installed.clone());
        }
        self.opening_restrictions.push(OpeningRestriction {
            unit: unit_id.to_string(),
            effect: installed,
            side,
        });
        String::new()
    }

    pub fn opening_restriction_description(&self, unit_id: &str) -> String {
        let mut descriptions = Vec::new();
        for entry in &self.opening_restrictions {
            if entry.unit == unit_id
                && self.unit(unit_id).is_some_and(|u| {
                    u.statuses
                        .iter()
                        .any(|s| s.opening_instance == entry.effect.opening_instance)
                })
            {
                let side_name = self
                    .sides
                    .iter()
                    .find(|side| side.id == entry.side)
                    .map_or_else(|| entry.side.to_string(), |side| side.name.clone());
                descriptions.push(format!(
                    "{} — expires at end of {}'s opening side phase",
                    entry.effect.describe(),
                    side_name
                ));
            }
        }
        descriptions.join("; ")
    }

    /// Current view only. Never serialize action catalogues, replay inputs, terrain,
    /// facts, complete logs or the legacy trace during command refresh.
    /// `original_definition` is included so lifecycle clears/changes project
    /// explicitly instead of leaving stale consumer metadata.
    pub fn projection(&self, log_cursor: usize) -> Value {
        let mut out = Map::new();
        self.project_roster(&mut out, true);
        if matches!(self.rng, RngRuntime::Named(_)) {
            out.insert("rng".into(), RngSnapshot::of(&self.rng).to_snapshot_json());
        }
        out.insert(
            "events".into(),
            Value::from(self.log[log_cursor.min(self.log.len())..].to_vec()),
        );
        Value::Object(out)
    }

    fn project_roster(&self, out: &mut Map<String, Value>, include_definition: bool) {
        out.insert("round".into(), Value::from(self.round_number()));
        out.insert("active_side".into(), Value::from(self.active_side()));
        out.insert(
            "sides".into(),
            Value::Array(
                self.sides
                    .iter()
                    .map(|side| {
                        let mut map = Map::new();
                        map.insert("id".into(), Value::from(side.id));
                        map.insert("name".into(), Value::String(side.name.clone()));
                        map.insert(
                            "leader_initiative".into(),
                            Value::from(side.leader_initiative),
                        );
                        map.insert("is_attacker".into(), Value::Bool(side.is_attacker));
                        map.insert("passed".into(), Value::Bool(side.passed));
                        map.insert(
                            "units".into(),
                            Value::Array(side.units.iter().cloned().map(Value::String).collect()),
                        );
                        Value::Object(map)
                    })
                    .collect(),
            ),
        );
        out.insert(
            "units".into(),
            Value::Array(
                self.units
                    .iter()
                    .map(|unit| {
                        let mut map = combatant_to_json(unit, include_definition);
                        if let Value::Object(map) = &mut map {
                            map.insert(
                                "position".into(),
                                self.unit_position(&unit.instance_id)
                                    .map_or(Value::Null, |hex| {
                                        Value::Array(vec![Value::from(hex.0), Value::from(hex.1)])
                                    }),
                            );
                        }
                        map
                    })
                    .collect(),
            ),
        );
    }

    /// Native-owned battle-instance action availability (UI/consumer predicate).
    pub fn has_unit_action(&self, unit_id: &str, action_id: &str) -> bool {
        self.unit_actions
            .get(unit_id)
            .is_some_and(|actions| actions.contains_key(action_id))
    }

    /// Native-owned battle-instance action bindings derived at build: resolved
    /// per-unit grants, refusals and durable diagnostics. Read-only projection.
    pub fn action_binding(&self) -> Value {
        let mut out = Map::new();
        out.insert(
            "unit_actions".into(),
            unit_actions_to_json(&self.unit_actions),
        );
        out.insert(
            "action_refusals".into(),
            action_refusals_to_json(&self.action_refusals),
        );
        out.insert(
            "diagnostics".into(),
            Value::Array(self.action_provenance.diagnostics.clone()),
        );
        Value::Object(out)
    }

    /// The single native AI choice for the requested side (no mutation).
    pub fn ai_choose_command(&self, side_id: i64) -> Option<Command> {
        ai::choose_command(self, side_id)
    }

    pub fn attack_preview(&self, id: &str, kind: AttackKind) -> Option<f64> {
        let context = DamageContext {
            pipeline: Some(&PIPELINE),
            environment: Some(self),
        };
        damage::current_attack(self.unit(id)?, kind, Some(&context))
            .ok()
            .map(|(value, _)| value)
    }

    pub fn environment_modifiers(&self, id: &str) -> Vec<Modifier> {
        self.unit(id).map_or_else(Vec::new, |unit| {
            auras::modifiers_for(unit, &self.aura_book, self, None)
        })
    }

    pub fn restriction(&self, id: &str, capability: i64) -> String {
        self.unit(id)
            .map_or_else(String::new, |u| self.restriction_reason_for(u, capability))
    }

    pub fn movement_plan(&self, id: &str, col: i64, row: i64) -> Value {
        let goal = offset_to_axial(col, row);
        let label = self.label(id);
        let unreachable =
            || serde_json::json!({"ok":false,"reason":format!("{label} cannot reach {col},{row}")});
        let (Some(unit), Some(start)) = (self.unit(id), self.unit_position(id)) else {
            return unreachable();
        };
        let restriction = self.restriction_reason_for(unit, Capability::Movement.code());
        match command::plan_move(
            &self.field,
            &unit.activation,
            start,
            goal,
            !restriction.is_empty(),
        ) {
            Ok(command::MovePlanResult::Planned(plan)) => {
                serde_json::json!({"ok":true,"reason":"", "start":[start.0,start.1], "goal":[goal.0,goal.1], "path":plan.path.iter().map(|h| [h.0,h.1]).collect::<Vec<_>>(), "cost":plan.cost, "stamina_cost":plan.stamina_cost})
            }
            Ok(command::MovePlanResult::Refused(command::MoveRefusal::Restricted)) => {
                serde_json::json!({"ok":false,"reason":format!("{label} cannot move: {restriction}")})
            }
            Ok(command::MovePlanResult::Refused(command::MoveRefusal::LacksMovement)) => {
                serde_json::json!({"ok":false,"reason":format!("{label} lacks movement for {col},{row}")})
            }
            _ => unreachable(),
        }
    }

    /// Full battle snapshot, canonical sorted-key JSON.
    pub fn snapshot(&self) -> Value {
        let mut out = Map::new();
        out.insert("name".into(), Value::String(self.name.clone()));
        out.insert("seed".into(), Value::from(self.seed));
        out.insert("profile".into(), Value::String(self.profile.clone()));
        out.insert(
            "construction_error".into(),
            Value::String(self.construction_error.clone()),
        );
        out.insert(
            "runtime_error".into(),
            Value::String(self.runtime_error.clone()),
        );
        self.project_roster(&mut out, true);
        let mut tiles = Vec::new();
        for hex in self.field.coords() {
            let mut tile = Map::new();
            tile.insert("q".into(), Value::from(hex.0));
            tile.insert("r".into(), Value::from(hex.1));
            tile.insert(
                "bf_object".into(),
                Value::from(self.field.bf_object(hex).unwrap_or(0)),
            );
            tile.insert(
                "move_cost".into(),
                Value::from(self.field.move_cost(hex).unwrap_or(0)),
            );
            tile.insert(
                "stam_cost".into(),
                Value::from(self.field.stam_cost(hex).unwrap_or(0)),
            );
            tiles.push(Value::Object(tile));
        }
        let mut field = Map::new();
        field.insert("width".into(), Value::from(self.field.width()));
        field.insert("height".into(), Value::from(self.field.height()));
        field.insert("tiles".into(), Value::Array(tiles));
        out.insert("field".into(), Value::Object(field));
        out.insert("rng".into(), RngSnapshot::of(&self.rng).to_snapshot_json());
        out.insert(
            "auras".into(),
            Value::Array(
                self.aura_book
                    .sources
                    .iter()
                    .map(|(source, auras)| {
                        let mut map = Map::new();
                        map.insert("source".into(), Value::String(source.clone()));
                        map.insert(
                            "auras".into(),
                            Value::Array(auras.iter().map(Aura::to_dict).collect()),
                        );
                        Value::Object(map)
                    })
                    .collect(),
            ),
        );
        out.insert(
            "actions".into(),
            Value::Array(self.actions.values().map(Action::to_dict).collect()),
        );
        out.insert(
            "unit_actions".into(),
            unit_actions_to_json(&self.unit_actions),
        );
        out.insert(
            "action_refusals".into(),
            action_refusals_to_json(&self.action_refusals),
        );
        out.insert(
            "action_provenance".into(),
            action_provenance_to_json(&self.action_provenance),
        );
        out.insert(
            "resolver".into(),
            resolver_input_to_json(&self.resolver_input),
        );
        out.insert(
            "log".into(),
            Value::Array(self.log.iter().cloned().map(Value::String).collect()),
        );
        out.insert(
            "facts".into(),
            match &self.facts {
                Some(facts) => facts.to_snapshot_json(),
                None => Value::Null,
            },
        );
        out.insert(
            "opening_restrictions".into(),
            Value::Array(
                self.opening_restrictions
                    .iter()
                    .enumerate()
                    .map(|(index, entry)| {
                        let mut map = Map::new();
                        map.insert("unit".into(), Value::String(entry.unit.clone()));
                        map.insert("side".into(), Value::from(entry.side));
                        map.insert(
                            "opening_instance".into(),
                            Value::from(entry.effect.opening_instance.unwrap_or(index) as i64),
                        );
                        map.insert("effect".into(), entry.effect.to_dict());
                        Value::Object(map)
                    })
                    .collect(),
            ),
        );
        Value::Object(out)
    }

    /// Construct a validated RNG variant from a snapshot-shaped value (used by
    /// both full restore and the explicit `rng_override` build seam).
    fn rng_from_snapshot_value(value: &Value) -> Result<RngRuntime> {
        let Value::Object(map) = value else {
            return Err(Error::InvalidSnapshot);
        };
        let kind = map.get("kind").and_then(Value::as_str).unwrap_or("");
        match kind {
            "named" => {
                let seed = map
                    .get("seed")
                    .and_then(Value::as_i64)
                    .and_then(|value| u32::try_from(value).ok())
                    .ok_or(Error::InvalidSnapshot)?;
                let mut streams = Vec::new();
                if let Some(stream_map) = map.get("streams").and_then(|v| v.as_object()) {
                    for (name, state) in stream_map {
                        let calls = map
                            .get("calls")
                            .and_then(|v| v.as_object())
                            .and_then(|calls| calls.get(name))
                            .and_then(Value::as_i64)
                            .ok_or(Error::InvalidSnapshot)?;
                        let state = state
                            .as_i64()
                            .and_then(|value| u32::try_from(value).ok())
                            .ok_or(Error::InvalidSnapshot)?;
                        streams.push(crate::rng::NamedStreamSnapshot {
                            name: name.clone(),
                            state,
                            calls,
                        });
                    }
                } else {
                    return Err(Error::InvalidSnapshot);
                }
                let mut named = crate::rng::Named::new(i64::from(seed));
                named.restore(crate::rng::NamedSnapshot { seed, streams })?;
                Ok(RngRuntime::Named(named))
            }
            "legacy" => {
                let state = map
                    .get("state")
                    .and_then(Value::as_i64)
                    .and_then(|value| u32::try_from(value).ok())
                    .ok_or(Error::InvalidSnapshot)?;
                let calls = map
                    .get("calls")
                    .and_then(Value::as_i64)
                    .ok_or(Error::InvalidSnapshot)?;
                let epoch = map
                    .get("epoch")
                    .and_then(Value::as_str)
                    .ok_or(Error::InvalidSnapshot)?
                    .to_string();
                let tracing = map
                    .get("tracing")
                    .and_then(Value::as_bool)
                    .ok_or(Error::InvalidSnapshot)?;
                let mut trace = Vec::new();
                if let Some(entries) = map.get("trace").and_then(Value::as_array) {
                    for entry in entries {
                        let Some(item) = entry.as_object() else {
                            return Err(Error::InvalidSnapshot);
                        };
                        let consumer = item
                            .get("consumer")
                            .and_then(Value::as_str)
                            .ok_or(Error::InvalidSnapshot)?
                            .to_string();
                        let bound = item
                            .get("bound")
                            .and_then(Value::as_i64)
                            .ok_or(Error::InvalidSnapshot)?;
                        let state_before = item
                            .get("state_before")
                            .and_then(Value::as_i64)
                            .and_then(|value| u32::try_from(value).ok())
                            .ok_or(Error::InvalidSnapshot)?;
                        let state_after = item
                            .get("state_after")
                            .and_then(Value::as_i64)
                            .and_then(|value| u32::try_from(value).ok())
                            .ok_or(Error::InvalidSnapshot)?;
                        let advances = item
                            .get("advances")
                            .and_then(Value::as_i64)
                            .ok_or(Error::InvalidSnapshot)?;
                        let value = item
                            .get("value")
                            .and_then(Value::as_i64)
                            .ok_or(Error::InvalidSnapshot)?;
                        let epoch = item
                            .get("epoch")
                            .and_then(Value::as_str)
                            .ok_or(Error::InvalidSnapshot)?
                            .to_string();
                        trace.push(crate::rng::LegacyTraceEntry {
                            consumer,
                            bound,
                            state_before,
                            state_after,
                            advances,
                            value,
                            epoch,
                        });
                    }
                } else {
                    return Err(Error::InvalidSnapshot);
                }
                let mut legacy = crate::rng::Legacy::new(0);
                legacy.restore_capture(
                    crate::Snapshot {
                        state,
                        calls,
                        epoch,
                    },
                    tracing,
                    trace,
                )?;
                Ok(RngRuntime::Legacy(legacy))
            }
            "max_roll" => Ok(RngRuntime::max_roll()),
            _ => Err(Error::InvalidSnapshot),
        }
    }

    /// Rebuild the identical battle from a snapshot produced by `snapshot`.
    #[allow(clippy::field_reassign_with_default)]
    fn restore_unchecked(&mut self, value: &Value) -> Result<()> {
        let Value::Object(map) = value else {
            return Err(Error::InvalidSnapshot);
        };
        let mut battle = Battle::default();
        battle.name = map.get("name").map_or_else(String::new, gd_string);
        battle.seed = map.get("seed").map_or(0, |v| gd_int(v, 0));
        battle.profile = map.get("profile").map_or_else(String::new, gd_string);
        battle.rng = if battle.profile == "genesis" {
            RngRuntime::legacy(battle.seed)
        } else {
            RngRuntime::named(battle.seed)
        };
        battle.construction_error = map
            .get("construction_error")
            .map_or_else(String::new, gd_string);
        battle.runtime_error = map.get("runtime_error").map_or_else(String::new, gd_string);
        battle
            .schedule
            .set_round_number(map.get("round").map_or(0, |v| gd_int(v, 0)));
        battle
            .schedule
            .set_active_side(map.get("active_side").map_or(0, |v| gd_int(v, 0)));
        battle.resolver_input = map.get("resolver").map_or_else(
            || ResolverInput::new(&battle.profile),
            resolver_input_from_json,
        );
        battle.death_resolver = GenesisDeathReplacementResolver::new(battle.resolver_input.clone());

        // field
        let width = map
            .get("field")
            .and_then(|v| v.get("width"))
            .map_or(1, |v| gd_int(v, 1))
            .max(1);
        let height = map
            .get("field")
            .and_then(|v| v.get("height"))
            .map_or(1, |v| gd_int(v, 1))
            .max(1);
        battle.field = Spatial::new(width, height)?;
        if let Some(tiles) = map
            .get("field")
            .and_then(|v| v.get("tiles"))
            .and_then(|v| v.as_array())
        {
            for tile in tiles {
                let hex = Hex(gd_int(&tile["q"], 0) as i32, gd_int(&tile["r"], 0) as i32);
                let _ = battle
                    .field
                    .set_bf_object(hex, gd_int(&tile["bf_object"], 0));
                let _ = battle
                    .field
                    .set_move_cost(hex, gd_int(&tile["move_cost"], 1));
                let _ = battle
                    .field
                    .set_stam_cost(hex, gd_int(&tile["stam_cost"], 0));
            }
        }

        // units (with positions)
        let mut unit_positions: Vec<(String, Option<Hex>)> = Vec::new();
        if let Some(units) = map.get("units").and_then(|v| v.as_array()) {
            for unit_value in units {
                let unit = combatant_from_json(unit_value).map_err(|_| Error::InvalidSnapshot)?;
                let position = match unit_value.get("position") {
                    None | Some(Value::Null) => None,
                    Some(Value::Array(items)) if items.len() == 2 => Some(Hex(
                        gd_int(&items[0], 0) as i32,
                        gd_int(&items[1], 0) as i32,
                    )),
                    Some(_) => return Err(Error::InvalidSnapshot),
                };
                let id = unit.instance_id.clone();
                if battle.unit_index.contains_key(&id) {
                    return Err(Error::InvalidSnapshot);
                }
                unit_positions.push((id.clone(), position));
                battle.unit_index.insert(id.clone(), battle.units.len());
                battle.units.push(unit);
            }
        } else {
            return Err(Error::InvalidSnapshot);
        }
        for (id, position) in &unit_positions {
            if let Some(hex) = position {
                let token = battle.field.place(*hex)?;
                battle.tokens.insert(id.clone(), token);
                battle.token_units.insert(token, id.clone());
            }
        }

        // sides
        if let Some(sides) = map.get("sides").and_then(|v| v.as_array()) {
            for side_value in sides {
                let side = Side {
                    id: gd_int(&side_value["id"], 0),
                    name: side_value.get("name").map_or_else(String::new, gd_string),
                    leader_initiative: side_value
                        .get("leader_initiative")
                        .map_or(0, |v| gd_int(v, 0)),
                    is_attacker: side_value
                        .get("is_attacker")
                        .is_some_and(|v| v.as_bool().unwrap_or(false)),
                    passed: side_value
                        .get("passed")
                        .is_some_and(|v| v.as_bool().unwrap_or(false)),
                    units: side_value
                        .get("units")
                        .and_then(|v| v.as_array())
                        .cloned()
                        .unwrap_or_default()
                        .iter()
                        .map(gd_string)
                        .collect(),
                };
                battle.sides.push(side);
            }
        }

        // roster membership must be unique and every living unit must belong to
        // exactly one side and occupy a placed tile.
        let mut memberships: HashMap<String, i64> = HashMap::new();
        for side in &battle.sides {
            for id in &side.units {
                if !battle.unit_index.contains_key(id) {
                    return Err(Error::InvalidSnapshot);
                }
                if memberships.insert(id.clone(), side.id).is_some() {
                    return Err(Error::InvalidSnapshot);
                }
            }
        }
        for (id, index) in &battle.unit_index {
            let unit = &battle.units[*index];
            if unit.alive
                && unit.life > 0
                && (!memberships.contains_key(id) || !battle.tokens.contains_key(id))
            {
                return Err(Error::InvalidSnapshot);
            }
        }

        // rng: restore the validated actual variant, not the profile default.
        if let Some(rng_value) = map.get("rng") {
            battle.rng = Self::rng_from_snapshot_value(rng_value)?;
        } else {
            return Err(Error::InvalidSnapshot);
        }

        // auras
        if let Some(auras) = map.get("auras").and_then(|v| v.as_array()) {
            for aura_entry in auras {
                let source = aura_entry.get("source").map_or_else(String::new, gd_string);
                if let Some(list) = aura_entry.get("auras").and_then(|v| v.as_array()) {
                    for aura_value in list {
                        if let Ok(aura) = Aura::from_dict(aura_value, &source) {
                            battle.aura_book.push(&source, aura);
                        }
                    }
                }
            }
        }

        // actions and per-unit normalized grants/refusals/provenance
        if let Some(actions) = map.get("actions").and_then(|v| v.as_array()) {
            for action_value in actions {
                let action = Action::from_dict(action_value).map_err(|_| Error::InvalidSnapshot)?;
                if action.id.is_empty() {
                    return Err(Error::InvalidSnapshot);
                }
                battle.actions.insert(action.id.clone(), action);
            }
        }
        battle.unit_actions = parse_unit_actions(
            map.get("unit_actions").ok_or(Error::InvalidSnapshot)?,
            &battle.unit_index,
        )?;
        battle.action_refusals = parse_action_refusals(
            map.get("action_refusals").ok_or(Error::InvalidSnapshot)?,
            &battle.unit_index,
        )?;
        battle.action_provenance = parse_action_provenance(
            map.get("action_provenance").ok_or(Error::InvalidSnapshot)?,
            &battle.unit_index,
        )?;

        // ordered log and event continuation position
        let log = map
            .get("log")
            .and_then(Value::as_array)
            .ok_or(Error::InvalidSnapshot)?;
        battle.log = log.iter().map(gd_string).collect();

        // participant accounting ledger and its error state
        battle.facts = match map.get("facts").ok_or(Error::InvalidSnapshot)? {
            Value::Null => None,
            value => Some(Facts::from_snapshot_json(value).map_err(|_| Error::InvalidSnapshot)?),
        };
        battle.facts_enabled = battle.facts.is_some();

        // installed opening restrictions: identity and expiry side
        let restrictions = map
            .get("opening_restrictions")
            .and_then(Value::as_array)
            .ok_or(Error::InvalidSnapshot)?;
        for entry in restrictions {
            let Some(object) = entry.as_object() else {
                return Err(Error::InvalidSnapshot);
            };
            let unit_id = object
                .get("unit")
                .and_then(Value::as_str)
                .ok_or(Error::InvalidSnapshot)?
                .to_string();
            let side = object
                .get("side")
                .and_then(Value::as_i64)
                .ok_or(Error::InvalidSnapshot)?;
            let opening_instance = object
                .get("opening_instance")
                .and_then(Value::as_i64)
                .and_then(|value| usize::try_from(value).ok())
                .ok_or(Error::InvalidSnapshot)?;
            if !battle.unit_index.contains_key(&unit_id) {
                return Err(Error::InvalidSnapshot);
            }
            let effect_value = object.get("effect").ok_or(Error::InvalidSnapshot)?;
            let mut effect = Status::from_dict(effect_value).map_err(|_| Error::InvalidSnapshot)?;
            effect.opening_instance = Some(opening_instance);
            let serialized = effect.to_dict();
            if let Some(unit) = battle.unit_mut(&unit_id)
                && let Some(status) = unit.statuses.iter_mut().find(|status| {
                    status.opening_instance.is_none() && status.to_dict() == serialized
                })
            {
                status.opening_instance = Some(opening_instance);
            }
            battle.opening_restrictions.push(OpeningRestriction {
                unit: unit_id,
                effect,
                side,
            });
        }

        *self = battle;
        Ok(())
    }
}

/// Exact typed boundary for the gdext adapter and the JSON CLI.
///
/// GDScript and the CLI both validate into `ExactValue` first: integers stay
/// signed 64-bit `Int` values (never floats) and snapshots require every field
/// before any state is installed or restored.
impl Battle {
    /// Compatibility builder for tests holding JSON values. Malformed input is
    /// rejected into a failed construction battle instead of being coerced.
    pub fn build(spec: &Value) -> Battle {
        match ExactValue::from_json(spec).and_then(|exact| {
            validate::validate_build(&exact)?;
            Ok(exact)
        }) {
            Ok(_) => Self::build_unchecked(spec),
            Err(message) => {
                let mut battle = Battle::default();
                if let Some(name) = spec.get("name").and_then(Value::as_str) {
                    battle.name = name.to_string();
                }
                if let Some(seed) = spec.get("seed").and_then(Value::as_i64) {
                    battle.seed = seed;
                }
                if let Some(profile) = spec.get("profile").and_then(Value::as_str) {
                    battle.profile = profile.to_string();
                }
                battle.construction_error = message;
                battle
            }
        }
    }

    /// Strict typed build used by GDExtension: malformed types/ranges are an
    /// `Err` and never replace the caller's existing battle.
    pub fn build_from_exact(spec: &ExactValue) -> std::result::Result<Battle, String> {
        validate::validate_build(spec)?;
        let value = spec.to_json()?;
        Ok(Self::build_unchecked(&value))
    }

    /// Compatibility restore over JSON values, validating the full snapshot.
    pub fn restore(&mut self, value: &Value) -> Result<()> {
        let exact = ExactValue::from_json(value).map_err(|_| Error::InvalidSnapshot)?;
        validate::validate_snapshot(&exact).map_err(|_| Error::InvalidSnapshot)?;
        self.restore_unchecked(value)
    }

    /// Strict transactional restore used by GDExtension. A failed validation or
    /// parse leaves the existing battle untouched.
    pub fn restore_from_exact(&mut self, snapshot: &ExactValue) -> std::result::Result<(), String> {
        validate::validate_snapshot(snapshot)?;
        let value = snapshot.to_json()?;
        self.restore_unchecked(&value)
            .map_err(|error| format!("{error:?}"))
    }

    pub fn parse_commands_exact(
        commands: &ExactValue,
    ) -> std::result::Result<Vec<Command>, String> {
        let items = commands
            .as_array()
            .ok_or_else(|| "commands must be an array".to_string())?;
        let mut parsed = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            parsed.push(
                Command::from_exact(item).map_err(|error| format!("commands[{index}]: {error}"))?,
            );
        }
        Ok(parsed)
    }

    /// Validate the entire command list before running; returns the typed result.
    pub fn run_typed(&mut self, commands: &ExactValue) -> std::result::Result<ExactValue, String> {
        let parsed = Self::parse_commands_exact(commands)?;
        let result = self.run(&parsed);
        ExactValue::from_json(&result.to_json())
    }

    pub fn query_command_typed(
        &self,
        command: &ExactValue,
    ) -> std::result::Result<ExactValue, String> {
        let parsed = Command::from_exact(command)?;
        ExactValue::from_json(&self.query_command(&parsed).to_json())
    }

    pub fn execute_command_typed(
        &mut self,
        command: &ExactValue,
    ) -> std::result::Result<ExactValue, String> {
        let parsed = Command::from_exact(command)?;
        ExactValue::from_json(&self.execute_command(&parsed).to_json())
    }

    pub fn final_state_typed(&self) -> std::result::Result<ExactValue, String> {
        ExactValue::from_json(&self.final_state())
    }

    pub fn snapshot_typed(&self) -> std::result::Result<ExactValue, String> {
        ExactValue::from_json(&self.snapshot())
    }

    pub fn battle_facts_typed(&self) -> std::result::Result<ExactValue, String> {
        ExactValue::from_json(&self.battle_facts())
    }

    pub fn begin_battle_typed(&mut self) -> std::result::Result<(), String> {
        self.begin_battle().map_err(|error| format!("{error:?}"))
    }

    /// Typed single-choice native AI query for the requested side.
    pub fn ai_choose_command_typed(&self, side_id: i64) -> std::result::Result<ExactValue, String> {
        let value = self
            .ai_choose_command(side_id)
            .map(|command| command.to_json())
            .unwrap_or_else(|| Value::Object(Map::new()));
        ExactValue::from_json(&value)
    }

    pub fn action_binding_typed(&self) -> std::result::Result<ExactValue, String> {
        ExactValue::from_json(&self.action_binding())
    }

    /// Run the native Crimson policy phase and return the typed report.
    pub fn ai_run_phase_typed(&mut self) -> std::result::Result<ExactValue, String> {
        let report = ai::run_phase(self);
        let payload = json!({
            "commands": report.commands.iter().map(Command::to_json).collect::<Vec<Value>>(),
            "results": report.results.iter().map(CommandReply::to_json).collect::<Vec<Value>>(),
            "reason": report.reason,
        });
        ExactValue::from_json(&payload)
    }

    pub fn enable_rng_trace(&mut self, on: bool) {
        if let RngRuntime::Legacy(legacy) = &mut self.rng {
            legacy.enable_trace(on);
        }
    }
}
