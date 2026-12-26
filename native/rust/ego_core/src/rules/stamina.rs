use crate::combatant::Combatant;
use crate::trace::Trace;
use crate::{Error, Result};

/// Returns `(multiplier, note)` from the live stamina value.
pub fn modifier(unit: &Combatant) -> (f64, String) {
    let stamina = unit.stamina();
    if stamina > 5 {
        (1.0, String::new())
    } else {
        (0.4 + 0.1 * stamina as f64, format!("stamina {stamina}"))
    }
}

pub fn speed_penalty(unit: &Combatant) -> i64 {
    let stamina = unit.stamina();
    if stamina > 4 {
        0
    } else if stamina >= 3 {
        -1
    } else {
        -2
    }
}

pub fn is_exhausted(unit: &Combatant) -> bool {
    unit.stamina() == 0
}

pub fn apply_tactical_drain(
    unit: &mut Combatant,
    amount: i64,
    semantic_suppression_effective: bool,
) -> Result<Trace> {
    if amount > 0 {
        return Err(Error::InvalidRequest);
    }
    let mut trace = Trace::new(format!("{}.stamina_delta", unit.name));
    let base = unit.stamina();
    trace.base = base as f64;
    let suppressed = semantic_suppression_effective || unit.has_flag("Неутомимый");
    if amount != 0 && suppressed {
        trace.step(
            "stamina.mutation_suppressed",
            base as f64,
            base as f64,
            format!("requested tactical stamina drain {amount:+}"),
        );
    } else if amount < 0 {
        let after = base.checked_add(amount).ok_or(Error::Overflow)?.max(0);
        unit.set_stamina(after);
        trace.step(
            "tactical stamina mutation",
            base as f64,
            unit.stamina() as f64,
            format!("signed resource delta {amount:+}"),
        );
    }
    trace.result = unit.stamina() as f64;
    Ok(trace)
}
