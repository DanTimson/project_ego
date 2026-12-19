use crate::{Error, Result, activation::Activation};

pub const MAX_SIDES: usize = 64;
pub const MAX_UNITS: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideState {
    pub id: i64,
    pub leader_initiative: i64,
    pub is_attacker: bool,
    pub passed: bool,
}

impl SideState {
    pub fn new(id: i64, leader_initiative: i64, is_attacker: bool, passed: bool) -> Self {
        Self {
            id,
            leader_initiative,
            is_attacker,
            passed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct RoundInput {
    pub speed: i64,
    pub contribution: i64,
    pub stamina_base: i64,
    pub stamina_recovery: i64,
    pub zud: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitState {
    /// Mirrors Combatant.alive; round refresh runs for alive units.
    pub alive: bool,
    /// Mirrors Combatant.alive and Combatant.life > 0; selection eligibility.
    pub living: bool,
    pub inputs: RoundInput,
    pub activation: Activation,
}

impl UnitState {
    pub fn new(alive: bool, living: bool, inputs: RoundInput, activation: Activation) -> Self {
        Self {
            alive,
            living,
            inputs,
            activation,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideView {
    pub state: SideState,
    pub units: Vec<UnitState>,
}

impl SideView {
    pub fn new(state: SideState, units: Vec<UnitState>) -> Self {
        Self { state, units }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PhaseOutcome {
    pub ended: bool,
    pub new_round: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct AutoPhasePlan {
    pub should_end: bool,
    pub new_round: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Schedule {
    round_number: i64,
    active_side: i64,
}

impl Schedule {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn round_number(&self) -> i64 {
        self.round_number
    }

    pub fn set_round_number(&mut self, value: i64) {
        self.round_number = value;
    }

    pub fn active_side(&self) -> i64 {
        self.active_side
    }

    pub fn set_active_side(&mut self, value: i64) {
        self.active_side = value;
    }

    pub fn begin_battle(&mut self, sides: &mut [SideView]) -> Result<PhaseOutcome> {
        validate_sides(sides)?;
        let first = first_side_views(sides)?;
        let mut next = self.clone();
        next.round_number = 0;
        next.active_side = first;
        let outcome = next.begin_new_round(sides)?;
        *self = next;
        Ok(outcome)
    }

    pub fn begin_new_round(&mut self, sides: &mut [SideView]) -> Result<PhaseOutcome> {
        validate_sides(sides)?;
        let first = first_side_views(sides)?;
        let round = self.round_number.checked_add(1).ok_or(Error::Overflow)?;
        let mut staged = sides.to_vec();
        refresh_all(&mut staged)?;
        assign_sides(sides, &staged);
        self.round_number = round;
        self.active_side = first;
        Ok(PhaseOutcome {
            ended: true,
            new_round: true,
        })
    }

    pub fn end_phase(&mut self, sides: &mut [SideView]) -> Result<PhaseOutcome> {
        validate_sides(sides)?;
        let current_idx = sides
            .iter()
            .position(|s| s.state.id == self.active_side)
            .ok_or(Error::InvalidRequest)?;
        let other_idx = sides
            .iter()
            .position(|s| s.state.id != self.active_side)
            .ok_or(Error::InvalidRequest)?;
        let mut staged = sides.to_vec();
        staged[current_idx].state.passed = true;
        let other_done = phase_done(&staged[other_idx].units);
        if staged[other_idx].state.passed || other_done {
            let first = first_side_views(&staged)?;
            let round = self.round_number.checked_add(1).ok_or(Error::Overflow)?;
            refresh_all(&mut staged)?;
            assign_sides(sides, &staged);
            self.round_number = round;
            self.active_side = first;
            return Ok(PhaseOutcome {
                ended: true,
                new_round: true,
            });
        }
        let next_active = staged[other_idx].state.id;
        assign_sides(sides, &staged);
        self.active_side = next_active;
        Ok(PhaseOutcome {
            ended: true,
            new_round: false,
        })
    }

    pub fn auto_end_phase_if_exhausted(&mut self, sides: &mut [SideView]) -> Result<PhaseOutcome> {
        validate_sides(sides)?;
        if battle_over_views(sides) {
            return Ok(PhaseOutcome::default());
        }
        let idx = sides
            .iter()
            .position(|s| s.state.id == self.active_side)
            .ok_or(Error::InvalidRequest)?;
        if !phase_done(&sides[idx].units) {
            return Ok(PhaseOutcome::default());
        }
        self.end_phase(sides)
    }

    pub fn end_phase_will_begin_round(&self, sides: &[SideView]) -> Result<bool> {
        validate_sides(sides)?;
        sides
            .iter()
            .position(|s| s.state.id == self.active_side)
            .ok_or(Error::InvalidRequest)?;
        let other_idx = sides
            .iter()
            .position(|s| s.state.id != self.active_side)
            .ok_or(Error::InvalidRequest)?;
        Ok(sides[other_idx].state.passed || phase_done(&sides[other_idx].units))
    }

    pub fn auto_end_phase_plan(&self, sides: &[SideView]) -> Result<AutoPhasePlan> {
        validate_sides(sides)?;
        if battle_over_views(sides) {
            return Ok(AutoPhasePlan::default());
        }
        let idx = sides
            .iter()
            .position(|s| s.state.id == self.active_side)
            .ok_or(Error::InvalidRequest)?;
        if !phase_done(&sides[idx].units) {
            return Ok(AutoPhasePlan::default());
        }
        let new_round = self.end_phase_will_begin_round(sides)?;
        Ok(AutoPhasePlan {
            should_end: true,
            new_round,
        })
    }
}

pub fn first_side(sides: &[SideState]) -> Result<i64> {
    if sides.len() < 2 {
        return Err(Error::InvalidRequest);
    }
    if sides.len() > MAX_SIDES {
        return Err(Error::Limit);
    }
    for i in 0..sides.len() {
        for j in 0..i {
            if sides[i].id == sides[j].id {
                return Err(Error::InvalidRequest);
            }
        }
    }
    let a = &sides[0];
    let b = &sides[1];
    if a.leader_initiative != b.leader_initiative {
        return Ok(if a.leader_initiative > b.leader_initiative {
            a.id
        } else {
            b.id
        });
    }
    Ok(if a.is_attacker { a.id } else { b.id })
}

pub fn activatable_indices(units: &[UnitState]) -> Vec<usize> {
    units
        .iter()
        .enumerate()
        .filter_map(|(i, unit)| {
            (unit.living && unit.activation.has_resources(unit.alive)).then_some(i)
        })
        .collect()
}

pub fn phase_done(units: &[UnitState]) -> bool {
    !units
        .iter()
        .any(|unit| unit.living && unit.activation.has_resources(unit.alive))
}

pub fn battle_over_counts(living_counts: &[i64]) -> Result<bool> {
    if living_counts.len() > MAX_SIDES {
        return Err(Error::Limit);
    }
    if living_counts.iter().any(|&count| count < 0) {
        return Err(Error::InvalidRequest);
    }
    Ok(living_counts.contains(&0))
}

fn validate_sides(sides: &[SideView]) -> Result<()> {
    if sides.len() > MAX_SIDES {
        return Err(Error::Limit);
    }
    if sides.len() < 2 {
        return Err(Error::InvalidRequest);
    }
    let mut total = 0usize;
    for i in 0..sides.len() {
        for j in 0..i {
            if sides[i].state.id == sides[j].state.id {
                return Err(Error::InvalidRequest);
            }
        }
        total = total
            .checked_add(sides[i].units.len())
            .ok_or(Error::Limit)?;
        if total > MAX_UNITS {
            return Err(Error::Limit);
        }
    }
    Ok(())
}

fn first_side_views(sides: &[SideView]) -> Result<i64> {
    let states: Vec<SideState> = sides.iter().map(|side| side.state.clone()).collect();
    first_side(&states)
}

fn battle_over_views(sides: &[SideView]) -> bool {
    sides
        .iter()
        .any(|side| !side.units.iter().any(|unit| unit.living))
}

fn refresh_all(sides: &mut [SideView]) -> Result<()> {
    for side in sides {
        side.state.passed = false;
        for unit in &mut side.units {
            if unit.alive {
                unit.activation.begin_round(
                    unit.inputs.speed,
                    unit.inputs.contribution,
                    unit.inputs.stamina_base,
                    unit.inputs.stamina_recovery,
                    unit.inputs.zud,
                )?;
            }
        }
    }
    Ok(())
}

fn assign_sides(dst: &mut [SideView], src: &[SideView]) {
    for (target, source) in dst.iter_mut().zip(src.iter()) {
        *target = source.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(activation: Activation, alive: bool, living: bool, speed: i64) -> UnitState {
        UnitState::new(
            alive,
            living,
            RoundInput {
                speed,
                contribution: 0,
                stamina_base: 10,
                stamina_recovery: 0,
                zud: false,
            },
            activation,
        )
    }

    fn side(
        id: i64,
        initiative: i64,
        attacker: bool,
        passed: bool,
        units: Vec<UnitState>,
    ) -> SideView {
        SideView::new(SideState::new(id, initiative, attacker, passed), units)
    }

    #[test]
    fn defaults_and_forwarding() {
        let mut schedule = Schedule::new();
        assert_eq!((schedule.round_number(), schedule.active_side()), (0, 0));
        schedule.set_round_number(4);
        schedule.set_active_side(9);
        assert_eq!((schedule.round_number(), schedule.active_side()), (4, 9));
        let a = SideState::new(5, 7, false, true);
        let b = SideState::new(2, 7, true, false);
        assert_eq!(a.id, 5);
        assert!(a.passed && b.is_attacker);
    }

    #[test]
    fn first_side_uses_initiative_then_attacker_with_ids() {
        let high_a = [
            SideState::new(4, 7, false, false),
            SideState::new(9, 5, true, false),
        ];
        assert_eq!(first_side(&high_a).unwrap(), 4);
        let high_b = [
            SideState::new(4, 5, true, false),
            SideState::new(9, 7, false, false),
        ];
        assert_eq!(first_side(&high_b).unwrap(), 9);
        let tie_a_attacks = [
            SideState::new(4, 7, true, false),
            SideState::new(9, 7, true, false),
        ];
        assert_eq!(first_side(&tie_a_attacks).unwrap(), 4);
        let tie_b_attacks = [
            SideState::new(4, 7, false, false),
            SideState::new(9, 7, true, false),
        ];
        assert_eq!(first_side(&tie_b_attacks).unwrap(), 9);
        assert_eq!(first_side(&high_a[..1]).unwrap_err(), Error::InvalidRequest);
        let duplicate = [
            SideState::new(4, 1, true, false),
            SideState::new(4, 2, false, false),
        ];
        assert_eq!(first_side(&duplicate).unwrap_err(), Error::InvalidRequest);
    }

    #[test]
    fn selection_and_battle_over_respect_living_and_resources() {
        let mut ready = Activation::new();
        ready.set_movement_remaining(2);
        let mut spent = Activation::new();
        spent.set_action_spent(true);
        let units = vec![
            unit(ready.clone(), true, true, 3),
            unit(ready.clone(), false, true, 3),
            unit(ready.clone(), true, false, 3),
            unit(spent, true, true, 3),
        ];
        assert_eq!(activatable_indices(&units), vec![0]);
        assert!(!phase_done(&units));
        assert!(phase_done(&units[1..]));
        let mut exhausted = units.clone();
        exhausted[0].activation.set_action_spent(true);
        assert!(phase_done(&exhausted));
        assert!(battle_over_counts(&[1, 0]).unwrap());
        assert!(!battle_over_counts(&[2, 1]).unwrap());
        assert_eq!(
            battle_over_counts(&[1, -1]).unwrap_err(),
            Error::InvalidRequest
        );
        assert!(!battle_over_counts(&[]).unwrap());
    }

    #[test]
    fn begin_battle_refreshes_ordered_alive_units_and_serves_forced_rest() {
        let mut a = Activation::new();
        a.set_movement_remaining(1);
        a.set_steps_this_round(4);
        a.set_action_spent(true);
        a.set_resting(true);
        a.mark_triggered("old").unwrap();
        let mut forced = Activation::new();
        forced.set_stamina(1);
        forced.set_forced_rest(true);
        let mut dead = Activation::new();
        dead.set_movement_remaining(7);
        dead.set_steps_this_round(3);
        dead.set_resting(true);
        let mut sides = vec![
            side(
                7,
                3,
                false,
                true,
                vec![
                    unit(a, true, true, 4),
                    unit(forced, true, true, 3),
                    UnitState::new(
                        true,
                        false,
                        RoundInput {
                            speed: 5,
                            contribution: 0,
                            stamina_base: 10,
                            stamina_recovery: 0,
                            zud: false,
                        },
                        Activation::new(),
                    ),
                    unit(dead, false, false, 9),
                ],
            ),
            side(
                2,
                3,
                true,
                true,
                vec![UnitState::new(
                    true,
                    true,
                    RoundInput {
                        speed: 6,
                        contribution: -2,
                        stamina_base: 10,
                        stamina_recovery: 0,
                        zud: false,
                    },
                    Activation::new(),
                )],
            ),
        ];
        let mut schedule = Schedule::new();
        let outcome = schedule.begin_battle(&mut sides).unwrap();
        assert_eq!(
            outcome,
            PhaseOutcome {
                ended: true,
                new_round: true
            }
        );
        assert_eq!((schedule.round_number(), schedule.active_side()), (1, 2));
        assert!(sides.iter().all(|s| !s.state.passed));
        assert_eq!(
            (
                sides[0].units[0].activation.movement_remaining(),
                sides[0].units[0].activation.steps_this_round()
            ),
            (4, 0)
        );
        assert!(!sides[0].units[0].activation.action_spent());
        assert!(!sides[0].units[0].activation.resting());
        assert!(sides[0].units[0].activation.limiters().is_empty());
        assert_eq!(sides[0].units[1].activation.stamina(), 3);
        assert_eq!(sides[0].units[1].activation.movement_remaining(), 0);
        assert!(sides[0].units[1].activation.action_spent());
        assert!(sides[0].units[1].activation.resting());
        assert!(!sides[0].units[1].activation.forced_rest());
        assert_eq!(sides[0].units[2].activation.movement_remaining(), 5);
        assert_eq!(
            (
                sides[0].units[3].activation.movement_remaining(),
                sides[0].units[3].activation.steps_this_round()
            ),
            (7, 3)
        );
        assert!(sides[0].units[3].activation.resting());
        assert_eq!(sides[1].units[0].activation.movement_remaining(), 4);
    }

    #[test]
    fn end_phase_switches_side_then_starts_new_round() {
        let mut schedule = Schedule::new();
        let mut sides = vec![
            side(
                5,
                9,
                true,
                false,
                vec![unit(Activation::new(), true, true, 4)],
            ),
            side(
                8,
                1,
                false,
                false,
                vec![unit(Activation::new(), true, true, 3)],
            ),
        ];
        schedule.begin_battle(&mut sides).unwrap();
        assert_eq!(schedule.active_side(), 5);
        sides[0].units[0].activation.set_movement_remaining(1);
        sides[0].units[0].activation.set_steps_this_round(2);
        let outcome = schedule.end_phase(&mut sides).unwrap();
        assert_eq!(
            outcome,
            PhaseOutcome {
                ended: true,
                new_round: false
            }
        );
        assert_eq!((schedule.round_number(), schedule.active_side()), (1, 8));
        assert!(sides[0].state.passed);
        assert!(!sides[1].state.passed);
        assert_eq!(sides[0].units[0].activation.movement_remaining(), 1);
        let outcome = schedule.end_phase(&mut sides).unwrap();
        assert_eq!(
            outcome,
            PhaseOutcome {
                ended: true,
                new_round: true
            }
        );
        assert_eq!((schedule.round_number(), schedule.active_side()), (2, 5));
        assert!(sides.iter().all(|s| !s.state.passed));
        assert_eq!(sides[0].units[0].activation.movement_remaining(), 4);
        assert_eq!(sides[0].units[0].activation.steps_this_round(), 0);
        assert_eq!(sides[1].units[0].activation.movement_remaining(), 3);
    }

    #[test]
    fn end_phase_new_round_by_other_exhaustion_and_auto_difference() {
        let mut exhausted = Activation::new();
        exhausted.set_action_spent(true);
        let mut schedule = Schedule::new();
        let mut sides = vec![
            side(
                5,
                9,
                true,
                false,
                vec![unit(Activation::new(), true, true, 4)],
            ),
            side(8, 1, false, false, vec![unit(exhausted, true, true, 3)]),
        ];
        schedule.begin_battle(&mut sides).unwrap();
        sides[1].units[0].activation.set_action_spent(true);
        assert!(schedule.end_phase_will_begin_round(&sides).unwrap());
        assert_eq!(
            schedule.auto_end_phase_plan(&sides).unwrap(),
            AutoPhasePlan {
                should_end: false,
                new_round: false
            }
        );
        let outcome = schedule.end_phase(&mut sides).unwrap();
        assert!(outcome.new_round);
        assert_eq!((schedule.round_number(), schedule.active_side()), (2, 5));

        let mut schedule = Schedule::new();
        let mut sides = vec![
            side(
                5,
                9,
                true,
                false,
                vec![unit(Activation::new(), true, true, 4)],
            ),
            side(
                8,
                1,
                false,
                false,
                vec![unit(Activation::new(), true, true, 3)],
            ),
        ];
        schedule.begin_battle(&mut sides).unwrap();
        let before = sides.clone();
        assert!(!schedule.end_phase_will_begin_round(&sides).unwrap());
        assert_eq!(
            schedule.auto_end_phase_plan(&sides).unwrap(),
            AutoPhasePlan::default()
        );
        let outcome = schedule.auto_end_phase_if_exhausted(&mut sides).unwrap();
        assert_eq!(outcome, PhaseOutcome::default());
        assert_eq!(schedule.round_number(), 1);
        assert_eq!(sides, before);

        let mut dying = Activation::new();
        dying.set_action_spent(true);
        let mut battle_over_sides = vec![
            side(
                5,
                9,
                true,
                false,
                vec![unit(Activation::new(), true, true, 4)],
            ),
            side(8, 1, false, false, vec![unit(dying, true, false, 3)]),
        ];
        let before_over = battle_over_sides.clone();
        let outcome = schedule
            .auto_end_phase_if_exhausted(&mut battle_over_sides)
            .unwrap();
        assert_eq!(outcome, PhaseOutcome::default());
        assert_eq!(schedule.round_number(), 1);
        assert_eq!(battle_over_sides, before_over);
        let outcome = schedule.end_phase(&mut battle_over_sides).unwrap();
        assert_eq!(
            outcome,
            PhaseOutcome {
                ended: true,
                new_round: true
            }
        );
        assert_eq!((schedule.round_number(), schedule.active_side()), (2, 5));
    }

    #[test]
    fn failures_leave_schedule_sides_and_activations_unchanged() {
        let mut sides_one = vec![side(1, 1, true, false, vec![])];
        let mut schedule = Schedule::new();
        assert_eq!(
            schedule.begin_battle(&mut sides_one).unwrap_err(),
            Error::InvalidRequest
        );
        let mut duplicate = vec![
            side(
                1,
                1,
                true,
                false,
                vec![unit(Activation::new(), true, true, 4)],
            ),
            side(
                1,
                2,
                false,
                false,
                vec![unit(Activation::new(), true, true, 4)],
            ),
        ];
        assert_eq!(
            schedule.begin_battle(&mut duplicate).unwrap_err(),
            Error::InvalidRequest
        );
        assert_eq!(schedule.round_number(), 0);

        let overflow = RoundInput {
            speed: i64::MAX,
            contribution: 1,
            stamina_base: 10,
            stamina_recovery: 0,
            zud: false,
        };
        let mut ok_activation = Activation::new();
        ok_activation.set_movement_remaining(3);
        let mut sides = vec![
            side(
                4,
                5,
                true,
                true,
                vec![
                    UnitState::new(true, true, overflow, Activation::new()),
                    unit(ok_activation.clone(), true, true, 4),
                ],
            ),
            side(
                9,
                1,
                false,
                true,
                vec![unit(Activation::new(), true, true, 4)],
            ),
        ];
        let before = sides.clone();
        let mut schedule = Schedule::new();
        schedule.set_round_number(3);
        schedule.set_active_side(4);
        assert_eq!(
            schedule.begin_new_round(&mut sides).unwrap_err(),
            Error::Overflow
        );
        assert_eq!(schedule.round_number(), 3);
        assert_eq!(schedule.active_side(), 4);
        assert_eq!(sides, before);

        let err = schedule.end_phase(&mut sides).unwrap_err();
        assert_eq!(err, Error::Overflow);
        assert_eq!(schedule.round_number(), 3);
        assert_eq!(schedule.active_side(), 4);
        assert_eq!(sides, before);

        sides[0].units.pop();
        sides[0].units[0].inputs = RoundInput {
            speed: 4,
            contribution: 0,
            ..RoundInput::default()
        };
        let before_ok = sides.clone();
        let outcome = schedule.end_phase(&mut sides).unwrap();
        assert!(outcome.new_round);
        assert_eq!(sides[0].units[0].activation.movement_remaining(), 4);
        assert_eq!(sides[1].units[0].activation.movement_remaining(), 4);
        assert_ne!(before_ok, sides);

        let mut maxed = Schedule::new();
        maxed.set_round_number(i64::MAX);
        let mut sides = vec![
            side(
                4,
                5,
                true,
                false,
                vec![unit(Activation::new(), true, true, 4)],
            ),
            side(
                9,
                1,
                false,
                false,
                vec![unit(Activation::new(), true, true, 4)],
            ),
        ];
        let before = sides.clone();
        assert_eq!(
            maxed.begin_new_round(&mut sides).unwrap_err(),
            Error::Overflow
        );
        assert_eq!(maxed.round_number(), i64::MAX);
        assert_eq!(sides, before);
    }
}
