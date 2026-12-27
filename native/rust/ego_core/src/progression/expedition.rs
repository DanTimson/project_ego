//! Bounded two-encounter expedition lifecycle and checkpoint replay
//! (CX-043 P2).
//!
//! Local VAR loading and live tactical session composition stay on the
//! content/presentation side. This module owns the expedition state, queue
//! transactions, journal, deterministic checkpoint value/hash and replay
//! envelope/event validation.

use crate::canonical::{Sha256Provider, canonical_json, checked_sha256};
use crate::ordered::{OrderedMap, OrderedValue};
use crate::progression::experience;
use crate::progression::heroes;
use crate::progression::profile;
use crate::progression::queue::Queue;
use crate::progression::thresholds::unit_genesis;

pub const SCHEMA: &str = "expedition/1";
pub const NH: &str = "nh-26.0620.f01";

fn fail(message: &str) -> OrderedValue {
    OrderedValue::object([
        ("ok", OrderedValue::Bool(false)),
        ("error", OrderedValue::String(message.to_string())),
    ])
}

fn is_ok(value: &OrderedValue) -> bool {
    matches!(value.get("ok"), Some(OrderedValue::Bool(true)))
}

fn start_level(route: &str) -> Option<i64> {
    match route {
        "genesis" => Some(0),
        "specialize" => Some(9),
        "promote" => Some(19),
        "nh" => Some(-1),
        _ => None,
    }
}

fn snapshot_for(route: &str) -> &'static str {
    if route == "nh" { NH } else { "genesis" }
}

/// Validate route, profile settings and the NH medal capability restriction.
/// Returns the content snapshot slug required to load the vanguard unit.
pub fn validate_start(route: &str, rules: &OrderedValue) -> Result<&'static str, String> {
    if start_level(route).is_none() || !profile::valid(rules) {
        return Err("Invalid expedition settings or already started".to_string());
    }
    if route == "nh" {
        let defaults = profile::defaults("enhanced");
        for key in ["medal_preset", "per_battle", "lifetime"] {
            if rules.get(key) != defaults.get(key) {
                return Err("NH has no medal capability; use default medal settings".to_string());
            }
        }
    }
    Ok(snapshot_for(route))
}

#[derive(Clone, Debug)]
pub struct FightPlan {
    pub battle_id: String,
    pub seed: i64,
    pub deployed: Vec<OrderedValue>,
    pub opponent: OrderedValue,
    pub snapshot: String,
}

#[derive(Clone, Debug)]
pub enum ReplayEvent {
    Fight,
    Issue(OrderedValue),
    Resolve {
        id: String,
        owner: String,
        revision: String,
        choice: String,
    },
    Invalid,
}

#[derive(Clone, Debug)]
pub struct RestoreEnvelope {
    pub route: String,
    pub rules: OrderedValue,
    pub seed: i64,
    pub commands: Vec<OrderedValue>,
}

/// Validate an expedition checkpoint envelope without loading content.
pub fn validate_restore_envelope(data: &OrderedValue) -> Result<RestoreEnvelope, String> {
    let Some(map) = data.as_object() else {
        return Err("Invalid expedition save".to_string());
    };
    let schema_ok = matches!(map.get("schema"), Some(OrderedValue::String(text)) if text == SCHEMA);
    let route = match map.get("route") {
        Some(OrderedValue::String(text)) => Some(text.clone()),
        _ => None,
    };
    let rules = match map.get("rules") {
        Some(OrderedValue::Object(_)) => map.get("rules").cloned(),
        _ => None,
    };
    let seed = match map.get("seed") {
        Some(OrderedValue::Int(number)) => Some(*number),
        _ => None,
    };
    let commands = match map.get("commands") {
        Some(OrderedValue::Array(items)) if items.len() <= 4096 => Some(items.clone()),
        _ => None,
    };
    match (schema_ok, route, rules, seed, commands) {
        (true, Some(route), Some(rules), Some(seed), Some(commands)) => Ok(RestoreEnvelope {
            route,
            rules,
            seed,
            commands,
        }),
        _ => Err("Invalid expedition save".to_string()),
    }
}

/// Classify a journal replay event using the accepted `_replay` shapes.
pub fn classify_event(event: &OrderedValue) -> ReplayEvent {
    let Some(items) = event.as_array() else {
        return ReplayEvent::Invalid;
    };
    if items.len() == 1 && items[0].as_str() == Some("fight") {
        return ReplayEvent::Fight;
    }
    if items.len() == 2 && items[0].as_str() == Some("issue") && items[1].as_object().is_some() {
        return ReplayEvent::Issue(items[1].clone());
    }
    if items.len() == 5
        && items[0].as_str() == Some("resolve")
        && items.iter().all(|item| item.as_str().is_some())
    {
        return ReplayEvent::Resolve {
            id: items[1].as_str().unwrap_or("").to_string(),
            owner: items[2].as_str().unwrap_or("").to_string(),
            revision: items[3].as_str().unwrap_or("").to_string(),
            choice: items[4].as_str().unwrap_or("").to_string(),
        };
    }
    ReplayEvent::Invalid
}

#[derive(Clone, Debug)]
pub struct Expedition {
    route: String,
    snapshot: String,
    seed: i64,
    rules: OrderedValue,
    identity: String,
    source: String,
    enemy: OrderedValue,
    queue: Queue,
    journal: Vec<OrderedValue>,
    encounter_active: bool,
    active_battle: String,
    staged: Option<Queue>,
}

impl Expedition {
    pub fn start(
        route: &str,
        rules: &OrderedValue,
        seed: i64,
        vanguard: &OrderedValue,
        provider: &dyn Sha256Provider,
    ) -> Result<Self, String> {
        let snapshot = validate_start(route, rules)?;
        let has_vanguard = vanguard.as_object().is_some_and(|map| !map.is_empty());
        if !has_vanguard {
            return Err(format!("Prepare verified local VAR data for {snapshot}"));
        }
        let enemy = vanguard.clone();
        let mut guard = vanguard.clone();
        {
            let Some(guard_map) = guard.as_object_mut() else {
                return Err(format!("Prepare verified local VAR data for {snapshot}"));
            };
            guard_map.insert("id".to_string(), OrderedValue::String("guard".to_string()));
            if route == "genesis" {
                guard_map.insert("life".to_string(), OrderedValue::Int(10));
            }
            guard_map.insert(
                "at".to_string(),
                OrderedValue::Array(vec![OrderedValue::Int(1), OrderedValue::Int(2)]),
            );
        }
        let mut party: OrderedMap<String, OrderedValue> = OrderedMap::new();
        if route != "nh" {
            let level = start_level(route).unwrap_or(0);
            let mut hero = heroes::create(level);
            let hero_empty = hero.as_object().is_none_or(|map| map.is_empty());
            if hero_empty {
                return Err("Prepare Genesis hero tables".to_string());
            }
            if let Some(map) = hero.as_object_mut() {
                map.insert(
                    "at".to_string(),
                    OrderedValue::Array(vec![OrderedValue::Int(5), OrderedValue::Int(4)]),
                );
            }
            let exp_mod = guard
                .get("exp_mod")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0);
            if let Some(map) = guard.as_object_mut() {
                map.insert(
                    "xp".to_string(),
                    OrderedValue::Int(unit_genesis(exp_mod, 1) - 1),
                );
            }
            party.insert("guard".to_string(), guard);
            party.insert("hero".to_string(), hero);
        } else {
            party.insert("guard".to_string(), guard);
        }
        let party_value = OrderedValue::Object(party);
        let identity = profile::identity(Some(rules), provider)?;
        let party_text = canonical_json(&party_value);
        let source = format!("{snapshot}:{}", checked_sha256(provider, &party_text)?);
        let queue = Queue::new(rules, &identity, &source, seed, &party_value);
        Ok(Self {
            route: route.to_string(),
            snapshot: snapshot.to_string(),
            seed,
            rules: rules.clone(),
            identity,
            source,
            enemy,
            queue,
            journal: Vec::new(),
            encounter_active: false,
            active_battle: String::new(),
            staged: None,
        })
    }

    pub fn route(&self) -> &str {
        &self.route
    }

    pub fn snapshot_slug(&self) -> &str {
        &self.snapshot
    }

    pub fn seed(&self) -> i64 {
        self.seed
    }

    pub fn rules(&self) -> &OrderedValue {
        &self.rules
    }

    pub fn identity(&self) -> &str {
        &self.identity
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn enemy(&self) -> &OrderedValue {
        &self.enemy
    }

    pub fn queue(&self) -> &Queue {
        &self.queue
    }

    pub fn journal(&self) -> OrderedValue {
        OrderedValue::Array(self.journal.clone())
    }

    pub fn phase(&self) -> &'static str {
        if self.encounter_active {
            return "battle";
        }
        if self.queue.defeated() {
            return "defeat";
        }
        let blockers = self.queue.decisions().blockers("next_turn", "", false);
        if !blockers.as_array().is_some_and(|items| items.is_empty()) {
            return "pending";
        }
        if self.queue.turn() >= 2 {
            "complete"
        } else {
            "ready"
        }
    }

    pub fn prepare_fight(&self) -> Result<FightPlan, String> {
        if self.phase() != "ready" {
            return Err(
                "Resolve mandatory notices before deploying, or start a new expedition".to_string(),
            );
        }
        let mut deployed = Vec::new();
        for unit in self.queue.roster().values() {
            let life = unit.get("life").and_then(OrderedValue::as_i64).unwrap_or(0);
            if life > 0 {
                deployed.push(unit.clone());
            }
        }
        let mut opponent = self.enemy.clone();
        if let Some(map) = opponent.as_object_mut() {
            map.insert("id".to_string(), OrderedValue::String("raider".to_string()));
            map.insert(
                "at".to_string(),
                OrderedValue::Array(vec![OrderedValue::Int(2), OrderedValue::Int(2)]),
            );
            map.insert("life".to_string(), OrderedValue::Int(6));
        }
        Ok(FightPlan {
            battle_id: format!("{}-{}", self.route, self.queue.turn() + 1),
            seed: self.seed + self.queue.turn(),
            deployed,
            opponent,
            snapshot: self.snapshot.clone(),
        })
    }

    pub fn record_fight(&mut self) -> bool {
        if self.encounter_active || self.phase() != "ready" {
            return false;
        }
        self.encounter_active = true;
        self.active_battle = format!("{}-{}", self.route, self.queue.turn() + 1);
        self.journal
            .push(OrderedValue::Array(vec![OrderedValue::String(
                "fight".to_string(),
            )]));
        true
    }

    pub fn validate_issue(&self, command: &OrderedValue) -> bool {
        self.encounter_active && self.staged.is_none() && command.as_object().is_some()
    }

    pub fn record_issue(&mut self, command: &OrderedValue) -> bool {
        if !self.validate_issue(command) {
            return false;
        }
        self.journal.push(OrderedValue::Array(vec![
            OrderedValue::String("issue".to_string()),
            command.clone(),
        ]));
        true
    }

    pub fn pending(&self) -> OrderedValue {
        self.queue.pending()
    }

    pub fn stage_finalize(
        &mut self,
        outcome: &OrderedValue,
        provider: &dyn Sha256Provider,
    ) -> OrderedValue {
        if !self.encounter_active {
            return fail("No active encounter");
        }
        if self.staged.is_some() {
            return fail("Finalization already staged");
        }
        let battle = outcome
            .get("battle")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        if battle != self.active_battle {
            return fail("Mismatched encounter battle");
        }
        let mut settled = outcome.clone();
        if self.route == "nh" {
            let payout = self.nh_ordinary(&settled);
            if !is_ok(&payout) {
                return payout;
            }
            let Some(map) = settled.as_object_mut() else {
                return fail("Invalid outcome envelope");
            };
            map.insert("xp".to_string(), payout);
        }
        let mut staged = self.queue.clone();
        let result = staged.finalize(&settled, provider);
        if is_ok(&result) {
            self.staged = Some(staged);
        } else {
            self.staged = None;
        }
        result
    }

    pub fn commit_staged(&mut self) -> bool {
        if !self.encounter_active {
            return false;
        }
        let Some(staged) = self.staged.take() else {
            return false;
        };
        self.queue = staged;
        self.encounter_active = false;
        self.active_battle.clear();
        true
    }

    pub fn discard_staged(&mut self) {
        self.staged = None;
    }

    pub fn resolve(
        &mut self,
        id: &str,
        owner: &str,
        revision: &str,
        choice: &str,
        provider: &dyn Sha256Provider,
    ) -> OrderedValue {
        if self.phase() != "pending" {
            return fail("No pending decisions");
        }
        let mut staged = self.queue.clone();
        let result = staged.choose(id, owner, revision, choice, provider);
        if is_ok(&result) {
            self.queue = staged;
            self.journal.push(OrderedValue::Array(vec![
                OrderedValue::String("resolve".to_string()),
                OrderedValue::String(id.to_string()),
                OrderedValue::String(owner.to_string()),
                OrderedValue::String(revision.to_string()),
                OrderedValue::String(choice.to_string()),
            ]));
        }
        result
    }

    pub fn nh_ordinary(&self, outcome: &OrderedValue) -> OrderedValue {
        experience::nh_ordinary(&self.rules, &self.identity, outcome)
    }

    pub fn provenance_matches(
        &self,
        config: Option<&OrderedValue>,
        source: Option<&OrderedValue>,
    ) -> bool {
        matches!(config, Some(OrderedValue::String(text)) if *text == self.identity)
            && matches!(source, Some(OrderedValue::String(text)) if *text == self.source)
    }

    pub fn view_snapshot(&self) -> OrderedValue {
        OrderedValue::object([
            ("roster", OrderedValue::Object(self.queue.roster().clone())),
            ("turn", OrderedValue::Int(self.queue.turn())),
            ("route", OrderedValue::String(self.route.clone())),
            (
                "events",
                OrderedValue::Array(
                    self.queue
                        .events()
                        .iter()
                        .map(|event| OrderedValue::String(event.clone()))
                        .collect(),
                ),
            ),
            ("rules", self.rules.clone()),
            ("phase", OrderedValue::String(self.phase().to_string())),
        ])
    }

    pub fn checkpoint(&self, provider: &dyn Sha256Provider) -> OrderedValue {
        if self.encounter_active {
            return OrderedValue::Object(OrderedMap::new());
        }
        let state = OrderedValue::Array(vec![
            OrderedValue::Int(self.queue.turn()),
            OrderedValue::Object(self.queue.roster().clone()),
            self.queue.decisions_snapshot(),
            OrderedValue::Array(
                self.queue
                    .events()
                    .iter()
                    .map(|event| OrderedValue::String(event.clone()))
                    .collect(),
            ),
        ]);
        let state_hash = match checked_sha256(provider, &canonical_json(&state)) {
            Ok(hash) => hash,
            Err(_) => return OrderedValue::Object(OrderedMap::new()),
        };
        OrderedValue::object([
            ("schema", OrderedValue::String(SCHEMA.to_string())),
            ("route", OrderedValue::String(self.route.clone())),
            ("seed", OrderedValue::Int(self.seed)),
            ("rules", self.rules.clone()),
            ("source", OrderedValue::String(self.source.clone())),
            ("config", OrderedValue::String(self.identity.clone())),
            ("commands", OrderedValue::Array(self.journal.clone())),
            ("state", OrderedValue::String(state_hash)),
        ])
    }
}
