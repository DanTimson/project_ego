use ego_core::{
    self as core_sim, Error,
    activation::{self as act, Activation, RefreshInput, Report},
};
use godot::prelude::*;

fn limiter_string_key(key: &Variant) -> Option<String> {
    match key.get_type() {
        VariantType::STRING_NAME => key
            .try_to::<StringName>()
            .ok()
            .map(|value| value.to_string()),
        VariantType::STRING => key.try_to::<GString>().ok().map(|value| value.to_string()),
        _ => None,
    }
}

fn limiter_keys(view: &VarDictionary) -> Vec<String> {
    view.keys_shared()
        .filter_map(|key| limiter_string_key(&key))
        .collect()
}

fn find_string_key(view: &VarDictionary, source: &str) -> Option<Variant> {
    view.keys_shared()
        .find(|key| limiter_string_key(key).as_deref() == Some(source))
}

pub(crate) fn pack_report(report: Report) -> VarDictionary {
    let mut facts = PackedInt64Array::new();
    for fact in report.facts {
        facts.push(fact.kind as i64);
        facts.push(fact.a);
        facts.push(fact.b);
        facts.push(fact.c);
        facts.push(fact.d);
    }
    let mut out = VarDictionary::new();
    out.set("op", i64::from(report.op));
    out.set("label", i64::from(report.label));
    out.set("base", report.base);
    out.set("value", report.value);
    out.set("flag", report.flag);
    out.set("facts", &facts);
    out
}

fn pack_reply(result: core_sim::Result<Report>) -> VarDictionary {
    match result {
        Ok(report) => {
            let value = pack_report(report);
            let mut out = VarDictionary::new();
            out.set("ok", true);
            out.set("value", &value);
            out
        }
        Err(e) => {
            let mut out = VarDictionary::new();
            out.set("ok", false);
            out.set("error", format!("{e:?}").as_str());
            out
        }
    }
}
fn value_reply<T: ToGodot>(result: core_sim::Result<T>) -> VarDictionary {
    match result {
        Ok(value) => {
            let mut out = VarDictionary::new();
            out.set("ok", true);
            out.set("value", &value.to_variant());
            out
        }
        Err(e) => {
            let mut out = VarDictionary::new();
            out.set("ok", false);
            out.set("error", format!("{e:?}").as_str());
            out
        }
    }
}
struct RoundInputs {
    speed: i64,
    contribution: i64,
    stamina_base: i64,
    stamina_recovery: i64,
    zud: bool,
}
impl RoundInputs {
    fn refresh(&self) -> RefreshInput {
        RefreshInput {
            speed: self.speed,
            contribution: self.contribution,
            stamina_base: self.stamina_base,
            stamina_recovery: self.stamina_recovery,
            zud: self.zud,
        }
    }
}
fn round_inputs(inputs: &PackedInt64Array) -> core_sim::Result<RoundInputs> {
    let data = inputs.as_slice();
    if data.len() != 5 {
        return Err(Error::InvalidRequest);
    }
    let zud = match data[4] {
        0 => false,
        1 => true,
        _ => return Err(Error::InvalidRequest),
    };
    Ok(RoundInputs {
        speed: data[0],
        contribution: data[1],
        stamina_base: data[2],
        stamina_recovery: data[3],
        zud,
    })
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub(crate) struct EgoActivation {
    pub(crate) inner: Activation,
    /// The single live, order-preserving limiter key store. `inner` keeps its
    /// limiter vector empty between bridge calls.
    #[init(val = VarDictionary::new())]
    limiters: VarDictionary,
}

impl EgoActivation {
    fn limiter_keys(&self) -> Vec<String> {
        limiter_keys(&self.limiters)
    }

    /// Ephemeral hydrated activation for limiter-sensitive core operations.
    fn hydrated(&self) -> Activation {
        let mut activation = self.inner.clone();
        activation.replace_limiters(self.limiter_keys());
        activation.clear_limiters_cleared();
        activation
    }

    /// Adopt a staged activation: replace scalar fields, leave `inner`'s
    /// limiter vector empty, and apply only limiter changes to the live
    /// dictionary without rebuilding its entries, values, key types or order.
    fn adopt_staged(&mut self, mut staged: Activation) {
        let cleared = staged.limiters_cleared();
        let keys = staged.limiters().to_vec();
        staged.replace_limiters(Vec::new());
        staged.clear_limiters_cleared();
        self.inner = staged;
        if cleared {
            self.limiters.clear();
        } else {
            for source in keys {
                let key = StringName::from(source.as_str());
                if !self.limiters.contains_key(&key) {
                    self.limiters.set(&key, true);
                }
            }
        }
    }

    fn staged_limiters<T>(
        &mut self,
        action: impl FnOnce(&mut Activation) -> core_sim::Result<T>,
    ) -> core_sim::Result<T> {
        let mut staged = self.hydrated();
        let result = action(&mut staged);
        if result.is_ok() {
            self.adopt_staged(staged);
        }
        result
    }

    /// Clone this activation with its limiter keys hydrated for staging in a
    /// native schedule transaction. The backing dictionary is untouched.
    pub(crate) fn clone_hydrated(&self) -> Activation {
        self.hydrated()
    }

    /// Commit one staged activation from a successful native schedule mutation
    /// into this unit and its live dictionary, preserving dictionary aliases.
    pub(crate) fn commit_staged(&mut self, staged: Activation) {
        self.adopt_staged(staged);
    }
}

#[godot_api]
impl EgoActivation {
    #[func]
    fn get_movement_remaining(&self) -> i64 {
        self.inner.movement_remaining()
    }
    #[func]
    fn set_movement_remaining(&mut self, value: i64) {
        self.inner.set_movement_remaining(value);
    }
    #[func]
    fn get_steps_this_round(&self) -> i64 {
        self.inner.steps_this_round()
    }
    #[func]
    fn set_steps_this_round(&mut self, value: i64) {
        self.inner.set_steps_this_round(value);
    }
    #[func]
    fn get_action_spent(&self) -> bool {
        self.inner.action_spent()
    }
    #[func]
    fn set_action_spent(&mut self, value: bool) {
        self.inner.set_action_spent(value);
    }
    #[func]
    fn get_stamina(&self) -> i64 {
        self.inner.stamina()
    }
    #[func]
    fn set_stamina(&mut self, value: i64) {
        self.inner.set_stamina(value);
    }
    #[func]
    fn get_forced_rest(&self) -> bool {
        self.inner.forced_rest()
    }
    #[func]
    fn set_forced_rest(&mut self, value: bool) {
        self.inner.set_forced_rest(value);
    }
    #[func]
    fn get_resting(&self) -> bool {
        self.inner.resting()
    }
    #[func]
    fn set_resting(&mut self, value: bool) {
        self.inner.set_resting(value);
    }
    #[func]
    fn get_ammo(&self) -> i64 {
        self.inner.ammo()
    }
    #[func]
    fn set_ammo(&mut self, value: i64) {
        self.inner.set_ammo(value);
    }
    #[func]
    fn limiter_snapshot(&mut self) -> VarDictionary {
        self.limiters.duplicate_deep()
    }
    #[func]
    fn limiter_view(&mut self) -> VarDictionary {
        self.limiters.clone()
    }
    #[func]
    fn replace_limiter_view(&mut self, view: VarDictionary) {
        self.inner.replace_limiters(Vec::new());
        self.inner.clear_limiters_cleared();
        self.limiters = view;
    }
    #[func]
    fn assign(&mut self, other: Gd<EgoActivation>) {
        let (staged, source_cleared, entries) = {
            let other_ref = other.bind();
            let mut staged = other_ref.inner.clone();
            let source_cleared = staged.limiters_cleared();
            staged.replace_limiters(Vec::new());
            staged.clear_limiters_cleared();
            let entries: Vec<(Variant, Variant)> = other_ref.limiters.iter_shared().collect();
            (staged, source_cleared, entries)
        };
        self.inner = staged;
        if source_cleared {
            self.limiters.clear();
        }
        for (key, value) in entries {
            if !self.limiters.contains_key(&key) {
                self.limiters.set(&key, &value);
            }
        }
    }
    #[func]
    fn may_trigger_once(&mut self, source: GString) -> VarDictionary {
        let staged = self.hydrated();
        value_reply(staged.may_trigger_once(&source.to_string()))
    }
    #[func]
    fn mark_triggered(&mut self, source: GString) -> VarDictionary {
        let source = source.to_string();
        let result = {
            let mut staged = self.hydrated();
            staged.mark_triggered(&source)
        };
        match result {
            Ok(()) => {
                if let Some(existing) = find_string_key(&self.limiters, &source) {
                    self.limiters.set(&existing, true);
                } else {
                    let key = StringName::from(source.as_str());
                    self.limiters.set(&key, true);
                }
                value_reply(Ok::<bool, Error>(true))
            }
            Err(error) => value_reply(Err::<bool, Error>(error)),
        }
    }
    #[func]
    fn effective_speed(&self, speed: i64, contribution: i64) -> VarDictionary {
        pack_reply(self.inner.effective_speed(speed, contribution))
    }
    #[func]
    fn begin_round(&mut self, inputs: PackedInt64Array) -> VarDictionary {
        let r = match round_inputs(&inputs) {
            Ok(r) => r,
            Err(e) => return pack_reply(Err(e)),
        };
        pack_reply(self.staged_limiters(|inner| {
            inner.begin_round(
                r.speed,
                r.contribution,
                r.stamina_base,
                r.stamina_recovery,
                r.zud,
            )
        }))
    }
    #[func]
    fn refresh_for_extra_turn(
        &mut self,
        inputs: PackedInt64Array,
        fire_round_start: bool,
        reset_steps: bool,
    ) -> VarDictionary {
        let r = match round_inputs(&inputs) {
            Ok(r) => r,
            Err(e) => return pack_reply(Err(e)),
        };
        pack_reply(self.staged_limiters(|inner| {
            inner.refresh_for_extra_turn(r.refresh(), fire_round_start, reset_steps)
        }))
    }
    #[func]
    fn grant_extra_turn(
        &mut self,
        alive: bool,
        source: GString,
        once_per_round: bool,
        fire_round_start: bool,
        reset_steps: bool,
        inputs: PackedInt64Array,
    ) -> VarDictionary {
        let source = source.to_string();
        let r = match round_inputs(&inputs) {
            Ok(r) => r,
            Err(e) => return pack_reply(Err(e)),
        };
        pack_reply(self.staged_limiters(|inner| {
            inner.grant_extra_turn(
                alive,
                &source,
                once_per_round,
                fire_round_start,
                reset_steps,
                r.refresh(),
            )
        }))
    }
    #[func]
    fn can_move(&self, tiles: i64, restricted: bool) -> i64 {
        i64::from(self.inner.can_move(tiles, restricted))
    }
    #[func]
    fn spend_move(&mut self, cost: i64, stamina_cost: i64, suppressed: bool) -> VarDictionary {
        pack_reply(self.inner.spend_move(cost, stamina_cost, suppressed))
    }
    #[func]
    fn attack_stamina_cost(&self, speed: i64) -> VarDictionary {
        value_reply(self.inner.attack_stamina_cost(speed))
    }
    #[func]
    fn spend_attack(
        &mut self,
        speed: i64,
        contribution: i64,
        ranged: bool,
        suppressed: bool,
    ) -> VarDictionary {
        pack_reply(
            self.inner
                .spend_attack(speed, contribution, ranged, suppressed),
        )
    }
    #[func]
    fn rest(&mut self, stamina_base: i64, stamina_recovery: i64, zud: bool) -> VarDictionary {
        pack_reply(self.inner.rest(stamina_base, stamina_recovery, zud))
    }
    #[func]
    fn has_resources(&self, alive: bool) -> bool {
        self.inner.has_resources(alive)
    }
}

#[allow(dead_code)]
fn _keep_act_import() -> u8 {
    act::OP_REST
}
