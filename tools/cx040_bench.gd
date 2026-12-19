extends SceneTree

## CX-040 sequential benchmark workload. The same file and arguments run in
## prepared frozen and candidate projects; the Python driver verifies matched
## result signatures. No source or import writes are made here.

const WIDTHS := [9, 24]
const SAMPLES := 7
const FACADE_PAIRS := 20
const APPROACH_QUERIES := 20
const MUTATION_CYCLES := 200
const OBSERVATION_REPEATS := 10
const ACCESSOR_SWEEPS := 10
const ACTIVATION_ROUNDS := 6

var skirmish: Dictionary
var samples := {}
var signatures := {}
var route_meta := {}
var failed := false


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	if not _require(args.size() >= 2, "missing scenario/output arguments"):
		return
	var spec_text := FileAccess.get_file_as_string(String(args[0]))
	skirmish = JSON.parse_string(spec_text)
	if not _require(skirmish is Dictionary and not skirmish.is_empty(),
			"skirmish scenario did not parse"):
		return
	for n in WIDTHS:
		_measure_facade(n)
		_measure_approach(n)
		_measure_mutable(n)
		_measure_observation(n)
		_measure_accessor(n)
	_measure_phase()
	_measure_activation()
	if failed:
		quit(1)
		return
	var out := FileAccess.open(String(args[1]), FileAccess.WRITE)
	if not _require(out != null, "could not open output"):
		return
	out.store_string(JSON.stringify({
		"schema": "cx040-godot-bench-1",
		"samples": samples,
		"signatures": signatures,
		"workload": route_meta,
		"godot": String(Engine.get_version_info()["string"]),
	}))
	out.close()
	quit()


func _require(ok: bool, message: String) -> bool:
	if not ok:
		failed = true
		push_error("CX040 benchmark: %s" % message)
		quit(1)
	return ok


func _signature(value: Variant) -> String:
	return Marshalls.raw_to_base64(var_to_bytes(value)).sha256_text()


func _measure_route(name: String, workload: Dictionary, sample: Callable,
		verify: Callable) -> void:
	if failed:
		return
	route_meta[name] = workload
	var expected := _signature(verify.call())
	if not _require(expected != "", "empty result signature for %s" % name):
		return
	sample.call()
	var times: Array = []
	for _i in SAMPLES:
		var start := Time.get_ticks_usec()
		sample.call()
		times.append(Time.get_ticks_usec() - start)
	var after := _signature(verify.call())
	if not _require(after == expected, "result changed during %s" % name):
		return
	if not _require(times.size() == SAMPLES and int(times.min()) > 0,
			"incomplete samples for %s" % name):
		return
	samples[name] = times
	signatures[name] = expected


func _measure_facade(n: int) -> void:
	var field := Battlefield.new(n, n)
	var keys := field.tiles.keys()
	for i in keys.size():
		field.tiles[keys[i]].move_cost = 1 + i % 3
	var goal: Vector2i = keys.back()
	var workload := {
		"width": n, "height": n, "pairs_per_sample": FACADE_PAIRS,
		"costs": "1+i%3", "start": [0, 0], "goal": [goal.x, goal.y],
		"reach_budget": 12, "result": "20 path and reach results",
	}
	_measure_route("facade%d" % n, workload,
		func(): return _facade_run(field, goal, false),
		func(): return _facade_run(field, goal, true))


func _facade_run(field: Battlefield, goal: Vector2i, collect: bool) -> Variant:
	var out: Array = []
	for _i in FACADE_PAIRS:
		var path := field.path(Vector2i.ZERO, goal)
		var reach := field.reachable(Vector2i.ZERO, 12)
		if collect:
			out.append([path, reach.keys(), reach.values()])
	return out if collect else null


func _measure_approach(n: int) -> void:
	var spec := {
		"name": "cx040 approach %d" % n, "profile": "native",
		"seed": 404000 + n, "battlefield": {"width": n, "height": n},
		"sides": [
			{"id": 0, "name": "attackers", "leader_initiative": 5,
				"is_attacker": true, "units": [{
					"id": "a", "name": "Attacker", "at": [0, 0], "attack": 5,
					"counter_attack": 1, "defence": 1, "life": 50,
					"speed": 1000, "stamina": 10, "morale": 10,
				}]},
			{"id": 1, "name": "defenders", "leader_initiative": 3,
				"units": [{
					"id": "b", "name": "Target", "at": [n - 1, n - 1],
					"attack": 1, "counter_attack": 0, "defence": 1, "life": 50,
					"speed": 1, "stamina": 10, "morale": 10,
				}]},
		],
		"commands": [],
	}
	var scenario := Scenario.new(spec)
	if not _require(scenario.construction_error == "" and scenario.field != null,
			"approach scenario construction"):
		return
	var keys := scenario.field.tiles.keys()
	for i in keys.size():
		scenario.field.tiles[keys[i]].move_cost = 1 + i % 3
	var session := ManualBattleSession.new(scenario)
	var began := session.begin()
	if not _require(bool(began.get("ok", false)) and session.started
			and session.active_side_id() == 0, "approach session begin"):
		return
	var before_state := scenario.final_state()
	var before_log: Array = scenario.log.duplicate()
	var before_rng: Dictionary = scenario.rng.calls.duplicate(true)
	var probe := session.query_command({"op": "attack", "unit": "a", "target": "b"})
	if not _require(bool(probe["accepted"]) and String(probe["reason"]) == ""
			and scenario.final_state() == before_state
			and scenario.log == before_log
			and scenario.rng.calls == before_rng, "approach query probe"):
		return
	var workload := {
		"width": n, "height": n, "queries_per_sample": APPROACH_QUERIES,
		"op": "attack", "unit": "a", "target": "b", "costs": "1+i%3",
		"result": "20 accepted attack queries and unchanged state",
	}
	_measure_route("approach%d" % n, workload,
		func(): return _approach_run(session, false),
		func(): return _approach_run(session, true))


func _approach_run(session: ManualBattleSession, collect: bool) -> Variant:
	var out: Array = []
	for _i in APPROACH_QUERIES:
		var result := session.query_command({
			"op": "attack", "unit": "a", "target": "b",
		})
		if collect:
			out.append([result["accepted"], result["command"], result["reason"]])
	if collect:
		var scenario := session.scenario
		out.append([scenario.final_state(), scenario.log.duplicate(),
			scenario.rng.calls.duplicate(true), scenario.state.round_number,
			scenario.state.active_side])
	return out if collect else null


func _measure_mutable(n: int) -> void:
	var field := Battlefield.new(n, n)
	var keys := field.tiles.keys()
	var cells: Array = []
	for i in keys.size():
		var t: Battlefield.Tile = field.tiles[keys[i]]
		t.move_cost = 1 + i % 3
		if i % 3 == 0:
			cells.append(keys[i])
	var goal: Vector2i = keys.back()
	var unit := RefCounted.new()
	var workload := {
		"width": n, "height": n, "cycles_per_sample": MUTATION_CYCLES,
		"cells": cells.size(), "costs": "1+i%3",
		"operations": "tile writes, place, remove_occupant, restore",
		"result": "writes, placements, restored reads, path, reach, packed state",
	}
	_measure_route("mutable%d" % n, workload,
		func(): return _mutable_run(field, keys, cells, goal, unit, false),
		func(): return _mutable_run(field, keys, cells, goal, unit, true))


func _mutable_run(field: Battlefield, keys: Array, cells: Array, goal: Vector2i,
		unit: Variant, collect: bool) -> Variant:
	var observed: Array = []
	for i in MUTATION_CYCLES:
		var h: Vector2i = cells[i % cells.size()]
		var t := field.tile(h)
		t.move_cost = 2
		var placed := field.place(unit, h)
		if collect:
			var current := field.tile(h)
			observed.append([placed, current.move_cost,
				field.find_unit(unit) == h, current.occupant == unit])
		field.remove_occupant(h)
		t.stam_cost = 1
		t.stam_cost = 0
		t.move_cost = 1
	if collect:
		var path := field.path(Vector2i.ZERO, goal)
		var reach := field.reachable(Vector2i.ZERO, 12)
		observed.append([path, reach.keys(), reach.values(),
			_pack_field(field, keys)])
		return observed
	return null


func _measure_observation(n: int) -> void:
	var field := Battlefield.new(n, n)
	var keys := field.tiles.keys()
	for i in keys.size():
		var t: Battlefield.Tile = field.tiles[keys[i]]
		t.move_cost = 1 + i % 3
		t.stam_cost = i % 4
	if not _require(field.place(0, keys[1])
			and field.place(1, keys[keys.size() / 2]),
			"observation occupancy setup"):
		return
	var workload := {
		"width": n, "height": n, "snapshots_per_sample": OBSERVATION_REPEATS,
		"record": "8 packed i64 values per tile in insertion order",
		"occupants": "int zero and int one",
	}
	_measure_route("observation%d" % n, workload,
		func(): return _observation_run(field, keys, false),
		func(): return _observation_run(field, keys, true))


func _observation_run(field: Battlefield, keys: Array, collect: bool) -> Variant:
	var data := PackedInt64Array()
	for _i in OBSERVATION_REPEATS:
		data = _pack_field(field, keys)
	return data if collect else null


func _pack_field(field: Battlefield, keys: Array) -> PackedInt64Array:
	var data := PackedInt64Array()
	data.resize(8 * keys.size())
	var i := 0
	for h0 in keys:
		var h: Vector2i = h0
		var t := field.tile(h)
		data[i] = h.x
		data[i + 1] = h.y
		data[i + 2] = t.hex.x
		data[i + 3] = t.hex.y
		data[i + 4] = t.bf_object
		data[i + 5] = t.move_cost
		data[i + 6] = t.stam_cost
		data[i + 7] = 1 if t.occupant != null else 0
		i += 8
	return data


func _measure_accessor(n: int) -> void:
	var field := Battlefield.new(n, n)
	var keys := field.tiles.keys()
	for i in keys.size():
		var t: Battlefield.Tile = field.tiles[keys[i]]
		t.move_cost = 1 + i % 3
		t.stam_cost = i % 4
	if not _require(field.place(0, keys[1])
			and field.place(1, keys[keys.size() / 2])
			and field.place(0, keys[keys.size() - 2]),
			"accessor occupancy setup"):
		return
	if not _require(field.find_unit(0) == keys[1] and field.has_unit(1)
			and not field.has_unit(424242), "accessor first/sentinel probe"):
		return
	var occupants: Array = [0, 1, 424242]
	var workload := {
		"width": n, "height": n, "sweeps_per_sample": ACCESSOR_SWEEPS,
		"operations": "whole-grid tile/contains reads, find_unit/has_unit, geometry",
		"occupants": "int zero duplicate, int one, missing int",
	}
	_measure_route("accessor%d" % n, workload,
		func(): return _accessor_run(field, keys, occupants, false),
		func(): return _accessor_run(field, keys, occupants, true))


func _accessor_run(field: Battlefield, keys: Array, occupants: Array,
		collect: bool) -> Variant:
	var checksum := 0
	var finds: Array = []
	var center: Vector2i = keys[keys.size() / 2]
	for _sweep in ACCESSOR_SWEEPS:
		for h0 in keys:
			var h: Vector2i = h0
			if field.contains(h):
				checksum += 1
			var t := field.tile(h)
			checksum += h.x + h.y + t.hex.x + t.hex.y + t.bf_object + t.move_cost + t.stam_cost
			if t.occupant != null:
				checksum += 7
		for u in occupants:
			var found := field.find_unit(u)
			finds.append(found)
			checksum += found.x + found.y + (1 if field.has_unit(u) else 0)
		checksum += field.neighbours(center).size()
		checksum += field.adjacent_occupants(center).size()
		checksum += field.within(center, 2).size()
		checksum += field.ring(center, 2).size()
		checksum += field.line(keys[0], keys.back()).size()
	if collect:
		return [checksum, finds, _pack_field(field, keys)]
	return checksum


func _measure_phase() -> void:
	var probe := ManualBattleSession.new(Scenario.new(skirmish))
	var began := probe.begin()
	if not _require(bool(began.get("ok", false)), "phase session begin"):
		return
	var report := CrimsonPolicy.run_phase(probe)
	probe.end()
	if not _require(report.commands.size() > 1 and String(report.reason) == "",
			"phase probe commands"):
		return
	var workload := {
		"scenario": String(skirmish.get("name", "")),
		"scenario_seed": int(skirmish.get("seed", 0)),
		"phases_per_sample": 1,
		"operation": "ManualBattleSession begin, CrimsonPolicy.run_phase, end",
		"result": "commands, results, observations, final state, log, RNG",
	}
	_measure_route("phase9", workload,
		func(): return _phase_run(false),
		func(): return _phase_run(true))


func _phase_run(collect: bool) -> Variant:
	var session := ManualBattleSession.new(Scenario.new(skirmish))
	var began := session.begin()
	if not bool(began.get("ok", false)):
		_require(false, "phase session begin")
		return null
	var report := CrimsonPolicy.run_phase(session)
	if collect:
		var prepared := {
			"commands": report.commands.duplicate(true),
			"reason": report.reason,
			"results": [],
		}
		for entry in report.results:
			var observations: Array = []
			for obs in entry.get("observations", []):
				observations.append(obs.to_dict())
			var copy: Dictionary = entry.duplicate(true)
			copy["observations"] = observations
			prepared["results"].append(copy)
		session.end()
		return {
			"report": prepared,
			"final": session.scenario.final_state(),
			"log": session.scenario.log.duplicate(),
			"rng": session.scenario.rng.calls.duplicate(true),
			"round": session.scenario.state.round_number,
			"active_side": session.scenario.state.active_side,
		}
	session.end()
	return null


func _measure_activation() -> void:
	var probe: Variant = _activation_run(true)
	if not _require(probe is Dictionary and int(probe["round"]) > 1,
			"activation probe"):
		return
	var workload := {
		"rounds": ACTIVATION_ROUNDS, "units": 8,
		"operation": "ActionPoints/RoundLoop rounds, extras, groups, writes",
		"result": "ordered traces, per-step fields, final state and log",
	}
	_measure_route("activation", workload,
		func(): return _activation_run(false),
		func(): return _activation_run(true))


func _activation_units() -> Array:
	var speeds := [4, 3, 2, 5, 1, 3, 6, 2]
	var stamina := [10, 8, 5, 2, 10, 4, 7, 9]
	var recovery := [0, 1, 2, 0, 1, 0, 2, 1]
	var units: Array = []
	for i in speeds.size():
		var u := Combatant.new()
		u.name = "bench%d" % i
		u.instance_id = "bench%d" % i
		u.speed = speeds[i]
		u.stamina_base = 10
		u.stamina = stamina[i]
		u.stamina_recovery = recovery[i]
		u.ammo_base = 3
		u.ammo = 3 if i % 2 == 0 else 1
		u.life = 50
		u.alive = true
		if i == 2:
			u.set_flag(&"Неутомимый")
		if i == 3:
			u.set_flag(&"Зуд")
		if i == 4:
			u.modifiers.append(Modifier.make(0x12, &"modifier_0x12",
				Modifier.Hook.STAMINA, 0, {}, "0x12",
				[ModifierSemantic.Query.STAMINA_MUTATION_SUPPRESSED]))
		if i == 5 or i == 6:
			u.add_subtype(&"Демон")
		if i == 7:
			u.add_subtype(&"Нежить")
		units.append(u)
	return units


func _activation_run(collect: bool) -> Variant:
	var units := _activation_units()
	var a := RoundLoop.Side.new()
	a.id = 0
	a.leader_initiative = 5
	a.is_attacker = true
	var b := RoundLoop.Side.new()
	b.id = 1
	b.leader_initiative = 2
	for i in 4:
		a.units.append(units[i])
		b.units.append(units[i + 4])
	var st := RoundLoop.BattleState.new()
	st.sides = [a, b]
	RoundLoop.begin_battle(st)
	var records: Array = []
	for round_index in ACTIVATION_ROUNDS:
		for _half in 2:
			var side: RoundLoop.Side = st.side(st.active_side)
			for idx in side.units.size():
				var u: Combatant = side.units[idx]
				var speed := int(ActionPoints.effective_speed(
					u, round_index % 3)[0])
				var refusal := ActionPoints.can_move(u, 1)
				if collect:
					records.append([round_index, st.active_side, idx, speed,
						refusal, ActionPoints.has_resources(u)])
				if refusal == ActionPoints.Refusal.OK:
					var move_trace := ActionPoints.spend_move(
						u, 1, (round_index + idx) % 2, false)
					if collect:
						records.append([move_trace.label, move_trace.steps])
				if round_index == 2 and idx == 1:
					u.stamina = 2
				if round_index == 3 and idx == 0:
					u.ammo = 2
				if round_index == 3 and idx == 1:
					u.forced_rest = true
				if not u.action_spent:
					match (round_index + idx + st.active_side) % 3:
						0:
							var attack_trace := ActionPoints.spend_attack(u, idx == 4)
							if collect:
								records.append([attack_trace.label, attack_trace.steps])
						1:
							var ranged_trace := ActionPoints.spend_ranged_attack(
								u, idx == 4, idx % 2)
							if collect:
								records.append([ranged_trace.label,
									ranged_trace.steps])
						_:
							var rest_trace := ActionPoints.rest(u)
							if collect:
								records.append([rest_trace.label, rest_trace.steps])
				if idx == 0:
					var once_a: Array = ActionPoints.grant_extra_turn(
						u, &"bench_once", true)
					if collect:
						records.append([once_a[0], once_a[1].steps])
					var once_b: Array = ActionPoints.grant_extra_turn(
						u, &"bench_once", true)
					if collect:
						records.append([once_b[0], once_b[1].steps])
				if round_index % 2 == 1 and idx == 2:
					var group := ActionPoints.grant_extra_turn_to(
						side.units, [], &"Демон", &"bench_group")
					if collect:
						var group_records: Array = []
						for trace in group:
							group_records.append([trace.label, trace.steps])
						records.append(["group", group_records])
				u.ammo = (u.ammo + 1) % 4
				if collect:
					records.append([u.movement_remaining, u.steps_this_round,
						u.action_spent, u.stamina, u.forced_rest, u.resting,
						u.ammo, u.once_per_round.keys()])
			if collect:
				records.append(["activatable", st.active_side,
					RoundLoop.activatable(st, st.active_side).size(),
					RoundLoop.phase_done(st, st.active_side),
					RoundLoop.battle_over(st)])
			RoundLoop.end_phase(st)
	if not collect:
		return null
	var final_units: Array = []
	for u in units:
		final_units.append([u.movement_remaining, u.steps_this_round,
			u.action_spent, u.stamina, u.forced_rest, u.resting, u.ammo,
			u.once_per_round.keys(), int(ActionPoints.effective_speed(u)[0]),
			ActionPoints.can_move(u), ActionPoints.has_resources(u)])
	return {"records": records, "final": final_units, "round": st.round_number,
		"active": st.active_side, "log": st.log.duplicate()}
