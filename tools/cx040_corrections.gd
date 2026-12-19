extends SceneTree

## CX-040 independent R1-R4 corrective verifier.
##
## Uses only the frozen public GD facades. Writes one exact, labelled row per
## case to <outdir>/corrections.rows and a summary to corrections_summary.json.
## No candidate-derived expected values: frozen/candidate rows are compared
## byte for byte by tools/cx040_differential.py.

const ERROR_PREFIX := "CX040_CORR_ERROR:"
const SCHEMA := "cx040-corrections-v1"
const REQUIRED_LABELS: Array[String] = [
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
]
const MIN_COUNTS := {"R1": 12, "R2": 12, "R3": 12, "R4": 12}

var _rows_file: FileAccess
var _labels: Array[String] = []
var _coverage: Dictionary = {}
var _failures: Array[String] = []


func _fail(message: String) -> void:
	_failures.append(message)
	print(ERROR_PREFIX + " " + message)


func _enc(value: Variant) -> Variant:
	var out: Variant = ["other", typeof(value), var_to_str(value)]
	match typeof(value):
		TYPE_NIL:
			out = ["nil"]
		TYPE_BOOL:
			out = ["bool", bool(value)]
		TYPE_INT:
			out = ["int", int(value)]
		TYPE_FLOAT:
			out = ["float", var_to_str(float(value))]
		TYPE_STRING:
			out = ["str", String(value)]
		TYPE_STRING_NAME:
			out = ["sn", String(value)]
		TYPE_VECTOR2I:
			var vector: Vector2i = value
			out = ["v2i", vector.x, vector.y]
		TYPE_PACKED_INT64_ARRAY:
			var packed: PackedInt64Array = value
			var packed_out: Array = ["i64a"]
			for item in packed:
				packed_out.append(int(item))
			out = packed_out
		TYPE_ARRAY:
			var source: Array = value
			var array_out: Array = ["arr"]
			for item in source:
				array_out.append(_enc(item))
			out = array_out
		TYPE_DICTIONARY:
			var source_dict: Dictionary = value
			var dict_out: Array = ["dict"]
			for key in source_dict.keys():
				dict_out.append([_enc(key), _enc(source_dict[key])])
			out = dict_out
		TYPE_OBJECT:
			if value is Combatant:
				out = ["combatant", (value as Combatant).instance_id]
			else:
				var obj: Object = value
				out = ["object", obj.get_class()]
	return out


func _obj(value: Variant) -> Dictionary:
	if typeof(value) != TYPE_DICTIONARY:
		return {}
	return value as Dictionary


func _sorted_map(value: Dictionary) -> Array:
	var entries: Array = []
	for key in value.keys():
		entries.append([String(key), key, value[key]])
	entries.sort_custom(func(a, b): return String(a[0]) < String(b[0]))
	var out: Array = []
	for entry in entries:
		out.append([entry[1], entry[2]])
	return out


func _once_exact(view: Dictionary) -> Dictionary:
	return view.duplicate(true)


func _trace_row(trace: Trace) -> Array:
	var steps: Array = []
	if trace == null:
		return ["null_trace"]
	for step in trace.steps:
		steps.append([String(step["source"]), float(step["before"]),
			float(step["after"]), String(step["note"])])
	return [trace.label, trace.base, trace.result, steps, trace.explain()]


func _positive_tiles(width: int, height: int, stam_cost: int) -> Array:
	var out: Array = []
	for row in height:
		for col in width:
			out.append({"col": col, "row": row, "move_cost": 1,
				"stam_cost": stam_cost})
	return out


func _fighter(unit_id: String, at: Array, overrides: Dictionary = {}) -> Dictionary:
	var unit: Dictionary = {
		"id": unit_id, "name": unit_id, "at": at.duplicate(),
		"life": 100, "life_base": 100, "attack": 5, "counter_attack": 0,
		"ranged_attack": 5, "shooting_range": 5,
		"ammo": 0, "ammo_base": 0, "defence": 1, "ranged_defence": 1,
		"resist": 0, "speed": 4, "movement_remaining": 8,
		"stamina": 8, "stamina_base": 10, "stamina_recovery": 1,
		"morale": 10, "morale_base": 10,
	}
	unit.merge(overrides, true)
	return unit


func _building_spec(cfg: Dictionary) -> Dictionary:
	var width := int(cfg.get("width", 7))
	var height := int(cfg.get("height", 3))
	var actor_at: Array = cfg.get("actor_at", [0, 0])
	var target_at: Array = cfg.get("target_at", [3, 0])
	var actor_extra: Dictionary = cfg.get("actor", {})
	var target_extra: Dictionary = cfg.get("target", {})
	var allies: Array = cfg.get("allies", [])
	var side0_units: Array = [_fighter("actor", actor_at, actor_extra)]
	for ally in allies:
		side0_units.append(ally)
	var side1_units: Array = [_fighter("target", target_at, target_extra)]
	var extra_enemies: Array = cfg.get("enemies", [])
	for enemy in extra_enemies:
		side1_units.append(enemy)
	return {
		"name": String(cfg.get("name", "cx040-corrections")),
		"profile": "native",
		"seed": int(cfg.get("seed", 4041)),
		"battlefield": {"width": width, "height": height,
			"tiles": _positive_tiles(width, height, int(cfg.get("stam_cost", 2)))},
		"sides": [
			{"id": 0, "name": "Alpha", "leader_initiative": 3,
				"is_attacker": true, "units": side0_units},
			{"id": 1, "name": "Beta", "leader_initiative": 1,
				"is_attacker": false, "units": side1_units},
		],
		"commands": [],
	}


func _build_scenario(cfg: Dictionary) -> Scenario:
	var sc := Scenario.new(_building_spec(cfg))
	if sc.construction_error != "":
		_fail("scenario construction failed: " + sc.construction_error)
	return sc


func _aura_unit(unit_id: String, at: Array, affects: String) -> Dictionary:
	return _fighter(unit_id, at, {
		"life": 30, "life_base": 30, "movement_remaining": 0,
		"auras": [{
			"id": "stamina_suppress_aura",
			"name": "Synthetic stamina suppression aura",
			"scope": "ADJACENT", "affects": affects,
			"stacking": "CUMULATIVE", "power": 0,
			"modifiers": [{"ability": 18, "handler": "noop",
				"semantics": ["stamina.mutation_suppressed"]}],
		}],
	})


func _rng_snapshot(rng: Variant) -> Variant:
	if rng == null:
		return ["null"]
	if rng.has_method("snapshot"):
		var trace: Array = []
		if "trace" in rng:
			trace = rng.trace.duplicate(true)
		return ["legacy", rng.snapshot(), trace]
	return ["native", _sorted_map(rng.calls), _sorted_map(rng._streams)]


func _unit_exact(sc: Scenario, unit: Combatant) -> Dictionary:
	var status_ids: Array = []
	for effect in unit.statuses:
		status_ids.append(String(effect.id))
	return {
		"id": unit.instance_id, "name": unit.name,
		"alive": unit.alive, "life": unit.life,
		"stamina": unit.stamina, "stamina_base": unit.stamina_base,
		"stamina_recovery": unit.stamina_recovery,
		"movement_remaining": unit.movement_remaining,
		"steps_this_round": unit.steps_this_round,
		"action_spent": unit.action_spent, "forced_rest": unit.forced_rest,
		"resting": unit.resting, "ammo": unit.ammo, "ammo_base": unit.ammo_base,
		"speed": unit.speed, "morale": unit.morale,
		"damage_received": unit.damage_received.duplicate(),
		"position": sc.unit_position_offset(unit) if sc != null else Vector2i.ZERO,
		"once_per_round": _once_exact(unit.once_per_round),
		"flags": unit.flags.duplicate(true),
		"subtypes": unit.subtypes.duplicate(true),
		"status_ids": status_ids, "modifier_count": unit.modifiers.size(),
	}


func _scenario_snapshot(sc: Scenario) -> Dictionary:
	var units_rows: Array = []
	var ids: Array = sc.units.keys()
	ids.sort()
	for unit_id in ids:
		units_rows.append(_unit_exact(sc, sc.units[unit_id]))
	var occupancy: Array = []
	if sc.field != null:
		for hex_v in sc.field.tiles:
			var hex: Vector2i = hex_v
			var tile: Battlefield.Tile = sc.field.tiles[hex]
			if tile.occupant != null:
				occupancy.append([hex.x, hex.y, tile.occupant])
	var observation_rows: Array = []
	for observation in sc.observations:
		if observation is BattleObservation:
			observation_rows.append((observation as BattleObservation).to_dict())
		else:
			observation_rows.append(observation)
	var side_rows: Array = []
	if sc.state != null:
		for side in sc.state.sides:
			var side_ids: Array = []
			for unit in side.units:
				side_ids.append(unit.instance_id)
			side_rows.append([side.id, side.name, side.passed, side_ids])
	var final_state: Dictionary = {}
	if sc.field != null and not sc.units.is_empty():
		final_state = sc.final_state()
	return {
		"round": sc.state.round_number if sc.state != null else -1,
		"active_side": sc.state.active_side if sc.state != null else -1,
		"log": sc.log.duplicate(), "units": units_rows,
		"occupancy": occupancy, "observations": observation_rows,
		"sides": side_rows, "final": final_state,
		"facts": sc.battle_facts() if sc.has_method("battle_facts") else {},
		"rng": _rng_snapshot(sc.rng),
		"runtime_error": sc.runtime_error,
		"construction_error": sc.construction_error,
	}


func _valid_query(result: Variant) -> bool:
	if typeof(result) != TYPE_DICTIONARY:
		return false
	var query: Dictionary = result
	return query.has("accepted") and query.has("command") and query.has("reason")


func _valid_execution(result: Variant) -> bool:
	if typeof(result) != TYPE_DICTIONARY:
		return false
	var execution: Dictionary = result
	return execution.has("accepted") and execution.has("command") \
		and execution.has("reason") and execution.has("events") \
		and execution.has("observations")


func _query_summary(result: Variant) -> Array:
	if not _valid_query(result):
		return ["aborted"]
	var query: Dictionary = result
	return ["ok", query.get("accepted"), query.get("command"),
		query.get("reason")]


func _exec_summary(result: Variant) -> Array:
	if not _valid_execution(result):
		return ["aborted"]
	var execution: Dictionary = result
	var observations: Array = []
	for observation in execution.get("observations", []):
		if observation is BattleObservation:
			observations.append((observation as BattleObservation).to_dict())
		else:
			observations.append(observation)
	return ["ok", execution.get("accepted"), execution.get("command"),
		execution.get("reason"), execution.get("events"),
		execution.get("state_changed"), execution.get("errored"),
		execution.get("runtime_error"), execution.get("ok"),
		execution.get("message"), execution.get("log"), observations]


func _safe_query(sc: Scenario, command: Dictionary) -> Variant:
	return sc.query_command(command)


func _safe_execute(sc: Scenario, command: Dictionary) -> Variant:
	return sc.execute_command(command)


func _safe_call(callable: Callable, arguments: Array) -> Variant:
	return callable.callv(arguments)


func _apply_r1_mode(sc: Scenario, mode: String) -> void:
	var actor: Combatant = sc.units["actor"]
	match mode:
		"none":
			pass
		"grantflag_modifier":
			actor.modifiers.append(Modifier.make(777, &"grant_flag",
				Modifier.Hook.STAT_PASSIVE, 0, {"flag": "Неутомимый"},
				"synthetic corrective grant_flag"))
		"grantflag_status":
			var flag_status := Status.from_dict({
				"id": "cx040-corr-grant-flag", "name": "Grant Unfatigable",
				"duration": 50, "modifiers": [{
					"ability": 777, "handler": "grant_flag",
					"params": {"flag": "Неутомимый"}}]})
			if flag_status == null:
				_fail("R1 grantflag_status construction")
				return
			Statuses.apply(actor, flag_status)
		"semantic_modifier":
			actor.modifiers.append(Modifier.make(0x12, &"modifier_0x12",
				Modifier.Hook.STAMINA, 0, {}, "synthetic corrective semantic",
				[ModifierSemantic.Query.STAMINA_MUTATION_SUPPRESSED]))
		"semantic_status":
			var semantic_status := Status.from_dict({
				"id": "cx040-corr-semantic", "name": "Synthetic suppression",
				"duration": 50, "modifiers": [{
					"ability": 18, "handler": "noop",
					"semantics": ["stamina.mutation_suppressed"]}]})
			if semantic_status == null:
				_fail("R1 semantic_status construction")
				return
			Statuses.apply(actor, semantic_status)


func _r1_case(cfg: Dictionary, command: Dictionary, mode: String) -> Variant:
	var sc := _build_scenario(cfg)
	sc.enable_battle_facts()
	RoundLoop.begin_battle(sc.state, sc.combat)
	_apply_r1_mode(sc, mode)
	var before := _scenario_snapshot(sc)
	var query: Variant = _safe_query(sc, command)
	var after_query := _scenario_snapshot(sc)
	var execution: Variant = _safe_execute(sc, command)
	var after_execute := _scenario_snapshot(sc)
	var query_result := _query_summary(query)
	var execution_result := _exec_summary(execution)
	if query_result[0] == "aborted":
		_fail("command query aborted")
	if execution_result[0] == "aborted":
		_fail("command execution aborted")
	if before != after_query:
		_fail("command query mutated scenario")
	if _valid_execution(execution):
		var exec_dict: Dictionary = execution
		if not bool(exec_dict.get("accepted", false)) and before != after_execute:
			_fail("refused execution mutated scenario")
	return {"command": command, "before": before, "query": query_result,
		"after_query": after_query, "execution": execution_result,
		"after_execute": after_execute, "query_invariant": before == after_query,
		"refusal_invariant": true if not _valid_execution(execution) else (
			bool((execution as Dictionary).get("accepted", false))
			or before == after_execute)}


func _r2_case(cfg: Dictionary, command: Dictionary) -> Variant:
	return _r1_case(cfg, command, "none")


func _r4_case(context: String, malformed_to: Variant, label: String) -> Variant:
	var cfg: Dictionary = {"name": "cx040-corr-" + label}
	var sc := _build_scenario(cfg)
	sc.enable_battle_facts()
	RoundLoop.begin_battle(sc.state, sc.combat)
	# With no earlier refusal CX-039 only supports malformed outer shapes.
	# Keep invalid coordinate elements for every precedence probe.
	if context == "eligible":
		malformed_to = {} if label.ends_with("dictionary") else []
	var command: Dictionary = {"op": "move", "unit": "actor", "to": malformed_to}
	if context == "unknown_unit":
		command["unit"] = "ghost"
	elif context == "inactive_side":
		command["unit"] = "target"
	elif context == "spent_action":
		(sc.units["actor"] as Combatant).action_spent = true
	elif context == "restricted_action":
		var restriction := Status.new()
		restriction.id = &"cx040-corr-move-block"
		restriction.name = "Synthetic movement block"
		restriction.duration = 30
		restriction.hostile = true
		restriction.restrictions.append(Status.Capability.MOVEMENT)
		Statuses.apply(sc.units["actor"], restriction)
	elif context == "halted_battle":
		sc.runtime_error = "synthetic fatal halt"
	var before := _scenario_snapshot(sc)
	var query: Variant = _safe_query(sc, command)
	var after_query := _scenario_snapshot(sc)
	var execution: Variant = _safe_execute(sc, command)
	var after_execute := _scenario_snapshot(sc)
	var query_result := _query_summary(query)
	var execution_result := _exec_summary(execution)
	if query_result[0] == "aborted":
		_fail(label + " query aborted on malformed destination")
	if execution_result[0] == "aborted":
		_fail(label + " execution aborted on malformed destination")
	if _valid_query(query) and before != after_query:
		_fail(label + " query mutated scenario")
	if _valid_execution(execution):
		var exec_dict: Dictionary = execution
		if not bool(exec_dict.get("accepted", false)) and before != after_execute:
			_fail(label + " refused execution mutated scenario")
	return {"command": command, "before": before, "query": query_result,
		"after_query": after_query, "execution": execution_result,
		"after_execute": after_execute, "query_invariant": before == after_query,
		"refusal_invariant": true if not _valid_execution(execution) else (
			bool((execution as Dictionary).get("accepted", false))
			or before == after_execute)}


func _r3_unit(value_speed: int = 4, value_stamina: int = 8) -> Combatant:
	var unit := Combatant.new()
	unit.name = "r3_unit"
	unit.instance_id = "r3_unit"
	unit.speed = value_speed
	unit.stamina = value_stamina
	unit.stamina_base = 10
	unit.stamina_recovery = 0
	unit.life = 10
	unit.life_base = 10
	return unit


func _r3_case_fresh_view_alias() -> Variant:
	var unit := _r3_unit()
	unit.action_spent = true
	var view: Dictionary = unit.once_per_round
	var same_initial := is_same(view, unit.once_per_round)
	view[&"b"] = true
	view["a"] = false
	view[7] = "seven"
	var after_writes := _once_exact(unit.once_per_round)
	var may: Array = [
		ActionPoints.may_trigger_once(unit, &"b"),
		ActionPoints.may_trigger_once(unit, &"a"),
		ActionPoints.may_trigger_once(unit, &"7"),
		ActionPoints.may_trigger_once(unit, &"missing"),
	]
	var assigned: Dictionary = {&"z": false, "y": 3}
	unit.once_per_round = assigned
	var assigned_view: Dictionary = unit.once_per_round
	var same_assigned := is_same(assigned_view, unit.once_per_round)
	var same_external := is_same(assigned, assigned_view)
	assigned["late"] = 9
	var after_external := _once_exact(unit.once_per_round)
	view.clear()
	var after_clear := _once_exact(unit.once_per_round)
	return {
		"same_initial": same_initial, "after_writes": after_writes,
		"may": may, "same_assigned": same_assigned,
		"same_external": same_external, "after_external": after_external,
		"after_clear": after_clear,
		"same_after_clear": is_same(view, unit.once_per_round),
	}


func _r3_case_assign_noncanonical_values() -> Variant:
	var unit := _r3_unit()
	var values: Dictionary = {
		&"bool_false": false, &"int_zero": 0, "str_one": 1,
		11: "int_key", &"null_value": null, &"array_value": [1, 2],
		"dict_value": {"nested": false}, &"bool_true": true, "": "empty",
	}
	unit.once_per_round = values
	var view: Dictionary = unit.once_per_round
	var exact_after_assign := _once_exact(unit.once_per_round)
	var same_alias := is_same(view, unit.once_per_round)
	var probes: Array = []
	for source in [&"bool_false", &"int_zero", &"str_one", &"11",
			&"null_value", &"array_value", &"dict_value", &"bool_true", &""]:
		probes.append([String(source), ActionPoints.may_trigger_once(unit, source)])
	values[&"mutated_source"] = 5
	var exact_after_source_mutation := _once_exact(unit.once_per_round)
	return {
		"exact_after_assign": exact_after_assign, "same_alias": same_alias,
		"probes": probes, "exact_after_source_mutation": exact_after_source_mutation,
	}


func _r3_case_mark_existing_true() -> Variant:
	var unit := _r3_unit()
	unit.once_per_round = {&"src": false, "str_src": 0}
	var view: Dictionary = unit.once_per_round
	var before := _once_exact(unit.once_per_round)
	ActionPoints.mark_triggered(unit, &"src")
	var after_sn_mark := _once_exact(unit.once_per_round)
	var same_after := is_same(view, unit.once_per_round)
	var may_sn := ActionPoints.may_trigger_once(unit, &"src")
	var unit2 := _r3_unit()
	unit2.once_per_round = {"str_src": false}
	ActionPoints.mark_triggered(unit2, &"str_src")
	var after_str_mark := _once_exact(unit2.once_per_round)
	var may_str := ActionPoints.may_trigger_once(unit2, &"str_src")
	return {
		"before": before, "after_sn_mark": after_sn_mark,
		"same_after": same_after, "may_sn": may_sn,
		"after_str_mark": after_str_mark, "may_str": may_str,
	}


func _r3_case_mark_new_key_noncanonical() -> Variant:
	var unit := _r3_unit()
	unit.once_per_round = {&"first": false, "second": 0, 3: {"x": 1}}
	var view: Dictionary = unit.once_per_round
	var before := _once_exact(unit.once_per_round)
	ActionPoints.mark_triggered(unit, &"added")
	var after_first := _once_exact(unit.once_per_round)
	var same_first := is_same(view, unit.once_per_round)
	ActionPoints.mark_triggered(unit, &"added_again")
	var after_second := _once_exact(unit.once_per_round)
	var may: Array = [
		ActionPoints.may_trigger_once(unit, &"added"),
		ActionPoints.may_trigger_once(unit, &"added_again"),
		ActionPoints.may_trigger_once(unit, &"second"),
	]
	return {
		"before": before, "after_first": after_first,
		"same_first": same_first, "after_second": after_second, "may": may,
	}


func _r3_grant_snapshot(unit: Combatant, result: Array) -> Dictionary:
	return {
		"flag": bool(result[0]), "trace": _trace_row(result[1] as Trace),
		"state": [unit.movement_remaining, unit.steps_this_round,
			unit.action_spent, unit.stamina, unit.forced_rest, unit.resting],
		"once": _once_exact(unit.once_per_round),
	}


func _r3_case_grant_false_repeat() -> Variant:
	var unit := _r3_unit()
	unit.action_spent = true
	var stages: Array = []
	stages.append(["initial", _once_exact(unit.once_per_round)])
	var first: Array = ActionPoints.grant_extra_turn(unit, &"s", false, false, false, 0)
	stages.append(["false_1", _r3_grant_snapshot(unit, first)])
	var second: Array = ActionPoints.grant_extra_turn(unit, &"s", false, false, false, 0)
	stages.append(["false_2", _r3_grant_snapshot(unit, second)])
	var third: Array = ActionPoints.grant_extra_turn(unit, &"s", true, false, false, 0)
	stages.append(["true_1", _r3_grant_snapshot(unit, third)])
	var fourth: Array = ActionPoints.grant_extra_turn(unit, &"s", true, false, false, 0)
	stages.append(["true_2_refused", _r3_grant_snapshot(unit, fourth)])
	var fifth: Array = ActionPoints.grant_extra_turn(unit, &"other", false, false, false, 0)
	stages.append(["other_false", _r3_grant_snapshot(unit, fifth)])
	return {"stages": stages}


func _r3_case_grant_true_refuse() -> Variant:
	var unit := _r3_unit()
	unit.action_spent = true
	unit.once_per_round = {&"src": false, "str_src": 0}
	var view: Dictionary = unit.once_per_round
	var before := _once_exact(unit.once_per_round)
	var refused_false_value: Array = ActionPoints.grant_extra_turn(unit, &"src", true,
		false, false, 0)
	var after_false_value := {
		"flag": bool(refused_false_value[0]),
		"trace": _trace_row(refused_false_value[1] as Trace),
		"once": _once_exact(unit.once_per_round),
		"state": [unit.movement_remaining, unit.action_spent],
		"same_view": is_same(view, unit.once_per_round),
	}
	var accepted_new: Array = ActionPoints.grant_extra_turn(unit, &"new_src", true,
		false, false, 0)
	var after_new := _r3_grant_snapshot(unit, accepted_new)
	unit.action_spent = true
	var refused_repeat: Array = ActionPoints.grant_extra_turn(unit, &"new_src", true,
		false, false, 0)
	var after_repeat := _r3_grant_snapshot(unit, refused_repeat)
	return {
		"before": before, "after_false_value": after_false_value,
		"after_new": after_new, "after_repeat": after_repeat,
		"same_view": is_same(view, unit.once_per_round),
	}


func _r3_case_extra_turn_preserves_limiter() -> Variant:
	var unit := _r3_unit()
	unit.once_per_round = {&"keep": false, "two": 0}
	var view: Dictionary = unit.once_per_round
	var before := _once_exact(unit.once_per_round)
	var granted: Array = ActionPoints.grant_extra_turn(unit, &"new_source", false, false,
		true, 0)
	var after_grant := _once_exact(unit.once_per_round)
	var same_after_grant := is_same(view, unit.once_per_round)
	unit.stamina = 1
	unit.forced_rest = true
	var refreshed := ActionPoints.refresh_for_extra_turn(unit, true, true, 0)
	var after_refresh := _once_exact(unit.once_per_round)
	var same_after_refresh := is_same(view, unit.once_per_round)
	return {
		"before": before,
		"grant": {"flag": bool(granted[0]),
			"trace": _trace_row(granted[1] as Trace)},
		"after_grant": after_grant, "same_after_grant": same_after_grant,
		"refresh": _trace_row(refreshed),
		"after_refresh": after_refresh,
		"same_after_refresh": same_after_refresh,
		"state": [unit.stamina, unit.forced_rest, unit.resting,
			unit.action_spent, unit.movement_remaining],
	}


func _r3_group_snapshot(units: Array, views: Array, traces: Array) -> Dictionary:
	var rows: Array = []
	for index in units.size():
		var unit: Combatant = units[index]
		rows.append({
			"state": [unit.movement_remaining, unit.steps_this_round,
				unit.action_spent, unit.stamina],
			"once": _once_exact(unit.once_per_round),
			"same_view": is_same(views[index], unit.once_per_round),
		})
	var trace_rows: Array = []
	for trace in traces:
		trace_rows.append(_trace_row(trace as Trace))
	return {"units": rows, "traces": trace_rows}


func _r3_case_group_grant_once() -> Variant:
	var a := _r3_unit()
	var b := _r3_unit()
	var c := _r3_unit()
	a.name = "a"; a.instance_id = "a"; b.name = "b"; b.instance_id = "b"
	c.name = "c"; c.instance_id = "c"
	a.action_spent = true; b.action_spent = true; c.action_spent = true
	a.once_per_round = {&"pre_a": false, "str_a": 0}
	b.once_per_round = {&"pre_b": 1}
	c.once_per_round = {&"pre_c": false}
	c.add_subtype(&"Демон")
	var views: Array = [a.once_per_round, b.once_per_round, c.once_per_round]
	var before := _r3_group_snapshot([a, b, c], views, [])
	var traces: Array = ActionPoints.grant_extra_turn_to(
		[a, b, a, c], [b], &"", &"grp", true, false)
	var after_first := _r3_group_snapshot([a, b, c], views, traces)
	var traces_second: Array = ActionPoints.grant_extra_turn_to(
		[a, b, a, c], [b], &"", &"grp", true, false)
	var after_second := _r3_group_snapshot([a, b, c], views, traces_second)
	return {
		"before": before, "after_first": after_first,
		"after_second": after_second,
	}


func _r3_case_group_false_duplicates_alias() -> Variant:
	var a := _r3_unit()
	var b := _r3_unit()
	var c := _r3_unit()
	a.name = "a"; a.instance_id = "a"; b.name = "b"; b.instance_id = "b"
	c.name = "c"; c.instance_id = "c"
	a.action_spent = true; b.action_spent = true; c.action_spent = true
	a.once_per_round = {&"pre_a": false}
	b.once_per_round = {"pre_b": 0, &"two": null}
	c.once_per_round = {&"pre_c": 1}
	c.add_subtype(&"Демон")
	var views: Array = [a.once_per_round, b.once_per_round, c.once_per_round]
	var before := _r3_group_snapshot([a, b, c], views, [])
	var traces: Array = ActionPoints.grant_extra_turn_to([a, b, a], [],
		&"", &"grp2", false, false)
	var after_false := _r3_group_snapshot([a, b, c], views, traces)
	var subtype_traces: Array = ActionPoints.grant_extra_turn_to([a, b, c], [],
		&"Демон", &"grp_sub", true, false)
	var after_subtype := _r3_group_snapshot([a, b, c], views, subtype_traces)
	return {
		"before": before, "after_false": after_false,
		"after_subtype": after_subtype,
	}


func _r3_case_round_reset_alias() -> Variant:
	var unit := _r3_unit()
	unit.movement_remaining = 3
	unit.steps_this_round = 2
	unit.action_spent = true
	unit.resting = true
	unit.stamina = 5
	unit.once_per_round = {&"z": false, "y": 0}
	var view: Dictionary = unit.once_per_round
	var before := {"once": _once_exact(unit.once_per_round),
		"state": [unit.movement_remaining, unit.steps_this_round,
			unit.action_spent, unit.resting, unit.stamina]}
	var trace := ActionPoints.begin_round(unit, 0)
	var after := {"once": _once_exact(unit.once_per_round),
		"state": [unit.movement_remaining, unit.steps_this_round,
			unit.action_spent, unit.resting, unit.stamina],
		"same": is_same(view, unit.once_per_round),
		"view_empty": view.is_empty()}
	return {"before": before, "trace": _trace_row(trace), "after": after}


func _r3_side(side_id: int, initiative: int, attacker: bool,
		units: Array) -> RoundLoop.Side:
	var side := RoundLoop.Side.new()
	side.id = side_id
	side.name = "side%d" % side_id
	side.leader_initiative = initiative
	side.is_attacker = attacker
	side.units.assign(units)
	return side


func _r3_round_state_snapshot(state: RoundLoop.BattleState,
		units: Array, views: Array) -> Dictionary:
	var rows: Array = []
	for index in units.size():
		var unit: Combatant = units[index]
		rows.append([unit.instance_id, unit.movement_remaining,
			unit.steps_this_round, unit.action_spent, unit.resting,
			_once_exact(unit.once_per_round),
			is_same(views[index], unit.once_per_round)])
	return {"round": state.round_number, "active_side": state.active_side,
		"log": state.log.duplicate(), "units": rows}


func _r3_case_round_loop_begin_new_round() -> Variant:
	var a := _r3_unit()
	var b := _r3_unit()
	var c := _r3_unit()
	a.instance_id = "a"; a.name = "a"
	b.instance_id = "b"; b.name = "b"
	c.instance_id = "c"; c.name = "c"
	a.once_per_round = {&"za": false, "ya": 0}
	b.once_per_round = {"zb": 1}
	c.once_per_round = {&"zc": false}
	a.movement_remaining = 1; a.steps_this_round = 2; a.action_spent = true
	b.movement_remaining = 2; b.action_spent = true
	c.alive = false
	c.movement_remaining = 5; c.steps_this_round = 4; c.resting = true
	var views: Array = [a.once_per_round, b.once_per_round, c.once_per_round]
	var state := RoundLoop.BattleState.new()
	state.sides = [_r3_side(4, 9, true, [a, b]), _r3_side(9, 2, false, [c])]
	state.round_number = 1
	state.active_side = 4
	var before := _r3_round_state_snapshot(state, [a, b, c], views)
	RoundLoop.begin_battle(state)
	var after_battle := _r3_round_state_snapshot(state, [a, b, c], views)
	views[0][&"live_alias"] = true
	var after_alias_mutation := _r3_round_state_snapshot(state, [a, b, c], views)
	var end_a: bool = RoundLoop.end_phase(state)
	var after_end_a := _r3_round_state_snapshot(state, [a, b, c], views)
	var end_b: bool = RoundLoop.end_phase(state)
	var after_end_b := _r3_round_state_snapshot(state, [a, b, c], views)
	return {
		"before": before, "after_battle": after_battle,
		"after_alias_mutation": after_alias_mutation,
		"end_a": end_a, "after_end_a": after_end_a,
		"end_b": end_b, "after_end_b": after_end_b,
	}


func _r3_case_scenario_extra_turn() -> Variant:
	var sc := _build_scenario({"name": "cx040-corr-extra-turn"})
	sc.enable_battle_facts()
	RoundLoop.begin_battle(sc.state, sc.combat)
	var actor: Combatant = sc.units["actor"]
	actor.once_per_round = {&"pre": false, "str_pre": 0}
	var view: Dictionary = actor.once_per_round
	var before := _unit_exact(sc, actor)
	var log_start := sc.log.size()
	sc.cmd_extra_turn(actor, {"source": "se", "once_per_round": false,
		"fire_round_start": false})
	sc.cmd_extra_turn(actor, {"source": "se", "once_per_round": false,
		"fire_round_start": false})
	var after_false := _unit_exact(sc, actor)
	sc.cmd_extra_turn(actor, {"source": "se", "once_per_round": true,
		"fire_round_start": false})
	var after_true := _unit_exact(sc, actor)
	sc.cmd_extra_turn(actor, {"source": "se", "once_per_round": true,
		"fire_round_start": false})
	var after_refused := _unit_exact(sc, actor)
	return {
		"before": before, "after_false": after_false,
		"after_true": after_true, "after_refused": after_refused,
		"same_view": is_same(view, actor.once_per_round),
		"log": sc.log.slice(log_start),
	}


func _emit(label: String, payload: Variant) -> void:
	_labels.append(label)
	_coverage[label] = int(_coverage.get(label, 0)) + 1
	if _rows_file == null:
		_fail("rows file is not open")
		return
	_rows_file.store_line(label + "\t" + JSON.stringify(_enc(payload)))
	_rows_file.flush()


func _run_task(label: String, callable: Callable, arguments: Array) -> void:
	var result: Variant = _safe_call(callable, arguments)
	if typeof(result) == TYPE_NIL:
		_fail("case aborted: " + label)
		_emit(label, ["aborted"])
		return
	_emit(label, result)


func _validate_coverage() -> Array:
	var missing: Array = []
	for label in REQUIRED_LABELS:
		if int(_coverage.get(label, 0)) <= 0:
			missing.append(label)
	var counts: Dictionary = {}
	for category in ["R1", "R2", "R3", "R4"]:
		counts[category] = 0
	for label in _labels:
		var prefix := label.split("/")[0]
		if counts.has(prefix):
			counts[prefix] = int(counts[prefix]) + 1
		else:
			missing.append("unknown_category:" + label)
	for category in MIN_COUNTS:
		if int(counts.get(category, 0)) < int(MIN_COUNTS[category]):
			missing.append("below_minimum:" + category)
	return missing


func _task_list() -> Array:
	var tasks: Array = []
	var move_command: Dictionary = {"op": "move", "unit": "actor", "to": [2, 0]}
	var approach_command: Dictionary = {"op": "attack", "unit": "actor",
		"target": "target"}
	var r1_base: Dictionary = {"actor_at": [0, 0], "target_at": [3, 0]}
	var r1_flag: Dictionary = r1_base.duplicate(true)
	r1_flag["actor"] = {"flags": ["Неутомимый"]}
	var r1_none: Dictionary = r1_base.duplicate(true)
	for suffix in [
			["flag", r1_flag, "none"],
			["grantflag_modifier", r1_none, "grantflag_modifier"],
			["grantflag_status", r1_none, "grantflag_status"],
			["semantic_modifier", r1_none, "semantic_modifier"],
			["semantic_status", r1_none, "semantic_status"],
			["control", r1_none, "none"]]:
		var label_suffix := String(suffix[0])
		tasks.append(["R1/%s_move" % label_suffix, Callable(self, "_r1_case"),
			[suffix[1], move_command, suffix[2]]])
		tasks.append(["R1/%s_approach" % label_suffix, Callable(self, "_r1_case"),
			[suffix[1], approach_command, suffix[2]]])

	var aura_move_base: Dictionary = {"actor_at": [1, 0], "target_at": [6, 2]}
	var enemy_aura_target: Dictionary = _aura_unit("target", [5, 0], "ALLY")
	var r2_move_cases: Array = [
		["enter", {"actor_at": [3, 0], "target_at": [6, 2], "allies": [
			_aura_unit("banner", [5, 0], "ALLY")]},
			{"op": "move", "unit": "actor", "to": [4, 0]}],
		["leave", {"actor_at": [4, 0], "target_at": [6, 2], "allies": [
			_aura_unit("banner", [5, 0], "ALLY")]},
			{"op": "move", "unit": "actor", "to": [3, 0]}],
		["stay_outside", aura_move_base.duplicate(true).merged({"allies": [
			_aura_unit("banner", [5, 0], "ALLY")]}, true),
			{"op": "move", "unit": "actor", "to": [2, 0]}],
		["stay_adjacent", {"actor_at": [4, 0], "target_at": [6, 2], "allies": [
			_aura_unit("banner", [5, 0], "ALLY")]},
			{"op": "move", "unit": "actor", "to": [4, 1]}],
		["control_no_aura", {"actor_at": [1, 0], "target_at": [6, 2]},
			{"op": "move", "unit": "actor", "to": [2, 0]}],
		["control_enemy_aura", {"actor_at": [1, 0], "target": enemy_aura_target},
			{"op": "move", "unit": "actor", "to": [2, 0]}],
	]
	for entry in r2_move_cases:
		tasks.append(["R2/%s_move" % String(entry[0]), Callable(self, "_r2_case"),
			[entry[1], entry[2]]])
	var r2_approach_cases: Array = [
		["enter", {"actor_at": [0, 0], "target_at": [4, 0],
			"allies": [_aura_unit("banner", [2, 0], "ALLY")]}],
		["leave", {"actor_at": [0, 0], "target_at": [4, 0],
			"allies": [_aura_unit("banner", [0, 1], "ALLY")]}],
		["stay_outside", {"actor_at": [0, 0], "target_at": [4, 0],
			"allies": [_aura_unit("banner", [6, 2], "ALLY")]}],
		["stay_adjacent", {"actor_at": [0, 0], "target_at": [2, 0],
			"allies": [_aura_unit("banner", [0, 1], "ALLY")]}],
		["control_no_aura", {"actor_at": [0, 0], "target_at": [4, 0]}],
		["control_enemy_aura", {"actor_at": [0, 0],
			"target": _aura_unit("target", [4, 0], "ALLY")}],
	]
	for entry in r2_approach_cases:
		tasks.append(["R2/%s_approach" % String(entry[0]),
			Callable(self, "_r2_case"), [entry[1], approach_command]])

	for entry in [
			["R3/fresh_view_alias", "_r3_case_fresh_view_alias"],
			["R3/assign_noncanonical_values", "_r3_case_assign_noncanonical_values"],
			["R3/mark_existing_true", "_r3_case_mark_existing_true"],
			["R3/mark_new_key_noncanonical", "_r3_case_mark_new_key_noncanonical"],
			["R3/grant_false_repeat", "_r3_case_grant_false_repeat"],
			["R3/grant_true_refuse", "_r3_case_grant_true_refuse"],
			["R3/extra_turn_preserves_limiter",
				"_r3_case_extra_turn_preserves_limiter"],
			["R3/group_grant_once", "_r3_case_group_grant_once"],
			["R3/group_grant_false_duplicates_alias",
				"_r3_case_group_false_duplicates_alias"],
			["R3/round_reset_alias", "_r3_case_round_reset_alias"],
			["R3/round_loop_begin_new_round", "_r3_case_round_loop_begin_new_round"],
			["R3/scenario_extra_turn", "_r3_case_scenario_extra_turn"]]:
		tasks.append([entry[0], Callable(self, entry[1]), []])

	var r4_cases: Array = [
		["eligible", "eligible"],
		["unknown_unit", "unknown_unit"],
		["inactive_side", "inactive_side"],
		["spent_action", "spent_action"],
		["restricted_action", "restricted_action"],
		["halted_battle", "halted_battle"],
	]
	for entry in r4_cases:
		var context_name := String(entry[0])
		var context_key := String(entry[1])
		tasks.append(["R4/%s_dictionary" % context_name,
			Callable(self, "_r4_case"),
			[context_key, [{"x": 1}, 0], context_name]])
		tasks.append(["R4/%s_array" % context_name,
			Callable(self, "_r4_case"),
			[context_key, [1, [2]], context_name]])
	return tasks


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() != 1:
		_fail("usage: cx040_corrections.gd -- <output_dir>")
		quit(2)
		return
	var output_dir := String(args[0]).trim_suffix("/")
	DirAccess.make_dir_recursive_absolute(output_dir)
	_rows_file = FileAccess.open(output_dir + "/corrections.rows", FileAccess.WRITE)
	if _rows_file == null:
		_fail("cannot open corrections.rows")
		quit(1)
		return
	for task in _task_list():
		_run_task(String(task[0]), task[1], task[2])
	_rows_file.close()
	var missing := _validate_coverage()
	if not missing.is_empty():
		_fail("incomplete coverage: " + ",".join(missing))
	var counts := {}
	for category in ["R1", "R2", "R3", "R4"]:
		counts[category] = 0
	for label in _labels:
		var prefix := label.split("/")[0]
		if counts.has(prefix):
			counts[prefix] = int(counts[prefix]) + 1
	var summary := {
		"schema": SCHEMA,
		"rows": _labels.size(), "labels": _labels.duplicate(),
		"coverage": _coverage.duplicate(), "counts": counts,
		"missing": missing, "failures": _failures.duplicate(),
		"complete": missing.is_empty() and _failures.is_empty(),
	}
	var summary_file := FileAccess.open(output_dir + "/corrections_summary.json",
		FileAccess.WRITE)
	if summary_file == null:
		_fail("cannot open corrections_summary.json")
	else:
		summary_file.store_string(JSON.stringify(summary, "  ", true))
		summary_file.close()
	if not _failures.is_empty():
		print(ERROR_PREFIX + " failures=" + str(_failures.size()))
		quit(1)
		return
	print("PASS CX040 corrections rows=" + str(_labels.size()))
	quit(0)
