use crate::Hex;
use crate::combatant::Combatant;

use super::damage::{self, DamageContext};
use crate::Result;

pub fn command_entry_charge(attacker: Hex, target: Hex, movement_requested: bool) -> i64 {
    if !movement_requested {
        return 0;
    }
    let dq = (i64::from(target.0) - i64::from(attacker.0)).abs();
    let dr = (i64::from(target.1) - i64::from(attacker.1)).abs();
    (dq + dr - 2).max(0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChargeDecision {
    pub applicable: bool,
    pub value: i64,
}

pub fn genesis_charge(
    unit: &Combatant,
    attacker: Hex,
    target: Hex,
    movement_requested: bool,
    combat: Option<&DamageContext<'_>>,
) -> Result<ChargeDecision> {
    let applicable = damage::has_effective_modifier(unit, 0x25, combat);
    let value = if applicable {
        command_entry_charge(attacker, target, movement_requested)
    } else {
        0
    };
    Ok(ChargeDecision { applicable, value })
}
