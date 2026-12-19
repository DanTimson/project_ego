extends SceneTree

## CX-040 independent differential driver. Runs identical deterministic inputs
## against the frozen and candidate public facades and writes encoded rows.

const ERROR_PREFIX := "CX040_DIFF_ERROR:"
const SPATIAL := "spatial"
const ACTIVATION := "activation"
const ROUND := "round"
const COMMAND := "command"

var _failures: Array[String] = []
var _objects: Dictionary = {}
var _object_ids: Dictionary = {}
var _proxies: Dictionary = {}


func _fail(message: String) -> void:
	_failures.append(message)
	print(ERROR_PREFIX + " " + message)


func _canonical(value: Variant) -> Variant:
	match typeof(value):
		TYPE_DICTIONARY:
			var source: Dictionary = value
			var keys: Array = source.keys()
			keys.sort_custom(func(a, b): return String(a) < String(b))
			var result: Dictionary = {}
			for key in keys:
				result[key] = _canonical(source[key])
			return result
		TYPE_ARRAY:
			var source_array: Array = value
			var result_array: Array = []
			for item in source_array:
				result_array.append(_canonical(item))
			return result_array
		TYPE_VECTOR2I:
			var vector: Vector2i = value
			return [vector.x, vector.y]
		TYPE_STRING_NAME:
			return ["sn", String(value)]
	return value


func _encode(row: Variant) -> String:
	return Marshalls.raw_to_base64(var_to_bytes(_canonical(row)))


func _write_rows(path: String, rows: Array) -> void:
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		_fail("cannot open " + path)
		return
	for row in rows:
		file.store_line(_encode(row))
	file.close()


func _read_json(path: String) -> Variant:
	var text := FileAccess.get_file_as_string(path)
	if text.is_empty():
		_fail("missing input " + path)
		return null
	var parsed: Variant = JSON.parse_string(text)
	if parsed == null:
		_fail("invalid JSON " + path)
	return parsed


func _variant_from(kind: String, ident: Variant) -> Variant:
	var value: Variant = null
	match kind:
		"null":
			value = null
		"zero":
			value = 0
		"int":
			value = int(ident)
		"str":
			value = str(ident)
		"bool":
			value = int(ident) != 0
		"obj":
			var key := str(ident)
			if not _objects.has(key):
				var obj := RefCounted.new()
				_objects[key] = obj
				_object_ids[obj] = key
			value = _objects[key]
	return value

func _variant_key(value: Variant) -> Array:
	var out: Array = ["type", typeof(value)]
	if value == null:
		out = ["null"]
	elif typeof(value) == TYPE_OBJECT:
		if value is Combatant:
			out = ["combatant", (value as Combatant).instance_id]
		elif _object_ids.has(value):
			out = ["obj", String(_object_ids[value])]
		else:
			out = ["obj_unknown", value.get_class()]
	elif typeof(value) == TYPE_INT:
		out = ["int", int(value)]
	elif typeof(value) == TYPE_BOOL:
		out = ["bool", bool(value)]
	elif typeof(value) == TYPE_STRING or typeof(value) == TYPE_STRING_NAME:
		out = ["str", String(value)]
	return out

func _hex_array(values: Array) -> Array:
	var out: Array = []
	for h in values:
		var v: Vector2i = h
		out.append([v.x, v.y])
	return out


func _reach_array(values: Dictionary) -> Array:
	var out: Array = []
	for h in values:
		var v: Vector2i = h
		out.append([v.x, v.y, int(values[h])])
	return out


func _tile_record(field: Battlefield, h: Vector2i) -> Array:
	var tile: Battlefield.Tile = field.tile(h)
	if tile == null:
		return [false]
	return [true, tile.hex.x, tile.hex.y, Battlefield.axial_to_offset(tile.hex).x,
		Battlefield.axial_to_offset(tile.hex).y, tile.bf_object, tile.move_cost,
		tile.stam_cost, _variant_key(tile.occupant), tile.passable(), tile.is_free()]


func _field_snapshot(field: Battlefield) -> Array:
	var out: Array = []
	for target in field.tiles:
		var h: Vector2i = target
		var tile: Battlefield.Tile = field.tiles[h]
		out.append([h.x, h.y, tile.hex.x, tile.hex.y, tile.bf_object,
			tile.move_cost, tile.stam_cost, _variant_key(tile.occupant),
			tile.passable(), tile.is_free()])
	return out


func _spatial_op(fields: Array, op: Array) -> Variant:
	var result: Variant = ["unknown_op", String(op[1])]
	var index := int(op[0])
	var name := String(op[1])
	var field: Battlefield = fields[index]
	match name:
		"set":
			var h := Battlefield.offset_to_axial(int(op[2]), int(op[3]))
			var tile: Battlefield.Tile = field.tile(h)
			if tile == null:
				result = [false]
			else:
				match int(op[4]):
					0:
						tile.move_cost = int(op[5])
					1:
						tile.bf_object = int(op[5])
					_:
						tile.stam_cost = int(op[5])
				result = [true, _tile_record(field, h)]
		"occ":
			var h := Battlefield.offset_to_axial(int(op[2]), int(op[3]))
			var tile: Battlefield.Tile = field.tile(h)
			if tile == null:
				result = [false]
			else:
				tile.occupant = _variant_from(String(op[4]), op[5])
				result = [true, _tile_record(field, h)]
		"place":
			var h := Battlefield.offset_to_axial(int(op[3]), int(op[4]))
			var ok := field.place(_variant_from(String(op[2]), op[5]), h)
			result = [ok, _tile_record(field, h)]
		"remove":
			var h := Battlefield.offset_to_axial(int(op[2]), int(op[3]))
			field.remove_occupant(h)
			result = _tile_record(field, h)
		"path":
			var start := Battlefield.offset_to_axial(int(op[2]), int(op[3]))
			var goal := Battlefield.offset_to_axial(int(op[4]), int(op[5]))
			result = _hex_array(field.path(start, goal, bool(op[6]), int(op[7])))
		"reach":
			var start := Battlefield.offset_to_axial(int(op[2]), int(op[3]))
			result = _reach_array(field.reachable(start, int(op[4]), bool(op[5])))
		"neighbours":
			var h := Battlefield.offset_to_axial(int(op[2]), int(op[3]))
			result = _hex_array(field.neighbours(h))
		"within":
			var h := Battlefield.offset_to_axial(int(op[2]), int(op[3]))
			result = _hex_array(field.within(h, int(op[4])))
		"ring":
			var h := Battlefield.offset_to_axial(int(op[2]), int(op[3]))
			result = _hex_array(field.ring(h, int(op[4])))
		"line":
			var a := Battlefield.offset_to_axial(int(op[2]), int(op[3]))
			var b := Battlefield.offset_to_axial(int(op[4]), int(op[5]))
			result = _hex_array(field.line(a, b))
		"adjacent":
			var h := Battlefield.offset_to_axial(int(op[2]), int(op[3]))
			var keys: Array = []
			for occupant in field.adjacent_occupants(h):
				keys.append(_variant_key(occupant))
			result = keys
		"find":
			var found := field.find_unit(_variant_from(String(op[2]), op[3]))
			result = [found.x, found.y,
				field.has_unit(_variant_from(String(op[2]), op[3]))]
		"tile":
			result = _tile_record(field,
				Battlefield.offset_to_axial(int(op[2]), int(op[3])))
		"contains":
			var h := Battlefield.offset_to_axial(int(op[2]), int(op[3]))
			result = field.contains(h)
		"snapshot":
			result = _field_snapshot(field)
		"proxy_store":
			_proxies[int(op[2])] = field.tile(
				Battlefield.offset_to_axial(int(op[3]), int(op[4])))
			result = _proxies[int(op[2])] != null
		"proxy_check":
			var h := Battlefield.offset_to_axial(int(op[3]), int(op[4]))
			var stored: Battlefield.Tile = _proxies.get(int(op[2]))
			var current: Battlefield.Tile = field.tile(h)
			var same := stored != null and current != null and is_same(stored, current)
			result = [same, _tile_record(field, h)]
		"stats":
			result = [field.width, field.height, field.tiles.size(),
				Battlefield.offset_to_axial(0, 0), Battlefield.axial_to_offset(Vector2i.ZERO),
				Battlefield.distance(Vector2i.ZERO, Vector2i(2, -1)),
				field.neighbour_of(Vector2i(1, 1), 3)]
	return result

func _run_spatial(corpus: Dictionary) -> Dictionary:
	var rows: Array = []
	var scenes: Array = corpus.get("scenes", [])
	for scene_v in scenes:
		var scene: Dictionary = scene_v
		_objects.clear()
		_object_ids.clear()
		_proxies.clear()
		var fields: Array = []
		for field_spec in scene.get("fields", []):
			var dimensions: Array = field_spec
			fields.append(Battlefield.new(int(dimensions[0]), int(dimensions[1])))
		var ops: Array = scene.get("ops", [])
		for op_v in ops:
			var op: Array = op_v
			rows.append([_spatial_op(fields, op)])
		rows.append(["final_snapshots"])
		for field in fields:
			rows[-1].append(_field_snapshot(field))
	var malformed: Array = corpus.get("malformed", [])
	for item_v in malformed:
		var item: Dictionary = item_v
		var data := PackedInt64Array()
		for number in item.get("tiles", []):
			data.append(int(number))
		var start_v: Array = item.get("start", [0, 0])
		var goal_v: Array = item.get("goal", [0, 0])
		var start := Vector2i(int(start_v[0]), int(start_v[1]))
		var goal := Vector2i(int(goal_v[0]), int(goal_v[1]))
		if String(item.get("kind", "path")) == "reach":
			rows.append(["malformed_reach",
				EgoGrid.reachable(data, start, int(item.get("budget", 0)),
					bool(item.get("ignore", false)))])
		else:
			rows.append(["malformed_path",
				EgoGrid.path(data, start, goal, bool(item.get("ignore", false)),
					int(item.get("limit", -1)))])
	return {"rows": rows, "scenes": scenes.size(), "malformed": malformed.size()}


func _trace_row(trace: Trace) -> Array:
	var steps: Array = []
	for step in trace.steps:
		steps.append([String(step["source"]), float(step["before"]),
			float(step["after"]), String(step["note"])])
	return [trace.label, trace.base, trace.result, steps, trace.explain()]


func _unit_snapshot(unit: Combatant) -> Array:
	var once_keys: Array = unit.once_per_round.keys()
	once_keys.sort()
	var once_out: Array = []
	for key in once_keys:
		once_out.append(String(key))
	return [unit.name, unit.alive, unit.life, unit.stamina, unit.stamina_base,
		unit.movement_remaining, unit.steps_this_round, unit.action_spent,
		unit.forced_rest, unit.resting, unit.ammo, unit.ammo_base, once_out,
		unit.speed, unit.stamina_recovery, unit.damage_received.duplicate()]


func _build_unit(spec: Dictionary) -> Combatant:
	var unit := Combatant.new()
	unit.name = String(spec.get("name", "unit"))
	unit.speed = int(spec.get("speed", 3))
	unit.stamina_base = int(spec.get("stamina_base", 10))
	unit.stamina = int(spec.get("stamina", 10))
	unit.stamina_recovery = int(spec.get("stamina_recovery", 0))
	unit.movement_remaining = int(spec.get("movement_remaining", 0))
	unit.steps_this_round = int(spec.get("steps", 0))
	unit.action_spent = bool(spec.get("action_spent", false))
	unit.forced_rest = bool(spec.get("forced_rest", false))
	unit.resting = bool(spec.get("resting", false))
	unit.ammo = int(spec.get("ammo", 0))
	unit.ammo_base = int(spec.get("ammo_base", unit.ammo))
	unit.alive = bool(spec.get("alive", true))
	unit.life = int(spec.get("life", 10))
	for flag in spec.get("flags", []):
		unit.set_flag(StringName(String(flag)))
	for subtype in spec.get("subtypes", []):
		unit.add_subtype(StringName(String(subtype)))
	if bool(spec.get("suppress", false)):
		unit.modifiers.append(Modifier.make(0x12, &"modifier_0x12",
			Modifier.Hook.STAMINA, 0, {}, "0x12",
			[ModifierSemantic.Query.STAMINA_MUTATION_SUPPRESSED]))
	var restrictions: Array = spec.get("restrictions", [])
	if not restrictions.is_empty():
		var status := Status.from_dict({"id": "cx040-restriction",
			"name": "Synthetic restriction", "duration": 3,
			"restrictions": restrictions, "hostile": true})
		if status != null:
			Statuses.apply(unit, status)
	for key in spec.get("once", []):
		unit.once_per_round[StringName(String(key))] = true
	return unit


func _activation_op(unit: Combatant, op: Array) -> Variant:
	var result: Variant = ["unknown_op", String(op[0])]
	var name := String(op[0])
	match name:
		"speed":
			var speed_result: Array = ActionPoints.effective_speed(unit, int(op[1]))
			result = [int(speed_result[0]), _trace_row(speed_result[1])]
		"begin":
			result = _trace_row(ActionPoints.begin_round(unit, int(op[1])))
		"refresh":
			result = _trace_row(ActionPoints.refresh_for_extra_turn(unit,
				bool(op[1]), bool(op[2]), int(op[3])))
		"grant":
			var grant_result: Array = ActionPoints.grant_extra_turn(unit,
				StringName(String(op[1])), bool(op[2]), bool(op[3]), bool(op[4]),
				int(op[5]))
			result = [bool(grant_result[0]), _trace_row(grant_result[1])]
		"can_move":
			result = int(ActionPoints.can_move(unit, int(op[1])))
		"spend_move":
			result = _trace_row(ActionPoints.spend_move(unit, int(op[1]),
				int(op[2]), bool(op[3])))
		"attack_cost":
			result = ActionPoints.attack_stamina_cost(unit)
		"spend_attack":
			result = _trace_row(ActionPoints.spend_attack(unit, bool(op[1])))
		"spend_ranged":
			result = _trace_row(ActionPoints.spend_ranged_attack(unit,
				bool(op[1]), int(op[2])))
		"rest":
			result = _trace_row(ActionPoints.rest(unit))
		"has_resources":
			result = ActionPoints.has_resources(unit)
		"once":
			result = ActionPoints.may_trigger_once(unit, StringName(String(op[1])))
		"mark":
			ActionPoints.mark_triggered(unit, StringName(String(op[1])))
			result = null
		"set":
			var field_name := String(op[1])
			var value: Variant = op[2]
			match field_name:
				"movement_remaining":
					unit.movement_remaining = int(value)
				"steps_this_round":
					unit.steps_this_round = int(value)
				"action_spent":
					unit.action_spent = bool(value)
				"stamina":
					unit.stamina = int(value)
				"forced_rest":
					unit.forced_rest = bool(value)
				"resting":
					unit.resting = bool(value)
				"ammo":
					unit.ammo = int(value)
				"alive":
					unit.alive = bool(value)
				"speed":
					unit.speed = int(value)
				"stamina_base":
					unit.stamina_base = int(value)
				"stamina_recovery":
					unit.stamina_recovery = int(value)
				_:
					result = ["unknown_field", field_name]
			if result == ["unknown_op", name]:
				result = [unit.get(field_name)]
		"reset_round":
			unit.reset_round()
			result = null
	return result

func _run_activation(corpus: Dictionary) -> Dictionary:
	var rows: Array = []
	var sequences: Array = corpus.get("sequences", [])
	for sequence_v in sequences:
		var sequence: Dictionary = sequence_v
		var unit := _build_unit(sequence.get("unit", {}))
		var ops: Array = sequence.get("ops", [])
		for op_index in ops.size():
			var op: Array = ops[op_index]
			var before := _unit_snapshot(unit)
			var result: Variant = _activation_op(unit, op)
			var after := _unit_snapshot(unit)
			if String(op[0]) in ["speed", "can_move", "attack_cost",
					"has_resources", "once"] and before != after:
				_fail("activation query mutated unit")
			rows.append([int(sequence.get("id", 0)), op_index, op, before, result, after])
	var groups: Array = corpus.get("groups", [])
	var group_rows := 0
	for group_v in groups:
		var group: Dictionary = group_v
		var units: Array = []
		for spec in group.get("units", []):
			units.append(_build_unit(spec))
		var ops: Array = group.get("ops", [])
		for op_index in ops.size():
			var op: Array = ops[op_index]
			var before: Array = []
			for unit in units:
				before.append(_unit_snapshot(unit))
			var result: Variant = null
			if String(op[0]) == "unit_op":
				var target: Combatant = units[int(op[1])]
				var unit_before := _unit_snapshot(target)
				result = _activation_op(target, op.slice(2))
				if String(op[2]) in ["speed", "can_move", "attack_cost",
						"has_resources", "once"] and unit_before != _unit_snapshot(target):
					_fail("group activation query mutated unit")
			elif String(op[0]) == "group_op":
				var excluded: Array = []
				for excluded_index in op[1]:
					excluded.append(units[int(excluded_index)])
				var traces: Array = ActionPoints.grant_extra_turn_to(units, excluded,
					StringName(String(op[2])), StringName(String(op[3])),
					bool(op[4]), bool(op[5]))
				var trace_rows: Array = []
				for trace in traces:
					trace_rows.append(_trace_row(trace))
				result = trace_rows
			var after: Array = []
			for unit in units:
				after.append(_unit_snapshot(unit))
			rows.append(["group", int(group.get("id", 0)), op_index, op, before,
				result, after])
			group_rows += 1
	return {"rows": rows, "sequences": sequences.size(),
		"group_rows": group_rows, "groups": groups.size()}


func _round_units(side: RoundLoop.Side) -> Array:
	var out: Array = []
	for unit in side.units:
		out.append([unit.instance_id, unit.alive, unit.life, unit.stamina,
			unit.movement_remaining, unit.steps_this_round, unit.action_spent,
			unit.forced_rest, unit.resting])
	return out


func _round_snapshot(state: RoundLoop.BattleState) -> Array:
	var sides: Array = []
	for side in state.sides:
		var living: Array = []
		for unit in side.living():
			living.append(unit.instance_id)
		sides.append([side.id, side.name, side.passed, side.leader_initiative,
			side.is_attacker, _round_units(side), living])
	return [state.round_number, state.active_side, state.log.duplicate(), sides]


func _find_unit(side: RoundLoop.Side, unit_id: String) -> Combatant:
	for unit in side.units:
		if unit.instance_id == unit_id:
			return unit
	return null


func _make_round_unit(spec: Dictionary) -> Combatant:
	var unit := Combatant.new()
	unit.instance_id = String(spec.get("id", spec.get("name", "u")))
	unit.name = unit.instance_id
	unit.speed = int(spec.get("speed", 3))
	unit.stamina_base = int(spec.get("stamina_base", 10))
	unit.stamina = int(spec.get("stamina", 10))
	unit.movement_remaining = int(spec.get("movement_remaining", 0))
	unit.steps_this_round = int(spec.get("steps", 0))
	unit.action_spent = bool(spec.get("action_spent", false))
	unit.forced_rest = bool(spec.get("forced_rest", false))
	unit.resting = bool(spec.get("resting", false))
	unit.alive = bool(spec.get("alive", true))
	unit.life = int(spec.get("life", 10))
	return unit


func _round_op(state: RoundLoop.BattleState, op: Array) -> Variant:
	var result: Variant = ["unknown_op", String(op[0])]
	var name := String(op[0])
	match name:
		"first_side":
			result = RoundLoop.first_side(state.sides)
		"begin_battle":
			RoundLoop.begin_battle(state)
			result = null
		"begin_round":
			RoundLoop.begin_new_round(state)
			result = null
		"activatable":
			var ids: Array = []
			for unit in RoundLoop.activatable(state, int(op[1])):
				ids.append(unit.instance_id)
			result = ids
		"phase_done":
			result = RoundLoop.phase_done(state, int(op[1]))
		"auto_end":
			result = RoundLoop.auto_end_phase_if_exhausted(state)
		"end_phase":
			result = RoundLoop.end_phase(state)
		"battle_over":
			result = RoundLoop.battle_over(state)
		"set_active":
			state.active_side = int(op[1])
			result = state.active_side
		"set_round":
			state.round_number = int(op[1])
			result = state.round_number
		"set_passed":
			var side: RoundLoop.Side = state.sides[int(op[1])]
			side.passed = bool(op[2])
			result = side.passed
		"set_unit":
			var side: RoundLoop.Side = state.sides[int(op[1])]
			var unit := _find_unit(side, String(op[2]))
			if unit == null:
				result = ["missing_unit"]
			else:
				var field_name := String(op[3])
				var value: Variant = op[4]
				match field_name:
					"alive":
						unit.alive = bool(value)
					"life":
						unit.life = int(value)
					"action_spent":
						unit.action_spent = bool(value)
					"movement_remaining":
						unit.movement_remaining = int(value)
					"steps_this_round":
						unit.steps_this_round = int(value)
					"stamina":
						unit.stamina = int(value)
					"forced_rest":
						unit.forced_rest = bool(value)
					"resting":
						unit.resting = bool(value)
					_:
						result = ["unknown_field", field_name]
				if result == ["unknown_op", name]:
					result = [unit.get(field_name)]
		"erase_unit":
			var side: RoundLoop.Side = state.sides[int(op[1])]
			var unit := _find_unit(side, String(op[2]))
			if unit == null:
				result = false
			else:
				side.units.erase(unit)
				result = true
		"append_unit":
			var side: RoundLoop.Side = state.sides[int(op[1])]
			var unit := _make_round_unit(op[2])
			side.units.append(unit)
			result = unit.instance_id
	return result

func _run_round(corpus: Dictionary) -> Dictionary:
	var rows: Array = []
	var scenes: Array = corpus.get("scenes", [])
	var coverage: Dictionary = {}
	for scene_v in scenes:
		var scene: Dictionary = scene_v
		var state := RoundLoop.BattleState.new()
		var sides: Array = []
		for side_spec_v in scene.get("sides", []):
			var side_spec: Dictionary = side_spec_v
			var side := RoundLoop.Side.new()
			side.id = int(side_spec.get("id", sides.size()))
			side.name = String(side_spec.get("name", "Side"))
			side.leader_initiative = int(side_spec.get("leader_initiative", 0))
			side.is_attacker = bool(side_spec.get("is_attacker", false))
			for unit_spec in side_spec.get("units", []):
				side.units.append(_make_round_unit(unit_spec))
			sides.append(side)
		state.sides = sides
		var ops: Array = scene.get("ops", [])
		for op_v in ops:
			var op: Array = op_v
			var before := _round_snapshot(state)
			var result: Variant = _round_op(state, op)
			var after := _round_snapshot(state)
			var name := String(op[0])
			coverage[name] = int(coverage.get(name, 0)) + 1
			if name == "first_side":
				if before != after:
					_fail("round first_side mutated state")
				var side_rows: Array = before[3]
				if int(side_rows[0][3]) == int(side_rows[1][3]):
					var attacker := 0 if bool(side_rows[0][4]) else 1
					var key := "tie_attacker%d" % attacker
					coverage[key] = int(coverage.get(key, 0)) + 1
			elif name in ["auto_end", "end_phase", "battle_over", "erase_unit"]:
				var suffix := "true" if bool(result) else "false"
				var key := name + "_" + suffix
				coverage[key] = int(coverage.get(key, 0)) + 1
			elif name == "phase_done" and bool(result):
				coverage["phase_done_true"] = int(coverage.get("phase_done_true", 0)) + 1
			rows.append([int(scene.get("id", 0)), op, result, before, after])
	return {"rows": rows, "scenes": scenes.size(), "coverage": coverage}


func _rng_snapshot(rng: Variant) -> Variant:
	if rng == null:
		return ["null"]
	if rng.has_method("snapshot"):
		var trace: Array = []
		if "trace" in rng:
			trace = rng.trace.duplicate(true)
		return ["legacy", rng.snapshot(), trace]
	return ["native", rng.calls.duplicate(true), rng._streams.duplicate(true)]


func _battle_snapshot(scenario: Scenario) -> Dictionary:
	var occupancy: Array = []
	if scenario.field != null:
		for target in scenario.field.tiles:
			var h: Vector2i = target
			var tile: Battlefield.Tile = scenario.field.tiles[h]
			if tile.occupant != null:
				var occupant_id := ""
				if tile.occupant is Combatant:
					occupant_id = (tile.occupant as Combatant).instance_id
				occupancy.append([h.x, h.y, _variant_key(tile.occupant), occupant_id])
	var unit_rows: Array = []
	var unit_ids: Array = scenario.units.keys()
	unit_ids.sort()
	for unit_id in unit_ids:
		var unit: Combatant = scenario.units[unit_id]
		unit_rows.append([String(unit_id), _unit_snapshot(unit),
			unit.morale, unit.definition_id, unit.content_id])
	var sides: Array = []
	if scenario.state != null:
		for side in scenario.state.sides:
			var ids: Array = []
			for unit in side.units:
				ids.append(unit.instance_id)
			sides.append([side.id, side.name, side.passed, ids])
	var final_state: Dictionary = {}
	if scenario.field != null and scenario.units != null:
		final_state = scenario.final_state()
	var facts: Dictionary = {}
	if scenario.has_method("battle_facts"):
		facts = scenario.battle_facts()
	return {"round": scenario.state.round_number if scenario.state != null else -1,
		"active_side": scenario.state.active_side if scenario.state != null else -1,
		"log": scenario.log.duplicate(), "units": unit_rows, "sides": sides,
		"occupancy": occupancy, "final": final_state, "facts": facts,
		"rng": _rng_snapshot(scenario.rng),
		"runtime_error": scenario.runtime_error}


func _command_row_for(scenario: Scenario, command: Dictionary, setup: Variant) -> Array:
	var before := _battle_snapshot(scenario)
	var query := scenario.query_command(command)
	var after_query := _battle_snapshot(scenario)
	if before != after_query:
		_fail("command query mutated scenario state")
	var execution := scenario.execute_command(command)
	var after_execute := _battle_snapshot(scenario)
	if not bool(execution["accepted"]) and before != after_execute:
		_fail("refused command mutated scenario state")
	var observations: Array = []
	for observation in execution.get("observations", []):
		if observation is BattleObservation:
			observations.append(observation.to_dict())
		else:
			observations.append(_variant_key(observation))
	return [command, query, execution.get("accepted", false),
		execution.get("command", ""), execution.get("reason", ""),
		execution.get("events", []), execution.get("state_changed", false),
		observations, after_execute, before == after_query,
		before == after_execute if not bool(execution["accepted"]) else true,
		setup]


func _run_battle(spec: Dictionary, commands: Array, track: Dictionary) -> Array:
	var scenario := Scenario.new(spec)
	var rows: Array = []
	if scenario.construction_error != "":
		_fail("scenario construction failed: " + scenario.construction_error)
		return rows
	var facts_enabled := scenario.enable_battle_facts()
	track["facts_enabled"] = bool(track.get("facts_enabled", false)) or facts_enabled
	if scenario.rng != null and scenario.rng.has_method("enable_trace"):
		scenario.rng.enable_trace(true)
	RoundLoop.begin_battle(scenario.state, scenario.combat)
	var profile := String(spec.get("profile", "native"))
	var setup: Variant = {"facts_enabled": facts_enabled, "profile": profile}
	for command_v in commands:
		var command: Dictionary = command_v
		var row := _command_row_for(scenario, command, setup)
		setup = null
		rows.append(row)
		var query: Dictionary = row[1]
		var accepted := bool(query["accepted"]) and bool(row[2])
		var op := String(command.get("op", ""))
		var profile_key := profile + ":" + op + (":accepted" if accepted else ":refused")
		track[profile_key] = int(track.get(profile_key, 0)) + 1
		if accepted and op == "attack":
			var joined := " | ".join(row[5])
			if "closes to" in joined:
				var approach_key := profile + ":attack_approach:accepted"
				track[approach_key] = int(track.get(approach_key, 0)) + 1
			else:
				var adjacent_key := profile + ":attack_adjacent:accepted"
				track[adjacent_key] = int(track.get(adjacent_key, 0)) + 1
		if not accepted and op == "move":
			var reason := String(query.get("reason", ""))
			if "cannot reach" in reason:
				track[profile + ":move_refused_destination"] = int(track.get(
					profile + ":move_refused_destination", 0)) + 1
			elif "cannot move" in reason:
				track[profile + ":move_refused_restricted"] = int(track.get(
					profile + ":move_refused_restricted", 0)) + 1
	return rows


func _run_commands(corpus: Dictionary) -> Dictionary:
	var rows: Array = []
	var coverage: Dictionary = {}
	var battles: Array = corpus.get("battles", [])
	var replay_checked := 0
	for battle_v in battles:
		var battle: Dictionary = battle_v
		var spec: Dictionary = battle.get("spec", {})
		var commands: Array = battle.get("commands", [])
		var battle_coverage: Dictionary = {}
		var battle_rows := _run_battle(spec, commands, battle_coverage)
		for key in battle_coverage:
			coverage[key] = int(coverage.get(key, 0)) + int(battle_coverage[key])
		rows.append_array(battle_rows)
		if bool(battle.get("replay", false)):
			var replay_coverage: Dictionary = {}
			var replay_rows := _run_battle(spec, commands, replay_coverage)
			if battle_rows != replay_rows or battle_coverage != replay_coverage:
				_fail("replay diverged for battle " + String(battle.get("name", "?")))
			replay_checked += 1
	var content_rows := 0
	var content_battles: Array = corpus.get("content_battles", [])
	for content_v in content_battles:
		var content: Dictionary = content_v
		var source := String(content.get("path", ""))
		var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string(source))
		if typeof(parsed) != TYPE_DICTIONARY:
			_fail("missing content scenario " + source)
			continue
		var spec: Dictionary = parsed
		var scripted := Scenario.new(spec)
		if scripted.construction_error != "":
			_fail("content scenario construction failed: " + scripted.construction_error)
			continue
		var run_result := scripted.run()
		rows.append(["content_run", source, run_result])
		content_rows += 1
		var commands: Array = content.get("commands", [])
		if not commands.is_empty():
			var track: Dictionary = {}
			var battle_rows := _run_battle(spec, commands, track)
			rows.append_array(battle_rows)
			content_rows += battle_rows.size()
	var required := ["native:move:accepted", "native:attack:accepted",
		"native:shoot:accepted", "native:rest:accepted", "native:action:accepted",
		"native:end_phase:accepted", "native:attack_approach:accepted",
		"native:move:refused", "native:attack:refused", "native:shoot:refused",
		"native:rest:refused", "native:action:refused",
		"genesis:move:accepted", "genesis:attack:accepted",
		"genesis:shoot:accepted", "genesis:rest:accepted", "genesis:action:accepted",
		"genesis:end_phase:accepted", "genesis:attack_approach:accepted",
		"genesis:move:refused", "genesis:attack:refused", "genesis:shoot:refused",
		"genesis:rest:refused", "genesis:action:refused"]
	for key in required:
		if int(coverage.get(key, 0)) <= 0:
			_fail("missing command coverage " + key)
	return {"rows": rows, "battles": battles.size(), "coverage": coverage,
		"replay_checks": replay_checked, "content_rows": content_rows}


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() != 2:
		_fail("usage: driver <inputs_dir> <output_dir>")
		quit(1)
		return
	var inputs := args[0].trim_suffix("/")
	var output := args[1].trim_suffix("/")
	var summaries: Dictionary = {}
	var spatial_corpus: Variant = _read_json(inputs + "/spatial.json")
	if typeof(spatial_corpus) == TYPE_DICTIONARY:
		var spatial := _run_spatial(spatial_corpus)
		_write_rows(output + "/spatial.rows", spatial["rows"])
		summaries[SPATIAL] = {"rows": (spatial["rows"] as Array).size(),
			"scenes": spatial["scenes"], "malformed": spatial["malformed"]}
	var activation_corpus: Variant = _read_json(inputs + "/activation.json")
	if typeof(activation_corpus) == TYPE_DICTIONARY:
		var activation := _run_activation(activation_corpus)
		_write_rows(output + "/activation.rows", activation["rows"])
		summaries[ACTIVATION] = {"rows": (activation["rows"] as Array).size(),
			"sequences": activation["sequences"], "groups": activation["groups"],
			"group_rows": activation["group_rows"]}
	var round_corpus: Variant = _read_json(inputs + "/round.json")
	if typeof(round_corpus) == TYPE_DICTIONARY:
		var round_result := _run_round(round_corpus)
		_write_rows(output + "/round.rows", round_result["rows"])
		summaries[ROUND] = {"rows": (round_result["rows"] as Array).size(),
			"scenes": round_result["scenes"], "coverage": round_result["coverage"]}
	var command_corpus: Variant = _read_json(inputs + "/command.json")
	if typeof(command_corpus) == TYPE_DICTIONARY:
		var command_result := _run_commands(command_corpus)
		_write_rows(output + "/command.rows", command_result["rows"])
		summaries[COMMAND] = {"rows": (command_result["rows"] as Array).size(),
			"battles": command_result["battles"],
			"coverage": command_result["coverage"],
			"replay_checks": command_result["replay_checks"],
			"content_rows": command_result["content_rows"]}
	var summary_file := FileAccess.open(output + "/summary.json", FileAccess.WRITE)
	if summary_file == null:
		_fail("cannot write summary")
	else:
		summary_file.store_string(JSON.stringify(summaries, "", true))
		summary_file.close()
	if not _failures.is_empty():
		print(ERROR_PREFIX + " failures=" + str(_failures.size()))
		quit(1)
		return
	quit(0)
