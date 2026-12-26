extends SceneTree

func _check(ok: bool, what: String) -> bool:
	if not ok:
		print("FAIL: ", what)
	return ok

func _initialize() -> void:
	var ok := true
	var u := Combatant.new()
	ok = _check(u.stamina == 10 and u.ammo == 0 and u.movement_remaining == 0
		and u.steps_this_round == 0 and not u.action_spent and not u.forced_rest
		and not u.resting and u.once_per_round.is_empty(), "defaults") and ok
	u.stamina = 4; u.ammo = 9; u.movement_remaining = 3; u.steps_this_round = 2
	ok = _check(u._native.get_stamina() == 4 and u._native.get_ammo() == 9,
		"writes forward to native") and ok
	var snap := u.once_per_round.duplicate(true)
	snap[&"x"] = true
	ok = _check(u.once_per_round.is_empty(), "limiter duplicate is detached") and ok
	var ext := Combatant.new()
	ext.speed = 4; ext.stamina = 8; ext.stamina_base = 10; ext.action_spent = true
	ext.once_per_round[&"s1"] = true
	ext.once_per_round[&"s2"] = true
	var ext_keys := ext.once_per_round.keys()
	ok = _check(ext_keys.size() == 2 and String(ext_keys[0]) == "s1"
		and String(ext_keys[1]) == "s2", "external limiter assignment/order") and ok
	ok = _check(not ActionPoints.may_trigger_once(ext, &"s1")
		and ActionPoints.may_trigger_once(ext, &"s3"),
		"external limiters reach native queries") and ok
	var refused: Array = ActionPoints.grant_extra_turn(ext, &"s2", true)
	ok = _check(not bool(refused[0]) and ext.movement_remaining == 0
		and String(refused[1].steps[0]["source"]) == "refused",
		"external limiter refuses extra turn") and ok
	ext.once_per_round = {&"z": true}
	ok = _check(not ActionPoints.may_trigger_once(ext, &"z")
		and ActionPoints.may_trigger_once(ext, &"s1"),
		"whole limiter dictionary assignment") and ok
	ActionPoints.mark_triggered(ext, &"n")
	var mark_keys := ext.once_per_round.keys()
	ok = _check(mark_keys.size() == 2 and String(mark_keys[0]) == "z"
		and String(mark_keys[1]) == "n",
		"native limiter update refreshes view order") and ok
	ext.once_per_round.clear()
	ok = _check(ActionPoints.may_trigger_once(ext, &"z"),
		"external limiter clear writes through") and ok
	ext.once_per_round[&"s4"] = true
	ActionPoints.begin_round(ext)
	ok = _check(ext.once_per_round.is_empty(),
		"begin_round clears externally assigned limiters") and ok
	u.speed = 5; u.stamina_base = 10; u.stamina_recovery = 3
	var es: Array = ActionPoints.effective_speed(u, 2)
	ok = _check(int(es[0]) == 6 and int(es[1].result) == 6
		and String(es[1].steps[0]["source"]) == "speed provider contribution",
		"effective speed contribution/stamina") and ok
	var tr := ActionPoints.begin_round(u)
	ok = _check(u.movement_remaining == 4 and u.steps_this_round == 0
		and String(tr.steps[0]["source"]) == "refresh", "begin_round") and ok
	u.stamina = 1; u.forced_rest = true
	tr = ActionPoints.begin_round(u)
	ok = _check(u.stamina == 6 and u.movement_remaining == 0 and u.action_spent
		and u.resting and not u.forced_rest
		and String(tr.steps[1]["source"]) == "forced rest", "forced rest") and ok
	u.forced_rest = false; u.stamina = 5; u.movement_remaining = 3
	u.steps_this_round = 2; u.action_spent = true
	var r: Array = ActionPoints.grant_extra_turn(u, &"src", true, false, true, 0)
	ok = _check(bool(r[0]) and u.action_spent == false and u.steps_this_round == 0
		and u.movement_remaining == 5, "grant resets movement/steps") and ok
	var r2: Array = ActionPoints.grant_extra_turn(u, &"src", true)
	ok = _check(not bool(r2[0]) and String(r2[1].steps[0]["source"]) == "refused"
		and u.once_per_round.has(&"src"), "once per round limiter") and ok
	var dead := Combatant.new(); dead.alive = false
	var rd: Array = ActionPoints.grant_extra_turn(dead)
	ok = _check(not bool(rd[0]) and String(rd[1].label).ends_with("refused: dead"),
		"dead grant trace") and ok
	var alpha := Combatant.new(); alpha.name = "alpha"; alpha.speed = 4
	alpha.stamina = 8; alpha.stamina_base = 10; alpha.action_spent = true
	var beta := Combatant.new(); beta.name = "beta"; beta.speed = 4
	beta.stamina = 8; beta.stamina_base = 10; beta.action_spent = true
	var group: Array = ActionPoints.grant_extra_turn_to([alpha, beta, alpha], [],
		&"", &"grp", true, false)
	ok = _check(group.size() == 2 and alpha.movement_remaining == 4
		and beta.movement_remaining == 4 and alpha.once_per_round.has(&"grp")
		and beta.once_per_round.has(&"grp"), "group duplicate limiter once") and ok
	alpha = Combatant.new(); alpha.name = "alpha"; alpha.speed = 4
	alpha.stamina = 8; alpha.stamina_base = 10; alpha.action_spent = true
	beta = Combatant.new(); beta.name = "beta"; beta.speed = 4
	beta.stamina = 8; beta.stamina_base = 10; beta.action_spent = true
	var twice: Array = ActionPoints.grant_extra_turn_to([alpha, beta, alpha], [],
		&"", &"grp2", false, false)
	ok = _check(twice.size() == 3
		and String(twice[0].label).begins_with("alpha")
		and String(twice[1].label).begins_with("beta")
		and String(twice[2].label).begins_with("alpha")
		and float(twice[2].base) == 4.0 and alpha.movement_remaining == 4
		and beta.movement_remaining == 4, "group duplicate trace order/state") and ok
	u = Combatant.new(); u.stamina = 5; u.stamina_base = 10; u.movement_remaining = 4
	u.steps_this_round = 1; u.speed = 3
	tr = ActionPoints.spend_move(u, 2, 2, false)
	ok = _check(u.stamina == 3 and u.movement_remaining == 2 and u.steps_this_round == 3
		and tr.base == 4.0 and int(tr.result) == 2
		and String(tr.steps[2]["source"]) == "movement stamina mutation", "spend_move") and ok
	u.stamina = 5; u.movement_remaining = 4; u.steps_this_round = 0
	var staged := EgoActivation.new()
	staged.assign(u._native)
	var reply: Dictionary = staged.spend_move(2, 2, false)
	ok = _check(bool(reply["ok"]) and u.movement_remaining == 4
		and u.stamina == 5, "staged clone does not mutate unit") and ok
	u._native.assign(staged)
	var st := ActionPoints.move_trace(u, reply["value"])
	ok = _check(u.movement_remaining == 2 and u.stamina == 3 and st.steps.size() == 3,
		"staged commit + move_trace") and ok
	u.stamina = 4; u.movement_remaining = 3; u.speed = 3; u.action_spent = false
	ok = _check(ActionPoints.attack_stamina_cost(u) == 1, "attack cost boundary") and ok
	u.movement_remaining = 1
	ok = _check(ActionPoints.attack_stamina_cost(u) == 2, "attack cost below speed") and ok
	tr = ActionPoints.spend_ranged_attack(u, false, 0)
	ok = _check(u.stamina == 2 and u.movement_remaining == 0 and u.action_spent
		and String(tr.label).ends_with("ranged_attack_cost")
		and String(tr.steps[2]["source"]) == "ranged activation capacity clear",
		"ranged attack spends/clears") and ok
	u = Combatant.new(); u.stamina = 9; u.stamina_base = 10; u.stamina_recovery = 5
	u.speed = 2; u.modifiers.append(Modifier.make(0x12, &"m", Modifier.Hook.STAMINA, 0,
		{}, "0x12", [ModifierSemantic.Query.STAMINA_MUTATION_SUPPRESSED]))
	u.movement_remaining = 2; u.speed = 3
	tr = ActionPoints.spend_move(u, 1, 2)
	ok = _check(u.stamina == 9 and int(tr.steps[2]["before"]) == 9
		and String(tr.steps[2]["source"]) == "stamina.mutation_suppressed",
		"suppressed move") and ok
	u.action_spent = false; u.movement_remaining = 2
	tr = ActionPoints.spend_ranged_attack(u)
	ok = _check(u.stamina == 9 and u.movement_remaining == 0
		and String(tr.steps[1]["source"]) == "stamina.mutation_suppressed",
		"suppressed ranged") and ok
	u = Combatant.new(); u.stamina = 9; u.stamina_base = 10; u.stamina_recovery = 5
	u.speed = 3; u.set_flag(&"Зуд")
	tr = ActionPoints.rest(u)
	ok = _check(u.stamina == 10 and u.resting and u.action_spent
		and String(tr.steps[0]["note"]).begins_with("Зуд"), "rest zud cap") and ok
	u = Combatant.new(); u.stamina = 4; u.stamina_recovery = 3
	tr = ActionPoints.rest(u)
	ok = _check(u.stamina == 9 and String(tr.steps[0]["note"]) == "2 + 3 recovery",
		"rest recovery") and ok
	var restricted := Scenario.new({"profile": "native", "sides": [
		{"id": 0, "units": [{"id": "actor", "at": [0, 0], "statuses": [
			{"id": "r", "duration": 1, "restrictions": ["MOVEMENT"]}]}]},
		{"id": 1, "units": [{"id": "other", "at": [1, 0]}]}]})
	u = restricted.units.actor
	u.action_spent = true; u.movement_remaining = 0
	ok = _check(ActionPoints.can_move(u) == ActionPoints.Refusal.ACTION_SPENT,
		"action spent priority") and ok
	u.action_spent = false
	ok = _check(ActionPoints.can_move(u) == ActionPoints.Refusal.RESTRICTED,
		"restricted before no movement") and ok
	ok = _check(ActionPoints.round_inputs(u, 2).size() == 5, "round inputs packet") and ok
	var before := u._native.get_stamina()
	var bad: Dictionary = u._native.spend_move(1, 9223372036854775807, false)
	u._native.set_stamina(-9223372036854775808)
	var before2 := u._native.get_stamina()
	var bad2: Dictionary = u._native.spend_move(1, 1, false)
	ok = _check(not bool(bad2["ok"]) and u._native.get_stamina() == before2,
		"overflow leaves state unchanged") and ok
	var direct := Combatant.new()
	var direct_view: Dictionary = direct.once_per_round
	direct_view[&"b"] = true
	direct_view[&"a"] = true
	var direct_keys := direct.once_per_round.keys()
	ok = _check(is_same(direct_view, direct.once_per_round)
		and direct_keys.size() == 2 and String(direct_keys[0]) == "b"
		and String(direct_keys[1]) == "a"
		and not ActionPoints.may_trigger_once(direct, &"b"),
		"direct dictionary writes and aliases share one store") and ok
	ActionPoints.mark_triggered(direct, &"c")
	direct_keys = direct_view.keys()
	ok = _check(direct_keys.size() == 3 and String(direct_keys[2]) == "c"
		and is_same(direct_view, direct.once_per_round),
		"native limiter write updates live alias in order") and ok
	var assigned := {&"z": true}
	direct.once_per_round = assigned
	var assigned_view: Dictionary = direct.once_per_round
	assigned[&"y"] = true
	ok = _check(is_same(assigned_view, direct.once_per_round)
		and direct.once_per_round.keys().size() == 2
		and String(direct.once_per_round.keys()[0]) == "z"
		and String(direct.once_per_round.keys()[1]) == "y"
		and not ActionPoints.may_trigger_once(direct, &"y"),
		"direct dictionary assignment keeps live alias") and ok
	var ga := Combatant.new(); ga.name = "ga"; ga.speed = 4
	ga.stamina = 8; ga.stamina_base = 10; ga.action_spent = true
	var gb := Combatant.new(); gb.name = "gb"; gb.speed = 4
	gb.stamina = 8; gb.stamina_base = 10; gb.action_spent = true
	var ga_view: Dictionary = ga.once_per_round
	ga_view[&"pre"] = true
	ActionPoints.grant_extra_turn_to([ga, gb, ga], [], &"", &"grp", true, false)
	ok = _check(ga.movement_remaining == 4 and gb.movement_remaining == 4
		and is_same(ga_view, ga.once_per_round)
		and ga_view.has(&"pre") and ga_view.has(&"grp")
		and ga.once_per_round.has(&"grp")
		and String(ga_view.keys()[0]) == "pre"
		and gb.once_per_round.has(&"grp"),
		"group commit updates retained dictionaries independently") and ok
	print("PASS CX-040 activation" if ok else "FAIL CX-040 activation")
	quit(0 if ok else 1)
