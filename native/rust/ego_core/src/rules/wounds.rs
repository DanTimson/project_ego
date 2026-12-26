use crate::combatant::Combatant;

pub fn modifier(unit: &Combatant) -> (f64, String) {
    if unit.has_flag("Не чувствует боли") || unit.has_flag("Боевое безумие")
    {
        return (1.0, "immune to wound penalty".to_string());
    }
    if unit.life as f64 >= unit.life_base as f64 * 0.5 {
        return (1.0, String::new());
    }
    (
        0.5 + unit.life as f64 / unit.life_base as f64,
        format!("life {}/{}", unit.life, unit.life_base),
    )
}
