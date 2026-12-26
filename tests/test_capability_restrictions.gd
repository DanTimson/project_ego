extends SceneTree

## CX-015 typed tactical capability restriction acceptance coverage.

var failures := 0


func _check(ok: bool, what: String, detail: String = "") -> void:
	print("  %s  %s%s" % ["PASS" if ok else "FAIL", what,
		(" — " + detail) if detail != "" else ""])
	if not ok:
		failures += 1


func _fighter(unit_name: String, at: Array) -> Dictionary:
	return {
		"name": unit_name, "at": at, "life": 40, "life_base": 40,
		"attack": 9, "ranged_attack": 9, "shooting_range": 5, "ammo": 3,
		"ammo_base": 3, "counter_attack": 0, "defence": 1,
		"ranged_defence": 1, "speed": 3, "movement_remaining": 3,
		"stamina": 10, "stamina_base": 10, "morale": 10,
	}


func _action(action_id: String, magnitude: int = 4) -> Dictionary:
	if action_id == "crushing_blow":
		return {"id": action_id, "source_id": 59, "name": "Synthetic",
			"target": 1, "attack_surcharge": true, "is_attack": true,
			"damage_scale": 1.5}
	return {"id": "shield_bash", "source_id": 388, "name": "Synthetic",
		"target": 1, "cost_stamina": 1, "attack_surcharge": true,
		"consumes_action": true, "magnitude": magnitude, "is_attack": true,
		"damage_scale": 0.0, "excluded_targets": ["Бестелесный"]}


func _restriction_status(capability: int, identity: String = "") -> Dictionary:
	var capability_name := Status.capability_name(capability)
	return {
		"id": identity if identity != "" else ("block-" + capability_name),
		"name": "Synthetic %s block" % capability_name,
		"duration": 3, "hostile": true,
		"restrictions": [capability_name],
	}


func _battle(actor_restrictions: Array = []) -> Scenario:
	var actor: Dictionary = _fighter("actor", [0, 0])
	if not actor_restrictions.is_empty():
		var statuses: Array = []
		for capability in actor_restrictions:
			statuses.append(_restriction_status(int(capability)))
		actor["statuses"] = statuses
	var spec := {
		"name": "cx015", "profile": "native", "seed": 5,
		"battlefield": {"width": 4, "height": 3},
		"actions": [_action("crushing_blow"), _action("shield_bash")],
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 1,
				"units": [actor]},
			{"id": 1, "leader_initiative": 0,
				"units": [_fighter("target", [1, 0])]},
		], "commands": [],
	}
	return Scenario.new(spec)


func _snapshot(sc: Scenario) -> Array:
	var actor: Combatant = sc.units["actor"]
	var target: Combatant = sc.units["target"]
	var status_state: Array = []
	for effect in actor.statuses:
		status_state.append([String(effect.id), effect.duration])
	var target_status_state: Array = []
	for effect in target.statuses:
		target_status_state.append([String(effect.id), effect.duration])
	return [
		actor.alive, actor.life, actor.stamina, actor.ammo, actor.action_spent,
		actor.movement_remaining, actor.steps_this_round, actor.forced_rest,
		actor.resting, actor.damage_received.duplicate(), sc.unit_position_offset(actor),
		target.alive, target.life, target.stamina, target.ammo, target.action_spent,
		target.movement_remaining, target.steps_this_round, target.forced_rest,
		target.resting, target.damage_received.duplicate(), sc.unit_position_offset(target),
		status_state, target_status_state, sc.rng.calls.duplicate(true),
	]


func _declarative_battle(actor_restrictions: Array = []) -> Scenario:
	var actor_definition := _fighter("Actor", [0, 0])
	var target_definition := _fighter("Target", [0, 0])
	actor_definition.erase("at")
	target_definition.erase("at")
	var recipe := {"version": 1, "operations": [{
		"kind": "attack", "mode": "melee",
		"scale": {"numerator": 1, "denominator": 1},
	}]}
	var provider := ScenarioContentProvider.new("alpha", {
		"alpha:unit/1": actor_definition,
		"alpha:unit/2": target_definition,
	}, "v1", "", "", {
		"definitions": [{"source_id": 700, "name": "Synthetic pack action",
			"target": "enemy_melee", "recipe": recipe}],
		"grants": {"alpha:unit/1": [{"source_id": 700}]},
	})
	var actor_unit := {"id": "actor", "def": "alpha:unit/1", "at": [0, 0]}
	var spec := {
		"name": "cx015 declarative", "profile": "native", "seed": 5,
		"content": {"pack": "alpha", "version": "v1"},
		"battlefield": {"width": 3, "height": 2},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 1,
				"units": [actor_unit]},
			{"id": 1, "leader_initiative": 0,
				"units": [{"id": "target", "def": "alpha:unit/2",
				"at": [1, 0]}]},
		], "commands": [],
	}
	var sc := Scenario.new(spec, null, provider)
	for capability in actor_restrictions:
		var status := Status.from_dict(_restriction_status(capability))
		_check(sc.setup_opening_restriction("actor", status) == "", "install restriction")
	return sc


func _has_property(value: Object, property_name: StringName) -> bool:
	for property in value.get_property_list():
		if StringName(property["name"]) == property_name:
			return true
	return false


func _test_independence_matrix() -> void:
	print("\n[A] independence matrix and diagnostics")
	var capabilities := [Status.Capability.MOVEMENT, Status.Capability.MELEE,
		Status.Capability.RANGED, Status.Capability.CASTING,
		Status.Capability.ACTIVATED_ACTION]
	for blocked in capabilities:
		var battle := _battle([blocked])
		var unit: Combatant = battle.units.actor
		for queried in capabilities:
			var reason := Statuses.restriction_reason(unit, queried)
			var expected_allowed: bool = queried != blocked
			_check(reason.is_empty() == expected_allowed,
				"%s restriction leaves %s %s" % [Status.capability_name(blocked),
					Status.capability_name(queried), "allowed" if expected_allowed else "blocked"])
			if not expected_allowed:
				_check(reason.ends_with("Synthetic %s block" % Status.capability_name(blocked)),
					"blocking status is diagnostic")
	var unknown := Statuses.restriction_reason(_battle().units.actor, 999)
	_check("unknown capability" in unknown,
		"unknown typed query fails closed")


func _test_composition_and_lifecycle() -> void:
	print("\n[B/C] composition, contributors, and existing lifecycle")
	var capabilities := [Status.Capability.MOVEMENT, Status.Capability.MELEE,
		Status.Capability.RANGED, Status.Capability.CASTING,
		Status.Capability.ACTIVATED_ACTION]
	var parsed := Status.parse_restrictions([
		"movement", "melee", "ranged", "casting", "activated_action", "melee"])
	_check(bool(parsed["ok"]) and parsed["restrictions"].size() == 5,
		"duplicate declarations are idempotent")
	var sc := _battle()
	var all_status := Status.from_dict({"id": "all", "restrictions": [
		"movement", "melee", "ranged", "casting", "activated_action", "melee"]})
	_check(sc.setup_opening_restriction("actor", all_status) == "", "install all")
	_check(capabilities.all(func(capability):
		return not Statuses.restriction_reason(sc.units.actor, capability).is_empty()),
		"one status composes a full disable")
	_check(all_status.to_dict()["restrictions"] == [
		"movement", "melee", "ranged", "casting", "activated_action"],
		"serialization preserves normalized restrictions")

	var split := _battle(capabilities)
	_check(capabilities.all(func(capability):
		return not Statuses.restriction_reason(split.units.actor, capability).is_empty()),
		"split statuses union to the same full disable")
	# Explicit removal and duration reduction: cx042_battle::restriction_contributors.


func _test_model_boundary_and_generic_removal() -> void:
	print("\n[F] model boundary and generic authority removal")
	var original := Status.from_dict({"id": "copy",
		"restrictions": ["movement", "movement"]})
	var cloned := original.copy()
	original.restrictions.clear()
	_check(cloned.restrictions == [Status.Capability.MOVEMENT],
		"copy preserves restrictions without mutable aliasing")
	var invalid := Status.parse_restrictions(["raw-legacy-name"])
	_check(not bool(invalid["ok"]) and "unknown status capability" in invalid["reason"],
		"unknown serialized capability fails closed")
	_check(not bool(Status.parse_restrictions(null)["ok"])
		and not bool(Status.parse_restrictions("movement")["ok"])
		and not bool(Status.parse_restrictions([1])["ok"]),
		"malformed restriction declarations fail closed")
	_check(not _has_property(Status.new(), &"prevents_action"),
		"Status has no generic prevents_action field")
	_check(Status.from_dict({"id": "obsolete", "prevents_action": true}) == null,
		"removed prevents_action input is rejected")
	_check(not Statuses.new().has_method("can_act"),
		"Statuses has no generic can_act query")


func _test_integrated_refusals() -> void:
	print("\n[D] integrated mutation-free refusal and precedence")
	var battle := _battle([Status.Capability.MOVEMENT])
	var spent: Combatant = battle.units.actor
	spent.action_spent = true
	spent.movement_remaining = 0
	_check(ActionPoints.can_move(spent) == ActionPoints.Refusal.ACTION_SPENT,
		"action-spent keeps precedence over movement restriction")
	spent.action_spent = false
	_check(ActionPoints.can_move(spent) == ActionPoints.Refusal.RESTRICTED,
		"movement restriction precedes capacity refusal")

	var cases := [
		[Status.Capability.MOVEMENT, "move"],
		[Status.Capability.MELEE, "attack"],
		[Status.Capability.RANGED, "shoot"],
		[Status.Capability.ACTIVATED_ACTION, "crushing_blow"],
		[Status.Capability.ACTIVATED_ACTION, "shield_bash"],
	]
	for case in cases:
		var sc := _battle([int(case[0])])
		sc.begin_battle()
		var actor: Combatant = sc.units["actor"]
		var target: Combatant = sc.units["target"]
		var before := _snapshot(sc)
		var result: Dictionary
		match String(case[1]):
			"move":
				result = sc.cmd_move(actor, 0, 1)
			"attack":
				result = sc.cmd_attack(actor, target)
			"shoot":
				result = sc.cmd_shoot(actor, target)
			_:
				result = sc.cmd_action(actor, String(case[1]), target)
		_check(_snapshot(sc) == before,
			"%s refusal precedes payment/RNG/damage/terminality" % case[1], str(result))
		_check(Status.capability_name(int(case[0])) in String(result["reason"]),
			"%s refusal identifies capability" % case[1])

	# query_command is the authoritative presentation gate and must be equally inert.
	var query_cases := [
		[Status.Capability.MOVEMENT,
			{"op": "move", "unit": "actor", "to": [0, 1]}],
		[Status.Capability.MELEE,
			{"op": "attack", "unit": "actor", "target": "target"}],
		[Status.Capability.RANGED,
			{"op": "shoot", "unit": "actor", "target": "target"}],
		[Status.Capability.ACTIVATED_ACTION,
			{"op": "action", "unit": "actor", "action": "shield_bash",
				"target": "target"}],
	]
	for query_case in query_cases:
		var manual := _battle([int(query_case[0])])
		manual.begin_battle()
		var query_before := _snapshot(manual)
		var capability_name := Status.capability_name(int(query_case[0]))
		var query := manual.query_command(query_case[1])
		_check(not bool(query["accepted"]) and capability_name in query["reason"]
			and _snapshot(manual) == query_before,
			"manual %s query refuses without mutation or RNG" % capability_name,
			str(query))
		var execution := manual.execute_command(query_case[1])
		_check(not bool(execution["accepted"]) and not bool(execution["state_changed"])
			and execution["events"].is_empty() and _snapshot(manual) == query_before,
			"manual %s execution gate remains mutation-free" % capability_name,
			str(execution))


func _test_command_independence() -> void:
	print("\n[A/E] command and activated-action boundary independence")
	var movement_only := _battle([Status.Capability.MOVEMENT])
	movement_only.begin_battle()
	movement_only.cmd_attack(movement_only.units["actor"], movement_only.units["target"])
	_check(movement_only.units["target"].life < 40,
		"movement restriction leaves ordinary melee allowed")

	var melee_only := _battle([Status.Capability.MELEE])
	melee_only.begin_battle()
	melee_only.cmd_action(melee_only.units["actor"], "crushing_blow", melee_only.units["target"])
	_check(melee_only.units["target"].life < 40,
		"melee restriction leaves Crushing Blow allowed")

	var activated_only := _battle([Status.Capability.ACTIVATED_ACTION])
	activated_only.begin_battle()
	activated_only.cmd_attack(activated_only.units["actor"], activated_only.units["target"])
	_check(activated_only.units["target"].life < 40,
		"activated-action restriction leaves ordinary melee allowed")

	var ranged_only := _battle([Status.Capability.RANGED])
	ranged_only.begin_battle()
	ranged_only.cmd_move(ranged_only.units["actor"], 0, 1)
	_check(ranged_only.unit_position_offset(ranged_only.units["actor"]) == Vector2i(0, 1),
		"ranged restriction leaves movement allowed")

	var declarative_blocked := _declarative_battle([Status.Capability.ACTIVATED_ACTION])
	declarative_blocked.begin_battle()
	var before := _snapshot(declarative_blocked)
	var blocked_result := declarative_blocked.cmd_action(declarative_blocked.units["actor"],
		"alpha:action/700", declarative_blocked.units["target"])
	_check(_snapshot(declarative_blocked) == before
		and "activated_action restricted" in String(blocked_result["reason"]),
		"activated restriction blocks declarative pack action before execution")

	var declarative_melee := _declarative_battle([Status.Capability.MELEE])
	declarative_melee.begin_battle()
	declarative_melee.cmd_action(declarative_melee.units["actor"],
		"alpha:action/700", declarative_melee.units["target"])
	_check(declarative_melee.units["target"].life < 40
		and declarative_melee.log.any(func(line): return "resolved plan [AttackOp]" in line),
		"melee restriction does not inspect AttackOp inside activated action")


func _test_restriction_serialization_canonicalizes_noncanonical_input() -> void:
	print("\n[CX-015] canonical restriction serialization")
	var effect := Status.from_dict({
		"id": "serialization-order",
		"restrictions": ["ranged", "movement"],
	})
	_check(effect != null, "non-canonical restriction input parses")
	if effect == null:
		return
	_check(
		effect.to_dict()["restrictions"] == ["movement", "ranged"],
		"restriction serialization uses canonical capability order",
	)


func _init() -> void:
	_test_restriction_serialization_canonicalizes_noncanonical_input()
	_test_independence_matrix()
	_test_composition_and_lifecycle()
	_test_model_boundary_and_generic_removal()
	_test_integrated_refusals()
	_test_command_independence()
	print("\n%s" % ("ALL PASS" if failures == 0 else "%d FAILURES" % failures))
	quit(1 if failures else 0)
