//! Headless native battle CLI.
//!
//! Reads one normalized JSON request on stdin and writes one JSON reply to
//! stdout. The request is a scenario specification (already-normalized owned
//! inputs) with an optional scripted `commands` array or a single `command`.
//!
//! ```text
//! { "name": .., "seed": .., "profile": "native", "battlefield": ..,
//!   "sides": [..], "actions": [..], "commands": [..] }
//! ```
//!
//! No Godot, no external inputs, no network. Nonzero exit on malformed input.

#![forbid(unsafe_code)]

use std::io::{self, Read};

use ego_core::battle::{Battle, Command, CommandReply, RunResult};
use ego_core::bridge::{ExactValue, field as exact_field};
use serde_json::{Value, json};

const MAX_INPUT: usize = 8 * 1024 * 1024;

fn command_reply(value: &CommandReply) -> Value {
    value.to_json()
}

fn run() -> Result<Value, String> {
    let mut data = Vec::new();
    io::stdin()
        .take(MAX_INPUT as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|_| "failed to read stdin".to_string())?;
    if data.len() > MAX_INPUT {
        return Err("input too large".to_string());
    }
    let request: Value = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    if !request.is_object() {
        return Err("request must be an object".to_string());
    }
    let exact = ExactValue::from_json(&request)?;
    let exact_map = exact
        .as_object()
        .ok_or_else(|| "request must be an object".to_string())?;

    let mut battle = Battle::build_from_exact(&exact)?;
    if !battle.construction_error.is_empty() {
        return Ok(json!({
            "ok": false,
            "construction_error": battle.construction_error,
        }));
    }

    if let Some(commands) = exact_field(exact_map, "commands") {
        let scripted: Vec<Command> = Battle::parse_commands_exact(commands)?;
        let result = run_scripted(&mut battle, &scripted);
        let mut out = result.to_json();
        if let Value::Object(map) = &mut out {
            map.insert("ok".into(), Value::Bool(true));
        }
        return Ok(out);
    }

    if let Some(command) = exact_field(exact_map, "command") {
        let command = Command::from_exact(command)?;
        let mut result = match battle.begin_battle() {
            Ok(()) => battle.execute_command(&command),
            Err(_) => CommandReply {
                accepted: false,
                command: command.op.clone(),
                reason: "battle construction failed".to_string(),
                ..CommandReply::default()
            },
        };
        if battle.battle_over() && !result.battle_over {
            result.battle_over = true;
            result.winner = battle.winning_side();
        }
        return Ok(json!({
            "ok": true,
            "command": command_reply(&result),
            "final": battle.final_state(),
            "round": battle.round_number(),
            "active_side": battle.active_side(),
        }));
    }

    // Build-and-begin only: report the initial state.
    let _ = battle.begin_battle();
    Ok(json!({
        "ok": true,
        "name": battle.name,
        "seed": battle.seed,
        "profile": battle.profile,
        "round": battle.round_number(),
        "active_side": battle.active_side(),
        "final": battle.final_state(),
    }))
}

fn run_scripted(battle: &mut Battle, commands: &[Command]) -> RunResult {
    battle.run(commands)
}

fn main() {
    match run() {
        Ok(value) => println!("{value}"),
        Err(message) => {
            println!("{}", json!({"ok": false, "error": message}));
            std::process::exit(2);
        }
    }
}
