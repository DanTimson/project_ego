extends SceneTree

var failures := 0


func _battle_spec(bonus: int) -> Dictionary:
	return {
		"profile": "native", "seed": 42,
		"battlefield": {"width": 3, "height": 2},
		"sides": [
			{"id": 0, "name": "Azure", "is_attacker": true, "leader_initiative": 2,
				"units": [{"id": "actor", "name": "Actor", "at": [0, 0],
				"attack": 10, "life": 20, "stamina": 10, "morale": 10,
				"auras": [{"id": "attack-bonus", "scope": "SELF", "affects": "ALLY",
					"modifiers": [{"handler": "stat_delta", "power": bonus,
						"params": {"stat": "attack"}}]}]}]},
			{"id": 1, "name": "Crimson", "leader_initiative": 1,
				"units": [{"id": "enemy", "name": "Enemy", "at": [1, 0],
				"life": 20, "stamina": 10, "morale": 10}]},
		],
	}


func _check(ok: bool, message: String) -> void:
	print("%s: %s" % ["PASS" if ok else "FAIL", message])
	if not ok:
		failures += 1


func _snapshot(battle: Scenario) -> Dictionary:
	var positions := {}
	for key in battle.units:
		positions[key] = battle.field.find_unit(battle.units[key])
	return {"final": battle.final_state(), "positions": positions,
		"log": battle.log.duplicate(), "rng": battle.rng.calls.duplicate(true),
		"streams": battle.rng._streams.duplicate(true),
		"round": battle.state.round_number, "side": battle.state.active_side,
		"error": battle.runtime_error}


func _test_interleaved_provider_isolation() -> void:
	# Two independent battles with different providers. Interleaved inspection
	# must retain each battle's own provider values; no nested callback
	# reentrancy is required (owner decision 2).
	var outer := Scenario.new(_battle_spec(2))
	var inner := Scenario.new(_battle_spec(7))
	var outer_session := ManualBattleSession.new(outer)
	var inner_session := ManualBattleSession.new(inner)
	_check(outer_session.begin().ok and inner_session.begin().ok,
		"synthetic sessions begin")
	var before_outer := _snapshot(outer)
	var before_inner := _snapshot(inner)
	var first := outer_session.current_attack(outer.units["actor"])
	var second := inner_session.current_attack(inner.units["actor"])
	var third := outer_session.current_attack(outer.units["actor"])
	print("Interleaved attack values: ", [first, second, third])
	_check([first, second, third] == [12.0, 17.0, 12.0],
		"interleaved inspection retains each battle's providers")
	_check(_snapshot(outer) == before_outer and _snapshot(inner) == before_inner,
		"inspection preserves both combat states and RNG counters")


func _test_interleaved_refusal() -> void:
	# A refused command in one battle is inert and leaves the sibling untouched.
	var outer := Scenario.new(_battle_spec(2))
	var inner := Scenario.new(_battle_spec(7))
	var a := ManualBattleSession.new(outer)
	var b := ManualBattleSession.new(inner)
	a.begin()
	b.begin()
	var before_a := _snapshot(outer)
	var before_b := _snapshot(inner)
	var result := b.issue_command({"op": "attack", "unit": "missing", "target": "enemy"})
	_check(not result.accepted and not result.state_changed and result.events.is_empty(),
		"refused command is inert and emits no events")
	_check(a.current_attack(outer.units["actor"]) == 12.0,
		"outer providers survive sibling refusal")
	_check(_snapshot(outer) == before_a and _snapshot(inner) == before_b,
		"sibling refusal preserves both combat states and RNG counters")


func _fatal_spec() -> Dictionary:
	var specification := _battle_spec(0)
	specification.sides[1].units[0].life = 200
	specification.sides[1].units[0].counter_attack = 100
	return specification


func _test_fatal_isolation() -> void:
	# A fatal exchange in one battle never leaks into a sibling battle; each
	# battle records exactly its own fatal event.
	var outer := Scenario.new(_fatal_spec())
	var inner := Scenario.new(_fatal_spec())
	var a := ManualBattleSession.new(outer)
	var b := ManualBattleSession.new(inner)
	a.begin()
	b.begin()
	var command := {"op": "attack", "unit": "actor", "target": "enemy"}
	var before_outer := _snapshot(outer)
	var inner_result := b.issue_command(command)
	_check(inner_result.accepted and not inner_result.errored,
		"inner fatal exchange completes")
	_check(_snapshot(outer) == before_outer,
		"inner fatal exchange sends no events or mutations to outer battle")
	var before_inner := _snapshot(inner)
	var outer_result := a.issue_command(command)
	_check(outer_result.accepted and not outer_result.errored,
		"outer exchange completes after sibling fatal")
	_check(_snapshot(inner) == before_inner,
		"outer fatal exchange leaves completed inner battle and RNG untouched")
	for battle in [outer, inner]:
		var victim: Combatant = battle.units["actor"]
		_check(not victim.alive and victim.life == 0 and not battle.field.has_unit(victim),
			"retaliation victim is dead and removed from its owning battlefield")
		var fatal_count := 0
		for line in battle.log:
			if "death_started" in line:
				fatal_count += 1
		_check(fatal_count == 1, "each battle records exactly its own fatal event")


func _test_provider_eligibility() -> void:
	# A provider (aura stamina.mutation_suppressed semantic) grants eligibility
	# for a stamina-cost action even at low stamina; a battle composed without
	# that provider refuses the same action. Both states are spec-composed.
	var specification := _battle_spec(0)
	specification.actions = [{"id": "shield_bash", "target": 1,
		"cost_stamina": 5, "magnitude": 1, "consumes_action": true}]
	var actor: Dictionary = specification.sides[0].units[0]
	actor.stamina = 1
	actor.auras[0].modifiers = [{"handler": "stat_delta", "power": 0,
		"params": {"stat": "attack"}, "semantics": ["stamina.mutation_suppressed"]}]
	var battle := Scenario.new(specification)
	var session := ManualBattleSession.new(battle)
	_check(session.begin().ok, "provider eligibility session begins")
	var command := {"op": "action", "action": "shield_bash", "unit": "actor", "target": "enemy"}
	var before := _snapshot(battle)
	var query := session.query_command(command)
	_check(query.accepted and _snapshot(battle) == before,
		"query sees aura stamina suppression without state or RNG mutation")
	var result := session.issue_command(command)
	_check(result.accepted == query.accepted and result.accepted,
		"execution agrees with provider-dependent query at equal state")
	_check(battle.units["actor"].stamina == 1, "execution uses same suppression for payment")

	# The provider is composed, not removed: a battle without the suppression
	# aura refuses the same action and leaves state and RNG untouched.
	var unsuppressed := _battle_spec(0)
	unsuppressed.actions = [{"id": "shield_bash", "target": 1,
		"cost_stamina": 5, "magnitude": 1, "consumes_action": true}]
	var unsuppressed_actor: Dictionary = unsuppressed.sides[0].units[0]
	unsuppressed_actor.stamina = 1
	unsuppressed_actor.auras = []
	var fresh := Scenario.new(unsuppressed)
	var fresh_session := ManualBattleSession.new(fresh)
	fresh_session.begin()
	var fresh_before := _snapshot(fresh)
	query = fresh_session.query_command(command)
	result = fresh_session.issue_command(command)
	_check(not query.accepted and not result.accepted and query.reason == result.reason,
		"execution rechecks without provider and agrees with current query")
	_check(_snapshot(fresh) == fresh_before,
		"refused provider-dependent action leaves state and RNG untouched")


func _test_provider_transition() -> void:
	var spec := _battle_spec(7)
	var units: Array = spec.sides[0].units
	var aura: Dictionary = units[0].auras.pop_back()
	aura.scope = "ADJACENT"
	units.append({"id": "source", "at": [0, 1], "speed": 4, "auras": [aura]})
	var battle := Scenario.new(spec)
	var session := ManualBattleSession.new(battle)
	_check(session.begin().ok, "transition session begins")
	var actor: Combatant = battle.units.actor
	_check(session.current_attack(actor) == 17.0, "adjacent source contributes")
	var result := session.issue_command({"op": "move", "unit": "source", "to": [2, 1]})
	_check(result.accepted and actor == battle.units.actor and session.current_attack(actor) == 10.0,
		"moving the source changes the live preview on the same actor")


func _initialize() -> void:
	_test_provider_transition()
	_test_interleaved_provider_isolation()
	_test_interleaved_refusal()
	_test_fatal_isolation()
	_test_provider_eligibility()
	quit(0 if failures == 0 else 1)
