use ego_core::battle::Battle;
use ego_core::bridge::ExactValue;
use godot::prelude::*;

use crate::exact;

fn exact_reply(result: std::result::Result<ExactValue, String>) -> VarDictionary {
    match result {
        Ok(value) => {
            let typed = exact::to_variant(&value);
            vdict! { "ok" => true, "value" => &typed }
        }
        Err(error) => vdict! { "ok" => false, "error" => error.as_str() },
    }
}

/// The single native owned tactical state, exposed to GDScript through exact
/// typed Variants: integers remain signed 64-bit `int` values and invalid
/// types/ranges are rejected transactionally.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub(crate) struct EgoBattle {
    #[init(val = Battle::default())]
    inner: Battle,
}

#[godot_api]
impl EgoBattle {
    #[func]
    fn build(&mut self, spec: Variant) -> VarDictionary {
        let exact = match exact::from_variant(&spec) {
            Ok(value) => value,
            Err(error) => return vdict! { "ok" => false, "error" => error.as_str() },
        };
        match Battle::build_from_exact(&exact) {
            Ok(battle) => {
                let construction_error = battle.construction_error.clone();
                let profile = battle.profile.clone();
                let name = battle.name.clone();
                let seed = battle.seed;
                self.inner = battle;
                vdict! {
                    "ok" => true,
                    "construction_error" => construction_error.as_str(),
                    "profile" => profile.as_str(),
                    "name" => name.as_str(),
                    "seed" => seed,
                }
            }
            Err(error) => vdict! { "ok" => false, "error" => error.as_str() },
        }
    }

    #[func]
    fn begin_battle(&mut self) -> VarDictionary {
        match self.inner.begin_battle_typed() {
            Ok(()) => vdict! { "ok" => true },
            Err(error) => vdict! { "ok" => false, "error" => error.as_str() },
        }
    }

    #[func]
    fn run(&mut self, commands: Variant) -> VarDictionary {
        let exact = match exact::from_variant(&commands) {
            Ok(value) => value,
            Err(error) => return vdict! { "ok" => false, "error" => error.as_str() },
        };
        exact_reply(self.inner.run_typed(&exact))
    }

    #[func]
    fn query_command(&self, command: Variant) -> VarDictionary {
        let exact = match exact::from_variant(&command) {
            Ok(value) => value,
            Err(error) => return vdict! { "ok" => false, "error" => error.as_str() },
        };
        exact_reply(self.inner.query_command_typed(&exact))
    }

    #[func]
    fn execute_command(&mut self, command: Variant) -> VarDictionary {
        let exact = match exact::from_variant(&command) {
            Ok(value) => value,
            Err(error) => return vdict! { "ok" => false, "error" => error.as_str() },
        };
        exact_reply(self.inner.execute_command_typed(&exact))
    }

    #[func]
    fn final_state(&self) -> Variant {
        match self.inner.final_state_typed() {
            Ok(value) => exact::to_variant(&value),
            Err(error) => {
                godot_error!("final_state conversion failed: {error}");
                Variant::from(VarDictionary::new())
            }
        }
    }

    #[func]
    fn projection(&self, cursor: i64) -> VarDictionary {
        exact_reply(ExactValue::from_json(
            &self.inner.projection(cursor.max(0) as usize),
        ))
    }

    #[func]
    fn project_legacy(&self, mut reader: Gd<crate::EgoLegacy>, cursor: i64) -> i64 {
        if let ego_core::rules::RngRuntime::Legacy(source) = &self.inner.rng {
            source.project_into(&mut reader.bind_mut().inner, cursor.max(0) as usize) as i64
        } else {
            0
        }
    }

    #[func]
    fn attack_preview(&self, id: GString, kind: i64) -> f64 {
        ego_core::combatant::AttackKind::from_code(kind)
            .and_then(|k| self.inner.attack_preview(&id.to_string(), k))
            .unwrap_or_default()
    }

    #[func]
    fn restriction_reason(&self, id: GString, capability: i64) -> GString {
        GString::from(self.inner.restriction(&id.to_string(), capability).as_str())
    }

    #[func]
    fn display_flags(&self, id: GString) -> PackedStringArray {
        let Some(unit) = self.inner.unit(&id.to_string()) else {
            return PackedStringArray::new();
        };
        unit.all_flags()
            .iter()
            .map(|name| GString::from(name.as_str()))
            .collect()
    }

    #[func]
    fn roster(&self, side: i64, selectable: bool) -> PackedStringArray {
        let ids = if selectable {
            self.inner.activatable(side)
        } else {
            self.inner.living(side)
        };
        ids.iter().map(|id| GString::from(id.as_str())).collect()
    }

    #[func]
    fn environment_modifiers(&self, id: GString) -> VarArray {
        let mut out = VarArray::new();
        for modifier in self.inner.environment_modifiers(&id.to_string()) {
            if let Ok(value) = ExactValue::from_json(&modifier.to_definition_json()) {
                out.push(&exact::to_variant(&value));
            }
        }
        out
    }

    #[func]
    fn movement_plan(&self, id: GString, col: i64, row: i64) -> VarDictionary {
        exact_reply(ExactValue::from_json(&self.inner.movement_plan(
            &id.to_string(),
            col,
            row,
        )))
    }

    #[func]
    fn snapshot(&self) -> Variant {
        match self.inner.snapshot_typed() {
            Ok(value) => exact::to_variant(&value),
            Err(error) => {
                godot_error!("snapshot conversion failed: {error}");
                Variant::from(VarDictionary::new())
            }
        }
    }

    #[func]
    fn restore(&mut self, snapshot: Variant) -> VarDictionary {
        let exact = match exact::from_variant(&snapshot) {
            Ok(value) => value,
            Err(error) => return vdict! { "ok" => false, "error" => error.as_str() },
        };
        match self.inner.restore_from_exact(&exact) {
            Ok(()) => vdict! { "ok" => true },
            Err(error) => vdict! { "ok" => false, "error" => error.as_str() },
        }
    }

    #[func]
    fn log(&self) -> Variant {
        let mut array = VarArray::new();
        for line in &self.inner.log {
            array.push(&Variant::from(GString::from(line.as_str())));
        }
        array.to_variant()
    }

    #[func]
    fn enable_battle_facts(&mut self) -> bool {
        self.inner.enable_battle_facts()
    }

    #[func]
    fn battle_facts(&self) -> Variant {
        match self.inner.battle_facts_typed() {
            Ok(value) => exact::to_variant(&value),
            Err(error) => {
                godot_error!("battle_facts conversion failed: {error}");
                Variant::from(VarDictionary::new())
            }
        }
    }

    #[func]
    fn enable_rng_trace(&mut self, on: bool) {
        self.inner.enable_rng_trace(on);
    }

    #[func]
    fn ai_choose_command(&self, side_id: i64) -> Variant {
        match self.inner.ai_choose_command_typed(side_id) {
            Ok(value) => exact::to_variant(&value),
            Err(error) => {
                godot_error!("ai_choose_command conversion failed: {error}");
                Variant::from(VarDictionary::new())
            }
        }
    }

    #[func]
    fn action_binding(&self) -> Variant {
        match self.inner.action_binding_typed() {
            Ok(value) => exact::to_variant(&value),
            Err(error) => {
                godot_error!("action_binding conversion failed: {error}");
                Variant::from(VarDictionary::new())
            }
        }
    }

    #[func]
    fn has_unit_action(&self, unit_id: GString, action_id: GString) -> bool {
        self.inner
            .has_unit_action(&unit_id.to_string(), &action_id.to_string())
    }

    #[func]
    fn ai_run_phase(&mut self) -> Variant {
        match self.inner.ai_run_phase_typed() {
            Ok(value) => exact::to_variant(&value),
            Err(error) => {
                godot_error!("ai_run_phase conversion failed: {error}");
                Variant::from(VarDictionary::new())
            }
        }
    }

    #[func]
    fn construction_error(&self) -> GString {
        GString::from(self.inner.construction_error.as_str())
    }

    #[func]
    fn profile(&self) -> GString {
        GString::from(self.inner.profile.as_str())
    }

    #[func]
    fn runtime_error(&self) -> GString {
        GString::from(self.inner.runtime_error.as_str())
    }

    #[func]
    fn name(&self) -> GString {
        GString::from(self.inner.name.as_str())
    }

    #[func]
    fn seed(&self) -> i64 {
        self.inner.seed
    }

    #[func]
    fn round_number(&self) -> i64 {
        self.inner.round_number()
    }

    #[func]
    fn active_side(&self) -> i64 {
        self.inner.active_side()
    }

    #[func]
    fn battle_over(&self) -> bool {
        self.inner.battle_over()
    }

    #[func]
    fn winning_side(&self) -> i64 {
        self.inner.winning_side()
    }

    #[func]
    fn setup_opening_restriction(&mut self, unit_id: GString, effect: Variant) -> VarDictionary {
        let exact = match exact::from_variant(&effect) {
            Ok(value) => value,
            Err(error) => return vdict! { "ok" => false, "error" => error.as_str() },
        };
        let json = match exact.to_json() {
            Ok(value) => value,
            Err(error) => return vdict! { "ok" => false, "error" => error.as_str() },
        };
        let status = match ego_core::status::Status::from_dict(&json) {
            Ok(status) => status,
            Err(error) => return vdict! { "ok" => false, "error" => error.as_str() },
        };
        let error = self
            .inner
            .setup_opening_restriction(unit_id.to_string().as_str(), status);
        vdict! { "ok" => error.is_empty(), "error" => error.as_str() }
    }

    #[func]
    fn opening_restriction_description(&self, unit_id: GString) -> GString {
        GString::from(
            self.inner
                .opening_restriction_description(unit_id.to_string().as_str())
                .as_str(),
        )
    }
}
