extends SceneTree


class CountingCombat extends RefCounted:
	var calls: int = 0
	var delta: int = 0

	func speed_contribution(_unit: Combatant) -> int:
		calls += 1
		return delta


func _check(ok: bool, what: String) -> bool:
	if not ok:
		print("FAIL: ", what)
	return ok


func _unit(speed: int = 4, stamina: int = 10, life: int = 5) -> Combatant:
	var u := Combatant.new()
	u.name = "u"
	u.instance_id = "u"
	u.speed = speed
	u.stamina = stamina
	u.stamina_base = 10
	u.stamina_recovery = 0
	u.life = life
	u.life_base = life
	return u


func _side(id: int, initiative: int, attacker: bool,
		units: Array) -> RoundLoop.Side:
	var s := RoundLoop.Side.new()
	s.id = id
	s.name = "side%d" % id
	s.leader_initiative = initiative
	s.is_attacker = attacker
	s.units.assign(units)
	return s


func _state(sides: Array) -> RoundLoop.BattleState:
	var st := RoundLoop.BattleState.new()
	st.sides = sides
	return st


func _test_forwarding() -> bool:
	var ok := true
	var side := RoundLoop.Side.new()
	ok = _check(not side.passed and not side._native.get_passed(),
		"side passed default is native") and ok
	side.passed = true
	ok = _check(side.passed and side._native.get_passed(),
		"side passed setter forwards") and ok
	side._native.set_passed(false)
	ok = _check(not side.passed, "side passed getter reads native") and ok
	var st := RoundLoop.BattleState.new()
	ok = _check(st.round_number == 0 and st.active_side == 0
		and st._native.get_round_number() == 0
		and st._native.get_active_side() == 0, "state defaults are native") and ok
	st.round_number = 7
	st.active_side = 3
	ok = _check(st._native.get_round_number() == 7
		and st._native.get_active_side() == 3,
		"state setters forward") and ok
	st._native.set_round_number(2)
	st._native.set_active_side(9)
	ok = _check(st.round_number == 2 and st.active_side == 9,
		"state getters read native") and ok
	return ok


func _test_first_side() -> bool:
	var ok := true
	var a := _side(4, 7, false, [])
	var b := _side(9, 5, true, [])
	ok = _check(RoundLoop.first_side([a, b]) == 4, "higher initiative") and ok
	ok = _check(RoundLoop.first_side([b, a]) == 4, "initiative survives side order") and ok
	a.leader_initiative = 5
	ok = _check(RoundLoop.first_side([a, b]) == 9, "tie and B attacks") and ok
	a.is_attacker = true
	b.is_attacker = false
	ok = _check(RoundLoop.first_side([a, b]) == 4, "tie and A attacks") and ok
	var bad: Dictionary = EgoSchedule.first_side(PackedInt64Array([4, 1, 1]))
	ok = _check(not bool(bad["ok"]) and String(bad["error"]) == "InvalidRequest",
		"native first_side rejects malformed side count") and ok
	return ok


func _test_begin_battle_refresh() -> bool:
	var ok := true
	var u1 := _unit(4)
	u1.movement_remaining = 1
	u1.steps_this_round = 2
	u1.action_spent = true
	u1.resting = true
	ActionPoints.mark_triggered(u1, &"old")
	var u2 := _unit(5, 10, 0)
	var u3 := _unit(6, 10, 0)
	u3.alive = false
	u3.movement_remaining = 7
	u3.steps_this_round = 3
	u3.resting = true
	var b1 := _unit(3)
	b1.stamina = 1
	b1.stamina_recovery = 2
	b1.forced_rest = true
	var a := _side(4, 9, true, [u1, u2, u3])
	var b := _side(9, 2, false, [b1])
	var st := _state([a, b])
	RoundLoop.begin_battle(st)
	ok = _check(st.round_number == 1 and st.active_side == 4,
		"round one and higher initiative active") and ok
	ok = _check(st.log == ["round 1 begins, side 4 first"], "begin log line") and ok
	ok = _check(not a.passed and not b.passed, "passed reset") and ok
	ok = _check(u1.movement_remaining == 4 and u1.steps_this_round == 0
		and not u1.action_spent and not u1.resting and u1.once_per_round.is_empty(),
		"begin_round refresh clears per-round state") and ok
	ok = _check(u2.movement_remaining == 5,
		"alive unit with zero life still refreshes") and ok
	ok = _check(u3.movement_remaining == 7 and u3.steps_this_round == 3
		and u3.resting, "non-alive unit untouched") and ok
	ok = _check(b1.movement_remaining == 0 and b1.stamina == 5
		and b1.action_spent and b1.resting and not b1.forced_rest,
		"forced rest served in native refresh") and ok
	return ok


func _test_selection_and_battle_over() -> bool:
	var ok := true
	var u1 := _unit(4, 10, 5)
	var dead_life := _unit(4, 10, 0)
	var dead_alive := _unit(4, 10, 5)
	dead_alive.alive = false
	var b1 := _unit(3)
	var a := _side(4, 9, true, [u1, dead_life, dead_alive])
	var b := _side(9, 2, false, [b1])
	var st := _state([a, b])
	RoundLoop.begin_battle(st)
	ok = _check(RoundLoop.activatable(st, 4) == [u1],
		"activatable filters living and includes resources") and ok
	ActionPoints.spend_move(u1, 1)
	ok = _check(RoundLoop.activatable(st, 4) == [u1],
		"partial spend stays selectable") and ok
	ActionPoints.spend_attack(u1)
	ok = _check(RoundLoop.activatable(st, 4).is_empty()
		and RoundLoop.phase_done(st, 4), "terminal spend exhausts phase") and ok
	ok = _check(not RoundLoop.phase_done(st, 9)
		and RoundLoop.activatable(st, 9) == [b1],
		"other side still selectable") and ok
	ok = _check(not RoundLoop.battle_over(st), "both sides living") and ok
	dead_life.action_spent = false
	dead_alive.action_spent = false
	b1.alive = false
	ok = _check(RoundLoop.battle_over(st), "battle over when side has no living") and ok
	return ok


func _test_end_phase_and_new_round() -> bool:
	var ok := true
	var u1 := _unit(4)
	var b1 := _unit(3)
	var a := _side(4, 9, true, [u1])
	var b := _side(9, 2, false, [b1])
	var st := _state([a, b])
	RoundLoop.begin_battle(st)
	u1.movement_remaining = 1
	u1.steps_this_round = 2
	ok = _check(not RoundLoop.end_phase(st) and st.active_side == 9
		and a.passed and not b.passed and st.round_number == 1,
		"explicit pass switches side") and ok
	ok = _check(u1.movement_remaining == 1 and u1.steps_this_round == 2,
		"side switch does not refresh") and ok
	ok = _check(st.log.back() == "side 9 takes over", "takeover log line") and ok
	ok = _check(RoundLoop.end_phase(st) and st.round_number == 2
		and st.active_side == 4 and not a.passed and not b.passed,
		"second pass begins new round") and ok
	ok = _check(u1.movement_remaining == 4 and u1.steps_this_round == 0
		and b1.movement_remaining == 3, "new round refreshes units") and ok
	ok = _check(st.log.back() == "round 2 begins, side 4 first",
		"round log line") and ok

	var exhaust := _unit(3)
	var a2 := _side(4, 9, true, [_unit(4)])
	var b2 := _side(9, 2, false, [exhaust])
	var st2 := _state([a2, b2])
	RoundLoop.begin_battle(st2)
	exhaust.action_spent = true
	ok = _check(RoundLoop.end_phase(st2) and st2.round_number == 2
		and st2.active_side == 4 and not a2.passed and not b2.passed
		and not exhaust.action_spent,
		"other side exhaustion triggers refresh") and ok
	return ok


func _test_auto_and_battle_over_difference() -> bool:
	var ok := true
	var u1 := _unit(4)
	var dead := _unit(3, 10, 5)
	dead.alive = false
	var a := _side(4, 9, true, [u1])
	var b := _side(9, 2, false, [dead])
	var st := _state([a, b])
	RoundLoop.begin_battle(st)
	var log_size := st.log.size()
	ok = _check(RoundLoop.battle_over(st)
		and not RoundLoop.auto_end_phase_if_exhausted(st)
		and st.round_number == 1 and st.active_side == 4
		and not a.passed and st.log.size() == log_size,
		"auto refuses battle over without mutation") and ok
	ok = _check(RoundLoop.end_phase(st) and st.round_number == 2
		and st.active_side == 4,
		"direct end_phase does not guard battle over") and ok

	var u2 := _unit(4)
	var e2 := _unit(3)
	var a2 := _side(4, 9, true, [u2])
	var b2 := _side(9, 2, false, [e2])
	var st2 := _state([a2, b2])
	RoundLoop.begin_battle(st2)
	var log2 := st2.log.size()
	ok = _check(not RoundLoop.auto_end_phase_if_exhausted(st2)
		and st2.active_side == 4 and not a2.passed
		and st2.log.size() == log2,
		"auto does nothing while actionable units remain") and ok
	ActionPoints.spend_attack(u2)
	var switched: bool = RoundLoop.auto_end_phase_if_exhausted(st2)
	ok = _check(not switched and st2.active_side == 9 and a2.passed
		and st2.round_number == 1 and st2.log.back() == "side 9 takes over",
		"auto exhaustion hands control over") and ok
	ActionPoints.spend_attack(e2)
	var advanced: bool = RoundLoop.auto_end_phase_if_exhausted(st2)
	ok = _check(advanced and st2.round_number == 2 and st2.active_side == 4
		and not a2.passed and not b2.passed
		and st2.log.back() == "round 2 begins, side 4 first",
		"auto exhaustion advances round when both sides are done") and ok
	return ok


func _test_provider_call_timing() -> bool:
	var ok := true
	var combat := CountingCombat.new()
	combat.delta = 2
	var u1 := _unit(4)
	var b1 := _unit(3)
	var a := _side(4, 9, true, [u1])
	var b := _side(9, 2, false, [b1])
	var st := _state([a, b])
	RoundLoop.begin_battle(st, combat.speed_contribution)
	ok = _check(combat.calls == 2 and u1.movement_remaining == 6
		and b1.movement_remaining == 5,
		"begin_battle resolves one fresh provider per alive unit") and ok
	var before := combat.calls
	ok = _check(not RoundLoop.end_phase(st, combat.speed_contribution) and combat.calls == before
		and u1.movement_remaining == 6,
		"side switch does not resolve providers") and ok
	combat.calls = 0
	ok = _check(RoundLoop.end_phase(st, combat.speed_contribution) and combat.calls == 2
		and u1.movement_remaining == 6 and b1.movement_remaining == 5,
		"new round resolves one fresh provider per alive unit") and ok

	var u2 := _unit(4)
	var e2 := _unit(3)
	var a2 := _side(4, 9, true, [u2])
	var b2 := _side(9, 2, false, [e2])
	var st2 := _state([a2, b2])
	RoundLoop.begin_battle(st2, combat.speed_contribution)
	combat.calls = 0
	ok = _check(not RoundLoop.auto_end_phase_if_exhausted(st2, combat.speed_contribution)
		and combat.calls == 0,
		"auto early return does not resolve providers") and ok
	return ok


func _test_native_atomic_failures() -> bool:
	var ok := true
	var sched := EgoSchedule.new()
	var c0 := EgoSidePass.new()
	var c1 := EgoSidePass.new()
	var a0 := EgoActivation.new()
	var a1 := EgoActivation.new()
	a0.set_movement_remaining(2)
	a1.set_movement_remaining(3)
	a1.set_stamina(9)
	var meta := PackedInt64Array([4, 9, 1, 1, 9, 2, 0, 1])
	var flags := PackedInt64Array([1, 1, 1, 1])
	var inputs := PackedInt64Array([9223372036854775807, 1, 10, 0, 0,
		4, 0, 10, 0, 0])
	var cells_two: Array[EgoSidePass] = [c0, c1]
	var cells_dup: Array[EgoSidePass] = [c0, c0]
	var acts_two: Array[EgoActivation] = [a0, a1]
	var acts_dup: Array[EgoActivation] = [a0, a0]
	var reply: Dictionary = sched.begin_new_round(meta, cells_two, acts_two,
		flags, inputs)
	ok = _check(not bool(reply["ok"]) and String(reply["error"]) == "Overflow"
		and sched.get_round_number() == 0 and sched.get_active_side() == 0
		and not c0.get_passed() and not c1.get_passed()
		and a0.get_movement_remaining() == 2
		and a1.get_movement_remaining() == 3 and a1.get_stamina() == 9,
		"refresh overflow leaves schedule, passes and units unchanged") and ok
	var good_inputs := PackedInt64Array([4, 0, 10, 0, 0,
		4, 0, 10, 0, 0])
	reply = sched.begin_new_round(meta, cells_two, acts_two, flags, good_inputs)
	ok = _check(bool(reply["ok"]) and sched.get_round_number() == 1
		and sched.get_active_side() == 4
		and a0.get_movement_remaining() == 4
		and a1.get_movement_remaining() == 4,
		"native begin_new_round commits refreshed units") and ok

	c1.set_passed(true)
	var bad_inputs := PackedInt64Array([9223372036854775807, 1, 10, 0, 0,
		4, 0, 10, 0, 0])
	reply = sched.end_phase(meta, cells_two, acts_two, flags, bad_inputs)
	ok = _check(not bool(reply["ok"]) and String(reply["error"]) == "Overflow"
		and sched.get_round_number() == 1 and sched.get_active_side() == 4
		and not c0.get_passed() and c1.get_passed()
		and a0.get_movement_remaining() == 4
		and a1.get_movement_remaining() == 4,
		"end_phase refresh overflow leaves earlier passed flag uncommitted") and ok

	var dup_sched := EgoSchedule.new()
	var dup_meta := PackedInt64Array([4, 9, 1, 1, 9, 2, 0, 1])
	var dup: Dictionary = dup_sched.begin_new_round(dup_meta, cells_two,
		acts_dup, flags, good_inputs)
	ok = _check(not bool(dup["ok"]) and String(dup["error"]) == "InvalidRequest"
		and dup_sched.get_round_number() == 0, "duplicate activation refused") and ok
	var dup_side_meta := PackedInt64Array([4, 9, 1, 1, 4, 2, 0, 1])
	var dup_side: Dictionary = dup_sched.begin_new_round(dup_side_meta,
		cells_two, acts_two, flags, good_inputs)
	ok = _check(not bool(dup_side["ok"])
		and String(dup_side["error"]) == "InvalidRequest"
		and dup_sched.get_round_number() == 0, "duplicate side id refused") and ok
	var dup_cell: Dictionary = dup_sched.begin_new_round(dup_meta,
		cells_dup, acts_two, flags, good_inputs)
	ok = _check(not bool(dup_cell["ok"])
		and String(dup_cell["error"]) == "InvalidRequest"
		and dup_sched.get_round_number() == 0, "duplicate pass cell refused") and ok
	var short_flags: Dictionary = dup_sched.begin_new_round(dup_meta,
		cells_two, acts_two, PackedInt64Array([1, 1]), good_inputs)
	ok = _check(not bool(short_flags["ok"])
		and String(short_flags["error"]) == "InvalidRequest",
		"malformed flags refused") and ok
	var bad_over: Dictionary = dup_sched.battle_over(PackedInt64Array([1, -1]))
	ok = _check(not bool(bad_over["ok"])
		and String(bad_over["error"]) == "InvalidRequest",
		"negative living count refused") and ok
	var over: Dictionary = dup_sched.battle_over(PackedInt64Array([2, 0]))
	ok = _check(bool(over["ok"]) and bool(over["value"]),
		"battle_over native recognizes empty side") and ok
	return ok


func _test_limiter_dictionary_retention() -> bool:
	var ok := true
	var u1 := _unit(4)
	var b1 := _unit(3)
	u1.once_per_round[&"old"] = true
	var view1: Dictionary = u1.once_per_round
	var a := _side(4, 9, true, [u1])
	var b := _side(9, 2, false, [b1])
	var st := _state([a, b])
	RoundLoop.begin_battle(st)
	ok = _check(is_same(view1, u1.once_per_round)
		and view1.is_empty() and u1.once_per_round.is_empty(),
		"round begin clears retained limiter alias immediately") and ok
	view1[&"passed"] = true
	b1.once_per_round[&"other"] = true
	var view_b: Dictionary = b1.once_per_round
	var switched: bool = RoundLoop.end_phase(st)
	ok = _check(not switched and is_same(view1, u1.once_per_round)
		and is_same(view_b, b1.once_per_round)
		and view1.has(&"passed") and view_b.has(&"other"),
		"side pass without new round preserves retained dictionaries") and ok
	var advanced: bool = RoundLoop.end_phase(st)
	ok = _check(advanced and is_same(view1, u1.once_per_round)
		and is_same(view_b, b1.once_per_round)
		and view1.is_empty() and view_b.is_empty(),
		"new round clears retained limiter aliases immediately") and ok

	var sched := EgoSchedule.new()
	var c0 := EgoSidePass.new()
	var c1 := EgoSidePass.new()
	var x0 := EgoActivation.new()
	var x1 := EgoActivation.new()
	x0.set_movement_remaining(2)
	x1.set_movement_remaining(3)
	x0.mark_triggered("keep")
	var x0_view: Dictionary = x0.limiter_view()
	var meta := PackedInt64Array([4, 9, 1, 1, 9, 2, 0, 1])
	var flags := PackedInt64Array([1, 1, 1, 1])
	var cells: Array[EgoSidePass] = [c0, c1]
	var acts: Array[EgoActivation] = [x0, x1]
	var failed: Dictionary = sched.begin_new_round(meta, cells, acts, flags,
		PackedInt64Array([9223372036854775807, 1, 10, 0, 0, 4, 0, 10, 0, 0]))
	ok = _check(not bool(failed["ok"]) and is_same(x0_view, x0.limiter_view())
		and x0_view.has("keep") and x0.get_movement_remaining() == 2,
		"failed refresh preserves retained limiter alias") and ok
	var succeeded: Dictionary = sched.begin_new_round(meta, cells, acts, flags,
		PackedInt64Array([4, 0, 10, 0, 0, 4, 0, 10, 0, 0]))
	ok = _check(bool(succeeded["ok"]) and is_same(x0_view, x0.limiter_view())
		and x0_view.is_empty() and x0.get_movement_remaining() == 4,
		"successful refresh clears retained limiter alias immediately") and ok
	return ok


func _initialize() -> void:
	var ok := true
	ok = _test_forwarding() and ok
	ok = _test_first_side() and ok
	ok = _test_begin_battle_refresh() and ok
	ok = _test_selection_and_battle_over() and ok
	ok = _test_end_phase_and_new_round() and ok
	ok = _test_auto_and_battle_over_difference() and ok
	ok = _test_provider_call_timing() and ok
	ok = _test_native_atomic_failures() and ok
	ok = _test_limiter_dictionary_retention() and ok
	print("PASS CX-040 schedule" if ok else "FAIL CX-040 schedule")
	quit(0 if ok else 1)
