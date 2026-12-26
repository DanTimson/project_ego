extends SceneTree

## CX-040 workstream D command preflight and transaction coverage (no fixtures).

var failures: int = 0


func _check(ok: bool, what: String, detail: String = "") -> void:
	print("  %s  %s%s" % ["PASS" if ok else "FAIL", what,
		(" — " + detail) if detail != "" else ""])
	if not ok:
		failures += 1


func _fighter(unit_name: String, at: Array, overrides: Dictionary = {}) -> Dictionary:
	var unit := {
		"name": unit_name, "at": at, "life": 40, "life_base": 40,
		"attack": 9, "ranged_attack": 9, "shooting_range": 5, "ammo": 3,
		"ammo_base": 3, "counter_attack": 0, "defence": 1,
		"ranged_defence": 1, "speed": 3, "movement_remaining": 3,
		"stamina": 10, "stamina_base": 10, "morale": 10,
	}
	unit.merge(overrides, true)
	return unit


func _restriction_status(capability: int, identity: String = "") -> Dictionary:
	var capability_name := Status.capability_name(capability)
	return {
		"id": identity if identity != "" else ("block-" + capability_name),
		"name": "Synthetic %s block" % capability_name,
		"duration": 3, "hostile": true,
		"restrictions": [capability_name],
	}


func _shield_bash() -> Dictionary:
	return {"id": "shield_bash", "source_id": 388, "name": "Synthetic",
		"target": 1, "cost_stamina": 1, "attack_surcharge": true,
		"consumes_action": true, "magnitude": 4, "is_attack": true,
		"damage_scale": 0.0, "excluded_targets": ["Бестелесный"]}


func _scenario(actor_override: Dictionary = {}, target_override: Dictionary = {},
		width: int = 5, height: int = 3, rng: Variant = null,
		with_action: bool = false, actor_restrictions: Array = []) -> Scenario:
	var actor := _fighter("actor", [0, 0], actor_override)
	if not actor_restrictions.is_empty():
		var statuses: Array = []
		for capability in actor_restrictions:
			statuses.append(_restriction_status(int(capability)))
		actor["statuses"] = statuses
	var spec := {
		"name": "cx040 command", "profile": "native", "seed": 5,
		"battlefield": {"width": width, "height": height},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
				actor,
				_fighter("ally", [0, 1]),
			]},
			{"id": 1, "leader_initiative": 1, "units": [
				_fighter("target", [2, 0], target_override),
			]},
		], "commands": [],
	}
	if with_action:
		spec["actions"] = [_shield_bash()]
	return Scenario.new(spec, rng)


func _provider() -> ScenarioContentProvider:
	var definitions: Dictionary = {}
	for source in [21, 37, 56, 65]:
		definitions["balance_mod:unit/%d" % source] = {
			"name": "modified-%d" % source, "at": [0, 0],
			"life": 10, "life_base": 10, "stamina": 10, "stamina_base": 10,
			"morale": 10, "morale_base": 10, "speed": 2,
		}
	return ScenarioContentProvider.new("balance_mod", definitions, "", "", "", {},
		"genesis")


func _halted_scenario() -> Scenario:
	var spec := {
		"name": "halted", "profile": "genesis", "seed": 3,
		"death_replacement_load_mode": "permissive",
		"battlefield": {"width": 2, "height": 1},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 1,
				"units": [{"id": "actor", "name": "actor", "at": [0, 0],
					"attack": 100, "counter_attack": 0, "life": 10,
					"stamina": 10, "morale": 10, "speed": 2}]},
			{"id": 1, "leader_initiative": 0,
				"units": [{"id": "victim", "name": "victim", "at": [1, 0],
					"tier": 5, "life": 1, "counter_attack": 0,
					"stamina": 10, "morale": 10, "speed": 1,
					"statuses": [{"id": "replacement-bearing", "modifiers": [{
						"ability": GenesisDeathReplacementResolver.GENESIS_REPLACEMENT_MARKER,
						"handler": "noop"}]}]}]},
		], "commands": [],
	}
	return Scenario.new(spec, null, _provider())


func _start(sc: Scenario) -> void:
	sc.begin_battle()


func _snapshot(sc: Scenario) -> Array:
	var out: Array = []
	var names: Array = sc.units.keys()
	names.sort()
	for unit_name in names:
		var unit: Combatant = sc.units[unit_name]
		out.append([unit.alive, unit.life, unit.stamina, unit.ammo,
			unit.action_spent, unit.movement_remaining, unit.steps_this_round,
			unit.resting, unit.forced_rest,
			sc.unit_position_offset(unit), sc.field.occupant_token(
				Battlefield.offset_to_axial(sc.unit_position_offset(unit).x,
					sc.unit_position_offset(unit).y))])
	out.append([sc.state.round_number, sc.state.active_side])
	return out


func _query_reason(sc: Scenario, command: Dictionary) -> String:
	var result := sc.query_command(command)
	return String(result["reason"]) if not bool(result["accepted"]) else ""


func _preflight_queries() -> void:
	print("\n[1] native preflight query priority and branches")
	var sc := _scenario()
	_start(sc)
	var before := _snapshot(sc)
	_check(bool(sc.query_command(
		{"op": "move", "unit": "actor", "to": [1, 0]})["accepted"]),
		"legal move query accepted")
	_check(_snapshot(sc) == before, "move query mutates nothing")
	_check(_query_reason(sc, {"op": "teleport", "unit": "actor"})
		== "unknown command 'teleport'", "unknown command")
	_check(_query_reason(sc, {"op": "move", "unit": "ghost", "to": [0, 1]})
		== "unknown unit 'ghost'", "unknown unit")
	_check(_query_reason(sc, {"op": "move", "unit": "actor", "to": [1]})
		== "command.to must be an array of two integers", "malformed destination")
	_check(_query_reason(sc, {"op": "move", "unit": "target", "to": [1, 1]})
		== "target is not in the active side's phase", "inactive-side actor")
	_check(_query_reason(sc, {"op": "move", "unit": "actor", "to": [0, 1]})
		== "actor cannot reach 0,1", "occupied destination refused")
	_check(bool(sc.query_command({"op": "end_phase"})["accepted"]),
		"end_phase query accepted")
	_check(bool(sc.query_command({"op": "rest", "unit": "actor"})["accepted"]),
		"rest query accepted")
	_check(bool(sc.query_command({"op": "attack", "unit": "actor",
		"target": "target"})["accepted"]), "reachable attack query accepted")
	_check(bool(sc.query_command({"op": "shoot", "unit": "actor",
		"target": "target"})["accepted"]), "ranged query accepted")
	_check(_snapshot(sc) == before, "all queries inert")

	var down := _scenario({"alive": false})
	_start(down)
	_check(_query_reason(down, {"op": "move", "unit": "actor", "to": [1, 0]})
		== "actor is down and cannot act", "actor down")
	_check(_query_reason(down, {"op": "attack", "unit": "actor",
		"target": "missing"}) == "actor is down and cannot act",
		"actor-down priority before target checks")

	var spent := _scenario({}, {}, 5, 3, null, false, [Status.Capability.MOVEMENT])
	_start(spent)
	spent.execute_command({"op": "rest", "unit": "actor"})
	_check(_query_reason(spent, {"op": "move", "unit": "actor", "to": [1, 0]})
		== "actor has already acted", "spent priority before restriction")
	_check(_query_reason(spent, {"op": "rest", "unit": "actor"})
		== "actor has already acted", "spent rest refused")

	var restricted := _scenario({}, {}, 5, 3, null, false, [Status.Capability.MOVEMENT])
	_start(restricted)
	_check("cannot perform move: movement restricted by" in _query_reason(
		restricted, {"op": "move", "unit": "actor", "to": [1, 0]}),
		"move restriction")
	_check(bool(restricted.query_command({"op": "attack", "unit": "actor",
		"target": "target"})["accepted"]),
		"move restriction leaves melee query allowed")
	var melee_restricted := _scenario({}, {}, 5, 3, null, false, [Status.Capability.MELEE])
	_start(melee_restricted)
	_check("cannot perform melee: melee restricted by" in _query_reason(
		melee_restricted, {"op": "attack", "unit": "actor", "target": "target"}),
		"melee restriction")
	var ranged_restricted := _scenario({}, {}, 5, 3, null, false, [Status.Capability.RANGED])
	_start(ranged_restricted)
	_check("cannot perform ranged: ranged restricted by" in _query_reason(
		ranged_restricted, {"op": "shoot", "unit": "actor", "target": "target"}),
		"ranged restriction")

	var short := _scenario({"speed": 1})
	_start(short)
	_check(_query_reason(short, {"op": "move", "unit": "actor", "to": [3, 0]})
		== "actor cannot reach 3,0", "insufficient movement refuses")
	var unreachable := _scenario({"speed": 1}, {"at": [4, 0]})
	_start(unreachable)
	_check(_query_reason(unreachable, {"op": "attack", "unit": "actor",
		"target": "target"}) == "actor cannot reach target",
		"unreachable melee approach")


func _target_and_ranged_queries() -> void:
	print("\n[2] target legality and ranged range/ammo branches")
	var sc := _scenario()
	_start(sc)
	_check(_query_reason(sc, {"op": "attack", "unit": "actor",
		"target": "ghost"}) == "unknown target 'ghost'", "attack unknown target")
	_check(_query_reason(sc, {"op": "shoot", "unit": "actor",
		"target": "ghost"}) == "unknown target 'ghost'", "shoot unknown target")
	var down_target := _scenario({}, {"alive": false})
	_start(down_target)
	_check(_query_reason(down_target, {"op": "shoot", "unit": "actor",
		"target": "target"}) == "target is down and cannot be targeted",
		"down target")
	_check(_query_reason(sc, {"op": "attack", "unit": "actor",
		"target": "ally"}) == "ally is on the same side as actor",
		"same-side target")

	var adjacent := _scenario({}, {"at": [1, 0]}, 4, 3)
	_start(adjacent)
	_check("adjacent to actor; choose a non-adjacent ranged target"
		in _query_reason(adjacent, {"op": "shoot", "unit": "actor",
			"target": "target"}), "adjacent ranged refused")
	_check(bool(adjacent.query_command({"op": "attack", "unit": "actor",
		"target": "target"})["accepted"]), "adjacent melee accepted")

	var ranged := _scenario({"shooting_range": 1}, {}, 5, 3)
	_start(ranged)
	_check("target is out of range of actor (2 > 1)" in _query_reason(ranged,
		{"op": "shoot", "unit": "actor", "target": "target"}),
		"out-of-range refusal detail")
	var non_ranged := _scenario({"shooting_range": 0}, {}, 5, 3)
	_start(non_ranged)
	_check(_query_reason(non_ranged, {"op": "shoot", "unit": "actor",
		"target": "target"}) == "actor cannot make ranged attacks",
		"non-ranged attacker refused in query")
	var empty_ammo := _scenario({"ammo": 0}, {}, 5, 3)
	_start(empty_ammo)
	_check(_query_reason(empty_ammo, {"op": "shoot", "unit": "actor",
		"target": "target"}) == "actor is out of ammunition",
		"empty ammunition refused in query")

	var action := _scenario({}, {"at": [1, 0]}, 5, 3, null, true)
	_start(action)
	_check(bool(action.query_command({"op": "action", "unit": "actor",
		"action": "shield_bash", "target": "target"})["accepted"]),
		"adjacent action query accepted")
	var action_restricted := _scenario({}, {"at": [1, 0]}, 5, 3, null, true,
		[Status.Capability.ACTIVATED_ACTION])
	_start(action_restricted)
	_check("activated_action restricted by" in _query_reason(action_restricted,
		{"op": "action", "unit": "actor", "action": "shield_bash",
		"target": "target"}), "action capability restriction")


func _construction_and_halt_flags() -> void:
	print("\n[3] construction and halt gates")
	var invalid := Scenario.new({"name": "bad", "profile": "native", "seed": 0,
		"action_load_mode": "invalid-mode"})
	var query := invalid.query_command({"op": "end_phase"})
	_check(not bool(query["accepted"]) and "scenario construction failed"
		in String(query["reason"]), "construction failure precedes pass")
	var halted := _halted_scenario()
	var session := ManualBattleSession.new(halted)
	session.begin()
	session.issue_command({"op": "attack", "unit": "actor", "target": "victim"})
	query = halted.query_command({"op": "move", "unit": "actor", "to": [1, 0]})
	_check(not bool(query["accepted"]) and
		"battle halted after fatal resolution failure:" in String(query["reason"]),
		"runtime halt refusal")


func _direct_commands_and_transactions() -> void:
	print("\n[4] direct cmd_* paths and native transactions")
	var sc := _scenario()
	_start(sc)
	var actor: Combatant = sc.units["actor"]
	var target: Combatant = sc.units["target"]
	var start := sc.field.find_unit(actor)
	var token := sc.field.occupant_token(start)
	var result := sc.execute_command({"op": "move", "unit": "actor", "to": [1, 0]})
	_check(bool(result["accepted"]) and bool(result["state_changed"]),
		"move executes")
	_check(sc.unit_position_offset(actor) == Vector2i(1, 0)
		and sc.field.occupant_token(Battlefield.offset_to_axial(1, 0)) == token
		and sc.field.occupant_token(start) == 0,
		"move commits space and keeps occupant token")
	_check(actor.movement_remaining == 2 and actor.steps_this_round == 1
		and actor.stamina == 10, "move commits native activation spend")
	_check(sc.log.any(func(line): return "actor moves to" in line),
		"move log preserved")
	_check(sc.rng.calls.is_empty() and sc.rng._streams.is_empty(),
		"move consumes no RNG")

	var before := _snapshot(sc)
	result = sc.execute_command({"op": "move", "unit": "actor", "to": [2, 0]})
	_check(not bool(result["accepted"]) and _snapshot(sc) == before
		and result["events"].is_empty(), "occupied move refused without mutation")
	_check(_query_reason(sc, {"op": "move", "unit": "actor", "to": [2, 0]})
		== "actor cannot reach 2,0", "occupied move query reason")

	var direct := _scenario({}, {}, 5, 3, null, false, [Status.Capability.MOVEMENT])
	_start(direct)
	var direct_result := direct.cmd_move(direct.units["actor"], 1, 0)
	_check(String(direct_result["reason"]) ==
		"actor cannot perform move: movement restricted by Synthetic movement block",
		"direct cmd_move restriction text", String(direct_result["reason"]))
	_check(direct.unit_position_offset(direct.units["actor"]) == Vector2i(0, 0),
		"direct restricted move leaves position")

	var approach := _scenario({}, {}, 5, 3)
	_start(approach)
	var ap_actor: Combatant = approach.units["actor"]
	var ap_target: Combatant = approach.units["target"]
	var target_life := ap_target.life
	var move_result := approach.execute_command(
		{"op": "attack", "unit": "actor", "target": "target"})
	_check(bool(move_result["accepted"]) and bool(move_result["errored"]) == false,
		"attack executes with implicit approach")
	_check(approach.unit_position_offset(ap_actor) == Vector2i(1, 0)
		and ap_actor.movement_remaining == 2
		and ap_target.life < target_life, "approach commits move then strike")
	_check(approach.log.any(func(line): return "actor closes to" in line),
		"approach log preserved")

	var adjacent_attack := _scenario({}, {"at": [1, 0]}, 5, 3)
	_start(adjacent_attack)
	var adjacent_actor: Combatant = adjacent_attack.units["actor"]
	var adjacent_log_size := adjacent_attack.log.size()
	adjacent_attack.cmd_attack(adjacent_actor, adjacent_attack.units["target"])
	_check(adjacent_actor.movement_remaining == 3 and adjacent_actor.steps_this_round == 0
		and adjacent_actor.action_spent, "adjacent attack spends no movement")
	var close_lines := 0
	for index in range(adjacent_log_size, adjacent_attack.log.size()):
		if "closes to" in adjacent_attack.log[index]:
			close_lines += 1
	_check(close_lines == 0, "adjacent attack emits no approach log")

	var unreachable := _scenario({"speed": 1}, {"at": [4, 0]}, 5, 3)
	_start(unreachable)
	var unreachable_before := _snapshot(unreachable)
	var unreachable_result := unreachable.cmd_attack(
		unreachable.units["actor"], unreachable.units["target"])
	_check(String(unreachable_result["reason"]) == "actor cannot reach target"
		and _snapshot(unreachable) == unreachable_before,
		"unreachable direct approach is non-mutating")

	var shoot := _scenario()
	_start(shoot)
	var shooter: Combatant = shoot.units["actor"]
	var shot_target: Combatant = shoot.units["target"]
	var shoot_life := shot_target.life
	var shoot_result := shoot.execute_command(
		{"op": "shoot", "unit": "actor", "target": "target"})
	_check(bool(shoot_result["accepted"]) and shooter.ammo == 2
		and shooter.action_spent and shooter.movement_remaining == 0
		and shot_target.life < shoot_life, "ranged executes and clears capacity")

	var direct_shoot := _scenario({"shooting_range": 0}, {}, 5, 3)
	_start(direct_shoot)
	var zero_range_actor: Combatant = direct_shoot.units["actor"]
	var zero_range_target: Combatant = direct_shoot.units["target"]
	var zero_range_before := _snapshot(direct_shoot)
	var zero_range_result := direct_shoot.cmd_shoot(zero_range_actor, zero_range_target)
	_check(String(zero_range_result["reason"]) == "actor cannot make ranged attacks",
		"direct cmd_shoot refuses zero-range shooter",
		String(zero_range_result["reason"]))
	_check(_snapshot(direct_shoot) == zero_range_before,
		"direct zero-range shot mutates nothing")
	_check(_query_reason(direct_shoot, {"op": "shoot", "unit": "actor",
		"target": "target"}) == "actor cannot make ranged attacks",
		"query keeps positive-range gate")

	var rest := _scenario({"stamina": 4}, {}, 5, 3)
	_start(rest)
	var rest_actor: Combatant = rest.units["actor"]
	rest.cmd_rest(rest_actor)
	_check(rest.log.back() == "actor rests (stamina 6)"
		and rest_actor.action_spent and rest_actor.resting
		and rest_actor.movement_remaining == 0, "rest executes via native transaction")
	var rest_result := rest.cmd_rest(rest_actor)
	_check(String(rest_result["reason"]) == "actor has already acted",
		"direct rest spent refusal")

	var stale := Battlefield.new(3, 3)
	var stale_unit := Combatant.new()
	var stale_actor := Battlefield.offset_to_axial(0, 0)
	var stale_goal := Battlefield.offset_to_axial(1, 0)
	_check(stale.place(stale_unit, stale_actor), "stale transaction setup")
	var stale_token := stale.occupant_token(stale_actor)
	var stale_activation: EgoActivation = stale_unit._native
	stale_activation.set_movement_remaining(2)
	var stale_reply: Dictionary = EgoCommand.execute_move(
		stale._native, stale_activation, stale_actor, stale_goal,
		stale_token + 13, false, false)
	_check(not bool(stale_reply.get("ok", true))
		and String(stale_reply.get("error", "")) == "InvalidRequest",
		"stale token is rejected as invariant error")
	_check(stale.occupant_token(stale_actor) == stale_token
		and stale.occupant_token(stale_goal) == 0
		and stale_activation.get_movement_remaining() == 2,
		"stale token rejection is atomic")
	var commit_reply: Dictionary = EgoCommand.execute_move(
		stale._native, stale_activation, stale_actor, stale_goal,
		stale_token, false, false)
	_check(bool(commit_reply.get("ok", false))
		and int(commit_reply["value"]["status"]) == 1
		and stale.occupant_token(stale_goal) == stale_token
		and stale_activation.get_movement_remaining() == 1,
		"native move transaction commits atomically")
	var refused_reply: Dictionary = EgoCommand.execute_move(
		stale._native, stale_activation, stale_goal, stale_goal,
		stale_token, false, false)
	_check(bool(refused_reply.get("ok", false))
		and int(refused_reply["value"]["status"]) == 0
		and int(refused_reply["value"]["reason"]) == 15,
		"native move refusal is structured")


func _initialize() -> void:
	_preflight_queries()
	_target_and_ranged_queries()
	_construction_and_halt_flags()
	_direct_commands_and_transactions()
	print("\nCX040_COMMAND_%s (%d failures)" % [
		"PASS" if failures == 0 else "FAIL", failures])
	quit(0 if failures == 0 else 1)
