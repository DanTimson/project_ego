use crate::combatant::Combatant;

/// Band index n for morale >= 16. Iterative in the reference implementation;
/// this exact integer form returns the same value without floating sqrt.
pub fn band(morale: i64) -> i64 {
    // Original: n=1; while 15 + (n+1)*(n+2)/2 <= morale { n += 1 }.
    // (n+1)(n+2) is always even, so the condition is j(j+1) <= 2m-30 with j=n+1.
    if morale < 18 {
        return 1;
    }
    let threshold = 2i128 * i128::from(morale) - 30;
    let mut low = 2i128;
    let mut high = 2i128;
    while high * (high + 1) <= threshold {
        high *= 2;
    }
    while low < high {
        let mid = (low + high + 1) / 2;
        if mid * (mid + 1) <= threshold {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    low as i64
}

pub fn percent(unit: &Combatant) -> (i64, String) {
    if unit.has_flag("Боевое безумие") {
        return (0, "morale effects suppressed".to_string());
    }
    let morale = unit.morale;
    if morale <= 5 {
        let bonus = morale.max(0);
        return (-10i64 * (6 - bonus), format!("morale {morale}"));
    }
    if morale <= 15 {
        return (0, String::new());
    }
    (5i64 * band(morale), format!("morale {morale}"))
}

pub fn modifier(unit: &Combatant) -> (f64, String) {
    let (pct, note) = percent(unit);
    (1.0 + pct as f64 / 100.0, note)
}
