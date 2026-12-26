//! Activated abilities — the battle command surface for typed actions.
//!
//! Mirrors `core/model/action.gd`: an `Action` competes for a unit's action and
//! carries a declarative cost/effect recipe. Cost is not in the pack data; it
//! arrives already-normalized through the content boundary.

use crate::combatant::Combatant;
use crate::modifier::ModifierSemantic;
use crate::rules::damage;
use crate::trace::Trace;

/// Why an action is unavailable. Distinct because the UI and the AI need to
/// know whether waiting would help.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionRefusal {
    Ok,
    NoStamina,
    NoAmmo,
    ActionSpent,
    Exhausted,
    NoLegalTarget,
}

impl ActionRefusal {
    pub fn code(self) -> i64 {
        self as i64
    }

    pub fn text(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::NoStamina => "not enough stamina",
            Self::NoAmmo => "not enough ammo",
            Self::ActionSpent => "already acted this round",
            Self::Exhausted => "forced to rest at 0 stamina",
            Self::NoLegalTarget => "no legal target",
        }
    }
}

/// Action target vocabulary (`core/model/action.gd` `Target`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionTarget {
    Self_,
    EnemyMelee,
    EnemyRanged,
    AllAdjacentEnemies,
    AllyInShootingRange,
    Corpse,
    None,
}

impl ActionTarget {
    pub fn code(self) -> i64 {
        match self {
            Self::Self_ => 0,
            Self::EnemyMelee => 1,
            Self::EnemyRanged => 2,
            Self::AllAdjacentEnemies => 3,
            Self::AllyInShootingRange => 4,
            Self::Corpse => 5,
            Self::None => 6,
        }
    }

    pub fn from_code(value: i64) -> Self {
        match value {
            0 => Self::Self_,
            1 => Self::EnemyMelee,
            2 => Self::EnemyRanged,
            3 => Self::AllAdjacentEnemies,
            4 => Self::AllyInShootingRange,
            5 => Self::Corpse,
            _ => Self::None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub id: String,
    pub name: String,
    pub source_id: i64,
    pub target: ActionTarget,
    pub cost_stamina: i64,
    pub cost_ammo: i64,
    pub consumes_action: bool,
    pub attack_surcharge: bool,
    pub free_action_for: Vec<String>,
    pub magnitude: i64,
    pub is_attack: bool,
    pub damage_scale: f64,
    pub suppresses: Vec<String>,
    pub scales: std::collections::BTreeMap<String, f64>,
    pub excluded_targets: Vec<String>,
    pub grants: Vec<serde_json::Value>,
    pub notes: String,
    /// Composition-validated declarative recipe (normalized operations), or
    /// `None` when the shared engine recipe applies or no recipe exists.
    pub declarative_recipe: Option<serde_json::Value>,
    /// Durable content-composition recipe failure; unlike a missing recipe,
    /// this makes the action explicitly refuse as an invalid declarative recipe.
    pub declarative_recipe_error: String,
}

impl Default for Action {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            source_id: -1,
            target: ActionTarget::Self_,
            cost_stamina: 0,
            cost_ammo: 0,
            consumes_action: true,
            attack_surcharge: false,
            free_action_for: Vec::new(),
            magnitude: 0,
            is_attack: false,
            damage_scale: 1.0,
            suppresses: Vec::new(),
            scales: std::collections::BTreeMap::new(),
            excluded_targets: Vec::new(),
            grants: Vec::new(),
            notes: String::new(),
            declarative_recipe: None,
            declarative_recipe_error: String::new(),
        }
    }
}

fn gd_bool(value: &serde_json::Value, default: bool) -> bool {
    match value {
        serde_json::Value::Bool(flag) => *flag,
        serde_json::Value::Number(number) => number.as_f64().is_some_and(|float| float != 0.0),
        serde_json::Value::String(text) => !text.is_empty(),
        serde_json::Value::Null => false,
        _ => default,
    }
}

fn string_list(value: Option<&serde_json::Value>) -> Vec<String> {
    match value {
        Some(serde_json::Value::Array(items)) => {
            items.iter().map(crate::modifier::gd_string).collect()
        }
        _ => Vec::new(),
    }
}

impl Action {
    #[allow(clippy::field_reassign_with_default)]
    pub fn from_dict(specification: &serde_json::Value) -> std::result::Result<Self, String> {
        use serde_json::Value;
        let Value::Object(map) = specification else {
            return Err("action must be an object".into());
        };
        let mut action = Action::default();
        action.id = map
            .get("id")
            .map_or_else(String::new, crate::modifier::gd_string);
        action.name = map
            .get("name")
            .map_or_else(String::new, crate::modifier::gd_string);
        action.source_id = map
            .get("source_id")
            .map_or(-1, |v| crate::modifier::gd_int(v, -1));
        action.target = match map.get("target") {
            Some(Value::String(text)) => match text.to_uppercase().as_str() {
                "SELF" => ActionTarget::Self_,
                "ENEMY_MELEE" => ActionTarget::EnemyMelee,
                "ENEMY_RANGED" => ActionTarget::EnemyRanged,
                "ALL_ADJACENT_ENEMIES" => ActionTarget::AllAdjacentEnemies,
                "ALLY_IN_SHOOTING_RANGE" => ActionTarget::AllyInShootingRange,
                "CORPSE" => ActionTarget::Corpse,
                "NONE" => ActionTarget::None,
                _ => ActionTarget::Self_,
            },
            Some(Value::Number(number)) => ActionTarget::from_code(number.as_i64().unwrap_or(0)),
            _ => ActionTarget::Self_,
        };
        action.cost_stamina = map
            .get("cost_stamina")
            .map_or(0, |v| crate::modifier::gd_int(v, 0));
        action.cost_ammo = map
            .get("cost_ammo")
            .map_or(0, |v| crate::modifier::gd_int(v, 0));
        action.consumes_action = map.get("consumes_action").is_none_or(|v| gd_bool(v, true));
        action.attack_surcharge = map
            .get("attack_surcharge")
            .is_some_and(|v| gd_bool(v, false));
        action.free_action_for = string_list(map.get("free_action_for"));
        action.magnitude = map
            .get("magnitude")
            .map_or(0, |v| crate::modifier::gd_int(v, 0));
        action.is_attack = map.get("is_attack").is_some_and(|v| gd_bool(v, false));
        action.damage_scale = map.get("damage_scale").map_or(1.0, |v| {
            v.as_f64().unwrap_or_else(|| v.as_i64().unwrap_or(1) as f64)
        });
        action.suppresses = string_list(map.get("suppresses"));
        action.excluded_targets = string_list(map.get("excluded_targets"));
        if let Some(Value::Array(pairs)) = map.get("scales") {
            for pair in pairs {
                if let Value::Array(entry) = pair
                    && entry.len() == 2
                {
                    let key = crate::modifier::gd_string(&entry[0]);
                    let factor = entry[1]
                        .as_f64()
                        .unwrap_or_else(|| entry[1].as_i64().unwrap_or(0) as f64);
                    action.scales.insert(key, factor);
                }
            }
        }
        action.grants = map
            .get("grants")
            .map_or_else(Vec::new, |v| v.as_array().cloned().unwrap_or_default());
        action.notes = map
            .get("notes")
            .map_or_else(String::new, crate::modifier::gd_string);
        if let Some(Value::Object(_)) = map.get("__validated_declarative_recipe") {
            action.declarative_recipe = map.get("__validated_declarative_recipe").cloned();
        }
        if let Some(error) = map.get("__declarative_recipe_error") {
            let message = crate::modifier::gd_string(error);
            action.declarative_recipe = None;
            action.declarative_recipe_error = message;
        }
        Ok(action)
    }

    pub fn has_declarative_recipe(&self) -> bool {
        self.declarative_recipe.is_some()
    }

    pub fn declarative_recipe(&self) -> Option<&serde_json::Value> {
        self.declarative_recipe.as_ref()
    }

    /// Per-unit grant resolution: only `magnitude` may be overridden, matching
    /// `ActionDefinitionComposer.GRANT_OVERRIDE_FIELDS` and `resolve_grant`.
    pub fn with_magnitude_override(&self, magnitude: Option<i64>) -> Self {
        let mut resolved = self.clone();
        if let Some(value) = magnitude {
            resolved.magnitude = value;
        }
        resolved
    }

    pub fn to_dict(&self) -> serde_json::Value {
        use serde_json::Value;
        let mut out = serde_json::Map::new();
        out.insert("id".into(), Value::String(self.id.clone()));
        out.insert("name".into(), Value::String(self.name.clone()));
        out.insert("source_id".into(), Value::from(self.source_id));
        out.insert("target".into(), Value::from(self.target.code()));
        out.insert("cost_stamina".into(), Value::from(self.cost_stamina));
        out.insert("cost_ammo".into(), Value::from(self.cost_ammo));
        out.insert("consumes_action".into(), Value::Bool(self.consumes_action));
        out.insert(
            "attack_surcharge".into(),
            Value::Bool(self.attack_surcharge),
        );
        out.insert(
            "free_action_for".into(),
            Value::Array(
                self.free_action_for
                    .iter()
                    .cloned()
                    .map(Value::String)
                    .collect(),
            ),
        );
        out.insert("magnitude".into(), Value::from(self.magnitude));
        out.insert("is_attack".into(), Value::Bool(self.is_attack));
        if self.damage_scale.fract() == 0.0 {
            out.insert("damage_scale".into(), Value::from(self.damage_scale as i64));
        } else {
            out.insert(
                "damage_scale".into(),
                serde_json::Number::from_f64(self.damage_scale)
                    .map(Value::Number)
                    .unwrap_or(Value::Null),
            );
        }
        out.insert(
            "suppresses".into(),
            Value::Array(self.suppresses.iter().cloned().map(Value::String).collect()),
        );
        out.insert(
            "excluded_targets".into(),
            Value::Array(
                self.excluded_targets
                    .iter()
                    .cloned()
                    .map(Value::String)
                    .collect(),
            ),
        );
        out.insert(
            "scales".into(),
            Value::Array(
                self.scales
                    .iter()
                    .map(|(key, factor)| {
                        Value::Array(vec![Value::String(key.clone()), Value::from(*factor)])
                    })
                    .collect(),
            ),
        );
        out.insert("grants".into(), Value::Array(self.grants.clone()));
        out.insert("notes".into(), Value::String(self.notes.clone()));
        if let Some(recipe) = &self.declarative_recipe {
            out.insert("__validated_declarative_recipe".into(), recipe.clone());
        }
        if !self.declarative_recipe_error.is_empty() {
            out.insert(
                "__declarative_recipe_error".into(),
                Value::String(self.declarative_recipe_error.clone()),
            );
        }
        Value::Object(out)
    }

    /// The attack itself is charged separately, so a surcharged action pays one
    /// extra stamina on top of its stated cost.
    pub fn resolved_stamina(&self) -> i64 {
        self.cost_stamina + if self.attack_surcharge { 1 } else { 0 }
    }

    pub fn resolved_consumes_action(&self, actor: &Combatant) -> bool {
        if !self.consumes_action {
            return false;
        }
        !self
            .free_action_for
            .iter()
            .any(|subtype| actor.has_subtype(subtype))
    }

    fn stamina_suppressed(actor: &Combatant, semantic_suppression_effective: bool) -> bool {
        semantic_suppression_effective
            || actor.has_modifier_semantic(ModifierSemantic::StaminaMutationSuppressed)
            || actor.has_flag("Неутомимый")
    }

    pub fn availability(
        &self,
        actor: &Combatant,
        semantic_suppression_effective: bool,
    ) -> ActionRefusal {
        let stamina_suppressed = Self::stamina_suppressed(actor, semantic_suppression_effective);
        if actor.action_spent() && self.resolved_consumes_action(actor) {
            return ActionRefusal::ActionSpent;
        }
        if actor.stamina() <= 0 && !stamina_suppressed {
            return ActionRefusal::Exhausted;
        }
        let need = self.resolved_stamina();
        if need > 0 && !stamina_suppressed && actor.stamina() < need {
            return ActionRefusal::NoStamina;
        }
        if self.cost_ammo > 0 && actor.ammo() < self.cost_ammo {
            return ActionRefusal::NoAmmo;
        }
        ActionRefusal::Ok
    }

    pub fn is_available(&self, actor: &Combatant, semantic_suppression_effective: bool) -> bool {
        self.availability(actor, semantic_suppression_effective) == ActionRefusal::Ok
    }

    /// Charge the action's stamina/ammo cost and close the activation when it
    /// consumes the action.
    pub fn pay(&self, actor: &mut Combatant, semantic_suppression_effective: bool) -> Trace {
        let mut trace = Trace::new(format!("{}.action_stamina_cost", actor.name));
        let stamina_suppressed = Self::stamina_suppressed(actor, semantic_suppression_effective);
        let requested = self.resolved_stamina();
        trace.base = actor.stamina() as f64;
        if requested > 0 && stamina_suppressed {
            trace.step(
                "stamina.mutation_suppressed",
                trace.base,
                trace.base,
                format!("requested action stamina cost {requested}"),
            );
        } else if requested > 0 {
            let after = (actor.stamina() - requested).max(0);
            actor.set_stamina(after);
            trace.step(
                "action stamina mutation",
                trace.base,
                actor.stamina() as f64,
                "resolved action cost",
            );
        }
        let ammo = (actor.ammo() - self.cost_ammo).max(0);
        actor.set_ammo(ammo);
        if self.resolved_consumes_action(actor) {
            actor.set_action_spent(true);
        }
        trace.result = actor.stamina() as f64;
        trace
    }

    /// Reuse the damage-rule semantic query for stamina suppression, matching
    /// `ActionPoints._stamina_mutation_suppressed`.
    pub fn stamina_suppression_effective(
        actor: &Combatant,
        combat: Option<&damage::DamageContext<'_>>,
    ) -> bool {
        let resolved = damage::has_effective_modifier_semantic(
            actor,
            ModifierSemantic::StaminaMutationSuppressed,
            combat,
        );
        Self::stamina_suppressed(actor, resolved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combatant::Combatant;
    use serde_json::json;

    #[test]
    fn action_round_trip_and_costs() {
        let spec = json!({
            "id": "crushing_blow", "name": "Localized crushing action",
            "source_id": 59, "target": 1, "cost_stamina": 0, "cost_ammo": 0,
            "consumes_action": true, "attack_surcharge": true,
            "free_action_for": [], "magnitude": 0, "is_attack": true,
            "damage_scale": 1.5, "suppresses": [], "scales": [],
            "excluded_targets": [], "grants": [], "notes": ""
        });
        let action = Action::from_dict(&spec).unwrap();
        assert_eq!(action.id, "crushing_blow");
        assert_eq!(action.target, ActionTarget::EnemyMelee);
        assert_eq!(action.resolved_stamina(), 1);
        assert_eq!(action.damage_scale, 1.5);
        let round_tripped = Action::from_dict(&action.to_dict()).unwrap();
        assert_eq!(round_tripped.id, action.id);
        assert_eq!(round_tripped.resolved_stamina(), action.resolved_stamina());

        let mut actor = Combatant::new();
        actor.name = "Crusher".into();
        actor.set_stamina(10);
        assert_eq!(action.availability(&actor, false), ActionRefusal::Ok);
        let trace = action.pay(&mut actor, false);
        assert_eq!(actor.stamina(), 9);
        assert!(actor.action_spent());
        assert_eq!(trace.result, 9.0);
    }
}
