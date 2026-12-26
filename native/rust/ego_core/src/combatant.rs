use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::Hex;
use crate::activation::Activation;
use crate::modifier::{Modifier, ModifierSemantic, gd_int, gd_string};
use crate::status::Status;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackKind {
    Melee = 0,
    Counter = 1,
    Ranged = 2,
}

impl AttackKind {
    pub fn code(self) -> i64 {
        self as i64
    }

    pub fn from_code(value: i64) -> Option<Self> {
        match value {
            0 => Some(Self::Melee),
            1 => Some(Self::Counter),
            2 => Some(Self::Ranged),
            _ => None,
        }
    }
}

/// Definition snapshot / replacement patch. Optional fields preserve the
/// GDScript `has(field)` semantics of `restore_definition`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Definition {
    pub name: Option<String>,
    pub content_id: Option<String>,
    pub definition_id: Option<i64>,
    pub tier: Option<i64>,
    pub attack: Option<i64>,
    pub counter_attack: Option<i64>,
    pub ranged_attack: Option<i64>,
    pub shooting_range: Option<i64>,
    pub defence: Option<i64>,
    pub ranged_defence: Option<i64>,
    pub resist: Option<i64>,
    pub life_base: Option<i64>,
    pub stamina_base: Option<i64>,
    pub morale_base: Option<i64>,
    pub speed: Option<i64>,
    pub ammo_base: Option<i64>,
    pub flags: Option<BTreeSet<String>>,
    pub subtypes: Option<BTreeSet<String>>,
    pub modifiers: Option<Vec<Modifier>>,
    /// Current-value fields are retained only because `normalize_definition`
    /// derives missing maxima from them; `restore_definition` ignores them.
    pub life: Option<i64>,
    pub stamina: Option<i64>,
    pub morale: Option<i64>,
    pub ammo: Option<i64>,
    /// Keys outside the recognized definition vocabulary, preserved in orderless form.
    pub extra: BTreeMap<String, Value>,
}

fn parse_membership(value: &Value) -> Result<BTreeSet<String>, String> {
    match value {
        Value::Array(items) => Ok(items.iter().map(gd_string).collect()),
        Value::Object(map) => Ok(map.keys().cloned().collect()),
        _ => Err("flags and subtypes must be arrays or membership objects".into()),
    }
}

impl Definition {
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.content_id.is_none()
            && self.definition_id.is_none()
            && self.tier.is_none()
            && self.attack.is_none()
            && self.counter_attack.is_none()
            && self.ranged_attack.is_none()
            && self.shooting_range.is_none()
            && self.defence.is_none()
            && self.ranged_defence.is_none()
            && self.resist.is_none()
            && self.life_base.is_none()
            && self.stamina_base.is_none()
            && self.morale_base.is_none()
            && self.speed.is_none()
            && self.ammo_base.is_none()
            && self.flags.is_none()
            && self.subtypes.is_none()
            && self.modifiers.is_none()
            && self.life.is_none()
            && self.stamina.is_none()
            && self.morale.is_none()
            && self.ammo.is_none()
            && self.extra.is_empty()
    }

    pub fn from_json(value: &Value) -> Result<Self, String> {
        let Value::Object(map) = value else {
            return Err("definition must be an object".into());
        };
        let mut definition = Self::parse_fields(map)?;
        match map.get("modifiers") {
            None | Some(Value::Null) => {}
            Some(Value::Array(items)) => {
                let mut modifiers = Vec::with_capacity(items.len());
                for item in items {
                    modifiers.push(Modifier::from_definition_json(item)?);
                }
                definition.modifiers = Some(modifiers);
            }
            Some(_) => return Err("definition modifiers must be an array".into()),
        }
        Ok(definition)
    }

    pub(crate) fn parse_fields(map: &Map<String, Value>) -> Result<Self, String> {
        let mut definition = Self::default();
        for (key, value) in map {
            match key.as_str() {
                "name" => definition.name = Some(gd_string(value)),
                "content_id" => definition.content_id = Some(gd_string(value)),
                "definition_id" => definition.definition_id = Some(gd_int(value, 0)),
                "tier" => definition.tier = Some(gd_int(value, 1)),
                "attack" => definition.attack = Some(gd_int(value, 0)),
                "counter_attack" => definition.counter_attack = Some(gd_int(value, 0)),
                "ranged_attack" => definition.ranged_attack = Some(gd_int(value, 0)),
                "shooting_range" => definition.shooting_range = Some(gd_int(value, 0)),
                "defence" => definition.defence = Some(gd_int(value, 0)),
                "ranged_defence" => definition.ranged_defence = Some(gd_int(value, 0)),
                "resist" => definition.resist = Some(gd_int(value, 0)),
                "life_base" => definition.life_base = Some(gd_int(value, 0)),
                "stamina_base" => definition.stamina_base = Some(gd_int(value, 0)),
                "morale_base" => definition.morale_base = Some(gd_int(value, 0)),
                "speed" => definition.speed = Some(gd_int(value, 0)),
                "ammo_base" => definition.ammo_base = Some(gd_int(value, 0)),
                "flags" => definition.flags = Some(parse_membership(value)?),
                "subtypes" => definition.subtypes = Some(parse_membership(value)?),
                "modifiers" => {}
                "life" => definition.life = Some(gd_int(value, 0)),
                "stamina" => definition.stamina = Some(gd_int(value, 0)),
                "morale" => definition.morale = Some(gd_int(value, 0)),
                "ammo" => definition.ammo = Some(gd_int(value, 0)),
                _ => {
                    definition.extra.insert(key.clone(), value.clone());
                }
            }
        }
        Ok(definition)
    }

    pub fn normalize(&self, definition_id: i64) -> Self {
        let mut out = self.clone();
        if definition_id >= 0 {
            out.definition_id = Some(definition_id);
        }
        if out.life_base.is_none() && out.life.is_some() {
            out.life_base = out.life;
        }
        if out.stamina_base.is_none() && out.stamina.is_some() {
            out.stamina_base = out.stamina;
        }
        if out.morale_base.is_none() && out.morale.is_some() {
            out.morale_base = out.morale;
        }
        if out.ammo_base.is_none() && out.ammo.is_some() {
            out.ammo_base = out.ammo;
        }
        out
    }

    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        if let Some(value) = &self.name {
            out.insert("name".into(), Value::String(value.clone()));
        }
        if let Some(value) = &self.content_id {
            out.insert("content_id".into(), Value::String(value.clone()));
        }
        if let Some(value) = self.definition_id {
            out.insert("definition_id".into(), Value::from(value));
        }
        if let Some(value) = self.tier {
            out.insert("tier".into(), Value::from(value));
        }
        for (key, value) in [
            ("attack", self.attack),
            ("counter_attack", self.counter_attack),
            ("ranged_attack", self.ranged_attack),
            ("shooting_range", self.shooting_range),
            ("defence", self.defence),
            ("ranged_defence", self.ranged_defence),
            ("resist", self.resist),
            ("life_base", self.life_base),
            ("stamina_base", self.stamina_base),
            ("morale_base", self.morale_base),
            ("speed", self.speed),
            ("ammo_base", self.ammo_base),
            ("life", self.life),
            ("stamina", self.stamina),
            ("morale", self.morale),
            ("ammo", self.ammo),
        ] {
            if let Some(value) = value {
                out.insert(key.into(), Value::from(value));
            }
        }
        for (key, set) in [("flags", &self.flags), ("subtypes", &self.subtypes)] {
            if let Some(set) = set {
                out.insert(
                    key.into(),
                    Value::Object(
                        set.iter()
                            .map(|name| (name.clone(), Value::Bool(true)))
                            .collect(),
                    ),
                );
            }
        }
        if let Some(modifiers) = &self.modifiers {
            out.insert(
                "modifiers".into(),
                Value::Array(modifiers.iter().map(Modifier::to_definition_json).collect()),
            );
        }
        for (key, value) in &self.extra {
            out.insert(key.clone(), value.clone());
        }
        Value::Object(out)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Combatant {
    pub content_id: String,
    pub instance_id: String,
    pub definition_id: i64,
    pub tier: i64,
    pub original_definition: Definition,
    pub battle_owned: bool,
    pub discarded: bool,
    pub ammo_base: i64,
    pub morale_break_accumulator: i64,
    pub damage_received: [i64; 4],
    pub last_position: Option<Hex>,
    pub name: String,
    pub attack: i64,
    pub counter_attack: i64,
    pub ranged_attack: i64,
    pub shooting_range: i64,
    pub defence: i64,
    pub ranged_defence: i64,
    pub resist: i64,
    pub life_base: i64,
    pub life: i64,
    pub stamina_base: i64,
    pub morale_base: i64,
    pub morale: i64,
    pub speed: i64,
    pub attack_bonus: i64,
    pub defence_bonus: i64,
    pub conditional_bonus: i64,
    pub flags: BTreeSet<String>,
    pub subtypes: BTreeSet<String>,
    pub stamina_recovery: i64,
    pub alive: bool,
    pub modifiers: Vec<Modifier>,
    pub statuses: Vec<Status>,
    pub activation: Activation,
}

impl Default for Combatant {
    fn default() -> Self {
        Self {
            content_id: String::new(),
            instance_id: String::new(),
            definition_id: 0,
            tier: 1,
            original_definition: Definition::default(),
            battle_owned: false,
            discarded: false,
            ammo_base: 0,
            morale_break_accumulator: 0,
            damage_received: [0; 4],
            last_position: None,
            name: "unit".to_string(),
            attack: 0,
            counter_attack: 0,
            ranged_attack: 0,
            shooting_range: 0,
            defence: 0,
            ranged_defence: 0,
            resist: 0,
            life_base: 1,
            life: 1,
            stamina_base: 10,
            morale_base: 10,
            morale: 10,
            speed: 1,
            attack_bonus: 0,
            defence_bonus: 0,
            conditional_bonus: 0,
            flags: BTreeSet::new(),
            subtypes: BTreeSet::new(),
            stamina_recovery: 0,
            alive: true,
            modifiers: Vec::new(),
            statuses: Vec::new(),
            activation: Activation::new(),
        }
    }
}

impl Combatant {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn stamina(&self) -> i64 {
        self.activation.stamina()
    }

    pub fn set_stamina(&mut self, value: i64) {
        self.activation.set_stamina(value);
    }

    pub fn ammo(&self) -> i64 {
        self.activation.ammo()
    }

    pub fn set_ammo(&mut self, value: i64) {
        self.activation.set_ammo(value);
    }

    pub fn movement_remaining(&self) -> i64 {
        self.activation.movement_remaining()
    }

    pub fn set_movement_remaining(&mut self, value: i64) {
        self.activation.set_movement_remaining(value);
    }

    pub fn steps_this_round(&self) -> i64 {
        self.activation.steps_this_round()
    }

    pub fn set_steps_this_round(&mut self, value: i64) {
        self.activation.set_steps_this_round(value);
    }

    pub fn action_spent(&self) -> bool {
        self.activation.action_spent()
    }

    pub fn set_action_spent(&mut self, value: bool) {
        self.activation.set_action_spent(value);
    }

    pub fn forced_rest(&self) -> bool {
        self.activation.forced_rest()
    }

    pub fn set_forced_rest(&mut self, value: bool) {
        self.activation.set_forced_rest(value);
    }

    pub fn resting(&self) -> bool {
        self.activation.resting()
    }

    pub fn set_resting(&mut self, value: bool) {
        self.activation.set_resting(value);
    }

    pub fn definition_snapshot(&self) -> Definition {
        Definition {
            name: Some(self.name.clone()),
            content_id: Some(self.content_id.clone()),
            definition_id: Some(self.definition_id),
            tier: Some(self.tier),
            attack: Some(self.attack),
            counter_attack: Some(self.counter_attack),
            ranged_attack: Some(self.ranged_attack),
            shooting_range: Some(self.shooting_range),
            defence: Some(self.defence),
            ranged_defence: Some(self.ranged_defence),
            resist: Some(self.resist),
            life_base: Some(self.life_base),
            stamina_base: Some(self.stamina_base),
            morale_base: Some(self.morale_base),
            speed: Some(self.speed),
            ammo_base: Some(self.ammo_base),
            flags: Some(self.flags.clone()),
            subtypes: Some(self.subtypes.clone()),
            modifiers: Some(self.modifiers.clone()),
            ..Definition::default()
        }
    }

    pub fn restore_definition(&mut self, snapshot: &Definition) {
        if let Some(value) = &snapshot.name {
            self.name = value.clone();
        }
        if let Some(value) = &snapshot.content_id {
            self.content_id = value.clone();
        }
        if let Some(value) = snapshot.definition_id {
            self.definition_id = value;
        }
        if let Some(value) = snapshot.tier {
            self.tier = value;
        }
        if let Some(value) = snapshot.attack {
            self.attack = value;
        }
        if let Some(value) = snapshot.counter_attack {
            self.counter_attack = value;
        }
        if let Some(value) = snapshot.ranged_attack {
            self.ranged_attack = value;
        }
        if let Some(value) = snapshot.shooting_range {
            self.shooting_range = value;
        }
        if let Some(value) = snapshot.defence {
            self.defence = value;
        }
        if let Some(value) = snapshot.ranged_defence {
            self.ranged_defence = value;
        }
        if let Some(value) = snapshot.resist {
            self.resist = value;
        }
        if let Some(value) = snapshot.life_base {
            self.life_base = value;
        }
        if let Some(value) = snapshot.stamina_base {
            self.stamina_base = value;
        }
        if let Some(value) = snapshot.morale_base {
            self.morale_base = value;
        }
        if let Some(value) = snapshot.speed {
            self.speed = value;
        }
        if let Some(value) = snapshot.ammo_base {
            self.ammo_base = value;
        }
        if let Some(value) = &snapshot.flags {
            self.flags = value.clone();
        }
        if let Some(value) = &snapshot.subtypes {
            self.subtypes = value.clone();
        }
        if let Some(value) = &snapshot.modifiers {
            self.modifiers = value.clone();
        }
    }

    pub fn label(&self) -> String {
        if !self.instance_id.is_empty() && self.instance_id != self.name {
            format!("{}({})", self.name, self.instance_id)
        } else {
            self.name.clone()
        }
    }

    fn modifier_flag(modifier: &Modifier) -> String {
        modifier
            .params
            .get("flag")
            .map(gd_string)
            .unwrap_or_default()
    }

    pub fn has_flag(&self, flag: &str) -> bool {
        if self.flags.contains(flag) {
            return true;
        }
        for modifier in &self.modifiers {
            if modifier.handler == "grant_flag" && Self::modifier_flag(modifier) == flag {
                return true;
            }
        }
        for effect in &self.statuses {
            for modifier in &effect.modifiers {
                if modifier.handler == "grant_flag" && Self::modifier_flag(modifier) == flag {
                    return true;
                }
            }
        }
        false
    }

    pub fn has_modifier_id(&self, ability: i64) -> bool {
        if self.modifiers.iter().any(|m| m.ability == ability) {
            return true;
        }
        self.statuses
            .iter()
            .any(|effect| effect.modifiers.iter().any(|m| m.ability == ability))
    }

    pub fn has_modifier_semantic(&self, query: ModifierSemantic) -> bool {
        if self.modifiers.iter().any(|m| m.has_semantic(query)) {
            return true;
        }
        self.statuses
            .iter()
            .any(|effect| effect.modifiers.iter().any(|m| m.has_semantic(query)))
    }

    pub fn all_flags(&self) -> Vec<String> {
        let mut out = self.flags.clone();
        for modifier in &self.modifiers {
            if modifier.handler == "grant_flag" {
                let flag = Self::modifier_flag(modifier);
                if !flag.is_empty() {
                    out.insert(flag);
                }
            }
        }
        for effect in &self.statuses {
            for modifier in &effect.modifiers {
                if modifier.handler == "grant_flag" {
                    let flag = Self::modifier_flag(modifier);
                    if !flag.is_empty() {
                        out.insert(flag);
                    }
                }
            }
        }
        out.into_iter().collect()
    }

    pub fn set_flag(&mut self, flag: impl Into<String>) {
        self.flags.insert(flag.into());
    }

    pub fn has_subtype(&self, subtype: &str) -> bool {
        self.subtypes.contains(subtype)
    }

    pub fn add_subtype(&mut self, subtype: impl Into<String>) {
        self.subtypes.insert(subtype.into());
    }

    pub fn moved_this_round(&self) -> bool {
        self.steps_this_round() > 0
    }

    pub fn base_attack_for(&self, kind: AttackKind) -> i64 {
        match kind {
            AttackKind::Melee => self.attack,
            AttackKind::Counter => self.counter_attack,
            AttackKind::Ranged => self.ranged_attack,
        }
    }

    pub fn base_defence_for(&self, kind: AttackKind) -> i64 {
        if kind == AttackKind::Ranged {
            self.ranged_defence
        } else {
            self.defence
        }
    }

    pub fn reset_round(&mut self) {
        self.set_steps_this_round(0);
        self.set_action_spent(false);
    }

    pub fn runtime_status_index(&self, ability: i64) -> Option<usize> {
        self.statuses
            .iter()
            .position(|effect| effect.modifiers.iter().any(|m| m.ability == ability))
    }
}
