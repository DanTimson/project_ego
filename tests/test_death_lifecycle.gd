extends SceneTree

## CX-011 tactical death lifecycle distinguishing vectors.

var failures := 0


func _check(ok: bool, what: String) -> void:
	print("  %s  %s" % ["PASS" if ok else "FAIL", what])
	if not ok:
		failures += 1


func _upkeep_unit(unit_id: String, at: Array, battle_owned: bool = false) -> Dictionary:
	return {
		"id": unit_id, "name": unit_id, "at": at,
		"life": 1, "life_base": 1, "stamina": 1, "morale": 5,
		"speed": 1, "battle_owned": battle_owned,
		"auras": [{
			"id": "self-drain-" + unit_id, "scope": "SELF",
			"affects": "ALLY", "stacking": "MAXIMUM", "tick": {"life": -1},
		}],
	}


func _death_started_count(lines: Array[String], unit_id: String) -> int:
	var count := 0
	for line in lines:
		if "%s death_started" % unit_id in line:
			count += 1
	return count


func _test_upkeep_fatal_transition_is_single() -> void:
	print("\n[8] upkeep resolves only a new living-to-dead transition")
	var spec := {
		"name": "upkeep fatal transition", "profile": "native", "seed": 1,
		"battlefield": {"width": 5, "height": 5, "tiles": []},
		"sides": [
			{"id": 0, "is_attacker": true, "units": [
				_upkeep_unit("owned", [0, 0], true),
				_upkeep_unit("persistent", [2, 2]),
				{"id": "ally", "name": "ally", "at": [1, 2], "life": 10,
					"stamina": 1, "morale": 5, "speed": 1},
			]},
			{"id": 1, "units": [
				{"id": "enemy", "name": "enemy", "at": [4, 4], "life": 10,
					"stamina": 1, "morale": 5, "speed": 1},
			]},
		], "commands": [],
	}
	var scenario := Scenario.new(spec)
	_check(scenario.begin_battle().ok, "lifecycle battle begins")
	# Advance one full round to trigger the native aura upkeep (a full round
	# boundary is the only production path that applies aura upkeep).
	scenario.execute_command({"op": "end_phase"})
	scenario.execute_command({"op": "end_phase"})
	var persistent: Combatant = scenario.units["persistent"]
	var owned: Combatant = scenario.units["owned"]
	var ally: Combatant = scenario.units["ally"]
	_check(_death_started_count(scenario.log, "persistent") == 1
		and _death_started_count(scenario.log, "owned") == 1,
		"each newly fatal upkeep transition resolves exactly once")
	_check(ally.morale == 4, "adjacent death morale changes once")
	_check(scenario.state.sides[0].units.has(persistent)
		and not persistent.alive and not scenario.field.has_unit(persistent),
		"persistent dead record remains nonliving and nonoccupying")
	_check(not scenario.state.sides[0].units.has(owned) and owned.discarded,
		"battle-owned removal does not skip the following persistent unit")

	scenario.execute_command({"op": "end_phase"})
	scenario.execute_command({"op": "end_phase"})
	_check(_death_started_count(scenario.log, "persistent") == 1
		and _death_started_count(scenario.log, "owned") == 1,
		"later upkeep does not reopen either finalized fatal event")
	_check(ally.morale == 4 and not persistent.alive
		and not scenario.field.has_unit(persistent),
		"later upkeep preserves morale and nonliving occupancy state")


func _init() -> void:
	# Direct lifecycle vectors now run in cx042_rules::death_lifecycle_vectors.
	_test_upkeep_fatal_transition_is_single()
	print("\n%s" % ("ALL PASS" if failures == 0 else "%d FAILURES" % failures))
	quit(1 if failures > 0 else 0)
