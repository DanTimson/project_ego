use crate::{Error, MAX_TEXT, Result};

pub const OP_EFFECTIVE_SPEED: u8 = 1;
pub const OP_BEGIN_ROUND: u8 = 2;
pub const OP_REFRESH_FOR_EXTRA_TURN: u8 = 3;
pub const OP_GRANT_EXTRA_TURN: u8 = 4;
pub const OP_SPEND_MOVE: u8 = 5;
pub const OP_SPEND_ATTACK: u8 = 6;
pub const OP_REST: u8 = 7;
pub const LABEL_SPEED: u8 = 1;
pub const LABEL_BEGIN_ROUND: u8 = 2;
pub const LABEL_EXTRA_TURN: u8 = 3;
pub const LABEL_EXTRA_TURN_DEAD: u8 = 4;
pub const LABEL_MOVE: u8 = 5;
pub const LABEL_ATTACK_COST: u8 = 6;
pub const LABEL_RANGED_ATTACK_COST: u8 = 7;
pub const LABEL_REST: u8 = 8;
pub const FACT_SPEED_PROVIDER: u8 = 1;
pub const FACT_SPEED_STAMINA5: u8 = 2;
pub const FACT_SPEED_STAMINA3: u8 = 3;
pub const FACT_SPEED_FLOOR: u8 = 4;
pub const FACT_BEGIN_REFRESH: u8 = 5;
pub const FACT_BEGIN_FORCED_REST: u8 = 6;
pub const FACT_GRANT_REFUSED: u8 = 7;
pub const FACT_EXTRA_STEPS_RESET: u8 = 8;
pub const FACT_EXTRA_REFRESH: u8 = 9;
pub const FACT_EXTRA_FORCED_REST: u8 = 10;
pub const FACT_MOVE_TILES: u8 = 11;
pub const FACT_MOVE_STEPS: u8 = 12;
pub const FACT_MOVE_SUPPRESSED: u8 = 13;
pub const FACT_MOVE_STAMINA: u8 = 14;
pub const FACT_ATTACK_DISCRIMINATOR: u8 = 15;
pub const FACT_ATTACK_SUPPRESSED: u8 = 16;
pub const FACT_ATTACK_STAMINA: u8 = 17;
pub const FACT_ATTACK_RANGED_CLEAR: u8 = 18;
pub const FACT_ATTACK_EXHAUSTED: u8 = 19;
pub const FACT_REST_GAIN: u8 = 20;
pub const FACT_REST_GAIN_ZUD: u8 = 21;
pub const REFUSAL_OK: u8 = 0;
pub const REFUSAL_NO_MOVEMENT: u8 = 1;
pub const REFUSAL_ACTION_SPENT: u8 = 2;
pub const REFUSAL_RESTRICTED: u8 = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub kind: u8,
    pub a: i64,
    pub b: i64,
    pub c: i64,
    pub d: i64,
}
impl Fact {
    fn new(kind: u8, a: i64, b: i64, c: i64, d: i64) -> Self {
        Self { kind, a, b, c, d }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RefreshInput {
    pub speed: i64,
    pub contribution: i64,
    pub stamina_base: i64,
    pub stamina_recovery: i64,
    pub zud: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub op: u8,
    pub label: u8,
    pub base: i64,
    pub value: i64,
    pub flag: i64,
    pub facts: Vec<Fact>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Activation {
    movement_remaining: i64,
    steps_this_round: i64,
    action_spent: bool,
    stamina: i64,
    forced_rest: bool,
    resting: bool,
    ammo: i64,
    once_per_round: Vec<String>,
    limiters_cleared: bool,
}
impl Default for Activation {
    fn default() -> Self {
        Self {
            movement_remaining: 0,
            steps_this_round: 0,
            action_spent: false,
            stamina: 10,
            forced_rest: false,
            resting: false,
            ammo: 0,
            once_per_round: Vec::new(),
            limiters_cleared: false,
        }
    }
}

fn speed_with_facts(speed: i64, stamina: i64, contribution: i64) -> Result<(i64, Vec<Fact>)> {
    let mut value = speed.checked_add(contribution).ok_or(Error::Overflow)?;
    let mut facts = Vec::new();
    if contribution != 0 {
        facts.push(Fact::new(
            FACT_SPEED_PROVIDER,
            speed,
            value,
            contribution,
            0,
        ));
    }
    if stamina < 5 && value > 1 {
        let next = value - 1;
        facts.push(Fact::new(FACT_SPEED_STAMINA5, value, next, stamina, 0));
        value = next;
    }
    if stamina < 3 && value > 1 {
        let next = value - 1;
        facts.push(Fact::new(FACT_SPEED_STAMINA3, value, next, stamina, 0));
        value = next;
    }
    if value < 1 {
        facts.push(Fact::new(FACT_SPEED_FLOOR, value, 1, 0, 0));
        value = 1;
    }
    Ok((value, facts))
}
fn rest_values(stamina: i64, base: i64, recovery: i64, zud: bool) -> Result<(i64, i64)> {
    let gain = if zud {
        2
    } else {
        2i64.checked_add(recovery).ok_or(Error::Overflow)?
    };
    let raw = stamina.checked_add(gain).ok_or(Error::Overflow)?;
    Ok((raw.min(base), gain))
}

impl Activation {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn movement_remaining(&self) -> i64 {
        self.movement_remaining
    }
    pub fn set_movement_remaining(&mut self, v: i64) {
        self.movement_remaining = v;
    }
    pub fn steps_this_round(&self) -> i64 {
        self.steps_this_round
    }
    pub fn set_steps_this_round(&mut self, v: i64) {
        self.steps_this_round = v;
    }
    pub fn action_spent(&self) -> bool {
        self.action_spent
    }
    pub fn set_action_spent(&mut self, v: bool) {
        self.action_spent = v;
    }
    pub fn stamina(&self) -> i64 {
        self.stamina
    }
    pub fn set_stamina(&mut self, v: i64) {
        self.stamina = v;
    }
    pub fn forced_rest(&self) -> bool {
        self.forced_rest
    }
    pub fn set_forced_rest(&mut self, v: bool) {
        self.forced_rest = v;
    }
    pub fn resting(&self) -> bool {
        self.resting
    }
    pub fn set_resting(&mut self, v: bool) {
        self.resting = v;
    }
    pub fn ammo(&self) -> i64 {
        self.ammo
    }
    pub fn set_ammo(&mut self, v: i64) {
        self.ammo = v;
    }
    pub fn limiters(&self) -> &[String] {
        &self.once_per_round
    }
    pub fn limiters_cleared(&self) -> bool {
        self.limiters_cleared
    }
    pub fn clear_limiters_cleared(&mut self) {
        self.limiters_cleared = false;
    }
    /// Replace the externally assigned limiter set, preserving its order.
    /// Public dictionary assignment historically carries no text-length gate;
    /// mark_triggered/may_trigger_once/grant keep their existing MAX_TEXT checks.
    pub fn replace_limiters(&mut self, sources: Vec<String>) {
        self.once_per_round = sources;
    }

    pub fn may_trigger_once(&self, source: &str) -> Result<bool> {
        if source.len() > MAX_TEXT {
            return Err(Error::Limit);
        }
        Ok(!self.once_per_round.iter().any(|s| s == source))
    }
    pub fn mark_triggered(&mut self, source: &str) -> Result<()> {
        if source.len() > MAX_TEXT {
            return Err(Error::Limit);
        }
        if !self.once_per_round.iter().any(|s| s == source) {
            self.once_per_round.push(source.to_string());
        }
        Ok(())
    }
    pub fn effective_speed(&self, speed: i64, contribution: i64) -> Result<Report> {
        let (value, facts) = speed_with_facts(speed, self.stamina, contribution)?;
        Ok(Report {
            op: OP_EFFECTIVE_SPEED,
            label: LABEL_SPEED,
            base: speed,
            value,
            flag: 0,
            facts,
        })
    }
    pub fn begin_round(
        &mut self,
        speed: i64,
        contribution: i64,
        stamina_base: i64,
        stamina_recovery: i64,
        zud: bool,
    ) -> Result<Report> {
        let (new_speed, _) = speed_with_facts(speed, self.stamina, contribution)?;
        let mut next = self.clone();
        next.movement_remaining = new_speed;
        next.steps_this_round = 0;
        next.action_spent = false;
        next.resting = false;
        next.once_per_round.clear();
        next.limiters_cleared = true;
        let mut facts = vec![Fact::new(FACT_BEGIN_REFRESH, 0, new_speed, 0, 0)];
        let mut final_move = new_speed;
        if self.forced_rest {
            let (after, _) = rest_values(next.stamina, stamina_base, stamina_recovery, zud)?;
            next.stamina = after;
            next.resting = true;
            next.action_spent = true;
            next.movement_remaining = 0;
            next.forced_rest = false;
            facts.push(Fact::new(FACT_BEGIN_FORCED_REST, 0, after, 0, 0));
            final_move = 0;
        }
        *self = next;
        Ok(Report {
            op: OP_BEGIN_ROUND,
            label: LABEL_BEGIN_ROUND,
            base: 0,
            value: final_move,
            flag: 0,
            facts,
        })
    }
    pub fn refresh_for_extra_turn(
        &mut self,
        input: RefreshInput,
        fire_round_start: bool,
        reset_steps: bool,
    ) -> Result<Report> {
        let old_move = self.movement_remaining;
        let (new_speed, _) = speed_with_facts(input.speed, self.stamina, input.contribution)?;
        let mut next = self.clone();
        next.movement_remaining = new_speed;
        next.action_spent = false;
        let mut facts = Vec::new();
        if reset_steps {
            facts.push(Fact::new(
                FACT_EXTRA_STEPS_RESET,
                self.steps_this_round,
                0,
                0,
                0,
            ));
            next.steps_this_round = 0;
        }
        facts.push(Fact::new(
            FACT_EXTRA_REFRESH,
            old_move,
            new_speed,
            i64::from(fire_round_start),
            0,
        ));
        let mut final_move = new_speed;
        if fire_round_start && self.forced_rest {
            let (after, _) = rest_values(
                next.stamina,
                input.stamina_base,
                input.stamina_recovery,
                input.zud,
            )?;
            next.stamina = after;
            next.resting = true;
            next.action_spent = true;
            next.movement_remaining = 0;
            next.forced_rest = false;
            facts.push(Fact::new(FACT_EXTRA_FORCED_REST, 0, after, 0, 0));
            final_move = 0;
        }
        *self = next;
        Ok(Report {
            op: OP_REFRESH_FOR_EXTRA_TURN,
            label: LABEL_EXTRA_TURN,
            base: old_move,
            value: final_move,
            flag: 0,
            facts,
        })
    }
    pub fn grant_extra_turn(
        &mut self,
        alive: bool,
        source: &str,
        once_per_round: bool,
        fire_round_start: bool,
        reset_steps: bool,
        input: RefreshInput,
    ) -> Result<Report> {
        if !alive {
            return Ok(Report {
                op: OP_GRANT_EXTRA_TURN,
                label: LABEL_EXTRA_TURN_DEAD,
                base: 0,
                value: 0,
                flag: 0,
                facts: Vec::new(),
            });
        }
        if once_per_round {
            if source.len() > MAX_TEXT {
                return Err(Error::Limit);
            }
            if self.once_per_round.iter().any(|s| s == source) {
                return Ok(Report {
                    op: OP_GRANT_EXTRA_TURN,
                    label: LABEL_EXTRA_TURN,
                    base: 0,
                    value: 0,
                    flag: 0,
                    facts: vec![Fact::new(FACT_GRANT_REFUSED, 0, 0, 0, 0)],
                });
            }
        }
        let mut next = self.clone();
        if once_per_round && !next.once_per_round.iter().any(|s| s == source) {
            next.once_per_round.push(source.to_string());
        }
        let report = next.refresh_for_extra_turn(input, fire_round_start, reset_steps)?;
        *self = next;
        Ok(Report {
            op: OP_GRANT_EXTRA_TURN,
            label: report.label,
            base: report.base,
            value: report.value,
            flag: 1,
            facts: report.facts,
        })
    }
    pub fn can_move(&self, tiles: i64, restricted: bool) -> u8 {
        if self.action_spent {
            return REFUSAL_ACTION_SPENT;
        }
        if restricted {
            return REFUSAL_RESTRICTED;
        }
        if self.movement_remaining >= tiles {
            REFUSAL_OK
        } else {
            REFUSAL_NO_MOVEMENT
        }
    }
    pub fn spend_move(&mut self, cost: i64, stamina_cost: i64, suppressed: bool) -> Result<Report> {
        let before_move = self.movement_remaining;
        let after_move = before_move.checked_sub(cost).ok_or(Error::Overflow)?;
        let before_steps = self.steps_this_round;
        let after_steps = before_steps.checked_add(cost).ok_or(Error::Overflow)?;
        let mut next = self.clone();
        next.movement_remaining = after_move;
        next.steps_this_round = after_steps;
        let mut facts = vec![
            Fact::new(FACT_MOVE_TILES, before_move, after_move, cost, 0),
            Fact::new(FACT_MOVE_STEPS, before_steps, after_steps, 0, 0),
        ];
        // effective_speed floors at 1, so the historical extra-cost branch is unreachable.
        let total = stamina_cost;
        if total > 0 {
            if suppressed {
                facts.push(Fact::new(
                    FACT_MOVE_SUPPRESSED,
                    next.stamina,
                    next.stamina,
                    total,
                    0,
                ));
            } else {
                let diff = next.stamina.checked_sub(total).ok_or(Error::Overflow)?;
                let after = diff.max(0);
                facts.push(Fact::new(FACT_MOVE_STAMINA, next.stamina, after, total, 0));
                next.stamina = after;
            }
        }
        *self = next;
        Ok(Report {
            op: OP_SPEND_MOVE,
            label: LABEL_MOVE,
            base: before_move,
            value: after_move,
            flag: 0,
            facts,
        })
    }
    pub fn attack_stamina_cost(&self, speed: i64) -> Result<i64> {
        let (effective, _) = speed_with_facts(speed, self.stamina, 0)?;
        Ok(if self.movement_remaining < effective {
            2
        } else {
            1
        })
    }
    pub fn spend_attack(
        &mut self,
        speed: i64,
        contribution: i64,
        ranged: bool,
        suppressed: bool,
    ) -> Result<Report> {
        let (effective, _) = speed_with_facts(speed, self.stamina, contribution)?;
        let capacity = self.movement_remaining;
        let cost: i64 = if capacity < effective { 2 } else { 1 };
        let before_stamina = self.stamina;
        let mut next = self.clone();
        let mut facts = vec![Fact::new(
            FACT_ATTACK_DISCRIMINATOR,
            capacity,
            cost,
            effective,
            0,
        )];
        let mut after_stamina = before_stamina;
        if suppressed {
            facts.push(Fact::new(
                FACT_ATTACK_SUPPRESSED,
                before_stamina,
                before_stamina,
                cost,
                0,
            ));
        } else {
            let diff = before_stamina.checked_sub(cost).ok_or(Error::Overflow)?;
            after_stamina = diff.max(0);
            next.stamina = after_stamina;
            facts.push(Fact::new(
                FACT_ATTACK_STAMINA,
                before_stamina,
                after_stamina,
                cost,
                0,
            ));
        }
        next.action_spent = true;
        if ranged {
            let before_capacity = next.movement_remaining;
            next.movement_remaining = 0;
            facts.push(Fact::new(
                FACT_ATTACK_RANGED_CLEAR,
                before_capacity,
                0,
                0,
                0,
            ));
        }
        if after_stamina <= 0 && !suppressed {
            next.forced_rest = true;
            facts.push(Fact::new(
                FACT_ATTACK_EXHAUSTED,
                after_stamina,
                after_stamina,
                0,
                0,
            ));
        }
        *self = next;
        Ok(Report {
            op: OP_SPEND_ATTACK,
            label: if ranged {
                LABEL_RANGED_ATTACK_COST
            } else {
                LABEL_ATTACK_COST
            },
            base: before_stamina,
            value: after_stamina,
            flag: 0,
            facts,
        })
    }
    pub fn rest(&mut self, stamina_base: i64, stamina_recovery: i64, zud: bool) -> Result<Report> {
        let before = self.stamina;
        let (after, gain) = rest_values(before, stamina_base, stamina_recovery, zud)?;
        let mut next = self.clone();
        next.stamina = after;
        next.resting = true;
        next.action_spent = true;
        next.movement_remaining = 0;
        *self = next;
        let kind = if zud {
            FACT_REST_GAIN_ZUD
        } else {
            FACT_REST_GAIN
        };
        Ok(Report {
            op: OP_REST,
            label: LABEL_REST,
            base: before,
            value: after,
            flag: 0,
            facts: vec![Fact::new(kind, before, after, gain, stamina_recovery)],
        })
    }
    pub fn has_resources(&self, alive: bool) -> bool {
        alive && !self.action_spent
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replace_limiters_preserves_order() {
        let mut a = Activation::new();
        a.replace_limiters(vec!["s2".into(), "s1".into()]);
        assert_eq!(a.limiters(), ["s2", "s1"]);
        assert!(!a.may_trigger_once("s2").unwrap());
        assert!(a.may_trigger_once("s0").unwrap());
        a.mark_triggered("s3").unwrap();
        assert_eq!(a.limiters(), ["s2", "s1", "s3"]);
        a.replace_limiters(Vec::new());
        assert!(a.limiters().is_empty());
        assert!(a.may_trigger_once("s2").unwrap());
    }
    #[test]
    fn defaults_and_forwarding() {
        let mut a = Activation::new();
        assert_eq!((a.stamina(), a.movement_remaining(), a.ammo()), (10, 0, 0));
        assert!(!a.action_spent() && !a.resting() && !a.forced_rest());
        a.set_stamina(4);
        a.set_ammo(3);
        a.set_movement_remaining(2);
        a.set_steps_this_round(5);
        a.set_action_spent(true);
        a.set_resting(true);
        a.set_forced_rest(true);
        assert_eq!((a.stamina(), a.ammo(), a.movement_remaining()), (4, 3, 2));
        assert_eq!(
            (a.steps_this_round(), a.action_spent(), a.resting()),
            (5, true, true)
        );
        assert!(a.forced_rest());
        a.mark_triggered("s").unwrap();
        assert!(!a.may_trigger_once("s").unwrap());
        assert!(a.clone().limiters() == a.limiters());
    }
    #[test]
    fn speed_and_begin_round_vectors() {
        let mut a = Activation::new();
        a.set_stamina(3);
        let r = a.effective_speed(5, 2).unwrap();
        assert_eq!(r.value, 6);
        assert_eq!(r.facts.len(), 2);
        a.set_stamina(0);
        let r = a.effective_speed(1, -5).unwrap();
        assert_eq!(r.value, 1);
        assert_eq!(r.facts.last().unwrap().kind, FACT_SPEED_FLOOR);
        a.set_stamina(10);
        assert_eq!(a.effective_speed(i64::MAX, 1).unwrap_err(), Error::Overflow);
        a.set_movement_remaining(9);
        a.set_steps_this_round(4);
        a.set_action_spent(true);
        a.set_resting(true);
        a.mark_triggered("x").unwrap();
        let r = a.begin_round(4, 0, 10, 0, false).unwrap();
        assert_eq!(r.value, 4);
        assert_eq!((a.movement_remaining(), a.steps_this_round()), (4, 0));
        assert!(!a.action_spent() && !a.resting() && a.limiters().is_empty());
        a.set_stamina(0);
        a.set_forced_rest(true);
        let r = a.begin_round(4, 0, 10, 3, false).unwrap();
        assert_eq!((r.value, a.stamina(), a.movement_remaining()), (0, 5, 0));
        assert!(a.action_spent() && a.resting() && !a.forced_rest());
        let before = a.clone();
        assert_eq!(
            a.begin_round(i64::MAX, 1, 10, 0, false).unwrap_err(),
            Error::Overflow
        );
        assert_eq!(a, before);
    }
    #[test]
    fn extra_turn_limiter_reset_and_forced_rest() {
        let mut a = Activation::new();
        a.set_stamina(4);
        a.set_movement_remaining(2);
        a.set_steps_this_round(3);
        a.set_action_spent(true);
        let r = a
            .refresh_for_extra_turn(
                RefreshInput {
                    speed: 4,
                    contribution: 0,
                    stamina_base: 10,
                    stamina_recovery: 0,
                    zud: false,
                },
                false,
                true,
            )
            .unwrap();
        assert_eq!(r.value, 3);
        assert_eq!((a.movement_remaining(), a.steps_this_round()), (3, 0));
        assert!(!a.action_spent());
        a.set_forced_rest(true);
        a.set_stamina(1);
        let r = a
            .grant_extra_turn(
                true,
                "s",
                true,
                true,
                false,
                RefreshInput {
                    speed: 4,
                    contribution: 0,
                    stamina_base: 10,
                    stamina_recovery: 2,
                    zud: false,
                },
            )
            .unwrap();
        assert_eq!(
            (r.flag, r.value, a.stamina(), a.movement_remaining()),
            (1, 0, 5, 0)
        );
        assert!(a.resting() && a.action_spent() && !a.forced_rest());
        let before = a.clone();
        let r = a
            .grant_extra_turn(
                true,
                "s",
                true,
                false,
                false,
                RefreshInput {
                    speed: 4,
                    contribution: 0,
                    stamina_base: 10,
                    stamina_recovery: 0,
                    zud: false,
                },
            )
            .unwrap();
        assert_eq!((r.flag, r.facts[0].kind), (0, FACT_GRANT_REFUSED));
        assert_eq!(a, before);
        let dead = a
            .grant_extra_turn(
                false,
                "s",
                true,
                false,
                false,
                RefreshInput {
                    speed: 4,
                    contribution: 0,
                    stamina_base: 10,
                    stamina_recovery: 0,
                    zud: false,
                },
            )
            .unwrap();
        assert_eq!(
            (dead.label, dead.flag, dead.facts.len()),
            (LABEL_EXTRA_TURN_DEAD, 0, 0)
        );
        a.set_stamina(i64::MAX);
        a.set_forced_rest(true);
        let before = a.clone();
        let overflow = a.grant_extra_turn(
            true,
            "y",
            true,
            true,
            false,
            RefreshInput {
                speed: 4,
                contribution: 0,
                stamina_base: i64::MAX,
                stamina_recovery: 2,
                zud: false,
            },
        );
        assert_eq!(overflow.unwrap_err(), Error::Overflow);
        assert_eq!(a, before);
    }
    #[test]
    fn move_attack_rest_and_can_move() {
        let mut a = Activation::new();
        a.set_stamina(5);
        a.set_movement_remaining(4);
        a.set_steps_this_round(1);
        let r = a.spend_move(2, 2, false).unwrap();
        assert_eq!((r.base, r.value, a.stamina()), (4, 2, 3));
        assert_eq!((a.movement_remaining(), a.steps_this_round()), (2, 3));
        assert_eq!(r.facts.len(), 3);
        let before = a.clone();
        assert_eq!(a.spend_move(1, 1, false).unwrap().facts.len(), 3);
        assert_eq!((a.stamina(), a.movement_remaining()), (2, 1));
        a = before.clone();
        a.set_movement_remaining(i64::MIN);
        let before_overflow = a.clone();
        let r = a.spend_move(1, 0, false);
        assert!(r.is_err());
        assert_eq!(a, before_overflow);
        a.set_movement_remaining(2);
        assert_eq!(a.attack_stamina_cost(2).unwrap(), 1);
        assert_eq!(a.attack_stamina_cost(4).unwrap(), 2);
        let r = a.spend_attack(4, 0, true, false).unwrap();
        assert_eq!(
            (r.value, r.label, a.movement_remaining(), a.stamina()),
            (1, LABEL_RANGED_ATTACK_COST, 0, 1)
        );
        a.set_stamina(1);
        a.set_movement_remaining(5);
        let r = a.spend_attack(1, 0, false, false).unwrap();
        assert_eq!((r.value, a.stamina(), a.forced_rest()), (0, 0, true));
        assert!(a.action_spent());
        a.set_stamina(2);
        a.set_movement_remaining(5);
        a.set_action_spent(false);
        a.set_forced_rest(false);
        let r = a.spend_attack(2, 0, true, true).unwrap();
        assert_eq!(
            (
                r.value,
                a.stamina(),
                a.forced_rest(),
                a.movement_remaining()
            ),
            (2, 2, false, 0)
        );
        a.set_stamina(1);
        let r = a.rest(10, 3, false).unwrap();
        assert_eq!(
            (a.stamina(), r.value, r.facts[0].kind),
            (6, 6, FACT_REST_GAIN)
        );
        assert!(a.resting() && a.action_spent() && a.movement_remaining() == 0);
        a.set_stamina(9);
        let r = a.rest(10, 5, true).unwrap();
        assert_eq!((a.stamina(), r.facts[0].kind), (10, FACT_REST_GAIN_ZUD));
        a.set_action_spent(true);
        assert_eq!(a.can_move(0, true), REFUSAL_ACTION_SPENT);
        a.set_action_spent(false);
        assert_eq!(a.can_move(0, true), REFUSAL_RESTRICTED);
        a.set_movement_remaining(10);
        assert_eq!(a.can_move(11, false), REFUSAL_NO_MOVEMENT);
        assert_eq!(a.can_move(10, false), REFUSAL_OK);
        assert!(a.has_resources(true) && !a.has_resources(false));
        a.set_action_spent(true);
        assert!(!a.has_resources(true));
    }
}
