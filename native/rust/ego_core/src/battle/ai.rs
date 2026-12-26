//! Project EGO demo tactical policy (Crimson), ported to the native command
//! surface. Mirrors `core/battle/ai/policy.gd`; no random selection.

use super::{Battle, Command, CommandReply, axial_to_offset, offset_to_axial};
use crate::spatial::Spatial;

pub const CRIMSON: i64 = 1;
pub const COMMAND_LIMIT: usize = 64;

fn live(battle: &Battle, round_number: i64, side_id: i64) -> bool {
    battle.runtime_error.is_empty()
        && !battle.battle_over()
        && battle.active_side() == side_id
        && battle.round_number() == round_number
}

fn living_all(battle: &Battle) -> Vec<String> {
    battle
        .unit_ids()
        .into_iter()
        .filter(|id| battle.unit(id).is_some_and(|u| u.alive && u.life > 0))
        .collect()
}

pub fn unit_position_offset(battle: &Battle, id: &str) -> (i64, i64) {
    match battle.unit_position(id) {
        Some(hex) if battle.field.contains(hex) => {
            let (col, row) = axial_to_offset(hex);
            (col, row)
        }
        _ => (-1, -1),
    }
}

fn nearest(battle: &Battle, cell: (i64, i64), side_id: i64) -> i64 {
    let mut distance: i64 = 2_147_483_647;
    for id in living_all(battle) {
        if battle.side_of(&id) != Some(side_id)
            && let Some(target) = battle.unit_position(&id)
        {
            let cell_axial = offset_to_axial(cell.0, cell.1);
            distance = distance.min(Spatial::distance(cell_axial, target));
        }
    }
    distance
}

pub fn legal_melee_targets(battle: &Battle, unit_id: &str) -> Vec<String> {
    let mut out = Vec::new();
    for id in living_all(battle) {
        let command = Command {
            op: "attack".to_string(),
            unit: Some(unit_id.to_string()),
            target: Some(id.clone()),
            ..Command::default()
        };
        if battle.query_command(&command).accepted {
            out.push(id);
        }
    }
    out
}

pub fn legal_ranged_targets(battle: &Battle, unit_id: &str) -> Vec<String> {
    let mut out = Vec::new();
    for id in living_all(battle) {
        let command = Command {
            op: "shoot".to_string(),
            unit: Some(unit_id.to_string()),
            target: Some(id.clone()),
            ..Command::default()
        };
        if battle.query_command(&command).accepted {
            out.push(id);
        }
    }
    out
}

pub fn reachable_cells(battle: &Battle, unit_id: &str) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    if battle.unit(unit_id).is_none_or(|u| {
        !u.alive
            || !battle
                .activatable(battle.active_side())
                .contains(&unit_id.to_string())
    }) {
        return out;
    }
    for row in 0..battle.field.height() {
        for col in 0..battle.field.width() {
            let command = Command {
                op: "move".to_string(),
                unit: Some(unit_id.to_string()),
                to: Some([col, row]),
                ..Command::default()
            };
            if battle.query_command(&command).accepted {
                out.push((col, row));
            }
        }
    }
    out
}

pub fn choose_command(battle: &Battle, side_id: i64) -> Option<Command> {
    if !live(battle, battle.round_number(), side_id) {
        return None;
    }
    let mut units = battle.activatable(side_id);
    units.sort();
    for unit_id in units {
        for op in ["shoot", "attack"] {
            let mut targets = if op == "shoot" {
                legal_ranged_targets(battle, &unit_id)
            } else {
                legal_melee_targets(battle, &unit_id)
            };
            targets.sort();
            if let Some(target) = targets.first() {
                return Some(Command {
                    op: op.to_string(),
                    unit: Some(unit_id),
                    target: Some(target.clone()),
                    ..Command::default()
                });
            }
        }
        let start = unit_position_offset(battle, &unit_id);
        let mut best_distance = nearest(battle, start, side_id);
        let mut best: Option<(i64, i64)> = None;
        for cell in reachable_cells(battle, &unit_id) {
            let distance = nearest(battle, cell, side_id);
            if distance < best_distance {
                best_distance = distance;
                best = Some(cell);
            }
        }
        if let Some((col, row)) = best {
            return Some(Command {
                op: "move".to_string(),
                unit: Some(unit_id),
                to: Some([col, row]),
                ..Command::default()
            });
        }
    }
    None
}

#[derive(Clone, Debug, Default)]
pub struct AiReport {
    pub commands: Vec<Command>,
    pub results: Vec<CommandReply>,
    pub reason: String,
}

pub fn run_phase(battle: &mut Battle) -> AiReport {
    let mut report = AiReport::default();
    let round_number = battle.round_number();
    for _ in 0..COMMAND_LIMIT {
        if !live(battle, round_number, CRIMSON) {
            return report;
        }
        let Some(command) = choose_command(battle, CRIMSON) else {
            break;
        };
        let result = battle.execute_command(&command);
        report.commands.push(command);
        report.results.push(result.clone());
        if result.errored {
            report.reason = if result.runtime_error.is_empty() {
                "Battle runtime error.".to_string()
            } else {
                result.runtime_error.clone()
            };
            return report;
        }
        if !result.accepted {
            report.reason = result.reason.clone();
            break;
        }
    }
    if live(battle, round_number, CRIMSON) {
        let command = Command {
            op: "end_phase".to_string(),
            ..Command::default()
        };
        let result = battle.execute_command(&command);
        report.commands.push(command);
        report.results.push(result.clone());
        if !result.accepted || result.errored {
            report.reason = if result.errored {
                result.runtime_error.clone()
            } else {
                result.reason.clone()
            };
        }
    }
    report
}
