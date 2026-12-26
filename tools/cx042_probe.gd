# tools/cx042_probe.gd
# Temporary migration probe for CX-042 workstream P (baseline only).
#
# Standalone SceneTree script. Executes the CURRENT PUBLIC GODOT PATH (Scenario,
# ManualBattleSession, CrimsonPolicy), never Rust internals. Accepts exactly one
# output filename after `--` and writes deterministic canonical JSON:
#
#     $GODOT_BIN --headless --path . --script tools/cx042_probe.gd -- OUT.json
#
# The output is the sealed baseline for the R/B/I cutover: it is run twice on the
# frozen baseline and twice on the candidate and must remain byte-identical.
# No timestamps, host paths, counters or skipped cases are emitted.
extends SceneTree

const CONTRACT := "ego_core/1"

var output_path := ""


func _initialize() -> void:
	_run.call_deferred()


# -- deterministic JSON canonicalisation -------------------------------------

## Recursively canonicalise a value for stable JSON: sort Dictionary keys,
## preserve Array order, convert Vector2i/Vector2 to [x, y] pairs.
static func _canonical(value: Variant) -> Variant:
	match typeof(value):
		TYPE_DICTIONARY:
			var source: Dictionary = value
			var keys: Array = source.keys()
			keys.sort_custom(func(a: Variant, b: Variant) -> bool:
				return String(a) < String(b))
			var out := {}
			for key in keys:
				out[key] = _canonical(source[key])
			return out
		TYPE_ARRAY:
			var source_array: Array = value
			var out_array: Array = []
			for item in source_array:
				out_array.append(_canonical(item))
			return out_array
		TYPE_VECTOR2I:
			return [int(value.x), int(value.y)]
		TYPE_VECTOR2:
			return [value.x, value.y]
		TYPE_STRING_NAME:
			return String(value)
		TYPE_FLOAT:
			# Preserve floats, but collapse NaN/Inf which JSON cannot encode.
			if is_nan(value):
				return "nan"
			if is_inf(value):
				return "inf" if value > 0.0 else "-inf"
			return value
		_:
			return value


func _write_json(path: String, payload: Variant) -> void:
	var text: String = JSON.stringify(_canonical(payload))
	if text.is_empty():
		push_error("cx042_probe: JSON encoding produced an empty document")
		quit(2)
		return
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		push_error("cx042_probe: cannot open output %s" % path)
		quit(2)
		return
	file.store_string(text)
	file.close()


# -- RNG state capture -------------------------------------------------------

static func _rng_state(rng: Variant) -> Dictionary:
	if rng is LegacyRng:
		var legacy := rng as LegacyRng
		return {
			"kind": "legacy",
			"snapshot": legacy.snapshot(),
			"trace": legacy.trace.duplicate(true),
		}
	var named := rng as Rng
	return {
		"kind": "named",
		"calls": named.calls.duplicate(true),
		"streams": named._streams.duplicate(true),
	}


# -- observation conversion --------------------------------------------------

static func _observations(values: Variant) -> Array:
	var out: Array = []
	for observation in values:
		out.append((observation as BattleObservation).to_dict())
	return out


# -- scenario running --------------------------------------------------------

static func _scripted(spec: Dictionary, facts: bool = false,
		provider: Variant = null) -> Dictionary:
	var scenario := Scenario.new(spec.duplicate(true), null, provider)
	var case_data := {
		"construction_error": scenario.construction_error,
		"profile": scenario.profile,
		"seed": scenario.seed_value,
		"name": scenario.scenario_name,
	}
	if scenario.construction_error != "":
		case_data["log"] = []
		case_data["final"] = {}
		case_data["rng"] = {"kind": "unavailable"}
		return case_data
	if facts:
		case_data["facts_enabled"] = scenario.enable_battle_facts()
	if scenario.rng is LegacyRng:
		(scenario.rng as LegacyRng).enable_trace(true)
	var result: Dictionary = scenario.run()
	case_data["runtime_error"] = scenario.runtime_error
	case_data["log"] = result["log"]
	case_data["final"] = result["final"]
	case_data["rng"] = _rng_state(scenario.rng)
	if facts:
		case_data["facts"] = scenario.battle_facts()
	return case_data


static func _manual(spec: Dictionary, commands: Array) -> Dictionary:
	var scenario := Scenario.new(spec.duplicate(true))
	var session := ManualBattleSession.new(scenario)
	var case_data := {
		"profile": scenario.profile,
		"seed": scenario.seed_value,
		"name": scenario.scenario_name,
		"construction_error": scenario.construction_error,
		"begin": session.begin(),
		"commands": [],
	}
	for command in commands:
		var query: Dictionary = session.query_command((command as Dictionary).duplicate(true))
		var result: Dictionary = session.issue_command((command as Dictionary).duplicate(true))
		var entry := {
			"command": command,
			"query": {"accepted": query.get("accepted", false),
				"command": query.get("command", ""),
				"reason": query.get("reason", "")},
			"result": {
				"accepted": result.get("accepted", false),
				"command": result.get("command", ""),
				"reason": result.get("reason", ""),
				"state_changed": result.get("state_changed", false),
				"errored": result.get("errored", false),
				"runtime_error": result.get("runtime_error", ""),
				"events": result.get("events", []),
				"battle_over": result.get("battle_over", false),
				"winner": result.get("winner", -1),
				"observations": _observations(result.get("observations", [])),
			},
		}
		case_data["commands"].append(entry)
	case_data["log"] = scenario.log.duplicate()
	case_data["final"] = scenario.final_state()
	case_data["rng"] = _rng_state(scenario.rng)
	case_data["command_history"] = session.command_history.duplicate(true)
	return case_data


static func _ai(spec: Dictionary) -> Dictionary:
	var scenario := Scenario.new(spec.duplicate(true))
	var session := ManualBattleSession.new(scenario)
	var case_data := {
		"profile": scenario.profile,
		"seed": scenario.seed_value,
		"name": scenario.scenario_name,
		"construction_error": scenario.construction_error,
	}
	session.begin()
	# Azure (side 0) passes so the automated Crimson (side 1) phase owns the next
	# commands; this is the same route the tactical demo uses.
	var pass_result: Dictionary = session.issue_command({"op": "end_phase"})
	var report: Dictionary = CrimsonPolicy.run_phase(session)
	case_data["pass_result"] = {
		"accepted": pass_result.get("accepted", false),
		"reason": pass_result.get("reason", ""),
	}
	case_data["report"] = {
		"commands": report.get("commands", []).duplicate(true),
		"reason": report.get("reason", ""),
		"results": [],
	}
	for result in report.get("results", []):
		var entry := {
			"accepted": result.get("accepted", false),
			"command": result.get("command", ""),
			"reason": result.get("reason", ""),
			"state_changed": result.get("state_changed", false),
			"errored": result.get("errored", false),
			"runtime_error": result.get("runtime_error", ""),
			"events": result.get("events", []),
			"observations": _observations(result.get("observations", [])),
		}
		case_data["report"]["results"].append(entry)
	case_data["log"] = scenario.log.duplicate()
	case_data["final"] = scenario.final_state()
	case_data["rng"] = _rng_state(scenario.rng)
	return case_data


# -- scenario builders -------------------------------------------------------

static func _fighter(name: String, at: Array, overrides: Dictionary = {}) -> Dictionary:
	var unit := {
		"name": name, "at": at, "attack": 8, "ranged_attack": 8,
		"shooting_range": 8, "ammo": 2, "counter_attack": 3,
		"defence": 0, "ranged_defence": 0, "life": 40,
		"stamina": 10, "stamina_base": 10, "morale": 10, "speed": 5,
	}
	unit.merge(overrides, true)
	return unit


static func _spec_melee_counter() -> Dictionary:
	return {
		"name": "native melee exchange with counterattack", "profile": "native", "seed": 20260726,
		"battlefield": {"width": 5, "height": 3, "tiles": [
			{"col": 2, "row": 0, "bf_object": 2, "move_cost": 2, "stam_cost": 1},
			{"col": 2, "row": 2, "bf_object": 6, "move_cost": 0},
		]},
		"sides": [
			{"id": 0, "name": "attackers", "leader_initiative": 3, "is_attacker": true, "units": [
				{"name": "Мечник", "at": [1, 1], "attack": 8, "counter_attack": 8,
					"defence": 3, "ranged_defence": 5, "life": 17, "speed": 2,
					"stamina": 10, "morale": 10},
				{"name": "Лучник", "at": [0, 2], "ranged_attack": 6, "attack": 3,
					"defence": 1, "ranged_defence": 2, "life": 12, "speed": 2,
					"stamina": 10, "morale": 10, "ammo": 6, "shooting_range": 4},
			]},
			{"id": 1, "name": "defenders", "leader_initiative": 5, "units": [
				{"name": "Ополченец", "at": [3, 1], "attack": 5, "counter_attack": 4,
					"defence": 2, "ranged_defence": 3, "life": 12, "speed": 2,
					"stamina": 10, "morale": 10},
				{"name": "Копейщик", "at": [4, 0], "attack": 6, "counter_attack": 6,
					"defence": 4, "ranged_defence": 4, "life": 14, "speed": 2,
					"stamina": 10, "morale": 10},
			]},
		],
		"commands": [
			{"op": "attack", "unit": "Ополченец", "target": "Мечник"},
			{"op": "move", "unit": "Копейщик", "to": [3, 0]},
			{"op": "end_phase"},
			{"op": "attack", "unit": "Мечник", "target": "Ополченец"},
			{"op": "shoot", "unit": "Лучник", "target": "Ополченец"},
			{"op": "end_phase"},
			{"op": "rest", "unit": "Копейщик"},
			{"op": "end_phase"},
			{"op": "attack", "unit": "Мечник", "target": "Ополченец"},
			{"op": "shoot", "unit": "Лучник", "target": "Копейщик"},
			{"op": "end_phase"},
			{"op": "attack", "unit": "Ополченец", "target": "Мечник"},
			{"op": "attack", "unit": "Копейщик", "target": "Мечник"},
			{"op": "end_phase"},
			{"op": "attack", "unit": "Мечник", "target": "Ополченец"},
			{"op": "shoot", "unit": "Лучник", "target": "Ополченец"},
		],
	}


static func _spec_genesis_charge() -> Dictionary:
	return {
		"name": "genesis command-entry charge and live-capacity attack stamina",
		"profile": "genesis", "seed": 1,
		"death_replacement_load_mode": "permissive",
		"battlefield": {"width": 8, "height": 3, "tiles": [
			{"col": 1, "row": 0, "stam_cost": 2},
		]},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 1, "units": [{
				"name": "attacker", "at": [0, 0], "attack": 10, "counter_attack": 0,
				"defence": 0, "life": 100, "stamina": 10, "stamina_base": 10,
				"morale": 10, "speed": 8,
				"conditional_bonus": 5,
				"modifiers": [{"ability": 37, "handler": "genesis_charge",
					"hook": "DAMAGE_VS_TARGET", "source": "charge"}]}]},
			{"id": 1, "leader_initiative": 0, "units": [{
				"name": "target", "at": [4, 0], "attack": 0, "counter_attack": 0,
				"defence": 3, "life": 30, "stamina": 0, "morale": 10, "speed": 1,
				"modifiers": [{"ability": 4, "handler": "stat_delta",
					"hook": "STAT_PASSIVE", "power": 4, "params": {"stat": "defence"}}]}]},
		],
		"commands": [{"op": "attack", "unit": "attacker", "target": "target"}],
	}


static func _spec_ranged_resistance() -> Dictionary:
	return {
		"name": "ranged resistance branch through channel 2", "profile": "native", "seed": 9,
		"battlefield": {"width": 8, "height": 3, "tiles": []},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 1, "units": [{
				"name": "shooter", "at": [0, 0], "ranged_attack": 20,
				"shooting_range": 8, "ammo": 2, "counter_attack": 0,
				"life": 30, "stamina": 10, "stamina_base": 10, "morale": 10, "speed": 4,
				"modifiers": [{"ability": 28, "handler": "cx012_numeric_branch",
					"hook": "DAMAGE_VS_TARGET", "power": 1, "source": "modifier 0x1C"},
					{"ability": 95, "handler": "cx012_numeric_branch",
						"hook": "DAMAGE_VS_TARGET", "power": 3, "source": "modifier 0x5F"}]}]},
			{"id": 1, "leader_initiative": 0, "units": [{
				"name": "target", "at": [4, 0], "counter_attack": 0,
				"ranged_defence": 2, "resist": 7, "life": 30, "stamina": 10,
				"morale": 10, "speed": 1}]},
		],
		"commands": [
			{"op": "move", "unit": "shooter", "to": [1, 0]},
			{"op": "shoot", "unit": "shooter", "target": "target"},
		],
	}


static func _spec_ranged_ordinary() -> Dictionary:
	return {
		"name": "ranged ordinary-defence branch through channel 1", "profile": "native", "seed": 11,
		"battlefield": {"width": 8, "height": 3, "tiles": []},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 1, "units": [{
				"name": "shooter", "at": [0, 0], "ranged_attack": 20,
				"shooting_range": 8, "ammo": 2, "counter_attack": 0,
				"life": 30, "stamina": 10, "stamina_base": 10, "morale": 10, "speed": 4,
				"modifiers": [{"ability": 17, "handler": "cx012_numeric_branch",
					"hook": "DAMAGE_VS_TARGET", "power": 1, "source": "modifier 0x11"},
					{"ability": 77, "handler": "cx012_numeric_branch",
						"hook": "DAMAGE_VS_TARGET", "power": 2, "source": "modifier 0x4D"},
					{"ability": 60, "handler": "cx012_numeric_branch",
						"hook": "DAMAGE_VS_TARGET", "power": 3, "source": "modifier 0x3C"}]}]},
			{"id": 1, "leader_initiative": 0, "units": [{
				"name": "target", "at": [4, 0], "counter_attack": 0,
				"ranged_defence": 6, "resist": 2, "life": 30, "stamina": 10,
				"morale": 10, "speed": 1}]},
		],
		"commands": [
			{"op": "move", "unit": "shooter", "to": [1, 0]},
			{"op": "shoot", "unit": "shooter", "target": "target"},
		],
	}


static func _spec_status_aura() -> Dictionary:
	return {
		"name": "status modifier, aura modifier and aura tick", "profile": "native", "seed": 31337,
		"battlefield": {"width": 5, "height": 3},
		"sides": [
			{"id": 0, "name": "company", "leader_initiative": 6, "is_attacker": true, "units": [
				{"name": "Капитан", "at": [1, 1], "attack": 7, "counter_attack": 6,
					"defence": 4, "life": 20, "speed": 2, "stamina": 10, "morale": 10,
					"auras": [
						{"id": "valour", "name": "Аура доблести", "scope": "ADJACENT",
							"affects": "ALLY", "stacking": "MAXIMUM", "power": 3,
							"modifiers": [{"ability": 400, "handler": "stat_delta",
								"hook": "STAT_PASSIVE", "power": 3,
								"params": {"stat": "attack"}}]},
						{"id": "vigour", "name": "Аура бодрости", "scope": "ADJACENT",
							"affects": "ALLY", "power": 2, "tick": {"stamina": 2}},
					]},
				{"name": "Ветеран", "at": [1, 0], "attack": 6, "counter_attack": 5,
					"defence": 3, "life": 18, "speed": 2, "stamina": 4, "morale": 10,
					"statuses": [{"id": "synthetic_attack", "name": "Synthetic attack boon",
						"source": "CX-010 fixture", "duration": 2, "power": 3,
						"stacking": "REFRESH", "hostile": false, "tags": ["buff"],
						"modifiers": [{"ability": 2, "handler": "stat_delta",
							"hook": "STAT_PASSIVE", "power": 3,
							"params": {"stat": "attack"}, "source": "Synthetic attack boon"}]}]},
				{"name": "Одиночка", "at": [2, 2], "attack": 6, "counter_attack": 5,
					"defence": 3, "life": 18, "speed": 2, "stamina": 4, "morale": 10},
			]},
			{"id": 1, "name": "raiders", "leader_initiative": 2, "units": [
				{"name": "Отравитель", "at": [3, 1], "attack": 5, "counter_attack": 4,
					"defence": 2, "life": 14, "speed": 2, "stamina": 10, "morale": 10,
					"auras": [{"id": "withering", "name": "Аура увядания", "scope": "ADJACENT",
						"affects": "ENEMY", "power": 1, "tick": {"stamina": -1}}]},
				{"name": "Налётчик", "at": [3, 0], "attack": 6, "counter_attack": 5,
					"defence": 2, "life": 15, "speed": 2, "stamina": 10, "morale": 10},
			]},
		],
		"commands": [
			{"op": "attack", "unit": "Ветеран", "target": "Налётчик"},
			{"op": "attack", "unit": "Одиночка", "target": "Отравитель"},
			{"op": "end_phase"},
			{"op": "end_phase"},
			{"op": "attack", "unit": "Ветеран", "target": "Налётчик"},
			{"op": "end_phase"},
			{"op": "end_phase"},
		],
	}


static func _spec_action() -> Dictionary:
	return {
		"name": "typed action execution plan", "profile": "native", "seed": 909,
		"battlefield": {"width": 5, "height": 3},
		"actions": [
			{"id": "crushing_blow", "source_id": 59, "name": "Localized crushing action",
				"target": 1, "cost_stamina": 0, "cost_ammo": 0, "consumes_action": true,
				"attack_surcharge": true, "free_action_for": [], "magnitude": 0,
				"is_attack": true, "damage_scale": 1.5, "suppresses": [], "scales": [],
				"excluded_targets": [], "grants": [], "notes": ""},
			{"id": "shield_bash", "source_id": 388, "name": "Localized shield action",
				"target": 1, "cost_stamina": 1, "cost_ammo": 0, "consumes_action": true,
				"attack_surcharge": true, "free_action_for": [], "magnitude": 4,
				"is_attack": true, "damage_scale": 0.0, "suppresses": [], "scales": [],
				"excluded_targets": ["Бестелесный"], "grants": [], "notes": ""},
		],
		"sides": [
			{"id": 0, "name": "A", "leader_initiative": 5, "is_attacker": true, "units": [
				{"name": "Crusher", "at": [1, 0], "life": 30, "life_base": 30, "attack": 9,
					"counter_attack": 3, "defence": 2, "speed": 2, "stamina": 10,
					"stamina_base": 10, "morale": 10},
				{"name": "Basher", "at": [1, 2], "life": 20, "life_base": 20, "attack": 6,
					"counter_attack": 2, "defence": 2, "speed": 2, "stamina": 10,
					"stamina_base": 10, "morale": 10},
			]},
			{"id": 1, "name": "B", "leader_initiative": 2, "units": [
				{"name": "CrusherTarget", "at": [2, 0], "life": 30, "life_base": 30,
					"attack": 4, "counter_attack": 5, "defence": 4, "speed": 2,
					"stamina": 10, "stamina_base": 10, "morale": 10},
				{"name": "BashTarget", "at": [2, 2], "life": 25, "life_base": 25,
					"attack": 8, "counter_attack": 7, "defence": 3, "speed": 2,
					"stamina": 9, "stamina_base": 9, "morale": 10},
			]},
		],
		"commands": [
			{"op": "action", "unit": "Crusher", "action": "crushing_blow", "target": "CrusherTarget"},
			{"op": "action", "unit": "Basher", "action": "shield_bash", "target": "BashTarget"},
		],
	}


static func _spec_fatal_revival() -> Dictionary:
	return {
		"name": "fatal event and revival lifecycle", "profile": "native", "seed": 41,
		"battlefield": {"width": 5, "height": 5, "tiles": []},
		"sides": [
			{"id": 0, "name": "attackers", "is_attacker": true, "leader_initiative": 1, "units": [
				{"id": "initiator", "name": "Initiator", "at": [1, 2], "attack": 100,
					"counter_attack": 0, "defence": 0, "ranged_defence": 0, "life": 20,
					"stamina": 10, "morale": 5, "speed": 3},
			]},
			{"id": 1, "name": "defenders", "leader_initiative": 0, "units": [
				{"id": "reviver", "name": "Reviver", "at": [2, 2], "attack": 0,
					"counter_attack": 30, "defence": 0, "ranged_defence": 0, "life": 1,
					"life_base": 12, "stamina": 4, "stamina_base": 9, "morale": 7,
					"morale_base": 11, "ammo": 2, "ammo_base": 5, "speed": 3,
					"movement_remaining": 2,
					"statuses": [{"id": "runtime-4a", "name": "Synthetic lifecycle marker",
						"duration": -1, "modifiers": [{"ability": 74, "handler": "stat_delta",
							"hook": "STAT_PASSIVE", "power": 0, "params": {"stat": "unused"},
							"source": "synthetic CX-011 marker"}]}]},
				{"id": "ally", "name": "Adjacent ally", "at": [3, 2], "attack": 0,
					"counter_attack": 0, "defence": 0, "ranged_defence": 0, "life": 10,
					"stamina": 10, "morale": 5, "speed": 1},
			]},
		],
		"commands": [{"op": "attack", "unit": "initiator", "target": "reviver"}],
	}


static func _spec_fatal_death() -> Dictionary:
	return {
		"name": "fatal event and battle-owned final death", "profile": "native", "seed": 77,
		"battlefield": {"width": 4, "height": 3, "tiles": []},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
				{"id": "slayer", "name": "Slayer", "at": [0, 0], "attack": 50,
					"counter_attack": 0, "defence": 0, "life": 20, "stamina": 10,
					"morale": 5, "speed": 3},
			]},
			{"id": 1, "leader_initiative": 0, "units": [
				{"id": "doomed", "name": "Doomed", "at": [1, 0], "attack": 5,
					"counter_attack": 5, "defence": 0, "life": 10, "life_base": 10,
					"stamina": 10, "morale": 10, "speed": 1, "battle_owned": true},
			]},
		],
		"commands": [{"op": "attack", "unit": "slayer", "target": "doomed"}],
	}


static func _genesis_replacement_provider() -> ScenarioContentProvider:
	var definitions := {}
	for source in [21, 37, 56, 65]:
		definitions["genesis:unit/%d" % source] = {
			"name": "modified-%d" % source, "tier": 1, "life_base": 100 + source,
			"stamina_base": 7, "morale_base": 9, "ammo_base": 3, "speed": 2,
			"modifiers": [],
		}
	return ScenarioContentProvider.new("genesis", definitions, "", "", "", {}, "genesis")


static func _spec_genesis_replacement() -> Dictionary:
	return {
		"name": "genesis death replacement", "profile": "genesis", "seed": 5,
		"battlefield": {"width": 5, "height": 5},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 1, "units": [
				{"id": "initiator", "name": "Initiator", "at": [1, 2], "attack": 100,
					"counter_attack": 0, "defence": 0, "life": 20, "stamina": 10,
					"morale": 5, "speed": 3},
			]},
			{"id": 1, "leader_initiative": 0, "units": [
				{"id": "victim", "name": "Victim", "at": [2, 2], "attack": 0,
					"counter_attack": 0, "defence": 0, "life": 1, "life_base": 12,
					"stamina": 4, "stamina_base": 9, "morale": 7, "morale_base": 11,
					"ammo": 2, "ammo_base": 5, "speed": 3, "tier": 1,
					"original_definition": {"name": "Victim", "tier": 1, "ammo_base": 5},
					"statuses": [{"id": "runtime-5b", "name": "Genesis replacement marker",
						"duration": -1, "modifiers": [{"ability": 91, "handler": "noop",
							"hook": "STAT_PASSIVE", "power": 0, "params": {},
							"source": "synthetic 0x5B marker"}]}]},
			]},
		],
		"commands": [{"op": "attack", "unit": "initiator", "target": "victim"}],
	}


static func _spec_facts() -> Dictionary:
	return {
		"name": "battle facts accounting over an ordinary exchange", "profile": "native", "seed": 3,
		"battlefield": {"width": 5, "height": 3, "tiles": []},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
				{"id": "fact_att", "name": "fact_att", "at": [1, 0], "attack": 8,
					"counter_attack": 8, "defence": 3, "life": 20, "speed": 2,
					"stamina": 10, "morale": 10},
			]},
			{"id": 1, "leader_initiative": 1, "units": [
				{"id": "fact_def", "name": "fact_def", "at": [2, 0], "attack": 5,
					"counter_attack": 4, "defence": 2, "life": 30, "speed": 2,
					"stamina": 10, "morale": 10},
			]},
		],
		"commands": [
			{"op": "attack", "unit": "fact_att", "target": "fact_def"},
			{"op": "end_phase"},
		],
	}


static func _spec_manual_refusal() -> Dictionary:
	return {
		"name": "movement and command refusal through the manual gate", "profile": "native", "seed": 101,
		"battlefield": {"width": 6, "height": 3, "tiles": [
			{"col": 2, "row": 1, "move_cost": 0},
		]},
		"sides": [
			{"id": 0, "name": "attackers", "leader_initiative": 2, "is_attacker": true, "units": [
				{"id": "actor", "name": "Actor", "at": [0, 0], "attack": 8,
					"counter_attack": 3, "defence": 2, "life": 20, "speed": 3,
					"stamina": 10, "morale": 10},
				{"id": "ally", "name": "Ally", "at": [0, 2], "attack": 4,
					"counter_attack": 2, "defence": 2, "life": 20, "speed": 1,
					"stamina": 10, "morale": 10},
			]},
			{"id": 1, "name": "defenders", "leader_initiative": 1, "units": [
				{"id": "target", "name": "Target", "at": [4, 0], "attack": 5,
					"counter_attack": 4, "defence": 2, "life": 30, "speed": 2,
					"stamina": 10, "morale": 10},
				{"id": "far", "name": "Far", "at": [5, 2], "attack": 5,
					"counter_attack": 4, "defence": 2, "life": 30, "speed": 2,
					"stamina": 10, "morale": 10},
			]},
		],
	}


static func _spec_manual_ranged() -> Dictionary:
	return {
		"name": "ranged eligibility refusal through the manual gate", "profile": "native", "seed": 7,
		"battlefield": {"width": 6, "height": 3, "tiles": []},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
				{"id": "shooter", "name": "Shooter", "at": [0, 0], "ranged_attack": 6,
					"shooting_range": 4, "ammo": 3, "attack": 3, "counter_attack": 0,
					"defence": 1, "life": 15, "speed": 2, "stamina": 10, "morale": 10},
				{"id": "idle", "name": "Idle", "at": [0, 2], "attack": 4,
					"counter_attack": 2, "defence": 1, "life": 15, "speed": 1,
					"stamina": 10, "morale": 10},
			]},
			{"id": 1, "leader_initiative": 1, "units": [
				{"id": "near", "name": "Near", "at": [1, 0], "attack": 4,
					"counter_attack": 3, "defence": 1, "life": 10, "speed": 1,
					"stamina": 10, "morale": 10},
				{"id": "mid", "name": "Mid", "at": [3, 0], "attack": 4,
					"counter_attack": 3, "defence": 1, "life": 10, "speed": 1,
					"stamina": 10, "morale": 10},
				{"id": "far", "name": "Far", "at": [5, 0], "attack": 4,
					"counter_attack": 3, "defence": 1, "life": 10, "speed": 1,
					"stamina": 10, "morale": 10},
			]},
		],
	}


static func _spec_restriction() -> Dictionary:
	return {
		"name": "typed status restriction gates movement", "profile": "native", "seed": 13,
		"battlefield": {"width": 4, "height": 3, "tiles": []},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
				{"id": "bound", "name": "Bound", "at": [0, 0], "attack": 8,
					"counter_attack": 0, "defence": 1, "life": 20, "speed": 3,
					"stamina": 10, "morale": 10,
					"statuses": [{"id": "tangled", "name": "Tangled", "duration": -1,
						"restrictions": ["movement", "ranged"]}]},
			]},
			{"id": 1, "leader_initiative": 1, "units": [
				{"id": "victim", "name": "Victim", "at": [3, 0], "attack": 4,
					"counter_attack": 3, "defence": 1, "life": 30, "speed": 1,
					"stamina": 10, "morale": 10},
			]},
		],
		"commands": [
			{"op": "move", "unit": "bound", "to": [1, 0]},
			{"op": "attack", "unit": "bound", "target": "victim"},
		],
	}


static func _spec_ai_phase() -> Dictionary:
	return {
		"name": "automated Crimson phase", "profile": "native", "seed": 42,
		"battlefield": {"width": 5, "height": 2, "tiles": []},
		"sides": [
			{"id": 0, "name": "Azure", "is_attacker": true, "leader_initiative": 2, "units": [
				{"id": "azure", "name": "Azure", "at": [0, 0], "life": 50,
					"stamina": 10, "speed": 2, "attack": 8, "counter_attack": 6,
					"defence": 2, "morale": 10},
			]},
			{"id": 1, "name": "Crimson", "leader_initiative": 1, "units": [
				{"id": "crimson", "name": "Crimson", "at": [4, 0], "life": 50,
					"stamina": 10, "speed": 2, "attack": 7, "counter_attack": 5,
					"defence": 2, "morale": 10},
			]},
		],
	}


# -- runner ------------------------------------------------------------------

func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() != 1:
		push_error("Usage: --script tools/cx042_probe.gd -- OUTPUT.json")
		quit(2)
		return
	output_path = String(args[0])

	var payload := {
		"probe": "cx042",
		"contract": CONTRACT,
		"cases": [],
	}

	# Scripted scenarios: both profiles, melee/counter, ranged branches,
	# status/aura, action/resource, fatal lifecycle (revival, death, replacement),
	# and optional battle facts.
	var scripted_specs := [
		{"id": "native_melee_counter", "spec": _spec_melee_counter()},
		{"id": "genesis_charge", "spec": _spec_genesis_charge()},
		{"id": "ranged_resistance", "spec": _spec_ranged_resistance()},
		{"id": "ranged_ordinary", "spec": _spec_ranged_ordinary()},
		{"id": "status_aura", "spec": _spec_status_aura()},
		{"id": "action_resource", "spec": _spec_action()},
		{"id": "fatal_revival", "spec": _spec_fatal_revival()},
		{"id": "fatal_death", "spec": _spec_fatal_death()},
		{"id": "status_restriction", "spec": _spec_restriction()},
	]
	for entry in scripted_specs:
		var case_data: Dictionary = _scripted(entry["spec"])
		case_data["id"] = entry["id"]
		case_data["kind"] = "scripted"
		payload["cases"].append(case_data)

	# Genesis death replacement requires an injected synthetic content provider.
	var replacement_data: Dictionary = _scripted(
		_spec_genesis_replacement(), false, _genesis_replacement_provider())
	replacement_data["id"] = "genesis_replacement"
	replacement_data["kind"] = "scripted"
	payload["cases"].append(replacement_data)

	# Battle facts over an ordinary exchange.
	var facts_data: Dictionary = _scripted(_spec_facts(), true)
	facts_data["id"] = "battle_facts"
	facts_data["kind"] = "scripted"
	payload["cases"].append(facts_data)

	# Manual command sessions: movement/command refusal and ranged eligibility.
	var manual_refusal := _spec_manual_refusal()
	var refusal_commands := [
		{"op": "move", "unit": "actor", "to": [2, 1]},
		{"op": "move", "unit": "actor", "to": [5, 0]},
		{"op": "move", "unit": "actor", "to": [1, 0]},
		{"op": "attack", "unit": "actor", "target": "target"},
		{"op": "attack", "unit": "actor", "target": "target"},
		{"op": "move", "unit": "actor", "to": [0, 0]},
		{"op": "attack", "unit": "actor", "target": "far"},
		{"op": "dance", "unit": "actor"},
		{"op": "move", "unit": "ghost", "to": [0, 0]},
		{"op": "end_phase"},
		{"op": "move", "unit": "actor", "to": [0, 0]},
		{"op": "move", "unit": "target", "to": [3, 0]},
		{"op": "end_phase"},
	]
	var refusal_data := _manual(manual_refusal, refusal_commands)
	refusal_data["id"] = "manual_refusal"
	refusal_data["kind"] = "manual"
	payload["cases"].append(refusal_data)

	var manual_ranged := _spec_manual_ranged()
	var ranged_commands := [
		{"op": "shoot", "unit": "shooter", "target": "near"},
		{"op": "shoot", "unit": "shooter", "target": "far"},
		{"op": "shoot", "unit": "shooter", "target": "mid"},
		{"op": "shoot", "unit": "shooter", "target": "mid"},
		{"op": "move", "unit": "shooter", "to": [0, 1]},
	]
	var ranged_data := _manual(manual_ranged, ranged_commands)
	ranged_data["id"] = "manual_ranged"
	ranged_data["kind"] = "manual"
	payload["cases"].append(ranged_data)

	# Automated AI phase through the existing Crimson demo policy.
	var ai_data := _ai(_spec_ai_phase())
	ai_data["id"] = "ai_phase"
	ai_data["kind"] = "ai"
	payload["cases"].append(ai_data)

	_write_json(output_path, payload)
	quit(0)
