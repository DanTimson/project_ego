extends SceneTree

## CX-040 independent F boundary and counterexample coverage (no content fixtures).

const I64_MAX := 9223372036854775807

var failures: int = 0


func _check(ok: bool, what: String) -> bool:
	if not ok:
		print("FAIL: %s" % what)
		failures += 1
	return ok


func _activation_state(a: EgoActivation) -> Dictionary:
	return {
		"movement": a.get_movement_remaining(),
		"steps": a.get_steps_this_round(),
		"spent": a.get_action_spent(),
		"stamina": a.get_stamina(),
		"forced": a.get_forced_rest(),
		"resting": a.get_resting(),
		"ammo": a.get_ammo(),
		"limiters": a.limiter_snapshot(),
	}


func _as_cells(items: Array) -> Array[EgoSidePass]:
	var out: Array[EgoSidePass] = []
	for item in items:
		out.append(item)
	return out


func _as_units(items: Array) -> Array[EgoActivation]:
	var out: Array[EgoActivation] = []
	for item in items:
		out.append(item)
	return out


func _test_spatial_boundaries() -> bool:
	var ok := true
	var sp := EgoSpatial.new()
	var setup: Dictionary = sp.setup(3, 2)
	ok = _check(bool(setup.get("ok", false)) and sp.width() == 3
		and sp.height() == 2 and (setup["value"] as Array).size() == 6
		and sp.contains(Vector2i(2, 1)), "spatial setup topology") and ok
	var bad_setup: Dictionary = sp.setup(0, 1)
	ok = _check(not bool(bad_setup.get("ok", true))
		and String(bad_setup.get("error", "")) == "InvalidTile"
		and sp.width() == 3 and sp.height() == 2
		and sp.contains(Vector2i(2, 1)), "failed setup preserves topology") and ok
	var limit_setup: Dictionary = sp.setup(513, 513)
	ok = _check(not bool(limit_setup.get("ok", true))
		and String(limit_setup.get("error", "")) == "Limit"
		and sp.width() == 3 and sp.height() == 2,
		"oversized setup rejected without mutation") and ok
	ok = _check(not sp.set_tile_move_cost(Vector2i(9, 9), 2)
		and not sp.set_tile_stam_cost(Vector2i(9, 9), 2)
		and not sp.set_tile_bf_object(Vector2i(9, 9), 2),
		"out-of-bounds tile setters return false") and ok
	var bad_place: Dictionary = sp.place(Vector2i(9, 9))
	ok = _check(not bool(bad_place.get("ok", true))
		and String(bad_place.get("error", "")) == "InvalidTile"
		and sp.occupant_token(Vector2i(9, 9)) == 0,
		"out-of-bounds place is tagged error") and ok

	var wide := EgoSpatial.new()
	var wide_setup: Dictionary = wide.setup(4, 1)
	ok = _check(bool(wide_setup.get("ok", false)), "wide setup") and ok
	ok = _check(wide.set_tile_stam_cost(Vector2i(1, 0), 1 << 62)
		and wide.set_tile_stam_cost(Vector2i(2, 0), 1 << 62),
		"large stamina costs stored") and ok
	var overflow_plan: Dictionary = wide.move_plan(
		Vector2i(0, 0), Vector2i(2, 0), 10)
	ok = _check(not bool(overflow_plan.get("ok", true))
		and String(overflow_plan.get("error", "")) == "Overflow"
		and wide.tile_stam_cost(Vector2i(1, 0)) == 1 << 62
		and wide.tile_stam_cost(Vector2i(2, 0)) == 1 << 62,
		"stamina sum overflow is tagged and non-mutating") and ok
	wide.set_tile_stam_cost(Vector2i(1, 0), 0)
	wide.set_tile_stam_cost(Vector2i(2, 0), 0)
	ok = _check(wide.set_tile_move_cost(Vector2i(1, 0), -1),
		"negative cost stored") and ok
	var bad_path: Dictionary = wide.path(
		Vector2i(0, 0), Vector2i(2, 0), false, -1)
	ok = _check(not bool(bad_path.get("ok", true))
		and String(bad_path.get("error", "")) == "InvalidTile"
		and not bool(wide.move_plan(
			Vector2i(0, 0), Vector2i(2, 0), 10).get("ok", true)),
		"negative cost tagged InvalidTile") and ok
	ok = _check(wide.set_tile_move_cost(Vector2i(1, 0), 1),
		"negative cost cleared") and ok
	var restored: Dictionary = wide.path(
		Vector2i(0, 0), Vector2i(2, 0), false, -1)
	ok = _check(bool(restored.get("ok", false))
		and (restored["value"] as Array).size() == 2,
		"malformed cost recovery") and ok

	var moved := EgoSpatial.new()
	var moved_setup: Dictionary = moved.setup(2, 1)
	ok = _check(bool(moved_setup.get("ok", false)), "relocate setup") and ok
	var placed: Dictionary = moved.place(Vector2i(0, 0))
	ok = _check(bool(placed.get("ok", false)), "relocate place") and ok
	var token := int(placed.get("value", 0))
	var zero_token: Dictionary = moved.relocate(Vector2i(0, 0), Vector2i(1, 0), 0)
	var stale_token: Dictionary = moved.relocate(
		Vector2i(0, 0), Vector2i(1, 0), token + 1)
	var bad_tile: Dictionary = moved.relocate(
		Vector2i(0, 0), Vector2i(9, 9), token)
	ok = _check(not bool(zero_token.get("ok", true))
		and String(zero_token.get("error", "")) == "InvalidRequest"
		and not bool(stale_token.get("ok", true))
		and String(stale_token.get("error", "")) == "InvalidRequest"
		and not bool(bad_tile.get("ok", true))
		and String(bad_tile.get("error", "")) == "InvalidTile"
		and moved.occupant_token(Vector2i(0, 0)) == token
		and moved.occupant_token(Vector2i(1, 0)) == 0,
		"relocate errors leave source intact") and ok
	return ok


func _test_command_boundaries() -> bool:
	var ok := true
	var field := Battlefield.new(4, 2)
	var unit := Combatant.new()
	var start := Battlefield.offset_to_axial(0, 0)
	var goal := Battlefield.offset_to_axial(1, 0)
	ok = _check(field.place(unit, start), "move overflow setup") and ok
	unit.movement_remaining = 3
	unit.steps_this_round = I64_MAX
	unit.stamina = 10
	var token := field.occupant_token(start)
	var before := _activation_state(unit._native)
	var reply: Dictionary = EgoCommand.execute_move(
		field._native, unit._native, start, goal, token, false, false)
	ok = _check(not bool(reply.get("ok", true))
		and String(reply.get("error", "")) == "Overflow"
		and field.occupant_token(start) == token
		and field.occupant_token(goal) == 0
		and field.find_unit(unit) == start
		and _activation_state(unit._native) == before,
		"staged move overflow leaves space and activation unchanged") and ok

	var approach_field := Battlefield.new(4, 2)
	var actor := Combatant.new()
	var target := Combatant.new()
	var actor_pos := Battlefield.offset_to_axial(0, 0)
	var target_pos := Battlefield.offset_to_axial(2, 0)
	var side_cell := Battlefield.offset_to_axial(1, 0)
	ok = _check(approach_field.place(actor, actor_pos)
		and approach_field.place(target, target_pos), "approach setup") and ok
	actor.movement_remaining = 5
	actor.steps_this_round = I64_MAX
	var actor_token := approach_field.occupant_token(actor_pos)
	var target_token := approach_field.occupant_token(target_pos)
	var actor_before := _activation_state(actor._native)
	reply = EgoCommand.execute_approach(
		approach_field._native, actor._native, actor_pos, target_pos,
		actor_token, false)
	ok = _check(not bool(reply.get("ok", true))
		and String(reply.get("error", "")) == "Overflow"
		and approach_field.occupant_token(actor_pos) == actor_token
		and approach_field.occupant_token(target_pos) == target_token
		and approach_field.occupant_token(side_cell) == 0
		and approach_field.find_unit(actor) == actor_pos
		and approach_field.find_unit(target) == target_pos
		and _activation_state(actor._native) == actor_before,
		"staged approach overflow is atomic") and ok

	var adjacent_field := Battlefield.new(3, 1)
	var adjacent_actor := Combatant.new()
	var adjacent_target := Combatant.new()
	var adjacent_start := Battlefield.offset_to_axial(0, 0)
	var adjacent_target_pos := Battlefield.offset_to_axial(1, 0)
	ok = _check(adjacent_field.place(adjacent_actor, adjacent_start)
		and adjacent_field.place(adjacent_target, adjacent_target_pos),
		"adjacent setup") and ok
	adjacent_actor.movement_remaining = 4
	adjacent_actor.steps_this_round = 2
	var adjacent_token := adjacent_field.occupant_token(adjacent_start)
	var adjacent_target_token := adjacent_field.occupant_token(adjacent_target_pos)
	var adjacent_before := _activation_state(adjacent_actor._native)
	reply = EgoCommand.execute_approach(
		adjacent_field._native, adjacent_actor._native, adjacent_start,
		adjacent_target_pos, adjacent_token + 99, false)
	ok = _check(bool(reply.get("ok", false))
		and int(reply["value"]["status"]) == 2
		and bool(reply["value"]["already_adjacent"])
		and adjacent_field.occupant_token(adjacent_start) == adjacent_token
		and adjacent_field.occupant_token(adjacent_target_pos)
			== adjacent_target_token
		and _activation_state(adjacent_actor._native) == adjacent_before,
		"adjacent approach skips token check and mutation") and ok

	var rest_activation := EgoActivation.new()
	rest_activation.set_stamina(I64_MAX)
	rest_activation.set_movement_remaining(2)
	rest_activation.set_ammo(1)
	var rest_before := _activation_state(rest_activation)
	reply = EgoCommand.execute_rest(rest_activation, I64_MAX, 0, false)
	ok = _check(not bool(reply.get("ok", true))
		and String(reply.get("error", "")) == "Overflow"
		and _activation_state(rest_activation) == rest_before,
		"rest overflow leaves activation unchanged") and ok

	var request := {
		"op": "end_phase",
		"construction_failed": false,
		"halted": false,
		"actor_present": false,
		"actor_alive": false,
		"actor_active_side": false,
		"target_present": false,
		"target_alive": false,
		"target_same_side": false,
		"move_restricted": false,
		"melee_restricted": false,
		"ranged_restricted": false,
		"action_ok": false,
		"destination_valid": false,
		"destination": Vector2i.ZERO,
		"actor_pos": Vector2i.ZERO,
		"target_pos": Vector2i.ZERO,
		"shooting_range": 0,
	}
	var valid: Dictionary = EgoCommand.preflight(null, null, request)
	ok = _check(bool(valid.get("ok", false))
		and bool(valid["value"]["accepted"]), "preflight null handles enabled") and ok
	var missing := request.duplicate(true)
	missing.erase("actor_pos")
	var wrong_type := request.duplicate(true)
	wrong_type["actor_pos"] = "bad"
	var missing_destination := request.duplicate(true)
	missing_destination["op"] = "move"
	missing_destination["actor_present"] = true
	missing_destination["destination_valid"] = true
	missing_destination.erase("destination")
	ok = _check(not bool(EgoCommand.preflight(
			null, null, missing).get("ok", true))
		and not bool(EgoCommand.preflight(
			null, null, wrong_type).get("ok", true))
		and not bool(EgoCommand.preflight(
			null, null, missing_destination).get("ok", true)),
		"malformed preflight packets are tagged errors") and ok
	return ok


func _test_activation_boundaries() -> bool:
	var ok := true
	var a := EgoActivation.new()
	a.set_movement_remaining(4)
	a.set_steps_this_round(2)
	a.set_stamina(5)
	a.set_ammo(3)
	a.mark_triggered("kept")
	var before := _activation_state(a)
	var short_packet: Dictionary = a.begin_round(
		PackedInt64Array([4, 0, 10, 0]))
	var bad_zud: Dictionary = a.begin_round(
		PackedInt64Array([4, 0, 10, 0, 2]))
	ok = _check(not bool(short_packet.get("ok", true))
		and String(short_packet.get("error", "")) == "InvalidRequest"
		and not bool(bad_zud.get("ok", true))
		and String(bad_zud.get("error", "")) == "InvalidRequest"
		and _activation_state(a) == before,
		"malformed round packets leave activation unchanged") and ok
	var long_source := "x".repeat(4097)
	var long_grant: Dictionary = a.grant_extra_turn(
		true, long_source, true, false, false,
		PackedInt64Array([4, 0, 10, 0, 0]))
	var long_mark: Dictionary = a.mark_triggered(long_source)
	var long_check: Dictionary = a.may_trigger_once(long_source)
	ok = _check(not bool(long_grant.get("ok", true))
		and String(long_grant.get("error", "")) == "Limit"
		and not bool(long_mark.get("ok", true))
		and String(long_mark.get("error", "")) == "Limit"
		and not bool(long_check.get("ok", true))
		and String(long_check.get("error", "")) == "Limit"
		and _activation_state(a) == before,
		"oversized limiter source is rejected unchanged") and ok

	var b := EgoActivation.new()
	b.set_stamina(I64_MAX)
	b.set_forced_rest(true)
	b.set_movement_remaining(3)
	b.set_steps_this_round(1)
	var b_before := _activation_state(b)
	var forced_overflow: Dictionary = b.begin_round(
		PackedInt64Array([4, 0, I64_MAX, 2, 0]))
	var refresh_overflow: Dictionary = b.refresh_for_extra_turn(
		PackedInt64Array([4, 0, I64_MAX, 2, 0]), true, true)
	ok = _check(not bool(forced_overflow.get("ok", true))
		and String(forced_overflow.get("error", "")) == "Overflow"
		and not bool(refresh_overflow.get("ok", true))
		and String(refresh_overflow.get("error", "")) == "Overflow"
		and _activation_state(b) == b_before,
		"forced-rest refresh overflow leaves activation unchanged") and ok

	var c := EgoActivation.new()
	c.set_stamina(10)
	c.set_ammo(2)
	var c_before := _activation_state(c)
	var speed_overflow: Dictionary = c.effective_speed(I64_MAX, 1)
	var attack_overflow: Dictionary = c.spend_attack(I64_MAX, 1, true, false)
	ok = _check(not bool(speed_overflow.get("ok", true))
		and String(speed_overflow.get("error", "")) == "Overflow"
		and not bool(attack_overflow.get("ok", true))
		and String(attack_overflow.get("error", "")) == "Overflow"
		and _activation_state(c) == c_before,
		"speed overflow leaves activation unchanged") and ok
	return ok


func _schedule_fixture() -> Dictionary:
	var sched := EgoSchedule.new()
	sched.set_round_number(4)
	sched.set_active_side(9)
	var c0 := EgoSidePass.new()
	var c1 := EgoSidePass.new()
	c0.set_passed(true)
	c1.set_passed(false)
	var u0 := EgoActivation.new()
	u0.set_movement_remaining(1)
	u0.set_steps_this_round(2)
	u0.set_action_spent(true)
	u0.set_resting(true)
	u0.set_stamina(9)
	var u1 := EgoActivation.new()
	u1.set_movement_remaining(7)
	u1.set_steps_this_round(5)
	u1.set_ammo(4)
	var u2 := EgoActivation.new()
	u2.set_stamina(I64_MAX)
	u2.set_forced_rest(true)
	u2.set_movement_remaining(3)
	u2.set_steps_this_round(1)
	return {
		"schedule": sched,
		"cells": _as_cells([c0, c1]),
		"units": _as_units([u0, u1, u2]),
		"meta": PackedInt64Array([4, 9, 1, 2, 9, 2, 0, 1]),
		"flags": PackedInt64Array([1, 1, 1, 1, 1, 1]),
		"inputs": PackedInt64Array([4, 0, 10, 0, 0, 5, 0, 10, 0, 0,
			4, 0, I64_MAX, 2, 0]),
	}


func _test_schedule_boundaries() -> bool:
	var ok := true
	var fx := _schedule_fixture()
	var sched: EgoSchedule = fx["schedule"]
	var cells: Array = fx["cells"]
	var units: Array = fx["units"]
	var meta: PackedInt64Array = fx["meta"]
	var flags: PackedInt64Array = fx["flags"]
	var inputs: PackedInt64Array = fx["inputs"]
	var states_before: Array = []
	for unit in units:
		states_before.append(_activation_state(unit))
	var before := {
		"round": sched.get_round_number(),
		"active": sched.get_active_side(),
		"passed": [cells[0].get_passed(), cells[1].get_passed()],
	}
	var reply: Dictionary = sched.begin_new_round(meta, cells, units, flags, inputs)
	ok = _check(not bool(reply.get("ok", true))
		and String(reply.get("error", "")) == "Overflow"
		and sched.get_round_number() == before["round"]
		and sched.get_active_side() == before["active"]
		and cells[0].get_passed()
		and not cells[1].get_passed()
		and _activation_state(units[0]) == states_before[0]
		and _activation_state(units[1]) == states_before[1]
		and _activation_state(units[2]) == states_before[2],
		"late-unit refresh overflow leaves all units and passes unchanged") and ok
	reply = sched.end_phase(meta, cells, units, flags, inputs)
	ok = _check(not bool(reply.get("ok", true))
		and String(reply.get("error", "")) == "Overflow"
		and sched.get_round_number() == before["round"]
		and sched.get_active_side() == before["active"]
		and cells[0].get_passed()
		and not cells[1].get_passed()
		and _activation_state(units[0]) == states_before[0]
		and _activation_state(units[1]) == states_before[1]
		and _activation_state(units[2]) == states_before[2],
		"end_phase refresh overflow leaves staged pass uncommitted") and ok
	reply = sched.begin_battle(meta, cells, units, flags, inputs)
	ok = _check(not bool(reply.get("ok", true))
		and String(reply.get("error", "")) == "Overflow"
		and sched.get_round_number() == before["round"]
		and sched.get_active_side() == before["active"]
		and cells[0].get_passed()
		and not cells[1].get_passed()
		and _activation_state(units[0]) == states_before[0]
		and _activation_state(units[1]) == states_before[1]
		and _activation_state(units[2]) == states_before[2],
		"begin_battle overflow preserves prior schedule") and ok

	var mal := EgoSchedule.new()
	var mc0 := EgoSidePass.new()
	var mc1 := EgoSidePass.new()
	var mu0 := EgoActivation.new()
	var mu1 := EgoActivation.new()
	var m_cells := _as_cells([mc0, mc1])
	var m_units := _as_units([mu0, mu1])
	var m_meta := PackedInt64Array([4, 9, 1, 1, 9, 2, 0, 1])
	var m_flags := PackedInt64Array([1, 1, 1, 1])
	var m_inputs := PackedInt64Array([4, 0, 10, 0, 0, 4, 0, 10, 0, 0])
	var bad_zud: Dictionary = mal.begin_new_round(m_meta, m_cells, m_units,
		m_flags, PackedInt64Array([4, 0, 10, 0, 0, 4, 0, 10, 0, 2]))
	var bad_flag: Dictionary = mal.begin_new_round(m_meta, m_cells, m_units,
		PackedInt64Array([1, 2, 1, 1]), m_inputs)
	var bad_meta: Dictionary = mal.begin_new_round(
		PackedInt64Array([4, 9, 1, 1, 9, 2, 0]), m_cells, m_units,
		m_flags, m_inputs)
	var bad_count: Dictionary = mal.begin_new_round(
		PackedInt64Array([4, 9, 1, -1, 9, 2, 0, 1]), m_cells, m_units,
		m_flags, m_inputs)
	var short_units: Dictionary = mal.begin_new_round(m_meta, m_cells,
		_as_units([mu0]), m_flags, m_inputs)
	ok = _check(not bool(bad_zud.get("ok", true))
		and String(bad_zud.get("error", "")) == "InvalidRequest"
		and not bool(bad_flag.get("ok", true))
		and String(bad_flag.get("error", "")) == "InvalidRequest"
		and not bool(bad_meta.get("ok", true))
		and String(bad_meta.get("error", "")) == "InvalidRequest"
		and not bool(bad_count.get("ok", true))
		and String(bad_count.get("error", "")) == "InvalidRequest"
		and not bool(short_units.get("ok", true))
		and String(short_units.get("error", "")) == "InvalidRequest"
		and mal.get_round_number() == 0 and mal.get_active_side() == 0
		and not mc0.get_passed() and not mc1.get_passed()
		and _activation_state(mu0) == _activation_state(EgoActivation.new())
		and _activation_state(mu1) == _activation_state(EgoActivation.new()),
		"malformed schedule packets are rejected without mutation") and ok
	return ok


func _test_occupancy_variants() -> bool:
	var ok := true
	var left := Battlefield.new(3, 2)
	var right := Battlefield.new(3, 2)
	var cell := Battlefield.offset_to_axial(0, 0)
	var other := Battlefield.offset_to_axial(1, 0)
	var shared := RefCounted.new()
	var zero: Variant = 0
	ok = _check(left.place(shared, cell) and right.place(shared, cell),
		"same occupant placed in independent fields") and ok
	ok = _check(left.place(zero, other) and right.place(zero, other),
		"duplicate equal arbitrary Variant allowed independently") and ok
	var left_token := left.occupant_token(cell)
	var right_token := right.occupant_token(cell)
	var missing := Vector2i(1 << 30, 1 << 30)
	left.remove_occupant(cell)
	ok = _check(left.occupant_token(cell) == 0
		and right.occupant_token(cell) == right_token
		and right.tile(cell).occupant == shared
		and left.find_unit(shared) == missing
		and right.find_unit(shared) == cell
		and left.find_unit(0) == other and right.find_unit(0) == other,
		"cross-field duplicate removal is isolated") and ok
	var left_tile := left.tile(other)
	var replacement := {"tag": "occupant"}
	left_tile.occupant = replacement
	ok = _check(left.tile(other).occupant == replacement
		and right.tile(other).occupant == zero
		and not left.has_unit(shared) and not left.has_unit(0),
		"direct proxy overwrite is field-local") and ok
	right.remove_occupant(other)
	ok = _check(left.tile(other).occupant == replacement
		and right.find_unit(zero) == missing
		and left.find_unit(replacement) == other,
		"equal int and Variant occupant lookup preserved") and ok

	var typed := Battlefield.new(4, 1)
	var h0 := Battlefield.offset_to_axial(0, 0)
	var h1 := Battlefield.offset_to_axial(1, 0)
	var h2 := Battlefield.offset_to_axial(2, 0)
	var h3 := Battlefield.offset_to_axial(3, 0)
	typed.place(StringName("token"), h0)
	typed.place(2.0, h1)
	typed.place(false, h2)
	typed.place(0, h3)
	ok = _check(typed.find_unit("token") == h0
		and typed.find_unit(2) == h1
		and typed.find_unit(false) == h2
		and typed.find_unit(0) == h3
		and not typed.has_unit(null)
		and typed.find_unit(null) == missing,
		"variant equality classes and full-field null sentinel") and ok

	var holder := Battlefield.new(2, 2)
	var origin := Battlefield.offset_to_axial(0, 0)
	var marker := RefCounted.new()
	holder.place(marker, origin)
	var tile: Battlefield.Tile = holder.tile(origin)
	holder = null
	ok = _check(tile.occupant == marker and tile.hex == origin,
		"proxy retains native and registry after field release") and ok
	tile.move_cost = 3
	tile.stam_cost = 2
	tile.occupant = null
	ok = _check(tile.move_cost == 3 and tile.stam_cost == 2
		and tile.occupant == null and tile.passable(),
		"released proxy remains readable and writable") and ok
	tile.occupant = marker
	ok = _check(tile.occupant == marker, "released proxy accepts occupant") and ok
	return ok


func _fighter(unit_name: String, at: Array, overrides := {}) -> Dictionary:
	var unit := {
		"name": unit_name, "at": at, "life": 40, "life_base": 40,
		"attack": 9, "ranged_attack": 9, "shooting_range": 5, "ammo": 3,
		"ammo_base": 3, "counter_attack": 0, "defence": 1,
		"ranged_defence": 1, "speed": 3, "movement_remaining": 3,
		"stamina": 10, "stamina_base": 10, "morale": 10,
	}
	unit.merge(overrides, true)
	return unit


func _battle() -> Scenario:
	var spec := {
		"name": "cx040 boundaries", "profile": "native", "seed": 17,
		"battlefield": {"width": 5, "height": 3},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
				_fighter("actor", [0, 0]),
				_fighter("ally", [0, 1]),
			]},
			{"id": 1, "leader_initiative": 1, "units": [
				_fighter("target", [2, 0]),
			]},
		], "commands": [],
	}
	return Scenario.new(spec)


func _snapshot(sc: Scenario) -> Dictionary:
	var unit_data := {}
	var ids: Array = sc.units.keys()
	ids.sort()
	for id in ids:
		var unit: Combatant = sc.units[id]
		var at := sc.field.find_unit(unit)
		unit_data[id] = {
			"alive": unit.alive, "life": unit.life, "stamina": unit.stamina,
			"ammo": unit.ammo, "action_spent": unit.action_spent,
			"movement": unit.movement_remaining,
			"steps": unit.steps_this_round, "resting": unit.resting,
			"forced_rest": unit.forced_rest,
			"position": sc.unit_position_offset(unit),
			"token": sc.field.occupant_token(at),
			"limiters": unit.once_per_round.duplicate(true),
		}
	var passed: Array = []
	for side in sc.state.sides:
		passed.append([side.id, side.passed])
	return {
		"units": unit_data,
		"round": sc.state.round_number,
		"active_side": sc.state.active_side,
		"passed": passed,
		"rng_calls": sc.rng.calls.duplicate(true),
		"log": sc.log.duplicate(),
	}


func _run_commands(sc: Scenario, commands: Array) -> Array:
	var trace: Array = []
	for command in commands:
		var result: Dictionary = sc.execute_command(command)
		var observations: Array = []
		for observation in result["observations"]:
			observations.append(observation.to_dict())
		trace.append({
			"accepted": result["accepted"],
			"command": result["command"],
			"reason": result["reason"],
			"events": (result["events"] as Array).duplicate(),
			"state_changed": result["state_changed"],
			"errored": result["errored"],
			"observations": observations,
		})
	return trace


func _test_isolation_and_replay() -> bool:
	var ok := true
	var first := _battle()
	var second := _battle()
	RoundLoop.begin_battle(first.state, first.combat)
	RoundLoop.begin_battle(second.state, second.combat)
	var initial_second := _snapshot(second)
	var commands: Array = [
		{"op": "move", "unit": "actor", "to": [1, 0]},
		{"op": "move", "unit": "actor", "to": [2, 0]},
		{"op": "move", "unit": "actor", "to": [1]},
		{"op": "move", "unit": "actor", "to": [0, 0]},
		{"op": "rest", "unit": "actor"},
		{"op": "end_phase"},
		{"op": "move", "unit": "target", "to": [3, 0]},
		{"op": "end_phase"},
	]
	var first_trace := _run_commands(first, commands)
	var first_snapshot := _snapshot(first)
	ok = _check(_snapshot(second) == initial_second,
		"commands in one battle do not mutate another") and ok
	var second_trace := _run_commands(second, commands)
	var second_snapshot := _snapshot(second)
	ok = _check(second_trace == first_trace
		and second_snapshot == first_snapshot
		and first.state.round_number == 2
		and not bool(first_trace[1]["accepted"])
		and not bool(first_trace[2]["accepted"])
		and bool(first_trace[4]["accepted"])
		and bool(first_trace[7]["accepted"]),
		"fresh replay reproduces traces, observations and final state") and ok
	var replay := _battle()
	RoundLoop.begin_battle(replay.state, replay.combat)
	var replay_trace := _run_commands(replay, commands)
	ok = _check(replay_trace == first_trace
		and _snapshot(replay) == first_snapshot,
		"second replay remains deterministic") and ok
	return ok


func _initialize() -> void:
	var ok := true
	ok = _test_spatial_boundaries() and ok
	ok = _test_command_boundaries() and ok
	ok = _test_activation_boundaries() and ok
	ok = _test_schedule_boundaries() and ok
	ok = _test_occupancy_variants() and ok
	ok = _test_isolation_and_replay() and ok
	print("PASS CX-040 boundaries" if failures == 0 and ok
		else "FAIL CX-040 boundaries (%d)" % failures)
	quit(0 if failures == 0 and ok else 1)
