#!/usr/bin/env python3
"""CX-040 independent frozen differential comparator.

Runs the same deterministic inputs through the frozen control project and the
candidate project with the repository's external Godot driver script, compares
the encoded outputs byte for byte, and writes the cx040-differential-v1 report.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import random
import re
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
VERSION = "4.8.stable.official.6b1d9928d"
DRIVER = ROOT / "tools/cx040_diff_driver.gd"
CORRECTIONS = ROOT / "tools/cx040_corrections.gd"
CORRECTIONS_MINIMUMS = {"R1": 12, "R2": 12, "R3": 12, "R4": 12}
CORRECTIONS_REQUIRED = (
    "R1/flag_move", "R1/flag_approach",
    "R1/grantflag_modifier_move", "R1/grantflag_modifier_approach",
    "R1/grantflag_status_move", "R1/grantflag_status_approach",
    "R1/semantic_modifier_move", "R1/semantic_modifier_approach",
    "R1/semantic_status_move", "R1/semantic_status_approach",
    "R1/control_move", "R1/control_approach",
    "R2/enter_move", "R2/leave_move", "R2/stay_outside_move",
    "R2/stay_adjacent_move", "R2/control_no_aura_move",
    "R2/control_enemy_aura_move",
    "R2/enter_approach", "R2/leave_approach", "R2/stay_outside_approach",
    "R2/stay_adjacent_approach", "R2/control_no_aura_approach",
    "R2/control_enemy_aura_approach",
    "R3/fresh_view_alias", "R3/assign_noncanonical_values",
    "R3/mark_existing_true", "R3/mark_new_key_noncanonical",
    "R3/grant_false_repeat", "R3/grant_true_refuse",
    "R3/extra_turn_preserves_limiter", "R3/group_grant_once",
    "R3/group_grant_false_duplicates_alias", "R3/round_reset_alias",
    "R3/round_loop_begin_new_round", "R3/scenario_extra_turn",
    "R4/eligible_dictionary", "R4/eligible_array",
    "R4/unknown_unit_dictionary", "R4/unknown_unit_array",
    "R4/inactive_side_dictionary", "R4/inactive_side_array",
    "R4/spent_action_dictionary", "R4/spent_action_array",
    "R4/restricted_action_dictionary", "R4/restricted_action_array",
    "R4/halted_battle_dictionary", "R4/halted_battle_array",
)
WORK_BASE = ROOT / ".local/cx040"
SEED_SPATIAL = 400041
SEED_ACTIVATION = 400042
SEED_ROUND = 400043
SEED_COMMAND = 400044
MINIMUMS = {"spatial": 4096, "activation": 4096, "round": 1024, "command": 1024}
ERROR_RE = re.compile(
    r"^\s*(?:SCRIPT ERROR|Parse Error|Parser Error|Compile Error|Compiler Error|ERROR):",
    re.MULTILINE,
)
LOAD_ERROR_RE = re.compile(r"Failed to load script|CX040_DIFF_ERROR:")
CORRECTIONS_ERROR_RE = re.compile(r"CX040_CORR_ERROR:")


def digest_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def digest_file(path: Path) -> str:
    return digest_bytes(path.read_bytes())


def dump_json(path: Path, value: object) -> str:
    data = json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    path.write_text(data, encoding="utf-8")
    return digest_bytes(data.encode("utf-8"))


def choice(rng: random.Random, values: list):
    return values[rng.randrange(len(values))]


def build_spatial() -> dict:
    rng = random.Random(SEED_SPATIAL)
    dim_layouts = [
        [(9, 9), (24, 24)],
        [(24, 24), (9, 9)],
        [(9, 9), (1, 1), (24, 1), (1, 24)],
        [(24, 24), (5, 3)],
        [(9, 9), (24, 24)],
        [(9, 9), (24, 24)],
        [(24, 24), (9, 9)],
        [(9, 9), (5, 7)],
    ]
    ids_by_kind = {
        "obj": ["o0", "o1", "o2"],
        "int": [0, 1, -3, 7],
        "str": ["u", "x"],
        "null": [0],
    }
    kind_cycle = ["obj", "int", "str", "null", "obj", "int"]
    scenes = []
    for scene_index, dims in enumerate(dim_layouts):
        ops = []
        field_kinds = [kind_cycle[(scene_index + fi) % len(kind_cycle)]
            for fi in range(len(dims))]
        proxy_coords: dict[int, tuple[int, int, int]] = {}
        for fi, (w, h) in enumerate(dims):
            for col, row in [(0, 0), (w - 1, h - 1), (w // 2, h // 2)]:
                field_index = choice(rng, [0, 1, 2])
                value = choice(rng, [0, 1, 1, 2, 3, 5, 1000])
                ops.append([fi, "set", col, row, field_index, value])
            for _ in range(4):
                col = rng.randrange(w)
                row = rng.randrange(h)
                kind = field_kinds[fi]
                ident = choice(rng, ids_by_kind[kind])
                if rng.random() < 0.5:
                    ops.append([fi, "occ", col, row, kind, ident])
                else:
                    ops.append([fi, "place", kind, ident, col, row])
            proxy_id = fi * 4
            proxy_coords[proxy_id] = (fi, rng.randrange(w), rng.randrange(h))
            ops.append([fi, "proxy_store", proxy_id, proxy_coords[proxy_id][1],
                proxy_coords[proxy_id][2]])
        for _ in range(600):
            fi = rng.randrange(len(dims))
            w, h = dims[fi]
            if rng.random() < 0.10:
                col = choice(rng, [-1, w, w + 2, -9, 99])
                row = choice(rng, [-1, h, h + 1, -4, 77])
            else:
                col = rng.randrange(w)
                row = rng.randrange(h)
            roll = rng.randrange(100)
            if roll < 8:
                ops.append([fi, "set", col, row, rng.randrange(3),
                    choice(rng, [0, 1, 1, 2, 3, 5, 17, 1000])])
            elif roll < 16:
                kind = field_kinds[fi]
                ident = choice(rng, ids_by_kind[kind])
                ops.append([fi, "occ", col, row, kind, ident])
            elif roll < 23:
                kind = field_kinds[fi]
                ident = choice(rng, ids_by_kind[kind])
                ops.append([fi, "place", kind, ident, col, row])
            elif roll < 28:
                ops.append([fi, "remove", col, row])
            elif roll < 45:
                sc = col
                sr = row
                gc = rng.randrange(w)
                gr = rng.randrange(h)
                ops.append([fi, "path", sc, sr, gc, gr, bool(rng.randrange(2)),
                    choice(rng, [-2, -1, 0, 1, 2, 5, 20, 1000, 1 << 20])])
            elif roll < 58:
                start_col = choice(rng, [col, rng.randrange(-1, w + 1)])
                start_row = choice(rng, [row, rng.randrange(-1, h + 1)])
                ops.append([fi, "reach", start_col, start_row,
                    choice(rng, [-5, -1, 0, 1, 2, 5, 20, 100, 1000]),
                    bool(rng.randrange(2))])
            elif roll < 63:
                ops.append([fi, "neighbours", col, row])
            elif roll < 68:
                ops.append([fi, "within", col, row, choice(rng, [0, 1, 2, 3, 5])])
            elif roll < 73:
                ops.append([fi, "ring", col, row, choice(rng, [-1, 0, 1, 2, 4])])
            elif roll < 78:
                ops.append([fi, "line", col, row, rng.randrange(w), rng.randrange(h)])
            elif roll < 82:
                ops.append([fi, "adjacent", col, row])
            elif roll < 87:
                kind = field_kinds[fi]
                ident = choice(rng, ids_by_kind[kind])
                ops.append([fi, "find", kind, ident])
            elif roll < 91:
                ops.append([fi, "tile", col, row])
            elif roll < 94:
                ops.append([fi, "contains", col, row])
            elif roll < 96:
                proxy_id = choice(rng, sorted(proxy_coords.keys()))
                _, pcol, prow = proxy_coords[proxy_id]
                ops.append([proxy_id // 4, "proxy_check", proxy_id, pcol, prow])
            elif roll < 98:
                ops.append([fi, "snapshot"])
            else:
                ops.append([fi, "stats"])
        scenes.append({"fields": [list(pair) for pair in dims], "ops": ops})
    malformed = [
        {"kind": "path", "tiles": [], "start": [0, 0], "goal": [1, 0], "limit": -1},
        {"kind": "path", "tiles": [0], "start": [0, 0], "goal": [1, 0], "limit": -1},
        {"kind": "path", "tiles": [1, 0, -1, 0], "start": [1, 0], "goal": [1, 0],
         "limit": -1},
        {"kind": "path", "tiles": [1, 0, 0, 2], "start": [1, 0], "goal": [1, 0],
         "limit": -1},
        {"kind": "path", "tiles": [1, 0, 1, 0, 1, 0, 2, 0], "start": [1, 0],
         "goal": [1, 0], "limit": -1},
        {"kind": "path", "tiles": [1 << 32, 0, 1, 0], "start": [1, 0], "goal": [1, 0],
         "limit": -1},
        {"kind": "path", "tiles": [0, 0, 1, 0, 1, 0, 1, 0], "start": [0, 0],
         "goal": [1, 0], "ignore": True, "limit": 1 << 30},
        {"kind": "reach", "tiles": [0], "start": [0, 0], "budget": 5, "ignore": False},
        {"kind": "reach", "tiles": [1, 0, -2, 0], "start": [1, 0], "budget": 5,
         "ignore": False},
        {"kind": "reach", "tiles": [0, 0, 1, 0, 1, 0, 2, 0], "start": [0, 0],
         "budget": -3, "ignore": True},
    ]
    return {"scenes": scenes, "malformed": malformed}


def make_activation_unit(rng: random.Random, index: int) -> dict:
    flags = []
    if rng.random() < 0.12:
        flags.append("Неутомимый")
    if rng.random() < 0.10:
        flags.append("Зуд")
    subtypes = []
    for subtype in ["Демон", "Нежить", "Крысолюд", "Слуга Смерти"]:
        if rng.random() < 0.18:
            subtypes.append(subtype)
    restrictions = []
    if rng.random() < 0.16:
        restrictions = [choice(rng, ["movement", "melee", "ranged",
            "activated_action", "casting"])]
    once = ["s1", "s2"][:rng.randrange(3)]
    stamina_base = choice(rng, [5, 8, 10, 12])
    return {
        "name": f"u{index}", "speed": choice(rng, [0, 1, 2, 3, 4, 5, 6, 8]),
        "stamina_base": stamina_base,
        "stamina": choice(rng, [0, 1, 2, 3, 4, 5, 6, stamina_base, stamina_base + 2]),
        "stamina_recovery": choice(rng, [0, 0, 1, 2, 3]),
        "movement_remaining": choice(rng, [0, 1, 2, 3, 4, 6, 10]),
        "steps": choice(rng, [0, 1, 2, 3]),
        "action_spent": bool(rng.randrange(2)),
        "forced_rest": bool(rng.randrange(5) == 0),
        "resting": bool(rng.randrange(5) == 0),
        "ammo": choice(rng, [0, 1, 2, 3, 5]),
        "ammo_base": 5, "alive": bool(rng.randrange(10) != 0),
        "life": choice(rng, [0, 1, 5, 10]), "flags": flags,
        "subtypes": subtypes, "suppress": bool(rng.randrange(5) == 0),
        "restrictions": restrictions, "once": once,
    }


def activation_ops(rng: random.Random, count: int) -> list:
    ops = []
    set_fields = [
        ("movement_remaining", [0, 1, 2, 5, 10, 999999999]),
        ("steps_this_round", [0, 1, 2, 5, 100]),
        ("action_spent", [True, False]),
        ("stamina", [0, 1, 2, 3, 4, 5, 6, 10, 20]),
        ("forced_rest", [True, False]),
        ("resting", [True, False]),
        ("ammo", [0, 1, 2, 5, 999999999]),
        ("alive", [True, False]),
        ("speed", [0, 1, 2, 4, 7]),
        ("stamina_base", [1, 5, 10, 15]),
        ("stamina_recovery", [0, 1, 2, 4]),
    ]
    sources = ["s1", "s2", "s3", ""]
    for _ in range(count):
        roll = rng.randrange(100)
        if roll < 8:
            ops.append(["speed", choice(rng, [-9, -4, -2, -1, 0, 1, 2, 3, 5, 10])])
        elif roll < 13:
            ops.append(["begin", choice(rng, [-3, -1, 0, 1, 2, 5, 10])])
        elif roll < 20:
            ops.append(["refresh", bool(rng.randrange(2)), bool(rng.randrange(2)),
                choice(rng, [-2, 0, 1, 3, 5])])
        elif roll < 28:
            ops.append(["grant", choice(rng, sources), bool(rng.randrange(2)),
                bool(rng.randrange(2)), bool(rng.randrange(2)),
                choice(rng, [-2, 0, 1, 4])])
        elif roll < 34:
            ops.append(["can_move", choice(rng, [0, 1, 2, 3, 5, 10])])
        elif roll < 46:
            ops.append(["spend_move", choice(rng, [0, 1, 2, 3, 4]),
                choice(rng, [0, 0, 1, 2, 3, 5]), bool(rng.randrange(2))])
        elif roll < 51:
            ops.append(["attack_cost"])
        elif roll < 59:
            ops.append(["spend_attack", bool(rng.randrange(2))])
        elif roll < 67:
            ops.append(["spend_ranged", bool(rng.randrange(2)),
                choice(rng, [-2, 0, 1, 3])])
        elif roll < 73:
            ops.append(["rest"])
        elif roll < 78:
            ops.append(["has_resources"])
        elif roll < 82:
            ops.append(["once", choice(rng, sources)])
        elif roll < 86:
            ops.append(["mark", choice(rng, sources)])
        elif roll < 97:
            field_name, values = choice(rng, set_fields)
            ops.append(["set", field_name, choice(rng, values)])
        else:
            ops.append(["reset_round"])
    return ops


def build_activation() -> dict:
    rng = random.Random(SEED_ACTIVATION)
    sequences = []
    for index in range(56):
        sequences.append({"id": index, "unit": make_activation_unit(rng, index),
            "ops": activation_ops(rng, 75)})
    groups = []
    group_ops_templates = [
        ["unit_op", 0, "begin", 0],
        ["unit_op", 1, "spend_move", 2, 1, False],
        ["group_op", [], "Демон", "s1", True, False],
        ["unit_op", 2, "can_move", 1],
        ["group_op", [3], "Нежить", "s2", False, True],
        ["unit_op", 1, "spend_attack", False],
        ["unit_op", 0, "rest"],
        ["group_op", [0], "", "s3", True, False],
        ["unit_op", 3, "spend_ranged", False, 1],
        ["unit_op", 2, "set", "forced_rest", True],
        ["unit_op", 0, "begin", 2],
        ["group_op", [], "", "s4", False, False],
    ]
    for group_index in range(24):
        units = []
        for unit_index in range(4):
            spec = make_activation_unit(rng, group_index * 4 + unit_index)
            spec["subtypes"] = []
            if unit_index in (1, 2):
                spec["subtypes"].append("Демон")
            if unit_index in (2, 3):
                spec["subtypes"].append("Нежить")
            if unit_index == 3:
                spec["subtypes"].append("Слуга Смерти")
            units.append(spec)
        ops = [list(row) for row in group_ops_templates]
        groups.append({"id": group_index, "units": units, "ops": ops})
    return {"sequences": sequences, "groups": groups}


def build_round() -> dict:
    rng = random.Random(SEED_ROUND)
    scenes = []
    for index in range(48):
        if index % 8 == 5:
            ids = [7, 3]
        elif index % 8 == 6:
            ids = [3, 7]
        else:
            ids = [0, 1]
        if index % 4 == 0:
            init0 = init1 = 3
            attacker0 = True
        elif index % 4 == 1:
            init0 = init1 = 2
            attacker0 = False
        else:
            init0 = rng.randrange(6)
            init1 = rng.randrange(6)
            if init0 == init1:
                init1 = (init1 + 1) % 6
            attacker0 = bool(rng.randrange(2))
        sides = []
        for side_index in range(2):
            count = 1 + rng.randrange(3)
            units = []
            for unit_index in range(count):
                dead = index % 8 == 5 and side_index == 1
                units.append({
                    "id": f"s{index}u{side_index}_{unit_index}",
                    "speed": rng.randrange(1, 5), "stamina": rng.randrange(0, 11),
                    "stamina_base": 10, "movement_remaining": rng.randrange(0, 5),
                    "steps": rng.randrange(0, 3),
                    "action_spent": bool(rng.randrange(2)),
                    "forced_rest": bool(rng.randrange(6) == 0),
                    "resting": bool(rng.randrange(6) == 0),
                    "alive": not dead, "life": 0 if dead else rng.randrange(1, 12),
                })
            sides.append({"id": ids[side_index], "name": f"Side {ids[side_index]}",
                "leader_initiative": init0 if side_index == 0 else init1,
                "is_attacker": attacker0 if side_index == 0 else not attacker0,
                "units": units})
        unit0 = sides[0]["units"][0]["id"]
        unit1 = sides[1]["units"][0]["id"]
        unit1last = sides[1]["units"][-1]["id"]
        new_id = f"new{index}"
        ops = [
            ["first_side"],
            ["begin_battle"],
            ["activatable", ids[0]],
            ["phase_done", ids[0]],
            ["set_unit", 0, unit0, "action_spent", True],
            ["phase_done", ids[0]],
            ["auto_end"],
            ["end_phase"],
            ["activatable", ids[1]],
            ["set_unit", 1, unit1, "action_spent", True],
            ["auto_end"],
            ["set_passed", 1, True],
            ["end_phase"],
            ["erase_unit", 1, unit1last],
            ["activatable", ids[1]],
            ["append_unit", 1, {"id": new_id, "life": 5, "alive": True}],
            ["set_unit", 1, new_id, "movement_remaining", 2],
            ["set_unit", 1, new_id, "alive", False],
            ["set_unit", 1, new_id, "life", 0],
            ["battle_over"],
            ["set_active", ids[0]],
            ["set_round", 5],
            ["begin_round"],
            ["auto_end"],
        ]
        if index % 3 == 0:
            ops.insert(6, ["set_unit", 0, unit0, "movement_remaining", 0])
        scenes.append({"id": index, "sides": sides, "ops": ops})
    return {"scenes": scenes}


def first_side(init0: int, attacker0: bool, init1: int) -> int:
    if init0 != init1:
        return 0 if init0 > init1 else 1
    return 0 if attacker0 else 1


def command_battle(index: int) -> tuple[dict, list]:
    profile = "native" if index % 2 == 0 else "genesis"
    low_life = index >= 32
    life = 24 if low_life else 200
    if index % 6 == 0:
        init0 = init1 = 3
        attacker0 = True
    elif index % 6 == 1:
        init0 = init1 = 2
        attacker0 = False
    elif index % 7 == 5:
        init0 = 1
        init1 = 5
        attacker0 = True
    else:
        init0 = 2 + (index % 4)
        init1 = 1 + ((index * 5) % 3)
        if init0 == init1:
            init1 += 1
        attacker0 = index % 2 == 0
    tiles = [
        {"col": 0, "row": 0, "bf_object": 2, "move_cost": 2, "stam_cost": 1},
        {"col": 2, "row": 0, "bf_object": 2, "move_cost": 3, "stam_cost": 2},
        {"col": 5, "row": 4, "bf_object": 2, "move_cost": 2, "stam_cost": 1},
        {"col": 4, "row": 4, "bf_object": 2, "move_cost": 2, "stam_cost": 1},
        {"col": 5, "row": 2, "bf_object": 2, "move_cost": 2, "stam_cost": 1},
        {"col": 6, "row": 4, "bf_object": 6, "move_cost": 0},
        {"col": 7, "row": 2, "bf_object": 6, "move_cost": 0},
        {"col": 0, "row": 4, "bf_object": 6, "move_cost": 0},
        {"col": 5, "row": 0, "bf_object": 6, "move_cost": 0},
    ]

    def fighter(unit_id: str, at: list) -> dict:
        return {
            "id": unit_id, "name": unit_id.upper(), "at": at,
            "life": life, "life_base": life, "attack": 5, "counter_attack": 2,
            "ranged_attack": 5, "shooting_range": 7, "defence": 2,
            "ranged_defence": 2, "resist": 0, "speed": 6, "stamina": 6,
            "stamina_base": 10, "morale": 10, "ammo": 4, "ammo_base": 4,
            "stamina_recovery": 2,
        }

    units_a = [fighter("a0", [1, 1]), fighter("a1", [1, 3]),
        fighter("a2", [2, 3]), fighter("a3", [0, 1])]
    units_b = [fighter("b0", [4, 1]), fighter("b1", [6, 3]),
        fighter("b2", [3, 3]), fighter("b3", [6, 1])]
    if index % 9 == 1:
        units_a[0]["modifiers"] = [{"ability": 101, "handler": "stat_delta",
            "power": 1, "params": {"stat": "speed"}}]
    elif index % 9 == 2:
        units_a[1]["statuses"] = [{"id": "cx040-ranged-block",
            "name": "Ranged block", "duration": 3, "restrictions": ["ranged"],
            "hostile": True}]
    elif index % 9 == 4:
        units_a[1]["shooting_range"] = 3
    elif index % 9 == 5:
        units_a[0]["statuses"] = [{"id": "cx040-move-block",
            "name": "Move block", "duration": 3, "restrictions": ["movement"],
            "hostile": True}]
    elif index % 9 == 6:
        for unit in (units_a[0], units_b[0]):
            unit["modifiers"] = [{"ability": 18, "handler": "noop",
                "semantics": ["stamina.mutation_suppressed"]}]
    elif index % 9 == 7:
        units_a[1]["ammo"] = 0
        units_a[1]["ammo_base"] = 0
    elif index % 9 == 8:
        units_a[2]["statuses"] = [{"id": "cx040-action-block",
            "name": "Action block", "duration": 3,
            "restrictions": ["activated_action"], "hostile": True}]
    if index % 13 == 5:
        units_a[0]["statuses"] = units_a[0].get("statuses", [])
        units_a[0]["statuses"].append({"id": "cx040-melee-block",
            "name": "Melee block", "duration": 3, "restrictions": ["melee"],
            "hostile": True})
    actions = [
        {"id": "crushing_blow", "source_id": 59, "name": "Synthetic Crushing Blow",
         "target": 1, "cost_stamina": 2, "attack_surcharge": True,
         "is_attack": True, "damage_scale": 1.5},
        {"id": "shield_bash", "source_id": 388, "name": "Synthetic Shield Bash",
         "target": 1, "cost_stamina": 1, "attack_surcharge": True,
         "consumes_action": True, "magnitude": 2, "is_attack": True,
         "damage_scale": 0.0, "excluded_targets": ["Бестелесный"]},
    ]
    spec = {
        "name": f"cx040-command-{index}", "profile": profile,
        "seed": 40000 + index * 101,
        "battlefield": {"width": 8, "height": 5, "tiles": tiles},
        "sides": [
            {"id": 0, "name": "Alpha", "leader_initiative": init0,
             "is_attacker": attacker0, "units": units_a},
            {"id": 1, "name": "Beta", "leader_initiative": init1,
             "is_attacker": not attacker0, "units": units_b},
        ],
        "commands": [],
    }
    if index % 9 != 3:
        spec["actions"] = actions
    if profile == "genesis":
        spec["death_replacement_load_mode"] = "permissive"
    active = first_side(init0, attacker0, init1)
    commands: list = []
    for round_index in range(2):
        for side in (active, 1 - active):
            if side == 0:
                u = ["a0", "a1", "a2", "a3"]
                e = ["b0", "b1", "b2", "b3"]
                dest = [1, 2] if round_index == 0 else [3, 2]
                support = [0, 1]
            else:
                u = ["b0", "b1", "b2", "b3"]
                e = ["a0", "a1", "a2", "a3"]
                dest = [4, 2] if round_index == 0 else [5, 2]
                support = [6, 1]
            commands.extend([
                {"op": "move", "unit": u[0], "to": dest},
                {"op": "attack", "unit": u[0], "target": e[0]},
                {"op": "action", "unit": u[2], "action": "crushing_blow",
                 "target": e[2]},
                {"op": "shoot", "unit": u[1], "target": e[1]},
                {"op": "action", "unit": u[3], "action": "crushing_blow",
                 "target": e[0]},
                {"op": "move", "unit": u[3], "to": "bad"},
                {"op": "rest", "unit": u[3]},
                {"op": "move", "unit": u[1], "to": support},
                {"op": "shoot", "unit": u[1], "target": e[1]},
                {"op": "attack", "unit": u[2], "target": e[2]},
                {"op": "action", "unit": u[2], "action": "shield_bash",
                 "target": e[2]},
                {"op": "attack", "unit": u[0], "target": u[2]},
                {"op": "move", "unit": "ghost", "to": [0, 0]},
                {"op": "bogus", "unit": u[0]},
                {"op": "end_phase"},
            ])
    return spec, commands


def build_command() -> dict:
    battles = []
    for index in range(36):
        spec, commands = command_battle(index)
        battles.append({"name": spec["name"], "spec": spec, "commands": commands,
            "replay": index in {0, 2, 17, 34}})
    skirmish = json.loads((ROOT / "scenarios/skirmish.json").read_text(encoding="utf-8"))
    playable = json.loads(
        (ROOT / "scenarios/playable_tactical_slice.json").read_text(encoding="utf-8"))
    content_battles = [
        {"path": "res://scenarios/skirmish.json",
         "commands": skirmish.get("commands", [])},
        {"path": "res://scenarios/playable_tactical_slice.json", "commands": [
            {"op": "move", "unit": "azure-vanguard-01", "to": [2, 1]},
            {"op": "attack", "unit": "azure-vanguard-01",
             "target": "crimson-guard-42"},
            {"op": "shoot", "unit": "azure-ranger-17",
             "target": "crimson-marksman-88"},
            {"op": "move", "unit": "azure-ranger-17", "to": [0, 2]},
            {"op": "rest", "unit": "azure-ranger-17"},
            {"op": "end_phase"},
            {"op": "move", "unit": "crimson-guard-42", "to": [4, 1]},
            {"op": "end_phase"},
        ]},
    ]
    return {"battles": battles, "content_battles": content_battles}


def locate_godot() -> str:
    requested = os.environ.get("GODOT_BIN")
    if not requested:
        raise RuntimeError("GODOT_BIN is required")
    candidate = Path(requested).expanduser()
    if candidate.is_file() and os.access(candidate, os.X_OK):
        return str(candidate.resolve())
    resolved = None
    for directory in os.environ.get("PATH", "").split(os.pathsep):
        probe = Path(directory) / requested
        if probe.is_file() and os.access(probe, os.X_OK):
            resolved = str(probe.resolve())
            break
    if resolved is None:
        raise RuntimeError(f"GODOT_BIN does not name an executable: {requested}")
    return resolved


def validate_roots() -> tuple[Path, Path]:
    control_value = os.environ.get("EGO_CX040_CONTROL")
    if not control_value:
        raise RuntimeError("EGO_CX040_CONTROL is required")
    control = Path(control_value).resolve()
    candidate = ROOT.resolve()
    if control == candidate:
        raise RuntimeError("EGO_CX040_CONTROL must not be the candidate project")
    for tag, root in (("frozen", control), ("candidate", candidate)):
        if not (root / "project.godot").is_file():
            raise RuntimeError(f"{tag} project.godot is missing: {root}")
        if not (root / ".godot/global_script_class_cache.cfg").is_file():
            raise RuntimeError(
                f"{tag} project has no Godot class cache; run Godot --headless --import once: {root}"
            )
    if not DRIVER.is_file():
        raise RuntimeError(f"driver is missing: {DRIVER}")
    if not CORRECTIONS.is_file():
        raise RuntimeError(f"corrections script is missing: {CORRECTIONS}")
    return control, candidate


def run_godot(godot: str, root: Path, args: list[str], cwd: Path, timeout: int = 900):
    command = [godot, *args]
    result = subprocess.run(command, cwd=str(cwd), text=True,
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=timeout)
    return command, result


def run_driver(godot: str, root: Path, inputs: Path, outdir: Path,
        commands_log: list) -> dict:
    outdir.mkdir(parents=True, exist_ok=True)
    args = ["--headless", "--path", str(root), "--script", str(DRIVER), "--",
        str(inputs), str(outdir)]
    command, result = run_godot(godot, root, args, root)
    (outdir / "stdout.log").write_text(result.stdout, encoding="utf-8")
    commands_log.append({"root": str(root), "cwd": str(root), "command": command,
        "returncode": result.returncode, "stdout": str(outdir / "stdout.log")})
    if result.returncode != 0:
        raise RuntimeError(
            f"driver failed for {root} (exit {result.returncode}):\n{result.stdout[-4000:]}"
        )
    if ERROR_RE.search(result.stdout) or LOAD_ERROR_RE.search(result.stdout):
        raise RuntimeError(f"driver reported errors for {root}:\n{result.stdout[-4000:]}")
    summary_path = outdir / "summary.json"
    if not summary_path.is_file():
        raise RuntimeError(f"driver did not write summary for {root}")
    summary = json.loads(summary_path.read_text(encoding="utf-8"))
    if not isinstance(summary, dict):
        raise RuntimeError("malformed summary")
    for domain in MINIMUMS:
        if domain not in summary:
            raise RuntimeError(f"summary missing domain {domain}")
        rows_path = outdir / f"{domain}.rows"
        if not rows_path.is_file():
            raise RuntimeError(f"missing rows file {rows_path}")
        line_count = len(rows_path.read_bytes().splitlines())
        if line_count != int(summary[domain]["rows"]):
            raise RuntimeError(f"row count mismatch in {rows_path}")
    return summary


def validate_corrections(summary: dict, rows_path: Path) -> None:
    if not isinstance(summary, dict) or summary.get("schema") != "cx040-corrections-v1":
        raise RuntimeError("malformed corrections summary")
    if summary.get("failures"):
        raise RuntimeError(f"corrections reported failures: {summary['failures'][:3]}")
    if summary.get("missing"):
        raise RuntimeError(f"corrections reported missing coverage: {summary['missing'][:8]}")
    if summary.get("complete") is not True:
        raise RuntimeError("corrections summary incomplete")
    rows = rows_path.read_bytes().splitlines()
    if len(rows) != int(summary.get("rows", -1)):
        raise RuntimeError(f"corrections row count mismatch in {rows_path}")
    labels = []
    for line in rows:
        if b"\t" not in line:
            raise RuntimeError("corrections row missing label separator")
        labels.append(line.split(b"\t", 1)[0].decode("utf-8"))
    if labels != summary.get("labels"):
        raise RuntimeError("corrections labels mismatch")
    coverage = summary.get("coverage", {})
    if not isinstance(coverage, dict):
        raise RuntimeError("corrections coverage malformed")
    for label in CORRECTIONS_REQUIRED:
        if int(coverage.get(label, 0)) <= 0:
            raise RuntimeError(f"corrections coverage missing {label}")
    counts = summary.get("counts", {})
    if not isinstance(counts, dict):
        raise RuntimeError("corrections counts malformed")
    for category, minimum in CORRECTIONS_MINIMUMS.items():
        if int(counts.get(category, 0)) < minimum:
            raise RuntimeError(
                f"corrections {category} count {counts.get(category, 0)} below minimum {minimum}"
            )


def run_corrections(godot: str, root: Path, outdir: Path,
        commands_log: list) -> tuple[bytes, dict]:
    outdir.mkdir(parents=True, exist_ok=True)
    args = ["--headless", "--path", str(root), "--script", str(CORRECTIONS),
        "--", str(outdir)]
    command, result = run_godot(godot, root, args, root)
    (outdir / "corrections_stdout.log").write_text(result.stdout, encoding="utf-8")
    commands_log.append({"root": str(root), "cwd": str(root), "command": command,
        "returncode": result.returncode,
        "stdout": str(outdir / "corrections_stdout.log")})
    if result.returncode != 0:
        raise RuntimeError(
            f"corrections failed for {root} (exit {result.returncode}):\n"
            f"{result.stdout[-4000:]}"
        )
    if ERROR_RE.search(result.stdout) or LOAD_ERROR_RE.search(result.stdout) \
            or CORRECTIONS_ERROR_RE.search(result.stdout):
        raise RuntimeError(f"corrections reported errors for {root}:\n"
            f"{result.stdout[-4000:]}")
    rows_path = outdir / "corrections.rows"
    summary_path = outdir / "corrections_summary.json"
    if not rows_path.is_file():
        raise RuntimeError(f"corrections did not write rows for {root}")
    if not summary_path.is_file():
        raise RuntimeError(f"corrections did not write summary for {root}")
    summary = json.loads(summary_path.read_text(encoding="utf-8"))
    validate_corrections(summary, rows_path)
    return rows_path.read_bytes(), summary


def validate_summary(domain: str, summary: dict) -> None:
    domain_summary = summary[domain]
    count = int(domain_summary["rows"])
    if count < MINIMUMS[domain]:
        raise RuntimeError(f"{domain} count {count} below minimum {MINIMUMS[domain]}")
    if domain == "spatial" and int(domain_summary["malformed"]) < 5:
        raise RuntimeError("spatial malformed counterexamples incomplete")
    if domain == "activation" and int(domain_summary["group_rows"]) <= 0:
        raise RuntimeError("activation isolation rows missing")
    if domain == "round":
        coverage = domain_summary["coverage"]
        for key in ["first_side", "begin_battle", "auto_end_true",
                "auto_end_false", "end_phase", "end_phase_true", "battle_over_true",
                "erase_unit_true", "append_unit", "tie_attacker0", "tie_attacker1",
                "phase_done_true"]:
            if int(coverage.get(key, 0)) <= 0:
                raise RuntimeError(f"round coverage missing {key}")
    if domain == "command":
        command_summary = domain_summary
        if int(command_summary["battles"]) < 32:
            raise RuntimeError("command battles below 32")
        if int(command_summary["replay_checks"]) <= 0:
            raise RuntimeError("command replay checks missing")
        if int(command_summary["content_rows"]) <= 0:
            raise RuntimeError("content scenario rows missing")
        coverage = command_summary["coverage"]
        for profile in ("native", "genesis"):
            for key in ("move:accepted", "attack:accepted", "shoot:accepted",
                    "rest:accepted", "action:accepted", "end_phase:accepted",
                    "attack_approach:accepted", "move:refused", "attack:refused",
                    "shoot:refused", "rest:refused", "action:refused"):
                full_key = f"{profile}:{key}"
                if int(coverage.get(full_key, 0)) <= 0:
                    raise RuntimeError(f"command coverage missing {full_key}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", default=".local/cx040/differential.json")
    args = parser.parse_args()
    try:
        godot = locate_godot()
        version_command, version_result = run_godot(godot, ROOT,
            ["--version"], ROOT, timeout=60)
        if version_result.returncode != 0 or version_result.stdout.strip() != VERSION:
            raise RuntimeError(
                f"expected Godot {VERSION}, got {version_result.stdout.strip()!r}"
            )
        control, candidate = validate_roots()
        work = WORK_BASE / f"differential-{int(time.time() * 1000)}-{os.getpid()}"
        inputs_dir = work / "inputs"
        inputs_dir.mkdir(parents=True, exist_ok=True)
        corpus = {
            "spatial": build_spatial(),
            "activation": build_activation(),
            "round": build_round(),
            "command": build_command(),
        }
        input_hashes = {}
        for domain, value in corpus.items():
            input_hashes[domain] = dump_json(inputs_dir / f"{domain}.json", value)
        commands_log = [{
            "godot_version_check": version_command,
            "godot_version_output": version_result.stdout.strip(),
        }]
        frozen_dir = work / "frozen"
        candidate_dir = work / "candidate"
        frozen_summary = run_driver(godot, control, inputs_dir, frozen_dir,
            commands_log)
        candidate_summary = run_driver(godot, candidate, inputs_dir,
            candidate_dir, commands_log)
        metadata = {
            "seeds": {
                "spatial": SEED_SPATIAL, "activation": SEED_ACTIVATION,
                "round": SEED_ROUND, "command": SEED_COMMAND,
            },
            "godot": VERSION,
            "godot_bin": godot,
            "driver": str(DRIVER),
            "driver_sha256": digest_file(DRIVER),
            "inputs": input_hashes,
            "runs": commands_log,
        }
        (work / "commands.json").write_text(
            json.dumps(metadata, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
            encoding="utf-8")
        if frozen_summary != candidate_summary:
            raise RuntimeError("driver summaries differ between frozen and candidate")
        for domain in MINIMUMS:
            validate_summary(domain, frozen_summary)
        domains_report = {}
        for domain in ("spatial", "activation", "round", "command"):
            frozen_rows_path = frozen_dir / f"{domain}.rows"
            candidate_rows_path = candidate_dir / f"{domain}.rows"
            frozen_rows = frozen_rows_path.read_bytes().splitlines()
            candidate_rows = candidate_rows_path.read_bytes().splitlines()
            if len(frozen_rows) != len(candidate_rows):
                raise RuntimeError(
                    f"{domain} row count differs: {len(frozen_rows)} vs {len(candidate_rows)}"
                )
            if frozen_rows != candidate_rows:
                for index, (left, right) in enumerate(
                        zip(frozen_rows, candidate_rows, strict=True)):
                    if left != right:
                        raise RuntimeError(
                            f"{domain} differs at zero-based row {index}: "
                            f"{len(left)} vs {len(right)} bytes"
                        )
            domains_report[domain] = {
                "count": len(frozen_rows),
                "input_sha256": input_hashes[domain],
                "frozen_sha256": digest_file(frozen_rows_path),
                "candidate_sha256": digest_file(candidate_rows_path),
            }
        frozen_corr_rows, frozen_corr_summary = run_corrections(
            godot, control, frozen_dir, commands_log)
        candidate_corr_rows, candidate_corr_summary = run_corrections(
            godot, candidate, candidate_dir, commands_log)
        if frozen_corr_summary != candidate_corr_summary:
            raise RuntimeError("corrections summaries differ between frozen and candidate")
        if frozen_corr_rows != candidate_corr_rows:
            frozen_lines = frozen_corr_rows.splitlines()
            candidate_lines = candidate_corr_rows.splitlines()
            if len(frozen_lines) != len(candidate_lines):
                raise RuntimeError(
                    f"corrections row count differs: {len(frozen_lines)} vs "
                    f"{len(candidate_lines)}"
                )
            for index, (left, right) in enumerate(
                    zip(frozen_lines, candidate_lines, strict=True)):
                if left != right:
                    label = left.split(b"\t", 1)[0].decode("utf-8", "replace")
                    raise RuntimeError(
                        f"corrections differ at row {index} ({label}): "
                        f"{len(left)} vs {len(right)} bytes"
                    )
            raise RuntimeError("corrections rows differ")
        metadata["runs"] = commands_log
        (work / "commands.json").write_text(
            json.dumps(metadata, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
            encoding="utf-8")
        report = {
            "schema": "cx040-differential-v1",
            "godot": VERSION,
            "domains": domains_report,
        }
        output_path = Path(args.output)
        if not output_path.is_absolute():
            output_path = Path.cwd() / output_path
        output_path.parent.mkdir(parents=True, exist_ok=True)
        output_path.write_text(
            json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
            encoding="utf-8")
        print(f"seed={SEED_SPATIAL},{SEED_ACTIVATION},{SEED_ROUND},{SEED_COMMAND} "
            f"work={work} output={output_path}")
        for domain in ("spatial", "activation", "round", "command"):
            entry = domains_report[domain]
            print(f"{domain}: count={entry['count']} "
                f"input={entry['input_sha256']} "
                f"frozen={entry['frozen_sha256']} "
                f"candidate={entry['candidate_sha256']}")
        print(f"corrections: count={len(frozen_corr_rows.splitlines())} "
            f"frozen={digest_bytes(frozen_corr_rows)} "
            f"candidate={digest_bytes(candidate_corr_rows)}")
        return 0
    except Exception as exc:
        import traceback
        print(f"ERROR: {exc}", file=sys.stderr)
        traceback.print_exc()
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
