//! GDExtension adapters for progression authority (CX-043 P1/P2).
//!
//! All rules, registry, queue, encounter outcome and expedition state live in
//! `ego_core::progression`. These classes only convert ordered values and
//! forward the adapter-injected Godot SHA-256 callable.

use ego_core::ordered::{OrderedMap, OrderedValue};
use ego_core::progression::decisions::Registry;
use ego_core::progression::encounter::DocumentedEncounter;
use ego_core::progression::expedition::{
    Expedition, ReplayEvent, classify_event, validate_restore_envelope,
};
use ego_core::progression::experience;
use ego_core::progression::heroes;
use ego_core::progression::medals;
use ego_core::progression::profile;
use ego_core::progression::queue::Queue;
use ego_core::progression::thresholds;
use ego_core::progression::units;
use godot::prelude::*;

use crate::ordered::{from_variant, to_variant};

use crate::digest::GodotSha256;

fn empty_object() -> OrderedValue {
    OrderedValue::Object(OrderedMap::new())
}

fn empty_array() -> OrderedValue {
    OrderedValue::Array(Vec::new())
}

fn fail_object(message: &str) -> OrderedValue {
    OrderedValue::object([
        ("ok", OrderedValue::Bool(false)),
        ("error", OrderedValue::String(message.to_string())),
    ])
}

fn convert(value: &Variant, fallback: OrderedValue) -> OrderedValue {
    from_variant(value).unwrap_or(fallback)
}

fn ordered_object(entries: Vec<(String, OrderedValue)>) -> OrderedValue {
    OrderedValue::Object(entries.into_iter().collect())
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct EgoProfile {
    #[init(val = None)]
    rules: Option<OrderedValue>,
}

#[godot_api]
impl EgoProfile {
    #[func]
    fn defaults(&self, policy: GString) -> Variant {
        to_variant(&profile::defaults(&policy.to_string()))
    }

    #[func]
    fn valid(&self, config: Variant) -> bool {
        match from_variant(&config) {
            Ok(config) => profile::valid(&config),
            Err(_) => false,
        }
    }

    #[func]
    fn configure(&mut self, config: Variant) -> bool {
        if self.rules.is_some() {
            return false;
        }
        let Ok(config) = from_variant(&config) else {
            return false;
        };
        if !profile::valid(&config) {
            return false;
        }
        self.rules = Some(config);
        true
    }

    #[func]
    fn rules(&self) -> Variant {
        to_variant(self.rules.as_ref().unwrap_or(&empty_object()))
    }

    #[func]
    fn identity(&self, hasher: Callable) -> GString {
        let provider = GodotSha256 { callable: &hasher };
        match profile::identity(self.rules.as_ref(), &provider) {
            Ok(identity) => GString::from(identity.as_str()),
            Err(_) => GString::from(""),
        }
    }
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct EgoProgressionRules {}

#[godot_api]
impl EgoProgressionRules {
    #[func]
    fn unit_genesis(&self, exp_mod: i64, level: i64) -> i64 {
        thresholds::unit_genesis(exp_mod, level)
    }

    #[func]
    fn unit_genesis_level(&self, exp_mod: i64, xp: i64) -> i64 {
        thresholds::unit_genesis_level(exp_mod, xp)
    }

    #[func]
    fn unit_nh(&self, exp_mod: i64, level: i64) -> i64 {
        thresholds::unit_nh_260620_f01(exp_mod, level)
    }

    #[func]
    fn hero_base_xp(&self, level: i64) -> i64 {
        thresholds::hero_base_xp(level)
    }

    #[func]
    fn experience_distribute(
        &self,
        rules: Variant,
        identity: GString,
        victory: bool,
        enemies: Variant,
        army: Variant,
    ) -> Variant {
        let rules = convert(&rules, empty_object());
        let enemies = convert(&enemies, OrderedValue::Null);
        let army = convert(&army, OrderedValue::Null);
        to_variant(&experience::distribute(
            &rules,
            &identity.to_string(),
            victory,
            &enemies,
            &army,
        ))
    }

    #[func]
    fn experience_nh_ordinary(
        &self,
        rules: Variant,
        identity: GString,
        outcome: Variant,
    ) -> Variant {
        let rules = convert(&rules, empty_object());
        let outcome = convert(&outcome, OrderedValue::Null);
        to_variant(&experience::nh_ordinary(
            &rules,
            &identity.to_string(),
            &outcome,
        ))
    }

    #[func]
    fn units_weights(&self, unit: Variant, policy: GString) -> Variant {
        let unit = convert(&unit, empty_object());
        match units::weights(&unit, &policy.to_string()) {
            Ok((pool, unsupported)) => {
                let weights = OrderedValue::Object(
                    pool.into_entries()
                        .into_iter()
                        .map(|(key, value)| (key, OrderedValue::Int(value)))
                        .collect(),
                );
                to_variant(&OrderedValue::object([
                    ("ok", OrderedValue::Bool(true)),
                    ("weights", weights),
                    (
                        "unsupported",
                        OrderedValue::Array(
                            unsupported.into_iter().map(OrderedValue::String).collect(),
                        ),
                    ),
                ]))
            }
            Err(_) => to_variant(&OrderedValue::object([
                ("ok", OrderedValue::Bool(false)),
                ("weights", empty_object()),
                ("unsupported", empty_array()),
            ])),
        }
    }

    #[func]
    fn units_offer(&self, unit: Variant, rules: Variant, seed_value: i64) -> Variant {
        let unit = convert(&unit, empty_object());
        let rules = convert(&rules, empty_object());
        to_variant(&units::offer(&unit, &rules, seed_value))
    }

    #[func]
    fn units_auto_pick(&self, choices: Variant, seed_value: i64) -> GString {
        let choices = convert(&choices, OrderedValue::Null);
        GString::from(units::auto_pick(&choices, seed_value).as_str())
    }

    #[func]
    fn units_apply(&self, unit: Variant, choice: GString) -> Variant {
        let unit = convert(&unit, empty_object());
        match units::apply(&unit, &choice.to_string()) {
            Some(updated) => to_variant(&OrderedValue::object([
                ("ok", OrderedValue::Bool(true)),
                ("unit", updated),
            ])),
            None => to_variant(&OrderedValue::object([
                ("ok", OrderedValue::Bool(false)),
                ("unit", unit),
            ])),
        }
    }

    #[func]
    fn heroes_create(&self, level: i64) -> Variant {
        to_variant(&heroes::create(level))
    }

    #[func]
    fn heroes_offer(&self, unit: Variant, rules: Variant, seed_value: i64) -> Variant {
        let unit = convert(&unit, empty_object());
        let rules = convert(&rules, empty_object());
        to_variant(&heroes::offer(&unit, &rules, seed_value))
    }

    #[func]
    fn heroes_apply(&self, unit: Variant, choice: GString) -> Variant {
        let unit = convert(&unit, empty_object());
        match heroes::apply(&unit, &choice.to_string()) {
            Some(updated) => to_variant(&OrderedValue::object([
                ("ok", OrderedValue::Bool(true)),
                ("unit", updated),
            ])),
            None => to_variant(&OrderedValue::object([
                ("ok", OrderedValue::Bool(false)),
                ("unit", unit),
            ])),
        }
    }

    #[func]
    fn medals_apply(
        &self,
        rules: Variant,
        victory: bool,
        battle: GString,
        row: Variant,
        unit: Variant,
        seed_value: i64,
    ) -> Variant {
        let rules = convert(&rules, empty_object());
        let row = convert(&row, empty_object());
        let unit = convert(&unit, empty_object());
        let outcome = medals::apply(
            &rules,
            victory,
            &battle.to_string(),
            &row,
            &unit,
            seed_value,
        );
        let updated = outcome.unit.unwrap_or(unit);
        to_variant(&OrderedValue::object([
            ("result", outcome.result),
            ("unit", updated),
        ]))
    }

    #[func]
    fn medals_battle_awards(
        &self,
        rules: Variant,
        battle: GString,
        row: Variant,
        unit: Variant,
        seed_value: i64,
    ) -> Variant {
        let rules = convert(&rules, empty_object());
        let row = convert(&row, empty_object());
        let unit = convert(&unit, empty_object());
        let outcome = medals::battle_awards(&rules, &battle.to_string(), &row, &unit, seed_value);
        let updated = outcome.unit.unwrap_or(unit);
        to_variant(&OrderedValue::object([
            ("result", outcome.result),
            ("unit", updated),
        ]))
    }
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct EgoProgressionEncounter {
    #[init(val = DocumentedEncounter::default())]
    inner: DocumentedEncounter,
}

#[godot_api]
impl EgoProgressionEncounter {
    #[func]
    fn configure(
        &mut self,
        definitions: Variant,
        rules: Variant,
        battle: GString,
        profile_mode: GString,
        content: Variant,
    ) -> bool {
        let (Ok(definitions), Ok(rules), Ok(content)) = (
            from_variant(&definitions),
            from_variant(&rules),
            from_variant(&content),
        ) else {
            return false;
        };
        self.inner.configure(
            &definitions,
            &rules,
            &battle.to_string(),
            &profile_mode.to_string(),
            &content,
        )
    }

    #[func]
    fn preview(&self, observation: Variant, winner: i64, hasher: Callable) -> Variant {
        let Ok(observation) = from_variant(&observation) else {
            return to_variant(&fail_object("changed participant"));
        };
        let provider = GodotSha256 { callable: &hasher };
        to_variant(&self.inner.preview(&observation, winner, &provider))
    }

    #[func]
    fn collect(&mut self, observation: Variant, winner: i64, hasher: Callable) -> Variant {
        let Ok(observation) = from_variant(&observation) else {
            return to_variant(&fail_object("changed participant"));
        };
        let provider = GodotSha256 { callable: &hasher };
        to_variant(&self.inner.collect(&observation, winner, &provider))
    }

    #[func]
    fn is_closed(&self) -> bool {
        self.inner.is_closed()
    }
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct EgoDecisionRegistry {
    #[init(val = Registry::new("", "", "enhanced"))]
    inner: Registry,
}

#[godot_api]
impl EgoDecisionRegistry {
    #[func]
    fn set_header(&mut self, config: GString, source: GString, policy: GString) {
        self.inner = Registry::new(
            &config.to_string(),
            &source.to_string(),
            &policy.to_string(),
        );
    }

    #[func]
    fn submit(&mut self, batch: Variant) -> Variant {
        let batch = convert(&batch, OrderedValue::Null);
        to_variant(&self.inner.submit(&batch))
    }

    #[func]
    fn detail(&self, id: GString) -> Variant {
        to_variant(&self.inner.detail(&id.to_string()))
    }

    #[func]
    fn pending(&self, owner: GString, kind: GString) -> Variant {
        to_variant(&self.inner.pending(&owner.to_string(), &kind.to_string()))
    }

    #[func]
    fn blockers(&self, command: GString, entity: GString, invalidates: bool) -> Variant {
        to_variant(
            &self
                .inner
                .blockers(&command.to_string(), &entity.to_string(), invalidates),
        )
    }

    #[func]
    fn offer(
        &mut self,
        id: GString,
        owner: GString,
        revision: GString,
        choices: Variant,
        live: Variant,
    ) -> Variant {
        let choices = convert(&choices, OrderedValue::Null);
        let live = convert(&live, OrderedValue::Null);
        to_variant(&self.inner.offer(
            &id.to_string(),
            &owner.to_string(),
            &revision.to_string(),
            &choices,
            &live,
        ))
    }

    #[func]
    fn resolve(
        &mut self,
        id: GString,
        owner: GString,
        revision: GString,
        choice: GString,
    ) -> Variant {
        to_variant(&self.inner.resolve(
            &id.to_string(),
            &owner.to_string(),
            &revision.to_string(),
            &choice.to_string(),
        ))
    }

    #[func]
    fn snapshot(&self) -> Variant {
        to_variant(&self.inner.snapshot())
    }

    #[func]
    fn restore(&mut self, data: Variant) -> Variant {
        let data = convert(&data, OrderedValue::Null);
        to_variant(&self.inner.restore(&data))
    }
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct EgoAdvancementQueue {
    #[init(val = None)]
    inner: Option<Queue>,
}

#[godot_api]
impl EgoAdvancementQueue {
    #[func]
    fn build(
        &mut self,
        rules: Variant,
        identity: GString,
        source: GString,
        seed: i64,
        party: Variant,
    ) -> Variant {
        let Ok(rules_value) = from_variant(&rules) else {
            return to_variant(&fail_object("invalid progression values"));
        };
        let Ok(party_value) = from_variant(&party) else {
            return to_variant(&fail_object("invalid party values"));
        };
        let identity_text = identity.to_string();
        let source_text = source.to_string();
        if identity_text.trim().is_empty() || source_text.trim().is_empty() {
            return to_variant(&fail_object("Invalid progression identity."));
        }
        self.inner = Some(Queue::new(
            &rules_value,
            &identity_text,
            &source_text,
            seed,
            &party_value,
        ));
        to_variant(&OrderedValue::object([("ok", OrderedValue::Bool(true))]))
    }

    #[func]
    fn snapshot(&self) -> Variant {
        match &self.inner {
            Some(queue) => to_variant(&queue.snapshot()),
            None => to_variant(&empty_object()),
        }
    }

    #[func]
    fn pending(&self) -> Variant {
        match &self.inner {
            Some(queue) => to_variant(&queue.pending()),
            None => to_variant(&empty_array()),
        }
    }

    #[func]
    fn finalize(&mut self, outcome: Variant, hasher: Callable) -> Variant {
        let Some(queue) = self.inner.as_mut() else {
            return to_variant(&fail_object("Already collected or awaiting decisions"));
        };
        let Ok(outcome_value) = from_variant(&outcome) else {
            return to_variant(&fail_object("Invalid outcome envelope"));
        };
        let provider = GodotSha256 { callable: &hasher };
        to_variant(&queue.finalize(&outcome_value, &provider))
    }

    #[func]
    fn choose(
        &mut self,
        id: GString,
        owner: GString,
        revision: GString,
        choice: GString,
        hasher: Callable,
    ) -> Variant {
        let Some(queue) = self.inner.as_mut() else {
            return to_variant(&fail_object("Unknown decision"));
        };
        let provider = GodotSha256 { callable: &hasher };
        to_variant(&queue.choose(
            &id.to_string(),
            &owner.to_string(),
            &revision.to_string(),
            &choice.to_string(),
            &provider,
        ))
    }

    #[func]
    fn fork(&self) -> Gd<EgoAdvancementQueue> {
        let mut copy = EgoAdvancementQueue::new_gd();
        copy.bind_mut().inner = self.inner.clone();
        copy
    }
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct EgoExpedition {
    #[init(val = None)]
    inner: Option<Expedition>,
}

#[godot_api]
impl EgoExpedition {
    #[func]
    fn prepare(&self, route: GString, rules: Variant) -> Variant {
        if self.inner.is_some() {
            return to_variant(&fail_object(
                "Invalid expedition settings or already started",
            ));
        }
        let Ok(rules_value) = from_variant(&rules) else {
            return to_variant(&fail_object(
                "Invalid expedition settings or already started",
            ));
        };
        match ego_core::progression::expedition::validate_start(&route.to_string(), &rules_value) {
            Ok(snapshot) => to_variant(&OrderedValue::object([
                ("ok", OrderedValue::Bool(true)),
                ("snapshot", OrderedValue::String(snapshot.to_string())),
            ])),
            Err(error) => to_variant(&fail_object(&error)),
        }
    }

    #[func]
    fn start(
        &mut self,
        route: GString,
        rules: Variant,
        seed: i64,
        vanguard: Variant,
        hasher: Callable,
    ) -> Variant {
        if self.inner.is_some() {
            return to_variant(&fail_object(
                "Invalid expedition settings or already started",
            ));
        }
        let Ok(rules_value) = from_variant(&rules) else {
            return to_variant(&fail_object(
                "Invalid expedition settings or already started",
            ));
        };
        let Ok(vanguard_value) = from_variant(&vanguard) else {
            return to_variant(&fail_object("Invalid progression values."));
        };
        let provider = GodotSha256 { callable: &hasher };
        match Expedition::start(
            &route.to_string(),
            &rules_value,
            seed,
            &vanguard_value,
            &provider,
        ) {
            Ok(expedition) => {
                self.inner = Some(expedition);
                to_variant(&OrderedValue::object([("ok", OrderedValue::Bool(true))]))
            }
            Err(error) => to_variant(&fail_object(&error)),
        }
    }

    #[func]
    fn has_state(&self) -> bool {
        self.inner.is_some()
    }

    #[func]
    fn prepare_fight(&self) -> Variant {
        let Some(expedition) = self.inner.as_ref() else {
            return to_variant(&fail_object(
                "Resolve mandatory notices before deploying, or start a new expedition",
            ));
        };
        match expedition.prepare_fight() {
            Ok(plan) => to_variant(&OrderedValue::object([
                ("ok", OrderedValue::Bool(true)),
                ("battle_id", OrderedValue::String(plan.battle_id)),
                ("seed", OrderedValue::Int(plan.seed)),
                ("deployed", OrderedValue::Array(plan.deployed)),
                ("opponent", plan.opponent),
                ("snapshot", OrderedValue::String(plan.snapshot)),
            ])),
            Err(error) => to_variant(&fail_object(&error)),
        }
    }

    #[func]
    fn record_fight(&mut self) -> bool {
        self.inner.as_mut().is_some_and(Expedition::record_fight)
    }

    #[func]
    fn validate_issue(&self, command: Variant) -> bool {
        let Ok(command) = from_variant(&command) else {
            return false;
        };
        self.inner
            .as_ref()
            .is_some_and(|expedition| expedition.validate_issue(&command))
    }

    #[func]
    fn record_issue(&mut self, command: Variant) -> bool {
        let Ok(command) = from_variant(&command) else {
            return false;
        };
        self.inner
            .as_mut()
            .is_some_and(|expedition| expedition.record_issue(&command))
    }

    #[func]
    fn pending(&self) -> Variant {
        match &self.inner {
            Some(expedition) => to_variant(&expedition.pending()),
            None => to_variant(&empty_array()),
        }
    }

    #[func]
    fn stage_finalize(&mut self, outcome: Variant, hasher: Callable) -> Variant {
        let Some(expedition) = self.inner.as_mut() else {
            return to_variant(&fail_object("Cannot stage progression state"));
        };
        let Ok(outcome_value) = from_variant(&outcome) else {
            return to_variant(&fail_object("Invalid outcome envelope"));
        };
        let provider = GodotSha256 { callable: &hasher };
        to_variant(&expedition.stage_finalize(&outcome_value, &provider))
    }

    #[func]
    fn commit_staged(&mut self) -> bool {
        self.inner.as_mut().is_some_and(Expedition::commit_staged)
    }

    #[func]
    fn discard_staged(&mut self) {
        if let Some(expedition) = self.inner.as_mut() {
            expedition.discard_staged();
        }
    }

    #[func]
    fn resolve(
        &mut self,
        id: GString,
        owner: GString,
        revision: GString,
        choice: GString,
        hasher: Callable,
    ) -> Variant {
        let Some(expedition) = self.inner.as_mut() else {
            return to_variant(&fail_object("No pending decisions"));
        };
        let provider = GodotSha256 { callable: &hasher };
        to_variant(&expedition.resolve(
            &id.to_string(),
            &owner.to_string(),
            &revision.to_string(),
            &choice.to_string(),
            &provider,
        ))
    }

    #[func]
    fn view_snapshot(&self) -> Variant {
        match &self.inner {
            Some(expedition) => to_variant(&expedition.view_snapshot()),
            None => to_variant(&empty_object()),
        }
    }

    #[func]
    fn queue_state(&self) -> Variant {
        match &self.inner {
            Some(expedition) => to_variant(&expedition.queue().snapshot()),
            None => to_variant(&empty_object()),
        }
    }

    #[func]
    fn journal(&self) -> Variant {
        match &self.inner {
            Some(expedition) => to_variant(&expedition.journal()),
            None => to_variant(&empty_array()),
        }
    }

    #[func]
    fn metadata(&self) -> Variant {
        let Some(expedition) = self.inner.as_ref() else {
            return to_variant(&empty_object());
        };
        to_variant(&ordered_object(vec![
            (
                "route".to_string(),
                OrderedValue::String(expedition.route().to_string()),
            ),
            (
                "snapshot".to_string(),
                OrderedValue::String(expedition.snapshot_slug().to_string()),
            ),
            ("seed".to_string(), OrderedValue::Int(expedition.seed())),
            (
                "source".to_string(),
                OrderedValue::String(expedition.source().to_string()),
            ),
            (
                "config".to_string(),
                OrderedValue::String(expedition.identity().to_string()),
            ),
            ("rules".to_string(), expedition.rules().clone()),
            ("enemy".to_string(), expedition.enemy().clone()),
        ]))
    }

    #[func]
    fn checkpoint(&self, hasher: Callable) -> Variant {
        let Some(expedition) = self.inner.as_ref() else {
            return to_variant(&empty_object());
        };
        let provider = GodotSha256 { callable: &hasher };
        to_variant(&expedition.checkpoint(&provider))
    }

    #[func]
    fn restore_validate(&self, data: Variant) -> Variant {
        if self.inner.is_some() {
            return to_variant(&OrderedValue::object([("ok", OrderedValue::Bool(false))]));
        }
        let Ok(data_value) = from_variant(&data) else {
            return to_variant(&OrderedValue::object([("ok", OrderedValue::Bool(false))]));
        };
        match validate_restore_envelope(&data_value) {
            Ok(envelope) => to_variant(&OrderedValue::object([
                ("ok", OrderedValue::Bool(true)),
                ("route", OrderedValue::String(envelope.route)),
                ("rules", envelope.rules),
                ("seed", OrderedValue::Int(envelope.seed)),
                ("commands", OrderedValue::Array(envelope.commands)),
            ])),
            Err(_) => to_variant(&OrderedValue::object([("ok", OrderedValue::Bool(false))])),
        }
    }

    #[func]
    fn provenance_matches(&self, config: Variant, source: Variant) -> bool {
        let Some(expedition) = self.inner.as_ref() else {
            return false;
        };
        let Ok(config_value) = from_variant(&config) else {
            return false;
        };
        let Ok(source_value) = from_variant(&source) else {
            return false;
        };
        expedition.provenance_matches(Some(&config_value), Some(&source_value))
    }

    #[func]
    fn classify_event(&self, event: Variant) -> Variant {
        let Ok(event_value) = from_variant(&event) else {
            return to_variant(&OrderedValue::object([(
                "kind",
                OrderedValue::String(String::new()),
            )]));
        };
        match classify_event(&event_value) {
            ReplayEvent::Fight => to_variant(&OrderedValue::object([(
                "kind",
                OrderedValue::String("fight".to_string()),
            )])),
            ReplayEvent::Issue(command) => to_variant(&OrderedValue::object([
                ("kind", OrderedValue::String("issue".to_string())),
                ("command", command),
            ])),
            ReplayEvent::Resolve {
                id,
                owner,
                revision,
                choice,
            } => to_variant(&OrderedValue::object([
                ("kind", OrderedValue::String("resolve".to_string())),
                ("id", OrderedValue::String(id)),
                ("owner", OrderedValue::String(owner)),
                ("revision", OrderedValue::String(revision)),
                ("choice", OrderedValue::String(choice)),
            ])),
            ReplayEvent::Invalid => to_variant(&OrderedValue::object([(
                "kind",
                OrderedValue::String(String::new()),
            )])),
        }
    }
}
