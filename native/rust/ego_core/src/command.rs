use crate::activation::{Activation, REFUSAL_RESTRICTED, Report};
use crate::spatial::{Plan, Spatial};
use crate::{Error, Hex, Result};

// Reason codes are the stable bridge contract: GD maps them to human-facing
// text. `REASON_NONE` means the command preflight accepted.
pub const REASON_NONE: i64 = 0;
pub const REASON_CONSTRUCTION_FAILED: i64 = 1;
pub const REASON_HALTED: i64 = 2;
pub const REASON_UNKNOWN_COMMAND: i64 = 3;
pub const REASON_UNKNOWN_UNIT: i64 = 4;
pub const REASON_ACTOR_DOWN: i64 = 5;
pub const REASON_NOT_ACTIVE_SIDE: i64 = 6;
pub const REASON_ALREADY_ACTED: i64 = 7;
pub const REASON_NO_RESOURCES: i64 = 8;
pub const REASON_RESTRICTED_MOVE_COMMAND: i64 = 9;
pub const REASON_RESTRICTED_MELEE: i64 = 10;
pub const REASON_RESTRICTED_RANGED: i64 = 11;
pub const REASON_ACTION_REJECTED: i64 = 12;
pub const REASON_MALFORMED_DESTINATION: i64 = 13;
pub const REASON_MOVE_RESTRICTED: i64 = 14;
pub const REASON_CANNOT_REACH: i64 = 15;
pub const REASON_LACKS_MOVEMENT: i64 = 16;
pub const REASON_UNKNOWN_TARGET: i64 = 17;
pub const REASON_TARGET_DOWN: i64 = 18;
pub const REASON_SAME_SIDE_TARGET: i64 = 19;
pub const REASON_TARGET_UNREACHABLE: i64 = 20;
pub const REASON_OUT_OF_AMMO: i64 = 21;
pub const REASON_NO_RANGED_ATTACK: i64 = 22;
pub const REASON_RANGED_ADJACENT: i64 = 23;
pub const REASON_RANGED_OUT_OF_RANGE: i64 = 24;

pub const OP_NONE: i64 = 0;
pub const OP_MOVE: i64 = 1;
pub const OP_ATTACK: i64 = 2;
pub const OP_SHOOT: i64 = 3;
pub const OP_REST: i64 = 4;
pub const OP_ACTION: i64 = 5;
pub const OP_END_PHASE: i64 = 6;
pub const OP_EXTRA_TURN: i64 = 7;

/// GD's missing-unit sentinel coordinate (`Battlefield._BIG`); request
/// callers pass it when no unit position was found.
pub const NO_POS: Hex = Hex(1 << 30, 1 << 30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Move,
    Attack,
    Shoot,
    Rest,
    Action,
    ExtraTurn,
    EndPhase,
}

impl Op {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "move" => Some(Self::Move),
            "attack" => Some(Self::Attack),
            "shoot" => Some(Self::Shoot),
            "rest" => Some(Self::Rest),
            "action" => Some(Self::Action),
            "end_phase" => Some(Self::EndPhase),
            "extra_turn" => Some(Self::ExtraTurn),
            _ => None,
        }
    }

    pub fn code(self) -> i64 {
        match self {
            Self::Move => OP_MOVE,
            Self::Attack => OP_ATTACK,
            Self::Shoot => OP_SHOOT,
            Self::Rest => OP_REST,
            Self::Action => OP_ACTION,
            Self::EndPhase => OP_END_PHASE,
            Self::ExtraTurn => OP_EXTRA_TURN,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    ConstructionFailed,
    Halted,
    UnknownCommand,
    UnknownUnit,
    ActorDown,
    NotActiveSide,
    AlreadyActed,
    NoResources,
    RestrictedMoveCommand,
    RestrictedMelee,
    RestrictedRanged,
    ActionRejected,
    MalformedDestination,
    MoveRestricted,
    CannotReach,
    LacksMovement,
    UnknownTarget,
    TargetDown,
    SameSideTarget,
    TargetUnreachable,
    OutOfAmmo,
    NoRangedAttack,
    RangedAdjacent,
    RangedOutOfRange { distance: i64, range: i64 },
}

impl Refusal {
    pub fn code(self) -> i64 {
        match self {
            Self::ConstructionFailed => REASON_CONSTRUCTION_FAILED,
            Self::Halted => REASON_HALTED,
            Self::UnknownCommand => REASON_UNKNOWN_COMMAND,
            Self::UnknownUnit => REASON_UNKNOWN_UNIT,
            Self::ActorDown => REASON_ACTOR_DOWN,
            Self::NotActiveSide => REASON_NOT_ACTIVE_SIDE,
            Self::AlreadyActed => REASON_ALREADY_ACTED,
            Self::NoResources => REASON_NO_RESOURCES,
            Self::RestrictedMoveCommand => REASON_RESTRICTED_MOVE_COMMAND,
            Self::RestrictedMelee => REASON_RESTRICTED_MELEE,
            Self::RestrictedRanged => REASON_RESTRICTED_RANGED,
            Self::ActionRejected => REASON_ACTION_REJECTED,
            Self::MalformedDestination => REASON_MALFORMED_DESTINATION,
            Self::MoveRestricted => REASON_MOVE_RESTRICTED,
            Self::CannotReach => REASON_CANNOT_REACH,
            Self::LacksMovement => REASON_LACKS_MOVEMENT,
            Self::UnknownTarget => REASON_UNKNOWN_TARGET,
            Self::TargetDown => REASON_TARGET_DOWN,
            Self::SameSideTarget => REASON_SAME_SIDE_TARGET,
            Self::TargetUnreachable => REASON_TARGET_UNREACHABLE,
            Self::OutOfAmmo => REASON_OUT_OF_AMMO,
            Self::NoRangedAttack => REASON_NO_RANGED_ATTACK,
            Self::RangedAdjacent => REASON_RANGED_ADJACENT,
            Self::RangedOutOfRange { .. } => REASON_RANGED_OUT_OF_RANGE,
        }
    }

    pub fn detail(self) -> (i64, i64) {
        match self {
            Self::RangedOutOfRange { distance, range } => (distance, range),
            _ => (0, 0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveRefusal {
    Restricted,
    CannotReach,
    LacksMovement,
}

impl MoveRefusal {
    pub fn as_refusal(self) -> Refusal {
        match self {
            Self::Restricted => Refusal::MoveRestricted,
            Self::CannotReach => Refusal::CannotReach,
            Self::LacksMovement => Refusal::LacksMovement,
        }
    }

    pub fn code(self) -> i64 {
        self.as_refusal().code()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MovePlanResult {
    Planned(Plan),
    Refused(MoveRefusal),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Accepted { op: Op, plan: Option<Plan> },
    Refused { op: Option<Op>, reason: Refusal },
}

// A private-packet request from the bridge. All identities and rules resolved
// by GD (action recipe check, capability restriction reasons, alive/side
// ownership) are explicit inputs; no provider call happens in native.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    pub op: &'a str,
    pub construction_failed: bool,
    pub halted: bool,
    pub actor_present: bool,
    pub actor_alive: bool,
    pub actor_active_side: bool,
    pub target_present: bool,
    pub target_alive: bool,
    pub target_same_side: bool,
    pub move_restricted: bool,
    pub melee_restricted: bool,
    pub ranged_restricted: bool,
    pub action_ok: bool,
    pub destination: Option<Hex>,
    pub actor_pos: Hex,
    pub target_pos: Hex,
    pub shooting_range: i64,
}

impl<'a> Request<'a> {
    pub fn new(op: &'a str) -> Self {
        Self {
            op,
            construction_failed: false,
            halted: false,
            actor_present: false,
            actor_alive: false,
            actor_active_side: false,
            target_present: false,
            target_alive: false,
            target_same_side: false,
            move_restricted: false,
            melee_restricted: false,
            ranged_restricted: false,
            action_ok: false,
            destination: None,
            actor_pos: NO_POS,
            target_pos: NO_POS,
            shooting_range: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangedCheck {
    Ok,
    OutOfAmmo,
    NoRangedAttack,
    Adjacent,
    OutOfRange { distance: i64, range: i64 },
}

#[derive(Debug, Clone)]
pub enum MoveResult {
    Committed { plan: Plan, report: Report },
    Refused(MoveRefusal),
}

#[derive(Debug, Clone)]
pub enum ApproachResult {
    Committed { plan: Plan, report: Report },
    AlreadyAdjacent,
    Refused,
}

#[derive(Debug, Clone)]
pub enum RestResult {
    Committed(Report),
    Refused,
}

/// Spatial movement plan gated by the native activation's spent flag and
/// movement budget, matching Scenario.movement_plan's prior decisions.
pub fn plan_move(
    spatial: &Spatial,
    activation: &Activation,
    start: Hex,
    goal: Hex,
    restricted: bool,
) -> Result<MovePlanResult> {
    if activation.can_move(1, restricted) == REFUSAL_RESTRICTED {
        return Ok(MovePlanResult::Refused(MoveRefusal::Restricted));
    }
    if activation.action_spent() {
        return Ok(MovePlanResult::Refused(MoveRefusal::CannotReach));
    }
    let budget = activation.movement_remaining();
    if budget < 0 {
        let goal_free = spatial.contains(goal)
            && spatial.move_cost(goal).is_some_and(|cost| cost != 0)
            && spatial.occupant_token(goal) == 0;
        if goal_free && !spatial.path(start, goal, false, budget)?.is_empty() {
            return Ok(MovePlanResult::Refused(MoveRefusal::LacksMovement));
        }
        return Ok(MovePlanResult::Refused(MoveRefusal::CannotReach));
    }
    let Some(plan) = spatial.move_plan(start, goal, budget)? else {
        return Ok(MovePlanResult::Refused(MoveRefusal::CannotReach));
    };
    if plan.cost > budget {
        return Ok(MovePlanResult::Refused(MoveRefusal::LacksMovement));
    }
    Ok(MovePlanResult::Planned(plan))
}

pub fn plan_approach(
    spatial: &Spatial,
    activation: &Activation,
    start: Hex,
    target: Hex,
) -> Result<Option<Plan>> {
    spatial.approach_plan(start, target, activation.movement_remaining())
}

/// Ranged eligibility. `check_ammo` and `check_positive_range` distinguish the
/// query gate (both true), direct cmd_shoot (ammo only), and the distance
/// helper (neither).
pub fn ranged_check(
    _spatial: &Spatial,
    activation: &Activation,
    actor_pos: Hex,
    target_pos: Hex,
    shooting_range: i64,
    check_ammo: bool,
    check_positive_range: bool,
) -> RangedCheck {
    if check_ammo && activation.ammo() <= 0 {
        return RangedCheck::OutOfAmmo;
    }
    if check_positive_range && shooting_range <= 0 {
        return RangedCheck::NoRangedAttack;
    }
    let distance = Spatial::distance(actor_pos, target_pos);
    if distance == 1 {
        return RangedCheck::Adjacent;
    }
    if distance > shooting_range {
        return RangedCheck::OutOfRange {
            distance,
            range: shooting_range,
        };
    }
    RangedCheck::Ok
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EarlyDecision {
    Refused { op: Option<Op>, reason: Refusal },
    Accepted { op: Op },
    Continue { op: Op },
}

/// Early native preflight stage: construction, halt, command kind, identity,
/// liveness, active side, spent action and resources. Later providers are not
/// consulted here.
pub fn preflight_early(activation: &Activation, req: &Request<'_>) -> Result<EarlyDecision> {
    if req.construction_failed {
        return Ok(EarlyDecision::Refused {
            op: None,
            reason: Refusal::ConstructionFailed,
        });
    }
    if req.halted {
        return Ok(EarlyDecision::Refused {
            op: None,
            reason: Refusal::Halted,
        });
    }
    let Some(op) = Op::parse(req.op) else {
        return Ok(EarlyDecision::Refused {
            op: None,
            reason: Refusal::UnknownCommand,
        });
    };
    if op == Op::EndPhase {
        return Ok(EarlyDecision::Accepted { op });
    }
    if !req.actor_present {
        return Ok(EarlyDecision::Refused {
            op: Some(op),
            reason: Refusal::UnknownUnit,
        });
    }
    if !req.actor_alive {
        return Ok(EarlyDecision::Refused {
            op: Some(op),
            reason: Refusal::ActorDown,
        });
    }
    if !req.actor_active_side {
        return Ok(EarlyDecision::Refused {
            op: Some(op),
            reason: Refusal::NotActiveSide,
        });
    }
    if activation.action_spent() {
        return Ok(EarlyDecision::Refused {
            op: Some(op),
            reason: Refusal::AlreadyActed,
        });
    }
    if !activation.has_resources(req.actor_alive) {
        return Ok(EarlyDecision::Refused {
            op: Some(op),
            reason: Refusal::NoResources,
        });
    }
    Ok(EarlyDecision::Continue { op })
}

pub fn restriction_refusal(
    op: Op,
    move_restricted: bool,
    melee_restricted: bool,
    ranged_restricted: bool,
) -> Option<Refusal> {
    match op {
        Op::Move if move_restricted => Some(Refusal::RestrictedMoveCommand),
        Op::Attack if melee_restricted => Some(Refusal::RestrictedMelee),
        Op::Shoot if ranged_restricted => Some(Refusal::RestrictedRanged),
        _ => None,
    }
}

/// Restriction stage of native preflight: capability refusal after the early
/// gates and before later command-specific inputs.
pub fn preflight_restriction(
    op: &str,
    move_restricted: bool,
    melee_restricted: bool,
    ranged_restricted: bool,
) -> Result<Option<Refusal>> {
    let op = Op::parse(op).ok_or(Error::InvalidRequest)?;
    Ok(restriction_refusal(
        op,
        move_restricted,
        melee_restricted,
        ranged_restricted,
    ))
}

/// Pure command preflight. Never mutates state; performs no RNG or provider
/// calls. GD supplies resolved inputs and formats the returned reason code.
pub fn preflight(
    spatial: &Spatial,
    activation: &Activation,
    req: &Request<'_>,
) -> Result<Decision> {
    let op = match preflight_early(activation, req)? {
        EarlyDecision::Refused { op, reason } => {
            return Ok(Decision::Refused { op, reason });
        }
        EarlyDecision::Accepted { op } => {
            return Ok(Decision::Accepted { op, plan: None });
        }
        EarlyDecision::Continue { op } => op,
    };
    if let Some(reason) = restriction_refusal(
        op,
        req.move_restricted,
        req.melee_restricted,
        req.ranged_restricted,
    ) {
        return Ok(Decision::Refused {
            op: Some(op),
            reason,
        });
    }
    match op {
        Op::Action => {
            if req.action_ok {
                Ok(Decision::Accepted { op, plan: None })
            } else {
                Ok(Decision::Refused {
                    op: Some(op),
                    reason: Refusal::ActionRejected,
                })
            }
        }
        Op::Move => {
            let Some(goal) = req.destination else {
                return Ok(Decision::Refused {
                    op: Some(op),
                    reason: Refusal::MalformedDestination,
                });
            };
            Ok(
                match plan_move(
                    spatial,
                    activation,
                    req.actor_pos,
                    goal,
                    req.move_restricted,
                )? {
                    MovePlanResult::Planned(plan) => Decision::Accepted {
                        op,
                        plan: Some(plan),
                    },
                    MovePlanResult::Refused(refusal) => Decision::Refused {
                        op: Some(op),
                        reason: refusal.as_refusal(),
                    },
                },
            )
        }
        Op::Rest => Ok(Decision::Accepted { op, plan: None }),
        Op::ExtraTurn => Ok(Decision::Accepted { op, plan: None }),
        Op::EndPhase => Ok(Decision::Accepted { op, plan: None }),
        Op::Attack | Op::Shoot => {
            if !req.target_present {
                return Ok(Decision::Refused {
                    op: Some(op),
                    reason: Refusal::UnknownTarget,
                });
            }
            if !req.target_alive {
                return Ok(Decision::Refused {
                    op: Some(op),
                    reason: Refusal::TargetDown,
                });
            }
            if req.target_same_side {
                return Ok(Decision::Refused {
                    op: Some(op),
                    reason: Refusal::SameSideTarget,
                });
            }
            if op == Op::Attack {
                return Ok(
                    match plan_approach(spatial, activation, req.actor_pos, req.target_pos)? {
                        Some(plan) => Decision::Accepted {
                            op,
                            plan: Some(plan),
                        },
                        None => Decision::Refused {
                            op: Some(op),
                            reason: Refusal::TargetUnreachable,
                        },
                    },
                );
            }
            Ok(
                match ranged_check(
                    spatial,
                    activation,
                    req.actor_pos,
                    req.target_pos,
                    req.shooting_range,
                    true,
                    true,
                ) {
                    RangedCheck::Ok => Decision::Accepted { op, plan: None },
                    RangedCheck::OutOfAmmo => Decision::Refused {
                        op: Some(op),
                        reason: Refusal::OutOfAmmo,
                    },
                    RangedCheck::NoRangedAttack => Decision::Refused {
                        op: Some(op),
                        reason: Refusal::NoRangedAttack,
                    },
                    RangedCheck::Adjacent => Decision::Refused {
                        op: Some(op),
                        reason: Refusal::RangedAdjacent,
                    },
                    RangedCheck::OutOfRange { distance, range } => Decision::Refused {
                        op: Some(op),
                        reason: Refusal::RangedOutOfRange { distance, range },
                    },
                },
            )
        }
    }
}

/// Atomic move transaction: re-plans from live spatial/activation state,
/// stages the activation spend on a clone, relocates with the expected live
/// occupant token, then commits the activation infallibly. A refusal or error
/// leaves both authorities unchanged.
pub fn execute_move(
    spatial: &mut Spatial,
    activation: &mut Activation,
    start: Hex,
    goal: Hex,
    expected_token: i64,
    restricted: bool,
    suppressed: bool,
) -> Result<MoveResult> {
    let plan = match plan_move(spatial, activation, start, goal, restricted)? {
        MovePlanResult::Planned(plan) => plan,
        MovePlanResult::Refused(refusal) => return Ok(MoveResult::Refused(refusal)),
    };
    if expected_token == 0 || spatial.occupant_token(start) != expected_token {
        return Err(Error::InvalidRequest);
    }
    let mut staged = activation.clone();
    let report = staged.spend_move(plan.cost, plan.stamina_cost, suppressed)?;
    spatial.relocate(start, plan.destination, expected_token)?;
    *activation = staged;
    Ok(MoveResult::Committed { plan, report })
}

/// Atomic approach move transaction. Adjacent targets never mutate state.
pub fn execute_approach(
    spatial: &mut Spatial,
    activation: &mut Activation,
    start: Hex,
    target: Hex,
    expected_token: i64,
    suppressed: bool,
) -> Result<ApproachResult> {
    let Some(plan) = plan_approach(spatial, activation, start, target)? else {
        return Ok(ApproachResult::Refused);
    };
    if plan.already_adjacent {
        return Ok(ApproachResult::AlreadyAdjacent);
    }
    if expected_token == 0 || spatial.occupant_token(start) != expected_token {
        return Err(Error::InvalidRequest);
    }
    let mut staged = activation.clone();
    let report = staged.spend_move(plan.cost, plan.stamina_cost, suppressed)?;
    spatial.relocate(start, plan.destination, expected_token)?;
    *activation = staged;
    Ok(ApproachResult::Committed { plan, report })
}

/// Atomic rest transaction with the native spent-action refusal.
pub fn execute_rest(
    activation: &mut Activation,
    stamina_base: i64,
    stamina_recovery: i64,
    zud: bool,
) -> Result<RestResult> {
    if activation.action_spent() {
        return Ok(RestResult::Refused);
    }
    let mut staged = activation.clone();
    let report = staged.rest(stamina_base, stamina_recovery, zud)?;
    *activation = staged;
    Ok(RestResult::Committed(report))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spatial_3() -> Spatial {
        Spatial::new(3, 3).unwrap()
    }

    fn activation(movement: i64, stamina: i64, ammo: i64) -> Activation {
        let mut a = Activation::new();
        a.set_movement_remaining(movement);
        a.set_stamina(stamina);
        a.set_ammo(ammo);
        a
    }

    #[test]
    fn op_parse_and_preflight_priority() {
        assert_eq!(Op::parse("move"), Some(Op::Move));
        assert_eq!(Op::parse("end_phase"), Some(Op::EndPhase));
        assert_eq!(Op::parse("other"), None);

        let field = spatial_3();
        let act = activation(3, 10, 0);
        let mut req = Request::new("bogus");
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: None,
                reason: Refusal::UnknownCommand
            }
        );
        req.construction_failed = true;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: None,
                reason: Refusal::ConstructionFailed
            }
        );
        req.construction_failed = false;
        req.halted = true;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: None,
                reason: Refusal::Halted
            }
        );
        req.halted = false;
        req.op = "end_phase";
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Accepted {
                op: Op::EndPhase,
                plan: None
            }
        );
        req.op = "move";
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Move),
                reason: Refusal::UnknownUnit
            }
        );
        req.actor_present = true;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Move),
                reason: Refusal::ActorDown
            }
        );
        req.actor_alive = true;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Move),
                reason: Refusal::NotActiveSide
            }
        );
        req.actor_active_side = true;
        let mut spent = act.clone();
        spent.set_action_spent(true);
        assert_eq!(
            preflight(&field, &spent, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Move),
                reason: Refusal::AlreadyActed
            }
        );
    }

    #[test]
    fn preflight_move_rest_action_and_targets() {
        let mut field = spatial_3();
        let start = Hex(0, 0);
        let goal = Hex(1, 0);
        field.place(start).unwrap();
        let mut act = activation(3, 10, 0);
        let mut req = Request::new("move");
        req.actor_present = true;
        req.actor_alive = true;
        req.actor_active_side = true;
        req.actor_pos = start;
        req.destination = Some(goal);
        match preflight(&field, &act, &req).unwrap() {
            Decision::Accepted {
                op: Op::Move,
                plan: Some(plan),
            } => {
                assert_eq!(plan.cost, 1);
                assert_eq!(plan.destination, goal);
            }
            other => panic!("expected move plan: {other:?}"),
        }
        req.move_restricted = true;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Move),
                reason: Refusal::RestrictedMoveCommand
            }
        );
        req.move_restricted = false;
        req.destination = None;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Move),
                reason: Refusal::MalformedDestination
            }
        );
        req.op = "rest";
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Accepted {
                op: Op::Rest,
                plan: None
            }
        );
        req.op = "action";
        req.action_ok = false;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Action),
                reason: Refusal::ActionRejected
            }
        );
        req.action_ok = true;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Accepted {
                op: Op::Action,
                plan: None
            }
        );

        req.op = "attack";
        req.target_present = false;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Attack),
                reason: Refusal::UnknownTarget
            }
        );
        req.target_present = true;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Attack),
                reason: Refusal::TargetDown
            }
        );
        req.target_alive = true;
        req.target_same_side = true;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Attack),
                reason: Refusal::SameSideTarget
            }
        );
        req.target_same_side = false;
        // Target two tiles away: approach plans to a free neighbour.
        let target = Hex(2, 0);
        field.place(target).unwrap();
        req.target_pos = target;
        match preflight(&field, &act, &req).unwrap() {
            Decision::Accepted {
                op: Op::Attack,
                plan: Some(plan),
            } => {
                assert!(!plan.already_adjacent);
                assert_eq!(plan.destination, Hex(1, 0));
            }
            other => panic!("expected approach plan: {other:?}"),
        }
        // Occupying every target neighbour leaves no approach route.
        for h in field.neighbours(target) {
            if field.occupant_token(h) == 0 {
                field.place(h).unwrap();
            }
        }
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Attack),
                reason: Refusal::TargetUnreachable
            }
        );
        act.set_movement_remaining(0);
        req.op = "move";
        req.destination = Some(Hex(1, 0));
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Move),
                reason: Refusal::CannotReach
            }
        );
        // Occupied goal is refused as unreachable.
        act.set_movement_remaining(3);
        req.destination = Some(target);
        req.actor_pos = start;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Move),
                reason: Refusal::CannotReach
            }
        );
    }

    #[test]
    fn preflight_ranged_branches() {
        let field = spatial_3();
        let act = activation(3, 10, 2);
        let mut req = Request::new("shoot");
        req.actor_present = true;
        req.actor_alive = true;
        req.actor_active_side = true;
        req.actor_pos = Hex(0, 0);
        req.target_present = true;
        req.target_alive = true;
        req.target_pos = Hex(2, 0);
        req.shooting_range = 2;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Accepted {
                op: Op::Shoot,
                plan: None
            }
        );
        req.target_pos = Hex(1, 0);
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Shoot),
                reason: Refusal::RangedAdjacent
            }
        );
        req.target_pos = Hex(2, 0);
        req.shooting_range = 1;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Shoot),
                reason: Refusal::RangedOutOfRange {
                    distance: 2,
                    range: 1
                },
            }
        );
        req.shooting_range = 0;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Shoot),
                reason: Refusal::NoRangedAttack
            }
        );
        let mut empty = act.clone();
        empty.set_ammo(0);
        req.shooting_range = 2;
        assert_eq!(
            preflight(&field, &empty, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Shoot),
                reason: Refusal::OutOfAmmo
            }
        );
        req.ranged_restricted = true;
        assert_eq!(
            preflight(&field, &act, &req).unwrap(),
            Decision::Refused {
                op: Some(Op::Shoot),
                reason: Refusal::RestrictedRanged
            }
        );
        assert_eq!(
            ranged_check(&field, &act, Hex(0, 0), Hex(1, 0), 0, false, false),
            RangedCheck::Adjacent
        );
        assert_eq!(
            ranged_check(&field, &act, Hex(0, 0), Hex(2, 0), 0, false, false),
            RangedCheck::OutOfRange {
                distance: 2,
                range: 0
            }
        );
    }

    #[test]
    fn execute_move_is_atomic_and_keeps_token() {
        let mut field = spatial_3();
        assert!(field.set_stam_cost(Hex(1, 0), 2));
        let start = Hex(0, 0);
        let goal = Hex(1, 0);
        let token = field.place(start).unwrap();
        let mut act = activation(3, 10, 0);

        // Wrong token is an internal invariant error with no mutation.
        assert!(matches!(
            execute_move(&mut field, &mut act, start, goal, token + 7, false, false),
            Err(Error::InvalidRequest)
        ));
        assert_eq!(field.occupant_token(start), token);
        assert_eq!(field.occupant_token(goal), 0);
        assert_eq!(act.movement_remaining(), 3);
        assert_eq!(act.stamina(), 10);

        let partial = execute_move(&mut field, &mut act, start, goal, token, false, true).unwrap();
        match partial {
            MoveResult::Committed { plan, report } => {
                assert_eq!(plan.cost, 1);
                assert_eq!(plan.stamina_cost, 2);
                assert_eq!(report.base, 3);
                assert_eq!(report.value, 2);
            }
            MoveResult::Refused(_) => panic!("expected commit"),
        }
        assert_eq!(field.occupant_token(start), 0);
        assert_eq!(field.occupant_token(goal), token);
        assert_eq!(act.movement_remaining(), 2);
        assert_eq!(act.stamina(), 10, "suppressed stamina stays unchanged");
        assert_eq!(act.steps_this_round(), 1);

        // Occupied goal refusal leaves activation and positions untouched.
        let before = act.clone();
        let blocked = execute_move(&mut field, &mut act, goal, goal, token, false, false).unwrap();
        assert!(matches!(blocked, MoveResult::Refused(_)));
        assert_eq!(act.movement_remaining(), before.movement_remaining());
        assert_eq!(field.occupant_token(goal), token);

        // Restriction refusal is distinct from action-spent refusal.
        let restricted =
            execute_move(&mut field, &mut act, goal, Hex(2, 0), token, true, false).unwrap();
        assert!(matches!(
            restricted,
            MoveResult::Refused(MoveRefusal::Restricted)
        ));
        act.set_action_spent(true);
        let spent =
            execute_move(&mut field, &mut act, goal, Hex(2, 0), token, true, false).unwrap();
        assert!(matches!(
            spent,
            MoveResult::Refused(MoveRefusal::CannotReach)
        ));
    }

    #[test]
    fn execute_approach_and_rest_transactions() {
        let mut field = spatial_3();
        let start = Hex(0, 0);
        let target = Hex(2, 0);
        let token = field.place(start).unwrap();
        field.place(target).unwrap();
        let mut act = activation(3, 10, 0);

        match execute_approach(&mut field, &mut act, start, target, token, false).unwrap() {
            ApproachResult::Committed { plan, report } => {
                assert_eq!(plan.destination, Hex(1, 0));
                assert_eq!(report.value, 2);
            }
            other => panic!("expected approach commit: {other:?}"),
        }
        assert_eq!(field.occupant_token(start), 0);
        assert_eq!(field.occupant_token(Hex(1, 0)), token);
        assert_eq!(act.movement_remaining(), 2);

        let adjacent =
            execute_approach(&mut field, &mut act, Hex(1, 0), target, token, false).unwrap();
        assert!(matches!(adjacent, ApproachResult::AlreadyAdjacent));
        assert_eq!(act.movement_remaining(), 2);

        let mut rest_act = activation(2, 1, 0);
        let result = execute_rest(&mut rest_act, 10, 0, false).unwrap();
        match result {
            RestResult::Committed(report) => {
                assert_eq!(report.base, 1);
                assert_eq!(report.value, 3);
            }
            RestResult::Refused => panic!("expected rest commit"),
        }
        assert!(rest_act.action_spent());
        assert!(rest_act.resting());
        assert_eq!(rest_act.movement_remaining(), 0);
        assert!(matches!(
            execute_rest(&mut rest_act, 10, 0, false).unwrap(),
            RestResult::Refused
        ));
    }
}
