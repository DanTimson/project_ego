//! Transactional post-battle advancement queue (CX-043 P2).
//!
//! Ported from `advancement_queue.gd`: roster, decision registry, pending
//! details/events, scheduling, medals, manual/automatic resolution. Callers
//! stage mutations with `clone()` and commit by replacing the active state.

use crate::canonical::{Sha256Provider, checked_sha256};
use crate::ordered::{OrderedMap, OrderedValue};
use crate::progression::decisions::Registry;
use crate::progression::heroes;
use crate::progression::medals;
use crate::progression::rng::{queue_auto_seed, queue_medal_seed, queue_offer_seed};
use crate::progression::thresholds::{hero_base_xp, unit_genesis};
use crate::progression::units;

pub const OWNER: &str = "player";

fn fail(message: &str) -> OrderedValue {
    OrderedValue::object([
        ("ok", OrderedValue::Bool(false)),
        ("error", OrderedValue::String(message.to_string())),
    ])
}

fn ok_value() -> OrderedValue {
    OrderedValue::object([("ok", OrderedValue::Bool(true))])
}

fn is_ok(value: &OrderedValue) -> bool {
    matches!(value.get("ok"), Some(OrderedValue::Bool(true)))
}

fn validate_outcome(outcome: &OrderedValue) -> Result<(), String> {
    let invalid = || "Invalid outcome envelope".to_string();
    let map = outcome.as_object().ok_or_else(invalid)?;
    if !map
        .get(&"battle".to_string())
        .and_then(OrderedValue::as_str)
        .is_some_and(|battle| !battle.is_empty())
    {
        return Err(invalid());
    }
    if !map
        .get(&"winner".to_string())
        .and_then(OrderedValue::as_i64)
        .is_some_and(|winner| (0..=1).contains(&winner))
    {
        return Err(invalid());
    }
    let participants = map
        .get(&"participants".to_string())
        .and_then(OrderedValue::as_object)
        .ok_or_else(invalid)?;
    for (id, row) in participants.iter() {
        if id.is_empty() {
            return Err(invalid());
        }
        let row = row.as_object().ok_or_else(invalid)?;
        if !matches!(
            row.get(&"life".to_string()),
            Some(OrderedValue::Int(life)) if *life >= 0
        ) {
            return Err(invalid());
        }
    }
    let xp = map
        .get(&"xp".to_string())
        .and_then(OrderedValue::as_object)
        .ok_or_else(invalid)?;
    let awards = xp
        .get(&"awards".to_string())
        .and_then(OrderedValue::as_object)
        .ok_or_else(invalid)?;
    for (id, award) in awards.iter() {
        if id.is_empty() {
            return Err(invalid());
        }
        let award = award.as_object().ok_or_else(invalid)?;
        if !matches!(
            award.get(&"xp".to_string()),
            Some(OrderedValue::Int(xp)) if *xp >= 0
        ) || !matches!(
            award.get(&"deferred".to_string()),
            Some(OrderedValue::Bool(_))
        ) {
            return Err(invalid());
        }
    }
    Ok(())
}

fn display_scalar(value: &OrderedValue) -> String {
    match value {
        OrderedValue::Null => "<null>".to_string(),
        OrderedValue::Bool(flag) => flag.to_string(),
        OrderedValue::Int(number) => number.to_string(),
        OrderedValue::Float(number) => number.to_string(),
        OrderedValue::String(text) => text.clone(),
        _ => String::new(),
    }
}

fn display_array(value: &OrderedValue) -> String {
    match value {
        OrderedValue::Array(items) => {
            let parts: Vec<String> = items.iter().map(display_scalar).collect();
            format!("[{}]", parts.join(", "))
        }
        other => display_scalar(other),
    }
}

fn threshold(unit: &OrderedValue) -> i64 {
    let level = unit
        .get("level")
        .and_then(OrderedValue::as_i64)
        .unwrap_or(0);
    let hero = unit
        .get("hero")
        .and_then(OrderedValue::as_bool)
        .unwrap_or(false);
    if hero {
        return hero_base_xp(level + 1);
    }
    let def = unit.get("def").and_then(OrderedValue::as_str).unwrap_or("");
    let exp_mod = unit
        .get("exp_mod")
        .and_then(OrderedValue::as_i64)
        .unwrap_or(0);
    if def.starts_with("nh-") {
        let n = level + 1;
        if n <= 20 {
            exp_mod * 5 * n * (n + 3) / 100
        } else {
            -1
        }
    } else {
        unit_genesis(exp_mod, level + 1)
    }
}

#[derive(Clone, Debug)]
pub struct Queue {
    rules: OrderedValue,
    identity: String,
    source: String,
    seed: i64,
    roster: OrderedMap<String, OrderedValue>,
    decisions: Registry,
    events: Vec<String>,
    turn: i64,
    defeated: bool,
    details: OrderedMap<String, OrderedValue>,
    battle: String,
}

impl Queue {
    pub fn new(
        rules: &OrderedValue,
        identity: &str,
        source: &str,
        seed: i64,
        party: &OrderedValue,
    ) -> Self {
        let policy = rules
            .get("resolution")
            .and_then(OrderedValue::as_str)
            .unwrap_or("enhanced");
        Self {
            rules: rules.clone(),
            identity: identity.to_string(),
            source: source.to_string(),
            seed,
            roster: party.as_object().cloned().unwrap_or_default(),
            decisions: Registry::new(identity, source, policy),
            events: Vec::new(),
            turn: 0,
            defeated: false,
            details: OrderedMap::new(),
            battle: String::new(),
        }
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

    pub fn seed(&self) -> i64 {
        self.seed
    }

    pub fn roster(&self) -> &OrderedMap<String, OrderedValue> {
        &self.roster
    }

    pub fn battle(&self) -> &str {
        &self.battle
    }

    pub fn decisions(&self) -> &Registry {
        &self.decisions
    }

    pub fn turn(&self) -> i64 {
        self.turn
    }

    pub fn events(&self) -> &[String] {
        &self.events
    }

    pub fn defeated(&self) -> bool {
        self.defeated
    }

    pub fn decisions_snapshot(&self) -> OrderedValue {
        self.decisions.snapshot()
    }

    pub fn snapshot(&self) -> OrderedValue {
        OrderedValue::object([
            ("roster", OrderedValue::Object(self.roster.clone())),
            (
                "events",
                OrderedValue::Array(
                    self.events
                        .iter()
                        .map(|event| OrderedValue::String(event.clone()))
                        .collect(),
                ),
            ),
            ("turn", OrderedValue::Int(self.turn)),
            ("defeated", OrderedValue::Bool(self.defeated)),
            ("battle", OrderedValue::String(self.battle.clone())),
            ("details", OrderedValue::Object(self.details.clone())),
            ("decisions", self.decisions.snapshot()),
        ])
    }

    pub fn pending(&self) -> OrderedValue {
        let rows = self.decisions.pending("", "");
        let mut result = Vec::new();
        if let Some(items) = rows.as_array() {
            for row in items {
                let mut copy = row.clone();
                if let Some(detail) = row
                    .get("id")
                    .and_then(OrderedValue::as_str)
                    .and_then(|id| self.details.get(&id.to_string()))
                    && let (Some(map), Some(detail_map)) =
                        (copy.as_object_mut(), detail.as_object())
                {
                    for (key, value) in detail_map.iter() {
                        map.insert(key.clone(), value.clone());
                    }
                }
                result.push(copy);
            }
        }
        OrderedValue::Array(result)
    }

    fn submit_row(
        &mut self,
        unit: &OrderedValue,
        kind: &str,
        message: String,
        offer: Option<&OrderedValue>,
        after: &str,
        provider: &dyn Sha256Provider,
    ) -> OrderedValue {
        let unit_id = unit.get("id").and_then(OrderedValue::as_str).unwrap_or("");
        let level = unit
            .get("level")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        let id = format!("{}/{}/{}/{}", self.battle, unit_id, kind, level + 1);
        let notification =
            offer.is_none_or(|value| value.as_object().is_none_or(|map| map.is_empty()));
        let choices = offer
            .and_then(|value| value.get("choices"))
            .cloned()
            .unwrap_or_else(|| OrderedValue::Array(Vec::new()));
        let labels = offer
            .and_then(|value| value.get("labels"))
            .cloned()
            .unwrap_or_else(|| OrderedValue::Object(OrderedMap::new()));
        let revision_text = format!("{}{}{}{}", self.source, self.identity, id, self.seed);
        let revision = match checked_sha256(provider, &revision_text) {
            Ok(revision) => revision,
            Err(error) => return fail(&error),
        };
        let dependencies = if after.is_empty() {
            OrderedValue::Array(Vec::new())
        } else {
            OrderedValue::Array(vec![OrderedValue::String(after.to_string())])
        };
        let row = OrderedValue::object([
            ("id", OrderedValue::String(id.clone())),
            ("owner", OrderedValue::String(OWNER.to_string())),
            ("battle", OrderedValue::String(self.battle.clone())),
            ("turn", OrderedValue::Int(self.turn)),
            ("entity", OrderedValue::String(unit_id.to_string())),
            ("kind", OrderedValue::String(kind.to_string())),
            ("notification", OrderedValue::Bool(notification)),
            ("revision", OrderedValue::String(revision)),
            ("dependencies", dependencies),
            ("deadline", OrderedValue::String("next_turn".to_string())),
            (
                "restrictions",
                OrderedValue::Array(vec![
                    OrderedValue::String("deploy".to_string()),
                    OrderedValue::String("transfer".to_string()),
                    OrderedValue::String("dismiss".to_string()),
                ]),
            ),
            ("choices", choices),
        ]);
        let detail = OrderedValue::object([
            ("message", OrderedValue::String(message)),
            ("labels", labels),
        ]);
        let submitted = self.decisions.submit(&OrderedValue::Array(vec![row]));
        if is_ok(&submitted) {
            self.details.insert(id, detail);
        }
        submitted
    }

    fn schedule(
        &mut self,
        unit: &mut OrderedValue,
        after: &str,
        provider: &dyn Sha256Provider,
    ) -> OrderedValue {
        loop {
            let life = unit.get("life").and_then(OrderedValue::as_i64).unwrap_or(0);
            if life <= 0 {
                break;
            }
            let cost = threshold(unit);
            let xp = unit.get("xp").and_then(OrderedValue::as_i64).unwrap_or(0);
            if cost < 0 || xp < cost {
                break;
            }
            let name = unit
                .get("name")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            let level = unit
                .get("level")
                .and_then(OrderedValue::as_i64)
                .unwrap_or(0);
            let title = format!("{name} • Level {}", level + 1);
            let unit_id = unit
                .get("id")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            let stream = queue_offer_seed(self.seed, &self.battle, &unit_id, level);
            let hero = unit
                .get("hero")
                .and_then(OrderedValue::as_bool)
                .unwrap_or(false);
            let offer = if hero {
                heroes::offer(unit, &self.rules, stream)
            } else {
                units::offer(unit, &self.rules, stream)
            };
            let unsupported: Vec<String> = offer
                .get("unsupported")
                .and_then(OrderedValue::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(OrderedValue::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            if !unsupported.is_empty() {
                self.events
                    .push(format!("{title} • unavailable: {}", unsupported.join("; ")));
            }
            let choices_empty = offer
                .get("choices")
                .and_then(OrderedValue::as_array)
                .is_none_or(|items| items.is_empty());
            if !choices_empty {
                return self.submit_row(
                    unit,
                    if hero { "hero" } else { "unit" },
                    title,
                    Some(&offer),
                    after,
                    provider,
                );
            }
            let exhaustion = self
                .rules
                .get("exhaustion")
                .and_then(OrderedValue::as_str)
                .unwrap_or("");
            if hero || !unsupported.is_empty() || exhaustion == "defer" {
                self.events.push(format!("{title} deferred; XP retained"));
                break;
            }
            if let Some(map) = unit.as_object_mut() {
                map.insert("level".to_string(), OrderedValue::Int(level + 1));
                if let Some(OrderedValue::Array(upgrades)) = map.get_mut(&"upgrades".to_string()) {
                    upgrades.push(OrderedValue::String(String::new()));
                }
            }
            self.events.push(format!("{title} • exhausted, no upgrade"));
        }
        ok_value()
    }

    fn apply_row(
        &mut self,
        row: &OrderedValue,
        choice: &str,
        provider: &dyn Sha256Provider,
    ) -> OrderedValue {
        let entity = row
            .get("entity")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let Some(unit) = self.roster.get(&entity).cloned() else {
            return fail("Invalid level or unsupported effect");
        };
        let level = unit
            .get("level")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        let hero = unit
            .get("hero")
            .and_then(OrderedValue::as_bool)
            .unwrap_or(false);
        let applied = if hero {
            heroes::apply(&unit, choice)
        } else {
            units::apply(&unit, choice)
        };
        let Some(mut updated) = applied else {
            return fail("Invalid level or unsupported effect");
        };
        if updated
            .get("level")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(-1)
            != level + 1
        {
            return fail("Invalid level or unsupported effect");
        }
        self.roster.insert(entity.clone(), updated.clone());
        let row_id = row
            .get("id")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let (message, label) = self
            .details
            .get(&row_id)
            .and_then(OrderedValue::as_object)
            .map(|detail| {
                (
                    detail
                        .get(&"message".to_string())
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("")
                        .to_string(),
                    detail
                        .get(&"labels".to_string())
                        .and_then(OrderedValue::as_object)
                        .and_then(|labels| labels.get(&choice.to_string()))
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("")
                        .to_string(),
                )
            })
            .unwrap_or_default();
        self.events.push(format!("{message}: {label}"));
        let result = self.schedule(&mut updated, &row_id, provider);
        self.roster.insert(entity, updated);
        result
    }

    fn automatic(&mut self, provider: &dyn Sha256Provider) -> OrderedValue {
        let unit_choice = self
            .rules
            .get("unit_choice")
            .and_then(OrderedValue::as_str)
            .unwrap_or("");
        if unit_choice == "auto" {
            let limit = 31 * self.roster.len() as i64;
            for _ in 0..limit {
                let pending = self.decisions.pending(OWNER, "unit");
                let rows = pending
                    .as_array()
                    .map(|items| items.to_vec())
                    .unwrap_or_default();
                let mut ready = false;
                for row in rows {
                    let blocked = row
                        .get("blocked")
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("");
                    if !blocked.is_empty() {
                        continue;
                    }
                    let row_id = row
                        .get("id")
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("")
                        .to_string();
                    let choice = units::auto_pick(
                        row.get("choices").unwrap_or(&OrderedValue::Null),
                        queue_auto_seed(self.seed, &row_id),
                    );
                    let revision = row
                        .get("revision")
                        .and_then(OrderedValue::as_str)
                        .unwrap_or("")
                        .to_string();
                    let result = self.decisions.resolve(&row_id, OWNER, &revision, &choice);
                    if !is_ok(&result) {
                        return result;
                    }
                    let result = self.apply_row(&row, &choice, provider);
                    if !is_ok(&result) {
                        return result;
                    }
                    ready = true;
                    break;
                }
                if !ready {
                    break;
                }
            }
        }
        ok_value()
    }

    pub fn choose(
        &mut self,
        id: &str,
        owner: &str,
        revision: &str,
        choice: &str,
        provider: &dyn Sha256Provider,
    ) -> OrderedValue {
        let mut trial = self.clone();
        let result = trial.choose_inner(id, owner, revision, choice, provider);
        if is_ok(&result) {
            *self = trial;
        }
        result
    }

    fn choose_inner(
        &mut self,
        id: &str,
        owner: &str,
        revision: &str,
        choice: &str,
        provider: &dyn Sha256Provider,
    ) -> OrderedValue {
        let result = self.decisions.resolve(id, owner, revision, choice);
        let ok = is_ok(&result);
        let notification = result
            .get("notification")
            .and_then(OrderedValue::as_bool)
            .unwrap_or(false);
        if ok && !notification {
            let row = self.decisions.detail(id);
            let applied = self.apply_row(&row, choice, provider);
            if !is_ok(&applied) {
                return applied;
            }
        }
        if ok {
            return self.automatic(provider);
        }
        result
    }

    fn medals(
        &mut self,
        unit: &mut OrderedValue,
        row: &mut OrderedValue,
        provider: &dyn Sha256Provider,
    ) -> OrderedValue {
        if row.as_object().is_none() {
            return fail("expected ordinary surviving participant");
        }
        let roster_size = self.roster.len() as i64;
        let damage_received = row
            .get("damage_received")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        if let Some(map) = row.as_object_mut() {
            map.insert(
                "received_melee".to_string(),
                OrderedValue::Int(damage_received),
            );
            map.insert("received_ranged".to_string(), OrderedValue::Int(0));
            map.insert("army_start".to_string(), OrderedValue::Int(roster_size));
            map.insert("army_survivors".to_string(), OrderedValue::Int(1));
        }
        let battle = self.battle.clone();
        let unit_id = unit
            .get("id")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let seed = queue_medal_seed(self.seed, &battle, &unit_id);
        let outcome = medals::battle_awards(&self.rules, &battle, row, unit, seed);
        if !is_ok(&outcome.result) {
            return outcome.result;
        }
        if let Some(updated) = outcome.unit {
            *unit = updated;
        }
        let awards = outcome
            .result
            .get("awards")
            .cloned()
            .unwrap_or_else(|| OrderedValue::Array(Vec::new()));
        let nonempty = awards.as_array().is_some_and(|items| !items.is_empty());
        if !nonempty {
            return ok_value();
        }
        let name = unit
            .get("name")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        let text = format!("{name} • Medals awarded: {}", display_array(&awards));
        self.events.push(text.clone());
        self.submit_row(unit, "medal", text, None, "", provider)
    }

    pub fn finalize(
        &mut self,
        outcome: &OrderedValue,
        provider: &dyn Sha256Provider,
    ) -> OrderedValue {
        let mut trial = self.clone();
        let result = trial.finalize_inner(outcome, provider);
        if is_ok(&result) {
            *self = trial;
        }
        result
    }

    fn finalize_inner(
        &mut self,
        outcome: &OrderedValue,
        provider: &dyn Sha256Provider,
    ) -> OrderedValue {
        if let Err(error) = validate_outcome(outcome) {
            return fail(&error);
        }
        let battle = outcome
            .get("battle")
            .and_then(OrderedValue::as_str)
            .unwrap_or("")
            .to_string();
        if self.battle == battle {
            return fail("Already collected or awaiting decisions");
        }
        let blockers = self.decisions.blockers("next_turn", "", false);
        if !blockers.as_array().is_some_and(|items| items.is_empty()) {
            return fail("Already collected or awaiting decisions");
        }
        let winner = outcome
            .get("winner")
            .and_then(OrderedValue::as_i64)
            .unwrap_or(0);
        self.turn += 1;
        self.battle = battle;
        self.defeated = winner != 0;
        self.events.push(format!(
            "{}{}",
            self.battle,
            if self.defeated {
                " • Defeat"
            } else {
                " • Victory"
            }
        ));
        let mut participants = outcome
            .get("participants")
            .and_then(OrderedValue::as_object)
            .cloned()
            .unwrap_or_default();
        let awards = outcome
            .get("xp")
            .and_then(|xp| xp.get("awards"))
            .and_then(OrderedValue::as_object)
            .cloned()
            .unwrap_or_default();
        let keys: Vec<String> = self.roster.keys().cloned().collect();
        for key in keys {
            let Some(mut unit) = self.roster.get(&key).cloned() else {
                continue;
            };
            let unit_id = unit
                .get("id")
                .and_then(OrderedValue::as_str)
                .unwrap_or("")
                .to_string();
            if !participants.contains_key(&unit_id) {
                continue;
            }
            let Some(row) = participants.get(&unit_id).cloned() else {
                continue;
            };
            if let Some(life) = row.get("life").and_then(OrderedValue::as_i64)
                && let Some(map) = unit.as_object_mut()
            {
                map.insert("life".to_string(), OrderedValue::Int(life));
            }
            if let Some(award) = awards.get(&unit_id).cloned() {
                let gained = award.get("xp").and_then(OrderedValue::as_i64).unwrap_or(0);
                let current_xp = unit.get("xp").and_then(OrderedValue::as_i64).unwrap_or(0);
                if let Some(map) = unit.as_object_mut() {
                    map.insert("xp".to_string(), OrderedValue::Int(current_xp + gained));
                }
                let name = unit
                    .get("name")
                    .and_then(OrderedValue::as_str)
                    .unwrap_or("")
                    .to_string();
                self.events.push(format!("{name} +{gained} XP"));
                let hero = unit
                    .get("hero")
                    .and_then(OrderedValue::as_bool)
                    .unwrap_or(false);
                let ordinary = unit
                    .get("ordinary")
                    .and_then(OrderedValue::as_bool)
                    .unwrap_or(false);
                let def = unit.get("def").and_then(OrderedValue::as_str).unwrap_or("");
                if !hero && ordinary && def.starts_with("genesis:") {
                    let mut row_mut = row.clone();
                    let result = self.medals(&mut unit, &mut row_mut, provider);
                    participants.insert(unit_id.clone(), row_mut);
                    if !is_ok(&result) {
                        self.roster.insert(key, unit);
                        return result;
                    }
                }
                let deferred = award
                    .get("deferred")
                    .and_then(OrderedValue::as_bool)
                    .unwrap_or(false);
                if !deferred {
                    let result = self.schedule(&mut unit, "", provider);
                    self.roster.insert(key, unit);
                    if !is_ok(&result) {
                        return result;
                    }
                    continue;
                }
            }
            self.roster.insert(key, unit);
        }
        self.automatic(provider)
    }
}
