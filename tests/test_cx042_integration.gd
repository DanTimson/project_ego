extends SceneTree

## CX-042 workstream I1: exact typed gdext transport for the owned native Battle.

var failures: int = 0


func _check(ok: bool, what: String) -> void:
	print("  %s  %s" % ["PASS" if ok else "FAIL", what])
	if not ok:
		failures += 1


func _canonical(value: Variant) -> String:
	match typeof(value):
		TYPE_DICTIONARY:
			var keys: Array = (value as Dictionary).keys()
			keys.sort_custom(func(a: Variant, b: Variant) -> bool:
				return String(a) < String(b))
			var parts: Array[String] = []
			for key in keys:
				parts.append("%s:%s" % [JSON.stringify(String(key)),
					_canonical(value[key])])
			return "{" + ",".join(parts) + "}"
		TYPE_ARRAY:
			var items: Array[String] = []
			for item in value:
				items.append(_canonical(item))
			return "[" + ",".join(items) + "]"
		_:
			return JSON.stringify(value)


func _load_spec() -> Dictionary:
	## Typed scenario input with real ints (never JSON-parsed floats).
	return {
		"name": "native melee exchange with counterattack",
		"profile": "native",
		"seed": 20260726,
		"battlefield": {
			"width": 5,
			"height": 3,
			"tiles": [{
					"col": 2,
					"row": 0,
					"bf_object": 2,
					"move_cost": 2,
					"stam_cost": 1
				}, {
					"col": 2,
					"row": 2,
					"bf_object": 6,
					"move_cost": 0
				}]
		},
		"sides": [{
				"id": 0,
				"name": "attackers",
				"leader_initiative": 3,
				"is_attacker": true,
				"units": [{
						"name": "Мечник",
						"at": [1, 1],
						"attack": 8,
						"counter_attack": 8,
						"defence": 3,
						"ranged_defence": 5,
						"life": 17,
						"speed": 2,
						"stamina": 10,
						"morale": 10
					}, {
						"name": "Лучник",
						"at": [0, 2],
						"ranged_attack": 6,
						"attack": 3,
						"defence": 1,
						"ranged_defence": 2,
						"life": 12,
						"speed": 2,
						"stamina": 10,
						"morale": 10,
						"ammo": 6,
						"shooting_range": 4
					}]
			}, {
				"id": 1,
				"name": "defenders",
				"leader_initiative": 5,
				"units": [{
						"name": "Ополченец",
						"at": [3, 1],
						"attack": 5,
						"counter_attack": 4,
						"defence": 2,
						"ranged_defence": 3,
						"life": 12,
						"speed": 2,
						"stamina": 10,
						"morale": 10
					}, {
						"name": "Копейщик",
						"at": [4, 0],
						"attack": 6,
						"counter_attack": 6,
						"defence": 4,
						"ranged_defence": 4,
						"life": 14,
						"speed": 2,
						"stamina": 10,
						"morale": 10
					}]
			}],
		"commands": [{
				"op": "attack",
				"unit": "Ополченец",
				"target": "Мечник"
			}, {
				"op": "move",
				"unit": "Копейщик",
				"to": [3, 0]
			}, {
				"op": "end_phase"
			}, {
				"op": "attack",
				"unit": "Мечник",
				"target": "Ополченец"
			}, {
				"op": "shoot",
				"unit": "Лучник",
				"target": "Ополченец"
			}, {
				"op": "end_phase"
			}, {
				"op": "rest",
				"unit": "Копейщик"
			}, {
				"op": "end_phase"
			}, {
				"op": "attack",
				"unit": "Мечник",
				"target": "Ополченец"
			}, {
				"op": "shoot",
				"unit": "Лучник",
				"target": "Копейщик"
			}, {
				"op": "end_phase"
			}, {
				"op": "attack",
				"unit": "Ополченец",
				"target": "Мечник"
			}, {
				"op": "attack",
				"unit": "Копейщик",
				"target": "Мечник"
			}, {
				"op": "end_phase"
			}, {
				"op": "attack",
				"unit": "Мечник",
				"target": "Ополченец"
			}, {
				"op": "shoot",
				"unit": "Лучник",
				"target": "Ополченец"
			}]
	}


func _run_native(spec: Dictionary) -> Dictionary:
	var battle := EgoBattle.new()
	var built: Dictionary = battle.build(spec)
	_check(bool(built["ok"]) and String(built["construction_error"]) == "",
		"native battle builds without construction error")
	if not bool(built["ok"]):
		return {}
	var reply: Dictionary = battle.run(spec["commands"])
	_check(bool(reply["ok"]), "native run replies ok")
	if not bool(reply["ok"]):
		return {}
	return reply["value"]


func _scripted_parity() -> void:
	var spec := _load_spec()
	var scenario := Scenario.new(spec.duplicate(true), null, null)
	_check(scenario.construction_error == "", "scenario constructs")
	var gd_result: Dictionary = scenario.run()
	var native := _run_native(spec)
	_check(gd_result["log"] == native["log"], "scripted log byte-identical")
	_check(_canonical(gd_result["final"]) == _canonical(native["final"]),
		"scripted final state identical by exact value")
	var native_rng: Dictionary = native["rng"]
	_check(native_rng["kind"] == "named", "named RNG captured")
	var gd_streams: Dictionary = (scenario.rng as Rng)._streams
	var native_streams: Dictionary = native_rng["streams"]
	_check(_canonical(gd_streams) == _canonical(native_streams),
		"named RNG stream state identical")
	var gd_calls: Dictionary = (scenario.rng as Rng).calls
	var native_calls: Dictionary = native_rng["calls"]
	_check(_canonical(gd_calls) == _canonical(native_calls),
		"named RNG call counts identical")


func _snapshot_roundtrip() -> void:
	var spec := _load_spec()
	var battle := EgoBattle.new()
	battle.build(spec)
	var reply: Dictionary = battle.run(spec["commands"])
	_check(bool(reply["ok"]), "native run before snapshot")
	var snap: Variant = battle.snapshot()
	_check(typeof(snap) == TYPE_DICTIONARY, "snapshot is a typed Dictionary")
	var restored := EgoBattle.new()
	restored.build(spec)
	var ok: Dictionary = restored.restore(snap)
	_check(bool(ok["ok"]), "restore accepts snapshot")
	_check(_canonical(restored.snapshot()) == _canonical(snap),
		"snapshot round-trips exactly")
	_check(_canonical(restored.final_state()) == _canonical(battle.final_state()),
		"restored final state matches")


func _snapshot_continuation() -> void:
	print("\n[GDExt] restored battle continues like uninterrupted execution")
	var spec := {
		"name": "continuation", "profile": "native", "seed": 42,
		"battlefield": {"width": 4, "height": 2},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
				{"id": "a", "name": "A", "at": [0, 0], "attack": 8,
					"counter_attack": 0, "defence": 1, "life": 30, "stamina": 10,
					"speed": 3, "morale": 10}]},
			{"id": 1, "leader_initiative": 1, "units": [
				{"id": "b", "name": "B", "at": [1, 0], "attack": 5,
					"counter_attack": 4, "defence": 1, "life": 30, "stamina": 10,
					"speed": 2, "morale": 10}]},
		],
	}
	var battle := EgoBattle.new()
	_check(bool(battle.build(spec)["ok"]), "continuation battle builds")
	_check(bool(battle.enable_battle_facts()), "battle facts enable")
	_check(bool(battle.setup_opening_restriction("a", {
		"id": "hold", "name": "Hold", "duration": 1,
		"restrictions": ["movement"]})["ok"]), "opening restriction installs")
	_check(bool(battle.begin_battle()["ok"]), "battle begins")
	var snap: Dictionary = battle.snapshot()
	var restored := EgoBattle.new()
	restored.build(spec)
	_check(bool(restored.restore(snap)["ok"]), "snapshot restores")
	_check(restored.log() == battle.log() and not battle.log().is_empty(),
		"restored log matches the ordered continuation log")
	_check(_canonical(restored.battle_facts()) == _canonical(battle.battle_facts()),
		"restored facts match")
	_check(String(restored.opening_restriction_description("a"))
		== String(battle.opening_restriction_description("a"))
		and String(battle.opening_restriction_description("a")) != "",
		"restored restriction description matches")
	var commands: Array = [
		{"op": "move", "unit": "a", "to": [0, 1]},
		{"op": "end_phase"},
		{"op": "end_phase"},
		{"op": "move", "unit": "a", "to": [0, 1]},
	]
	for index in commands.size():
		var original_reply: Dictionary = battle.execute_command(commands[index])
		var restored_reply: Dictionary = restored.execute_command(commands[index])
		_check(_canonical(original_reply) == _canonical(restored_reply),
			"continuation reply %d matches" % index)
		_check(battle.log() == restored.log(), "continuation log %d matches" % index)
		_check(_canonical(battle.final_state()) == _canonical(restored.final_state()),
			"continuation final state %d matches" % index)
		_check(String(battle.opening_restriction_description("a"))
			== String(restored.opening_restriction_description("a")),
			"continuation restriction %d matches" % index)
		_check(_canonical(battle.snapshot()) == _canonical(restored.snapshot()),
			"continuation snapshot %d matches" % index)
	_check(String(battle.opening_restriction_description("a")) == "",
		"restriction expires on both executions")


func _public_path_native_authority() -> void:
	print("\n[I2] public Scenario route is the native Battle")
	# The public composition root must build and drive the native battle; a
	# no-op bridge or the retired GDScript rule route would not advance the
	# native schedule or reproduce the ordered native log.
	var spec: Dictionary = _load_spec()
	var scenario := Scenario.new(spec.duplicate(true))
	_check(scenario.construction_error == "", "scenario constructs")
	_check(scenario._battle != null, "scenario owns a native EgoBattle")
	if scenario._battle == null:
		return
	var result: Dictionary = scenario.run()
	_check(scenario._battle.battle_over() or scenario._battle.round_number() > 0,
		"native battle advanced (round %d)" % scenario._battle.round_number())
	_check(result["log"] == scenario._battle.log(),
		"public log is the native log, not a GDScript re-derivation")
	var public_final: Dictionary = scenario.final_state()
	var result_final: Dictionary = result["final"]
	_check(_canonical(public_final) == _canonical(result_final),
		"public final state matches separately returned run final")
	_check(not public_final.is_empty() and public_final.size() == scenario.units.size(),
		"public final state reports every live unit")
	var projections_match := true
	var histories_present := true
	var populated_histories := 0
	for unit_id in scenario.units:
		var unit: Combatant = scenario.units[unit_id]
		var observed: Dictionary = public_final.get(unit_id, {})
		if not observed.has("life") or not observed.has("alive") \
				or not observed.has("stamina") or not observed.has("ammo") \
				or not observed.has("movement_remaining") \
				or not observed.has("steps_this_round") \
				or not observed.has("action_spent") or not observed.has("at") \
				or not observed.has("damage_received"):
			projections_match = false
			histories_present = false
			continue
		var offset := scenario.unit_position_offset(unit)
		var expected_at := "%d,%d" % [offset.x, offset.y] \
			if offset.x >= 0 and offset.y >= 0 else "-"
		if int(observed["life"]) != unit.life \
				or bool(observed["alive"]) != unit.alive \
				or int(observed["stamina"]) != unit.stamina \
				or int(observed["ammo"]) != unit.ammo \
				or int(observed["movement_remaining"]) != unit.movement_remaining \
				or int(observed["steps_this_round"]) != unit.steps_this_round \
				or bool(observed["action_spent"]) != unit.action_spent \
				or (unit.alive and String(observed["at"]) != expected_at):
			projections_match = false
		var history: Variant = observed["damage_received"]
		if typeof(history) != TYPE_ARRAY or (history as Array).size() != 4:
			histories_present = false
			continue
		var history_total := 0
		var history_ints := true
		for amount in (history as Array):
			if typeof(amount) != TYPE_INT:
				history_ints = false
			else:
				history_total += int(amount)
		if not history_ints \
				or _canonical(history) != _canonical(unit.damage_received):
			histories_present = false
		elif history_total > 0:
			populated_histories += 1
	_check(projections_match, "public final state matches live unit projections")
	_check(histories_present and populated_histories > 0,
		"public final state carries populated damage histories (%d units)" % populated_histories)

	var command_spec := {
		"name": "public command effect", "profile": "native", "seed": 42,
		"battlefield": {"width": 4, "height": 2},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
				{"id": "a", "name": "A", "at": [0, 0], "attack": 8,
					"counter_attack": 0, "defence": 1, "life": 30, "stamina": 10,
					"speed": 3, "morale": 10}]},
			{"id": 1, "leader_initiative": 1, "units": [
				{"id": "b", "name": "B", "at": [1, 0], "attack": 5,
					"counter_attack": 4, "defence": 1, "life": 30, "stamina": 10,
					"speed": 2, "morale": 10}]},
		],
	}
	var mover := Scenario.new(command_spec.duplicate(true))
	_check(mover.construction_error == "" and bool(mover.begin_battle().get("ok", false)),
		"command witness battle begins")
	var mover_unit: Combatant = mover.units["a"]
	var before_move := mover_unit.movement_remaining
	var moved: Dictionary = mover.cmd_move(mover_unit, 0, 1)
	var moved_final: Dictionary = mover.final_state()
	var moved_state: Dictionary = moved_final.get("a", {})
	_check(bool(moved.get("accepted", false))
		and String(moved_state.get("at", "")) == "0,1"
		and mover_unit.movement_remaining == before_move - 1
		and mover.unit_position_offset(mover_unit) == Vector2i(0, 1),
		"public move command changes reported final position and spends tile cost")

	var first_id := String(scenario.units.keys()[0])
	var baseline_life := (scenario.units[first_id] as Combatant).life
	var detached_final: Dictionary = scenario.final_state()
	var detached_state: Dictionary = detached_final.get(first_id, {})
	detached_state["life"] = 888888
	var detached_run_final: Dictionary = result["final"]
	var detached_run_state: Dictionary = detached_run_final.get(first_id, {})
	detached_run_state["life"] = 777777
	var after_mutation: Dictionary = scenario.final_state().get(first_id, {})
	_check(int(after_mutation.get("life", -1)) == baseline_life
		and (scenario.units[first_id] as Combatant).life == baseline_life,
		"detached final results cannot mutate live public state")


func _init() -> void:
	_scripted_parity()
	_snapshot_roundtrip()
	_snapshot_continuation()
	_public_path_native_authority()
	print("CX042_INTEGRATION_%s" % ("PASS" if failures == 0 else "FAIL"))
	quit(1 if failures > 0 else 0)
