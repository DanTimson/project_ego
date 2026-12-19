use crate::activation::{EgoActivation, pack_report};
use crate::spatial::EgoSpatial;
use ego_core::activation::Activation;
use ego_core::command::{
    self, ApproachResult, Decision, EarlyDecision, MovePlanResult, MoveResult, RangedCheck,
    Request, RestResult,
};
use ego_core::spatial::{Plan, Spatial};
use ego_core::{Error, Hex};
use godot::prelude::*;

fn hex(v: Vector2i) -> Hex {
    Hex(v.x, v.y)
}

fn vec(Hex(x, y): Hex) -> Vector2i {
    Vector2i::new(x, y)
}

fn ok_value(value: VarDictionary) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set("ok", true);
    out.set("value", &value);
    out
}

fn error_reply(error: Error) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set("ok", false);
    out.set("error", format!("{error:?}").as_str());
    out
}

fn req_bool(request: &VarDictionary, key: &str) -> ego_core::Result<bool> {
    request
        .get(key)
        .ok_or(Error::InvalidRequest)?
        .try_to::<bool>()
        .map_err(|_| Error::InvalidRequest)
}

fn req_i64(request: &VarDictionary, key: &str) -> ego_core::Result<i64> {
    request
        .get(key)
        .ok_or(Error::InvalidRequest)?
        .try_to::<i64>()
        .map_err(|_| Error::InvalidRequest)
}

fn req_vec(request: &VarDictionary, key: &str) -> ego_core::Result<Vector2i> {
    request
        .get(key)
        .ok_or(Error::InvalidRequest)?
        .try_to::<Vector2i>()
        .map_err(|_| Error::InvalidRequest)
}

fn req_string(request: &VarDictionary, key: &str) -> ego_core::Result<String> {
    let value = request
        .get(key)
        .ok_or(Error::InvalidRequest)?
        .try_to::<GString>()
        .map_err(|_| Error::InvalidRequest)?;
    Ok(value.to_string())
}

fn pack_plan(out: &mut VarDictionary, plan: &Plan) {
    let mut path = Array::<Vector2i>::new();
    for &h in &plan.path {
        path.push(vec(h));
    }
    out.set("path", &path.to_variant());
    out.set("cost", plan.cost);
    out.set("stamina_cost", plan.stamina_cost);
    out.set("destination", vec(plan.destination));
    out.set("already_adjacent", plan.already_adjacent);
}

fn pack_plan_slot(out: &mut VarDictionary, plan: Option<&Plan>) {
    if let Some(plan) = plan {
        pack_plan(out, plan);
    } else {
        let path = Array::<Vector2i>::new();
        out.set("path", &path.to_variant());
        out.set("cost", 0i64);
        out.set("stamina_cost", 0i64);
        out.set("destination", Vector2i::new(0, 0));
        out.set("already_adjacent", false);
    }
}

fn preflight_value(decision: Decision) -> VarDictionary {
    let mut out = VarDictionary::new();
    match decision {
        Decision::Accepted { op, plan } => {
            out.set("accepted", true);
            out.set("op", op.code());
            out.set("reason", command::REASON_NONE);
            out.set("distance", 0i64);
            out.set("range", 0i64);
            pack_plan_slot(&mut out, plan.as_ref());
        }
        Decision::Refused { op, reason } => {
            let (distance, range) = reason.detail();
            out.set("accepted", false);
            out.set("op", op.map_or(command::OP_NONE, |value| value.code()));
            out.set("reason", reason.code());
            out.set("distance", distance);
            out.set("range", range);
            pack_plan_slot(&mut out, None);
        }
    }
    out
}

fn pack_early(decision: EarlyDecision) -> VarDictionary {
    let mut out = VarDictionary::new();
    let (complete, accepted, op, reason, distance, range) = match decision {
        EarlyDecision::Refused { op, reason } => {
            let (distance, range) = reason.detail();
            (
                true,
                false,
                op.map_or(command::OP_NONE, |value| value.code()),
                reason.code(),
                distance,
                range,
            )
        }
        EarlyDecision::Accepted { op } => (true, true, op.code(), command::REASON_NONE, 0, 0),
        EarlyDecision::Continue { op } => (false, false, op.code(), command::REASON_NONE, 0, 0),
    };
    out.set("complete", complete);
    out.set("accepted", accepted);
    out.set("op", op);
    out.set("reason", reason);
    out.set("distance", distance);
    out.set("range", range);
    out
}

fn restriction_value(refusal: Option<command::Refusal>) -> VarDictionary {
    let mut out = VarDictionary::new();
    let reason = refusal.map_or(command::REASON_NONE, |value| value.code());
    out.set("accepted", refusal.is_none());
    out.set("reason", reason);
    out.set("distance", 0i64);
    out.set("range", 0i64);
    out
}

fn plan_value(result: MovePlanResult) -> VarDictionary {
    let mut out = VarDictionary::new();
    match result {
        MovePlanResult::Planned(plan) => {
            out.set("accepted", true);
            out.set("reason", command::REASON_NONE);
            pack_plan_slot(&mut out, Some(&plan));
        }
        MovePlanResult::Refused(refusal) => {
            out.set("accepted", false);
            out.set("reason", refusal.code());
            pack_plan_slot(&mut out, None);
        }
    }
    out
}

fn approach_plan_value(plan: Option<Plan>) -> VarDictionary {
    let mut out = VarDictionary::new();
    match plan {
        Some(plan) => {
            out.set("accepted", true);
            out.set("reason", command::REASON_NONE);
            pack_plan_slot(&mut out, Some(&plan));
        }
        None => {
            out.set("accepted", false);
            out.set("reason", command::REASON_TARGET_UNREACHABLE);
            pack_plan_slot(&mut out, None);
        }
    }
    out
}

fn ranged_value(check: RangedCheck) -> VarDictionary {
    let mut out = VarDictionary::new();
    let (reason, distance, range) = match check {
        RangedCheck::Ok => (command::REASON_NONE, 0, 0),
        RangedCheck::OutOfAmmo => (command::REASON_OUT_OF_AMMO, 0, 0),
        RangedCheck::NoRangedAttack => (command::REASON_NO_RANGED_ATTACK, 0, 0),
        RangedCheck::Adjacent => (command::REASON_RANGED_ADJACENT, 0, 0),
        RangedCheck::OutOfRange { distance, range } => {
            (command::REASON_RANGED_OUT_OF_RANGE, distance, range)
        }
    };
    out.set("reason", reason);
    out.set("distance", distance);
    out.set("range", range);
    out
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub(crate) struct EgoCommand {}

#[godot_api]
impl EgoCommand {
    #[func]
    fn preflight(
        spatial: Option<Gd<EgoSpatial>>,
        activation: Option<Gd<EgoActivation>>,
        request: VarDictionary,
    ) -> VarDictionary {
        let op = match req_string(&request, "op") {
            Ok(value) => value,
            Err(error) => return error_reply(error),
        };
        let empty_spatial = Spatial::empty();
        let empty_activation = Activation::new();
        let spatial_guard = spatial.as_ref().map(|value| value.bind());
        let activation_guard = activation.as_ref().map(|value| value.bind());
        let spatial_ref = spatial_guard
            .as_ref()
            .map_or(&empty_spatial, |guard| &guard.inner);
        let activation_ref = activation_guard
            .as_ref()
            .map_or(&empty_activation, |guard| &guard.inner);
        let result = (|| -> ego_core::Result<Decision> {
            let decoded = Request {
                op: op.as_str(),
                construction_failed: req_bool(&request, "construction_failed")?,
                halted: req_bool(&request, "halted")?,
                actor_present: req_bool(&request, "actor_present")?,
                actor_alive: req_bool(&request, "actor_alive")?,
                actor_active_side: req_bool(&request, "actor_active_side")?,
                target_present: req_bool(&request, "target_present")?,
                target_alive: req_bool(&request, "target_alive")?,
                target_same_side: req_bool(&request, "target_same_side")?,
                move_restricted: req_bool(&request, "move_restricted")?,
                melee_restricted: req_bool(&request, "melee_restricted")?,
                ranged_restricted: req_bool(&request, "ranged_restricted")?,
                action_ok: req_bool(&request, "action_ok")?,
                destination: if req_bool(&request, "destination_valid")? {
                    Some(hex(req_vec(&request, "destination")?))
                } else {
                    None
                },
                actor_pos: hex(req_vec(&request, "actor_pos")?),
                target_pos: hex(req_vec(&request, "target_pos")?),
                shooting_range: req_i64(&request, "shooting_range")?,
            };
            command::preflight(spatial_ref, activation_ref, &decoded)
        })();
        match result {
            Ok(decision) => ok_value(preflight_value(decision)),
            Err(error) => error_reply(error),
        }
    }

    #[func]
    fn preflight_early(
        activation: Option<Gd<EgoActivation>>,
        request: VarDictionary,
    ) -> VarDictionary {
        let op = match req_string(&request, "op") {
            Ok(value) => value,
            Err(error) => return error_reply(error),
        };
        let empty_activation = Activation::new();
        let activation_guard = activation.as_ref().map(|value| value.bind());
        let activation_ref = activation_guard
            .as_ref()
            .map_or(&empty_activation, |guard| &guard.inner);
        let result = (|| -> ego_core::Result<EarlyDecision> {
            let decoded = Request {
                op: op.as_str(),
                construction_failed: req_bool(&request, "construction_failed")?,
                halted: req_bool(&request, "halted")?,
                actor_present: req_bool(&request, "actor_present")?,
                actor_alive: req_bool(&request, "actor_alive")?,
                actor_active_side: req_bool(&request, "actor_active_side")?,
                ..Request::new(op.as_str())
            };
            command::preflight_early(activation_ref, &decoded)
        })();
        match result {
            Ok(decision) => ok_value(pack_early(decision)),
            Err(error) => error_reply(error),
        }
    }

    #[func]
    fn preflight_restriction(request: VarDictionary) -> VarDictionary {
        let op = match req_string(&request, "op") {
            Ok(value) => value,
            Err(error) => return error_reply(error),
        };
        let result = (|| -> ego_core::Result<Option<command::Refusal>> {
            command::preflight_restriction(
                op.as_str(),
                req_bool(&request, "move_restricted")?,
                req_bool(&request, "melee_restricted")?,
                req_bool(&request, "ranged_restricted")?,
            )
        })();
        match result {
            Ok(refusal) => ok_value(restriction_value(refusal)),
            Err(error) => error_reply(error),
        }
    }

    #[func]
    fn move_plan(
        spatial: Gd<EgoSpatial>,
        activation: Gd<EgoActivation>,
        start: Vector2i,
        goal: Vector2i,
        restricted: bool,
    ) -> VarDictionary {
        let spatial_guard = spatial.bind();
        let activation_guard = activation.bind();
        match command::plan_move(
            &spatial_guard.inner,
            &activation_guard.inner,
            hex(start),
            hex(goal),
            restricted,
        ) {
            Ok(result) => ok_value(plan_value(result)),
            Err(error) => error_reply(error),
        }
    }

    #[func]
    fn approach_plan(
        spatial: Gd<EgoSpatial>,
        activation: Gd<EgoActivation>,
        start: Vector2i,
        target: Vector2i,
    ) -> VarDictionary {
        let spatial_guard = spatial.bind();
        let activation_guard = activation.bind();
        match command::plan_approach(
            &spatial_guard.inner,
            &activation_guard.inner,
            hex(start),
            hex(target),
        ) {
            Ok(plan) => ok_value(approach_plan_value(plan)),
            Err(error) => error_reply(error),
        }
    }

    #[func]
    fn ranged_check(
        spatial: Gd<EgoSpatial>,
        activation: Gd<EgoActivation>,
        actor_pos: Vector2i,
        target_pos: Vector2i,
        shooting_range: i64,
        check_ammo: bool,
        check_positive_range: bool,
    ) -> VarDictionary {
        let spatial_guard = spatial.bind();
        let activation_guard = activation.bind();
        let check = command::ranged_check(
            &spatial_guard.inner,
            &activation_guard.inner,
            hex(actor_pos),
            hex(target_pos),
            shooting_range,
            check_ammo,
            check_positive_range,
        );
        ok_value(ranged_value(check))
    }

    #[func]
    fn execute_move(
        mut spatial: Gd<EgoSpatial>,
        mut activation: Gd<EgoActivation>,
        start: Vector2i,
        goal: Vector2i,
        expected_token: i64,
        restricted: bool,
        suppressed: bool,
    ) -> VarDictionary {
        let result = {
            let mut spatial_guard = spatial.bind_mut();
            let mut activation_guard = activation.bind_mut();
            command::execute_move(
                &mut spatial_guard.inner,
                &mut activation_guard.inner,
                hex(start),
                hex(goal),
                expected_token,
                restricted,
                suppressed,
            )
        };
        match result {
            Ok(MoveResult::Refused(refusal)) => {
                let mut value = VarDictionary::new();
                value.set("status", 0i64);
                value.set("reason", refusal.code());
                pack_plan_slot(&mut value, None);
                ok_value(value)
            }
            Ok(MoveResult::Committed { plan, report }) => {
                let mut value = VarDictionary::new();
                value.set("status", 1i64);
                value.set("reason", command::REASON_NONE);
                pack_plan_slot(&mut value, Some(&plan));
                let packed = pack_report(report);
                value.set("report", &packed);
                ok_value(value)
            }
            Err(error) => error_reply(error),
        }
    }

    #[func]
    fn execute_approach(
        mut spatial: Gd<EgoSpatial>,
        mut activation: Gd<EgoActivation>,
        start: Vector2i,
        target: Vector2i,
        expected_token: i64,
        suppressed: bool,
    ) -> VarDictionary {
        let result = {
            let mut spatial_guard = spatial.bind_mut();
            let mut activation_guard = activation.bind_mut();
            command::execute_approach(
                &mut spatial_guard.inner,
                &mut activation_guard.inner,
                hex(start),
                hex(target),
                expected_token,
                suppressed,
            )
        };
        match result {
            Ok(ApproachResult::Refused) => {
                let mut value = VarDictionary::new();
                value.set("status", 0i64);
                value.set("reason", command::REASON_TARGET_UNREACHABLE);
                pack_plan_slot(&mut value, None);
                ok_value(value)
            }
            Ok(ApproachResult::AlreadyAdjacent) => {
                let mut value = VarDictionary::new();
                value.set("status", 2i64);
                value.set("reason", command::REASON_NONE);
                let adjacent = Plan {
                    cost: 0,
                    stamina_cost: 0,
                    destination: hex(target),
                    path: Vec::new(),
                    already_adjacent: true,
                };
                pack_plan_slot(&mut value, Some(&adjacent));
                ok_value(value)
            }
            Ok(ApproachResult::Committed { plan, report }) => {
                let mut value = VarDictionary::new();
                value.set("status", 1i64);
                value.set("reason", command::REASON_NONE);
                pack_plan_slot(&mut value, Some(&plan));
                let packed = pack_report(report);
                value.set("report", &packed);
                ok_value(value)
            }
            Err(error) => error_reply(error),
        }
    }

    #[func]
    fn execute_rest(
        mut activation: Gd<EgoActivation>,
        stamina_base: i64,
        stamina_recovery: i64,
        zud: bool,
    ) -> VarDictionary {
        let result = {
            let mut activation_guard = activation.bind_mut();
            command::execute_rest(
                &mut activation_guard.inner,
                stamina_base,
                stamina_recovery,
                zud,
            )
        };
        match result {
            Ok(RestResult::Refused) => {
                let mut value = VarDictionary::new();
                value.set("status", 0i64);
                value.set("reason", command::REASON_ALREADY_ACTED);
                ok_value(value)
            }
            Ok(RestResult::Committed(report)) => {
                let mut value = VarDictionary::new();
                value.set("status", 1i64);
                value.set("reason", command::REASON_NONE);
                let packed = pack_report(report);
                value.set("report", &packed);
                ok_value(value)
            }
            Err(error) => error_reply(error),
        }
    }
}
