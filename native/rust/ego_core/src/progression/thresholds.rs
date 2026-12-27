//! Unit and hero cumulative XP thresholds (CX-043 P1).
//!
//! Ported from `unit_threshold.gd` and `hero_thresholds.gd`; integer
//! division order and unsupported sentinel `-1` are preserved.

pub const UNIT_GENESIS_CAP: i64 = 30;
pub const UNSUPPORTED: i64 = -1;

/// Genesis ordinary unit cumulative XP for a target level.
pub fn unit_genesis(exp_mod: i64, level: i64) -> i64 {
    if !(1..=500).contains(&exp_mod) || !(1..=UNIT_GENESIS_CAP).contains(&level) {
        return UNSUPPORTED;
    }
    // A single final division, not a sum of rounded terms (FORMULAS §11).
    exp_mod * 5 * level * (level + 3) / 100
}

/// Highest Genesis level reached for cumulative XP, or `UNSUPPORTED`.
pub fn unit_genesis_level(exp_mod: i64, xp: i64) -> i64 {
    if xp < 0 || unit_genesis(exp_mod, 1) == UNSUPPORTED {
        return UNSUPPORTED;
    }
    for level in 1..=UNIT_GENESIS_CAP {
        if xp < unit_genesis(exp_mod, level) {
            return level - 1;
        }
    }
    UNIT_GENESIS_CAP
}

/// Documented NH 26.0620.f01 subset: no assumed rounding or cap.
pub fn unit_nh_260620_f01(exp_mod: i64, level: i64) -> i64 {
    if !(1..=600).contains(&exp_mod) || !(1..=20).contains(&level) {
        return UNSUPPORTED;
    }
    let numerator = exp_mod * 5 * level * (level + 3);
    if numerator % 100 != 0 {
        return UNSUPPORTED;
    }
    numerator / 100
}

/// Hero documented base table (cumulative XP), or `-1` outside 1..=30.
pub fn hero_base_xp(target_level: i64) -> i64 {
    if !(1..=30).contains(&target_level) {
        return -1;
    }
    let mut cost = 40;
    let mut total = cost;
    for level in 2..=target_level {
        if level <= 10 {
            cost += 30;
        } else if level <= 20 {
            cost += 60;
        } else {
            cost += 90;
        }
        total += cost;
    }
    total
}
