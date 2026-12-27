//! GDExtension adapters for campaign and encounter authority (CX-043).
//!
//! All policy, validation and state mutation lives in `ego_core::campaign`.
//! These classes only convert ordered values, expose thin handles and invoke
//! the adapter-injected Godot SHA-256 callable for identity digests.

use ego_core::campaign::checkpoint::replay_bounds_error;
use ego_core::campaign::design::{
    contested_definition_error, contested_state_error, opening_contested_state,
    province_definition_error, strategic_definition_error,
};
use ego_core::campaign::encounter::{
    EncounterBinding, collect, collect_contest, prepare_contest, prepare_open, prepared_from_value,
    provider_provenance,
};
use ego_core::campaign::roster::{Roster, values_only};
use ego_core::campaign::strategic::StrategicModel;
use ego_core::canonical::{canonical_json, checked_sha256};
use ego_core::ordered::{OrderedMap, OrderedValue};
use godot::prelude::*;

use crate::ordered;

use crate::digest::GodotSha256;

fn refuse(reason: &str) -> Variant {
    ordered::to_variant(&OrderedValue::object([
        ("ok", OrderedValue::Bool(false)),
        ("reason", OrderedValue::String(reason.to_string())),
    ]))
}

fn ok_value() -> Variant {
    ordered::to_variant(&OrderedValue::object([("ok", OrderedValue::Bool(true))]))
}

fn value_ok(value: &OrderedValue) -> bool {
    matches!(value.get("ok"), Some(OrderedValue::Bool(true)))
}

fn empty_object() -> OrderedValue {
    OrderedValue::Object(OrderedMap::new())
}

fn definitions_from_entries(entries: &OrderedValue) -> OrderedMap<String, OrderedValue> {
    let mut definitions = OrderedMap::new();
    if let Some(items) = entries.as_array() {
        for entry in items {
            let Some(def) = entry.get("def").and_then(OrderedValue::as_str) else {
                continue;
            };
            let Some(definition) = entry.get("definition") else {
                continue;
            };
            definitions.insert(def.to_string(), definition.clone());
        }
    }
    definitions
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct EgoCampaignRules {}

#[godot_api]
impl EgoCampaignRules {
    #[func]
    fn roster_values_only(&self, value: Variant) -> bool {
        ordered::from_variant(&value).is_ok_and(|value| values_only(&value))
    }

    #[func]
    fn strategic_definition_error(&self, content: Variant) -> GString {
        match ordered::from_variant(&content) {
            Ok(content) => GString::from(strategic_definition_error(&content).unwrap_or("")),
            Err(_) => GString::from("Content must contain detached values."),
        }
    }

    #[func]
    fn contested_definition_error(&self, content: Variant) -> GString {
        match ordered::from_variant(&content) {
            Ok(content) => GString::from(contested_definition_error(&content).unwrap_or("")),
            Err(_) => GString::from("Content must contain detached values."),
        }
    }

    #[func]
    fn contested_state_error(&self, content: Variant, state: Variant) -> GString {
        let Ok(content) = ordered::from_variant(&content) else {
            return GString::from("Malformed strategic state.");
        };
        let Ok(state) = ordered::from_variant(&state) else {
            return GString::from("Malformed strategic state.");
        };
        GString::from(contested_state_error(&content, &state).unwrap_or(""))
    }

    #[func]
    fn province_definition_error(&self, content: Variant) -> GString {
        match ordered::from_variant(&content) {
            Ok(content) => GString::from(province_definition_error(&content).unwrap_or("")),
            Err(_) => GString::from("Content must contain detached values."),
        }
    }

    #[func]
    fn normalize(&self, value: Variant) -> Variant {
        match ordered::from_variant(&value) {
            Ok(value) => ordered::to_variant(&ego_core::campaign::checkpoint::normalize(&value)),
            Err(_) => value.clone(),
        }
    }

    #[func]
    fn replay_bounds_error(&self, data: Variant) -> GString {
        match ordered::from_variant(&data) {
            Ok(data) => GString::from(replay_bounds_error(&data).unwrap_or("")),
            Err(_) => GString::from("Malformed checkpoint data."),
        }
    }

    #[func]
    fn opening_contested_state(&self, definition: Variant) -> Variant {
        match ordered::from_variant(&definition) {
            Ok(definition) => ordered::to_variant(&opening_contested_state(&definition)),
            Err(_) => ordered::to_variant(&empty_object()),
        }
    }

    #[func]
    fn province_whole(&self, value: Variant, low: i64, high: i64) -> bool {
        matches!(value.get_type(), VariantType::INT)
            && value
                .try_to::<i64>()
                .is_ok_and(|number| number >= low && number <= high)
    }

    #[func]
    fn province_money(&self, value: Variant) -> bool {
        let Ok(value) = ordered::from_variant(&value) else {
            return false;
        };
        let Some(map) = value.as_object() else {
            return false;
        };
        let whole = |key: &str| {
            map.get(key)
                .and_then(OrderedValue::as_i64)
                .is_some_and(|number| (0..=1_000_000).contains(&number))
        };
        whole("gold") && whole("crystals")
    }

    #[func]
    fn content_fingerprint(&self, content: Variant, hasher: Callable) -> GString {
        let Ok(content) = ordered::from_variant(&content) else {
            return GString::from("");
        };
        let provider = GodotSha256 { callable: &hasher };
        match checked_sha256(&provider, &canonical_json(&content)) {
            Ok(fingerprint) => GString::from(fingerprint.as_str()),
            Err(_) => GString::from(""),
        }
    }
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct EgoCampaignRoster {
    #[init(val = None)]
    inner: Option<Roster>,
}

#[godot_api]
impl EgoCampaignRoster {
    #[func]
    fn build(&mut self, entries: Variant, rules_identity: GString, hasher: Callable) -> Variant {
        let Ok(entries_value) = ordered::from_variant(&entries) else {
            return refuse("invalid roster values or rules pin");
        };
        let definitions = definitions_from_entries(&entries_value);
        let provider = GodotSha256 { callable: &hasher };
        let Ok(provenance) = provider_provenance(&definitions, &provider) else {
            return refuse("invalid roster values or rules pin");
        };
        match Roster::create(
            &entries_value,
            rules_identity.to_string().as_str(),
            provenance,
        ) {
            Ok(roster) => {
                self.inner = Some(roster);
                ok_value()
            }
            Err(reason) => refuse(reason),
        }
    }

    #[func]
    fn snapshot(&self) -> Variant {
        match &self.inner {
            Some(roster) => ordered::to_variant(&roster.snapshot()),
            None => ordered::to_variant(&empty_object()),
        }
    }

    #[func]
    fn apply(&mut self, outcome: Variant) -> Variant {
        let Ok(outcome_value) = ordered::from_variant(&outcome) else {
            return refuse("invalid outcome envelope");
        };
        let Some(roster) = self.inner.as_mut() else {
            return refuse("invalid outcome envelope");
        };
        match roster.apply(&outcome_value) {
            Ok(receipt) => ordered::to_variant(&OrderedValue::object([
                ("ok", OrderedValue::Bool(true)),
                ("receipt", receipt),
            ])),
            Err(reason) => refuse(reason),
        }
    }
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct EgoEncounter {
    #[init(val = None)]
    binding: Option<EncounterBinding>,
}

#[godot_api]
impl EgoEncounter {
    #[allow(clippy::too_many_arguments)]
    #[func]
    fn prepare_open(
        &mut self,
        source: Variant,
        encounter_id: GString,
        seed: i64,
        mapping: Variant,
        battlefield: Variant,
        enemies: Variant,
        attacker_side: i64,
        side_names: Variant,
        hasher: Callable,
    ) -> Variant {
        let (Ok(source), Ok(mapping), Ok(battlefield), Ok(enemies), Ok(side_names)) = (
            ordered::from_variant(&source),
            ordered::from_variant(&mapping),
            ordered::from_variant(&battlefield),
            ordered::from_variant(&enemies),
            ordered::from_variant(&side_names),
        ) else {
            return refuse("invalid encounter inputs");
        };
        let provider = GodotSha256 { callable: &hasher };
        match prepare_open(
            &source,
            &encounter_id.to_string(),
            seed,
            &mapping,
            &battlefield,
            &enemies,
            attacker_side,
            &side_names,
            &provider,
        ) {
            Ok(prepared) => {
                let result = ordered::to_variant(&OrderedValue::object([
                    ("ok", OrderedValue::Bool(true)),
                    ("spec", prepared.spec),
                    ("definitions", prepared.definitions),
                ]));
                self.binding = Some(prepared.binding);
                result
            }
            Err(reason) => refuse(&reason),
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[func]
    fn prepare_contest(
        &mut self,
        entries: Variant,
        rules: GString,
        encounter_id: GString,
        seed: i64,
        mappings: Variant,
        battlefield: Variant,
        attacker_side: i64,
        side_names: Variant,
        hasher: Callable,
    ) -> Variant {
        let Ok(entries) = ordered::from_variant(&entries) else {
            return refuse("invalid roster values or rules pin");
        };
        let Ok(mappings_value) = ordered::from_variant(&mappings) else {
            return refuse("invalid two-sided mapping");
        };
        let (Ok(battlefield), Ok(side_names)) = (
            ordered::from_variant(&battlefield),
            ordered::from_variant(&side_names),
        ) else {
            return refuse("invalid encounter inputs");
        };
        let provider = GodotSha256 { callable: &hasher };
        match prepare_contest(
            &entries,
            rules.to_string().as_str(),
            &encounter_id.to_string(),
            seed,
            &mappings_value,
            &battlefield,
            attacker_side,
            &side_names,
            &provider,
        ) {
            Ok(prepared) => {
                let result = ordered::to_variant(&OrderedValue::object([
                    ("ok", OrderedValue::Bool(true)),
                    ("spec", prepared.spec),
                    ("definitions", prepared.definitions),
                ]));
                self.binding = Some(prepared.binding);
                result
            }
            Err(reason) => refuse(&reason),
        }
    }

    #[func]
    fn adopt_prepared(&mut self, prepared: Variant) -> Variant {
        let Ok(prepared) = ordered::from_variant(&prepared) else {
            return refuse("invalid prepared encounter");
        };
        match prepared_from_value(&prepared) {
            Ok(prepared) => {
                let result = ordered::to_variant(&OrderedValue::object([
                    ("ok", OrderedValue::Bool(true)),
                    ("spec", prepared.spec),
                    ("definitions", prepared.definitions),
                ]));
                self.binding = Some(prepared.binding);
                result
            }
            Err(reason) => refuse(&reason),
        }
    }

    #[func]
    fn bind_initial(&mut self, defaults: Variant) -> bool {
        let Ok(defaults_value) = ordered::from_variant(&defaults) else {
            return false;
        };
        let Some(map) = defaults_value.as_object() else {
            return false;
        };
        let Some(binding) = self.binding.as_mut() else {
            return false;
        };
        binding.initial_definitions = map.clone();
        true
    }

    #[func]
    fn member_ids(&self) -> Variant {
        let Some(binding) = self.binding.as_ref() else {
            return ordered::to_variant(&OrderedValue::Array(Vec::new()));
        };
        ordered::to_variant(&OrderedValue::Array(
            binding
                .members
                .iter()
                .map(|member| OrderedValue::String(member.key.clone()))
                .collect(),
        ))
    }

    #[func]
    fn initial_definitions(&self) -> Variant {
        let Some(binding) = self.binding.as_ref() else {
            return ordered::to_variant(&empty_object());
        };
        ordered::to_variant(&OrderedValue::Object(binding.initial_definitions.clone()))
    }

    #[func]
    fn token(&self) -> GString {
        match &self.binding {
            Some(binding) => GString::from(binding.encounter_id.as_str()),
            None => GString::from(""),
        }
    }

    #[func]
    fn collect(&self, observation: Variant) -> Variant {
        let (Some(binding), Ok(observation)) =
            (self.binding.as_ref(), ordered::from_variant(&observation))
        else {
            return refuse("encounter unfinished, halted or changed");
        };
        match collect(binding, &observation) {
            Ok(outcome) => ordered::to_variant(&OrderedValue::object([
                ("ok", OrderedValue::Bool(true)),
                ("outcome", outcome),
            ])),
            Err(reason) => refuse(&reason),
        }
    }

    #[func]
    fn collect_contest(&self, observation: Variant) -> Variant {
        let (Some(binding), Ok(observation)) =
            (self.binding.as_ref(), ordered::from_variant(&observation))
        else {
            return refuse("encounter unfinished, halted or changed");
        };
        match collect_contest(binding, &observation) {
            Ok((winner, units)) => ordered::to_variant(&OrderedValue::object([
                ("ok", OrderedValue::Bool(true)),
                ("winner", OrderedValue::Int(winner)),
                ("units", OrderedValue::Array(units)),
            ])),
            Err(reason) => refuse(&reason),
        }
    }
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct EgoStrategicCampaign {
    #[init(val = None)]
    inner: Option<StrategicModel>,
    #[init(val = None)]
    staged: Option<StrategicModel>,
}

fn publish_strategic(
    inner: &mut Option<StrategicModel>,
    staged: &mut Option<StrategicModel>,
    trial: StrategicModel,
    result: &OrderedValue,
) {
    if value_ok(result) {
        if result.get("encounter_request").is_some() {
            *staged = Some(trial);
        } else {
            *inner = Some(trial);
        }
    }
}

#[godot_api]
impl EgoStrategicCampaign {
    #[func]
    fn create(&mut self, content: Variant, hasher: Callable) -> Variant {
        let Ok(content) = ordered::from_variant(&content) else {
            return refuse("invalid definition");
        };
        let provider = GodotSha256 { callable: &hasher };
        match StrategicModel::create(content, &provider) {
            Ok(model) => {
                self.staged = None;
                self.inner = Some(model);
                ok_value()
            }
            Err(reason) => refuse(&reason),
        }
    }

    #[func]
    fn restore(&mut self, content: Variant, data: Variant, hasher: Callable) -> Variant {
        let Ok(content) = ordered::from_variant(&content) else {
            return refuse("Invalid campaign definition.");
        };
        let data_value = ordered::from_variant(&data).unwrap_or(OrderedValue::Null);
        let provider = GodotSha256 { callable: &hasher };
        match StrategicModel::restore(content, &data_value, &provider) {
            Ok(model) => {
                self.staged = None;
                self.inner = Some(model);
                ok_value()
            }
            Err(reason) => refuse(&reason),
        }
    }

    #[func]
    fn content(&self) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(model.content()),
            None => ordered::to_variant(&empty_object()),
        }
    }

    #[func]
    fn snapshot(&self) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(&model.snapshot()),
            None => ordered::to_variant(&empty_object()),
        }
    }

    #[func]
    fn in_battle(&self) -> bool {
        self.inner.as_ref().is_some_and(StrategicModel::in_battle)
    }

    #[func]
    fn query(&self, command: GString, destination: GString) -> Variant {
        let Some(model) = self.inner.as_ref() else {
            return refuse("Unknown strategic command.");
        };
        match model.query(
            command.to_string().as_str(),
            destination.to_string().as_str(),
        ) {
            Ok(()) => ordered::to_variant(&OrderedValue::object([
                ("ok", OrderedValue::Bool(true)),
                ("reason", OrderedValue::String(String::new())),
            ])),
            Err(reason) => refuse(&reason),
        }
    }

    #[func]
    fn travel(&mut self, destination: GString, hasher: Callable) -> Variant {
        if self.staged.is_some() {
            return refuse("A staged transition is still pending.");
        }
        let Some(mut trial) = self.inner.clone() else {
            return refuse("Unknown strategic command.");
        };
        let provider = GodotSha256 { callable: &hasher };
        let result = trial.travel(destination.to_string().as_str(), &provider);
        publish_strategic(&mut self.inner, &mut self.staged, trial, &result);
        ordered::to_variant(&result)
    }

    #[func]
    fn finish(
        &mut self,
        token: GString,
        observation: Variant,
        initial_definitions: Variant,
        hasher: Callable,
    ) -> Variant {
        if self.staged.is_some() {
            return refuse("A staged transition is still pending.");
        }
        let Some(mut trial) = self.inner.clone() else {
            return refuse("No matching in-flight encounter.");
        };
        let Ok(observation) = ordered::from_variant(&observation) else {
            return refuse("encounter unfinished, halted or changed");
        };
        let initial =
            ordered::from_variant(&initial_definitions).unwrap_or_else(|_| empty_object());
        let provider = GodotSha256 { callable: &hasher };
        let result = trial.finish(
            token.to_string().as_str(),
            &observation,
            &initial,
            &provider,
        );
        publish_strategic(&mut self.inner, &mut self.staged, trial, &result);
        ordered::to_variant(&result)
    }

    #[func]
    fn abandon(&mut self, token: GString) -> Variant {
        if self.staged.is_some() {
            return refuse("A staged transition is still pending.");
        }
        let Some(mut trial) = self.inner.clone() else {
            return refuse("No matching in-flight encounter.");
        };
        let result = trial.abandon(token.to_string().as_str());
        publish_strategic(&mut self.inner, &mut self.staged, trial, &result);
        ordered::to_variant(&result)
    }

    #[func]
    fn recover(&mut self, hasher: Callable) -> Variant {
        if self.staged.is_some() {
            return refuse("A staged transition is still pending.");
        }
        let Some(mut trial) = self.inner.clone() else {
            return refuse("Unknown strategic command.");
        };
        let provider = GodotSha256 { callable: &hasher };
        let result = trial.recover(&provider);
        publish_strategic(&mut self.inner, &mut self.staged, trial, &result);
        ordered::to_variant(&result)
    }

    #[func]
    fn recruit(&mut self, kind: GString, hasher: Callable) -> Variant {
        if self.staged.is_some() {
            return refuse("A staged transition is still pending.");
        }
        let Some(mut trial) = self.inner.clone() else {
            return refuse("Unknown strategic command.");
        };
        let provider = GodotSha256 { callable: &hasher };
        let result = trial.recruit(kind.to_string().as_str(), &provider);
        publish_strategic(&mut self.inner, &mut self.staged, trial, &result);
        ordered::to_variant(&result)
    }

    #[func]
    fn build(&mut self, id: GString) -> Variant {
        if self.staged.is_some() {
            return refuse("A staged transition is still pending.");
        }
        let Some(mut trial) = self.inner.clone() else {
            return refuse("Unknown strategic command.");
        };
        let result = trial.build(id.to_string().as_str());
        publish_strategic(&mut self.inner, &mut self.staged, trial, &result);
        ordered::to_variant(&result)
    }

    #[func]
    fn commit_staged(&mut self) -> bool {
        let Some(model) = self.staged.take() else {
            return false;
        };
        self.inner = Some(model);
        true
    }

    #[func]
    fn discard_staged(&mut self) {
        self.staged = None;
    }

    #[func]
    fn catalogue(&self) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(&model.catalogue()),
            None => ordered::to_variant(&OrderedValue::Array(Vec::new())),
        }
    }

    #[func]
    fn checkpoint(&self) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(&model.checkpoint()),
            None => refuse("Checkpoint is available only on the strategic map."),
        }
    }

    #[func]
    fn has_building(&self, id: GString) -> bool {
        self.inner
            .as_ref()
            .is_some_and(|model| model.has_building(id.to_string().as_str()))
    }

    #[func]
    fn recruit_options(&self) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(&model.recruit_options()),
            None => ordered::to_variant(&empty_object()),
        }
    }

    #[func]
    fn province_income(&self, id: GString) -> i64 {
        self.inner
            .as_ref()
            .map_or(0, |model| model.province_income(id.to_string().as_str()))
    }

    #[func]
    fn recovery_life(&self) -> i64 {
        self.inner.as_ref().map_or(0, StrategicModel::recovery_life)
    }
}

use ego_core::campaign::contested::ContestedModel;

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct EgoContestedCampaign {
    #[init(val = None)]
    inner: Option<ContestedModel>,
    #[init(val = None)]
    staged: Option<ContestedModel>,
}

fn publish_contested(
    inner: &mut Option<ContestedModel>,
    staged: &mut Option<ContestedModel>,
    trial: ContestedModel,
    result: &OrderedValue,
) {
    if value_ok(result) {
        if result.get("encounter_request").is_some() {
            *staged = Some(trial);
        } else {
            *inner = Some(trial);
        }
    }
}

#[godot_api]
impl EgoContestedCampaign {
    #[func]
    fn create(&mut self, definition: Variant, hasher: Callable) -> Variant {
        let Ok(definition) = ordered::from_variant(&definition) else {
            return refuse("invalid definition");
        };
        let provider = GodotSha256 { callable: &hasher };
        match ContestedModel::create(definition, &provider) {
            Ok(model) => {
                self.staged = None;
                self.inner = Some(model);
                ok_value()
            }
            Err(reason) => refuse(&reason),
        }
    }

    #[func]
    fn restore(&mut self, definition: Variant, data: Variant, hasher: Callable) -> Variant {
        let Ok(definition) = ordered::from_variant(&definition) else {
            return refuse("Invalid contested definition.");
        };
        let data_value = ordered::from_variant(&data).unwrap_or(OrderedValue::Null);
        let provider = GodotSha256 { callable: &hasher };
        match ContestedModel::from_checkpoint(definition, &data_value, &provider) {
            Ok(model) => {
                self.staged = None;
                self.inner = Some(model);
                ok_value()
            }
            Err(reason) => refuse(&reason),
        }
    }

    #[func]
    fn is_province(&self) -> bool {
        self.inner.as_ref().is_some_and(|model| model.province)
    }

    #[func]
    fn content(&self) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(model.content()),
            None => ordered::to_variant(&empty_object()),
        }
    }

    #[func]
    fn snapshot(&self) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(&model.snapshot()),
            None => ordered::to_variant(&empty_object()),
        }
    }

    #[func]
    fn in_battle(&self) -> bool {
        self.inner
            .as_ref()
            .is_some_and(|model| model.in_battle_public())
    }

    #[func]
    fn contest(&self) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(&model.contest()),
            None => ordered::to_variant(&empty_object()),
        }
    }

    #[func]
    fn active_faction(&self) -> GString {
        match &self.inner {
            Some(model) => GString::from(model.active_faction_name().as_str()),
            None => GString::from(""),
        }
    }

    #[func]
    fn rival_order(&self) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(&OrderedValue::Array(
                model
                    .rival_order_list()
                    .into_iter()
                    .map(OrderedValue::String)
                    .collect(),
            )),
            None => ordered::to_variant(&OrderedValue::Array(Vec::new())),
        }
    }

    #[func]
    fn members(&self, army: GString, province: GString) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(&OrderedValue::Array(
                model
                    .members_ids(army.to_string().as_str(), province.to_string().as_str())
                    .into_iter()
                    .map(OrderedValue::String)
                    .collect(),
            )),
            None => ordered::to_variant(&OrderedValue::Array(Vec::new())),
        }
    }

    #[func]
    fn field_at(&self, province: GString) -> GString {
        match &self.inner {
            Some(model) => GString::from(model.field_at(province.to_string().as_str()).as_str()),
            None => GString::from(""),
        }
    }

    #[func]
    fn army_count(&self, faction: GString) -> i64 {
        match &self.inner {
            Some(model) => model.army_count(faction.to_string().as_str()),
            None => 0,
        }
    }

    #[func]
    fn query(&self, command: Variant, hasher: Callable) -> Variant {
        let Some(model) = self.inner.as_ref() else {
            return refuse("Unknown command or fields.");
        };
        let Ok(command) = ordered::from_variant(&command) else {
            return refuse("Invalid command.");
        };
        let provider = GodotSha256 { callable: &hasher };
        match model.query(&command, &provider) {
            Ok(()) => ordered::to_variant(&OrderedValue::object([
                ("ok", OrderedValue::Bool(true)),
                ("reason", OrderedValue::String(String::new())),
            ])),
            Err(reason) => refuse(&reason),
        }
    }

    #[func]
    fn execute(&mut self, command: Variant, hasher: Callable) -> Variant {
        if self.staged.is_some() {
            return refuse("A staged transition is still pending.");
        }
        let Some(mut trial) = self.inner.clone() else {
            return refuse("Campaign complete.");
        };
        let Ok(command) = ordered::from_variant(&command) else {
            return refuse("Invalid command.");
        };
        let provider = GodotSha256 { callable: &hasher };
        let result = trial.execute(&command, &provider);
        publish_contested(&mut self.inner, &mut self.staged, trial, &result);
        ordered::to_variant(&result)
    }

    #[func]
    fn finish(
        &mut self,
        token: GString,
        observation: Variant,
        initial_definitions: Variant,
        hasher: Callable,
    ) -> Variant {
        if self.staged.is_some() {
            return refuse("A staged transition is still pending.");
        }
        let Some(mut trial) = self.inner.clone() else {
            return refuse("No matching in-flight encounter.");
        };
        let Ok(observation) = ordered::from_variant(&observation) else {
            return refuse("encounter unfinished, halted or changed");
        };
        let initial =
            ordered::from_variant(&initial_definitions).unwrap_or_else(|_| empty_object());
        let provider = GodotSha256 { callable: &hasher };
        let result = trial.finish(
            token.to_string().as_str(),
            &observation,
            &initial,
            &provider,
        );
        publish_contested(&mut self.inner, &mut self.staged, trial, &result);
        ordered::to_variant(&result)
    }

    #[func]
    fn abandon(&mut self, token: GString, hasher: Callable) -> Variant {
        if self.staged.is_some() {
            return refuse("A staged transition is still pending.");
        }
        let Some(mut trial) = self.inner.clone() else {
            return refuse(
                "Only a player attack may be abandoned; defense must resolve or concede.",
            );
        };
        let provider = GodotSha256 { callable: &hasher };
        let result = trial.abandon(token.to_string().as_str(), &provider);
        publish_contested(&mut self.inner, &mut self.staged, trial, &result);
        ordered::to_variant(&result)
    }

    #[func]
    fn concede(&mut self, hasher: Callable) -> Variant {
        if self.staged.is_some() {
            return refuse("A staged transition is still pending.");
        }
        let Some(mut trial) = self.inner.clone() else {
            return refuse("No player defense to concede.");
        };
        let provider = GodotSha256 { callable: &hasher };
        let result = trial.concede(&provider);
        publish_contested(&mut self.inner, &mut self.staged, trial, &result);
        ordered::to_variant(&result)
    }

    #[func]
    fn commit_staged(&mut self) -> bool {
        let Some(model) = self.staged.take() else {
            return false;
        };
        self.inner = Some(model);
        true
    }

    #[func]
    fn discard_staged(&mut self) {
        self.staged = None;
    }

    #[func]
    fn checkpoint(&self) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(&model.checkpoint()),
            None => refuse("Save only at a quiescent player map boundary."),
        }
    }

    #[func]
    fn faction_view(&self, faction: GString) -> Variant {
        match &self.inner {
            Some(model) => {
                ordered::to_variant(&model.faction_view_value(faction.to_string().as_str()))
            }
            None => ordered::to_variant(&empty_object()),
        }
    }

    #[func]
    fn hero_stats(&self, id: GString) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(&model.hero_stats(id.to_string().as_str())),
            None => ordered::to_variant(&empty_object()),
        }
    }

    #[func]
    fn yields(&self, id: GString, delayed: bool) -> Variant {
        match &self.inner {
            Some(model) => {
                ordered::to_variant(&model.yields_value_public(id.to_string().as_str(), delayed))
            }
            None => ordered::to_variant(&empty_object()),
        }
    }

    #[func]
    fn encounter_choice(&self) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(&model.decision()),
            None => ordered::to_variant(&empty_object()),
        }
    }

    #[func]
    fn price(&self, command: Variant) -> Variant {
        let Some(model) = self.inner.as_ref() else {
            return ordered::to_variant(&empty_object());
        };
        let Ok(command) = ordered::from_variant(&command) else {
            return ordered::to_variant(&empty_object());
        };
        ordered::to_variant(&model.price_value(&command))
    }

    #[func]
    fn province_income(&self, id: GString, payout: bool) -> i64 {
        match &self.inner {
            Some(model) => model.province_income(id.to_string().as_str(), payout),
            None => 0,
        }
    }

    #[func]
    fn journal(&self) -> Variant {
        match &self.inner {
            Some(model) => ordered::to_variant(&OrderedValue::Array(model.journal())),
            None => ordered::to_variant(&OrderedValue::Array(Vec::new())),
        }
    }

    #[func]
    fn choose(&self, faction: GString, hasher: Callable) -> Variant {
        let Some(model) = self.inner.as_ref() else {
            return ordered::to_variant(&empty_object());
        };
        let provider = GodotSha256 { callable: &hasher };
        ordered::to_variant(&model.choose_policy_public(faction.to_string().as_str(), &provider))
    }
}
