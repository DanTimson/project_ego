extends SceneTree


var failures := 0


func _specification() -> Dictionary:
	return {
		"profile": "native",
		"seed": 42,
		"battlefield": {"width": 3, "height": 2},
		"sides": [
			{"id": 0, "is_attacker": true, "units": [{
				"id": "actor", "name": "Actor", "at": [0, 0],
				"speed": 1, "life": 20, "stamina": 2, "morale": 10,
				"modifiers": [
					{"ability": 101, "handler": "stat_delta", "power": 3,
						"params": {"stat": "speed"}},
					{"ability": 7, "handler": "noop", "power": 99},
				],
				"statuses": [{"id": "runtime-speed", "duration": -1, "modifiers": [
					{"ability": 102, "handler": "stat_delta", "power": 2,
						"params": {"stat": "speed"}},
				]}],
				"auras": [{"id": "ordinary-aura", "scope": "SELF", "affects": "ALLY",
					"modifiers": [{"handler": "stat_delta", "power": 9,
						"params": {"stat": "speed"}}]}],
			}]},
			{"id": 1, "units": [{"id": "enemy", "name": "Enemy", "at": [1, 0],
				"life": 20, "stamina": 10, "morale": 10}]},
		],
	}

func _check(ok: bool, message: String) -> void:
	print("%s: %s" % ["PASS" if ok else "FAIL", message])
	if not ok:
		failures += 1


func _capacity(stamina: int, personal: int, runtime: bool) -> int:
	var spec := _specification()
	var actor: Dictionary = spec.sides[0].units[0]
	actor.stamina = stamina
	actor.modifiers[0].power = personal
	if not runtime:
		actor.erase("statuses")
	var battle := Scenario.new(spec)
	_check(battle.begin_battle().ok, "provider battle begins")
	return battle.units.actor.movement_remaining


func _test_terms() -> void:
	_check(_capacity(2, 3, true) == 4, "combined terms precede both decrements")
	_check(_capacity(2, 3, false) == 2, "personal alone")
	_check(_capacity(2, 0, false) == 1, "raw ID and tactical aura contribute zero")
	_check(_capacity(2, 0, true) == 1, "runtime alone at stamina two")
	_check(_capacity(5, 0, true) == 3, "runtime alone before stamina reductions")
	for vector in [[2, 4], [3, 5], [4, 5], [5, 6]]:
		_check(_capacity(vector[0], 3, true) == vector[1], "fixed stamina boundary %d" % vector[0])
	_check(_capacity(5, -1, true) == 2, "signed negative delta reduces a positive total")
	_check(_capacity(5, -4, true) == 1, "signed negative contribution floors at one")
	_check(_capacity(2, -4, true) == 1, "negative total cannot trigger a decrement")
	var unit := Combatant.new()
	unit.speed = 1
	unit.stamina = 2
	_check(ActionPoints.effective_speed(unit)[0] == 1, "standalone zero contribution")
	var trace: Trace = ActionPoints.effective_speed(unit, 5)[1]
	_check(trace.steps[0].source == "speed provider contribution"
		and trace.steps[1].after == 5.0 and trace.steps[2].after == 4.0,
		"trace exposes provider addition before guarded decrements")

	unit.stamina = 10
	unit.movement_remaining = 4
	ActionPoints.spend_attack(unit)
	_check(unit.stamina == 9 and unit.movement_remaining == 4,
		"battle melee cost keeps its established boundary despite speed providers")


func _test_lifecycle() -> void:
	var battle := Scenario.new(_specification())
	var session := ManualBattleSession.new(battle)
	_check(bool(session.begin().ok), "manual battle begins")
	var unit: Combatant = battle.units.actor
	_check(unit.movement_remaining == 4, "starter round capacity")
	_check(bool(session.issue_command({"op": "move", "unit": "actor", "to": [0, 1]}).accepted)
		and unit.movement_remaining == 3 and unit.steps_this_round == 1
		and unit.speed == 1,
		"ordinary movement spends live capacity without refreshing or rewriting base speed")
	var grant := battle.cmd_extra_turn(unit, {"source": "synthetic", "once_per_round": true})
	_check(grant.accepted and unit.movement_remaining == 4, "accepted extra turn resolves current providers")
	var refreshed := unit.movement_remaining
	var repeated := battle.cmd_extra_turn(unit, {"source": "synthetic", "once_per_round": true})
	_check(repeated.accepted and repeated.message.contains("is refused an extra turn")
		and unit.movement_remaining == refreshed, "refused extra turn cannot refresh capacity")
	_check(bool(session.issue_command({"op": "end_phase"}).accepted), "manual explicit pass")
	_check(bool(session.issue_command({"op": "end_phase"}).accepted)
		and unit.movement_remaining == 4 and battle.state.round_number == 2,
		"manual explicit true round refresh uses fresh providers")
	_check(bool(session.issue_command({"op": "rest", "unit": "actor"}).accepted),
		"manual exhaustion switches side")
	_check(bool(session.issue_command({"op": "rest", "unit": "enemy"}).accepted)
		and battle.state.round_number == 3 and unit.movement_remaining == 4,
		"manual exhaustion true round refresh uses fresh stamina and providers")

	# A composed provider change (no runtime-speed status) lowers the effective
	# speed to 2; every refresh resolves the composed providers, not a stale
	# value. This is the spec-composed replacement for mid-battle status removal.
	var personal_only := _specification()
	var personal_actor: Dictionary = personal_only.sides[0].units[0]
	personal_actor.erase("statuses")
	var personal_battle := Scenario.new(personal_only)
	var personal_session := ManualBattleSession.new(personal_battle)
	_check(bool(personal_session.begin().ok), "personal-only battle begins")
	var personal_unit: Combatant = personal_battle.units.actor
	_check(personal_unit.movement_remaining == 2, "personal-only starter capacity")
	var personal_grant := personal_battle.cmd_extra_turn(personal_unit, {"source": "synthetic", "once_per_round": true})
	_check(personal_grant.accepted and personal_unit.movement_remaining == 2,
		"extra turn resolves composed providers")

	for commands in [[], [{"op": "end_phase"}, {"op": "end_phase"}],
			[{"op": "rest", "unit": "actor"}, {"op": "rest", "unit": "enemy"}],
			[{"op": "extra_turn", "unit": "actor"}]]:
		var specification := _specification()
		specification["commands"] = commands
		var scripted := Scenario.new(specification)
		scripted.run()
		var expected := 4  # Rest is capped at the original stamina maximum of two.
		_check(scripted.units.actor.movement_remaining == expected,
			"scripted start/pass/exhaustion/extra-turn path %s" % str(commands))


func _test_ranged() -> void:
	# Ranged stamina cost is 2 when the live capacity is below the effective
	# speed and 1 otherwise. The full-spec effective speed is 6 (speed 1 +
	# contribution 5, stamina 10): a fresh capacity of 6 costs 1, a spent
	# capacity of 5 costs 2.
	for setup in [{"move_first": false, "cost": 1}, {"move_first": true, "cost": 2}]:
		var specification := _specification()
		specification.profile = "genesis"
		specification.death_replacement_load_mode = "permissive"
		var actor: Dictionary = specification.sides[0].units[0]
		actor.stamina = 10
		actor.ranged_attack = 1
		actor.ammo = 10
		actor.shooting_range = 4
		specification.sides[1].units[0].at = [2, 0]
		var battle := Scenario.new(specification)
		var session := ManualBattleSession.new(battle)
		_check(bool(session.begin().ok), "Genesis ranged session begins")
		var unit: Combatant = battle.units.actor
		_check(ActionPoints.attack_stamina_cost(unit) == 1,
			"standalone melee cost retains its existing base-speed boundary")
		if setup.move_first:
			_check(session.issue_command({"op": "move", "unit": "actor", "to": [0, 1]}).accepted,
				"ranged setup move accepted")
		var capacity_before := unit.movement_remaining
		var result := session.issue_command({"op": "shoot", "unit": "actor", "target": "enemy"})
		_check(bool(result.accepted) and unit.stamina == 10 - setup.cost,
			"authoritative ranged capacity %d costs %d" % [capacity_before, setup.cost])
		_check(unit.action_spent and unit.movement_remaining == 0, "ranged terminal clearing")
	# A composed provider change (no runtime-speed status, effective speed 4) and
	# suppression. Without suppression the ranged spend charges 1 stamina; the
	# suppression semantic leaves stamina unchanged.
	for suppressed in [false, true]:
		var specification := _specification()
		specification.profile = "genesis"
		specification.death_replacement_load_mode = "permissive"
		var actor: Dictionary = specification.sides[0].units[0]
		actor.stamina = 10
		actor.ranged_attack = 1
		actor.ammo = 10
		actor.shooting_range = 4
		actor.erase("statuses")
		if suppressed:
			actor.modifiers.append({"handler": "noop", "semantics": ["stamina.mutation_suppressed"]})
		specification.sides[1].units[0].at = [2, 0]
		var battle := Scenario.new(specification)
		var session := ManualBattleSession.new(battle)
		session.begin()
		var unit: Combatant = battle.units.actor
		var result := session.issue_command({"op": "shoot", "unit": "actor", "target": "enemy"})
		_check(bool(result.accepted) and unit.stamina == (10 if suppressed else 9),
			"ranged spend resolves changed provider; suppression %s" % str(suppressed))
		_check(unit.movement_remaining == 0 and unit.action_spent, "changed-provider terminal clearing")


func _initialize() -> void:
	_test_terms()
	_test_lifecycle()
	_test_ranged()
	# Restored-definition clamp runs in cx042_rules::rollback_provider_clamp.
	quit(0 if failures == 0 else 1)
