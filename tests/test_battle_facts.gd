extends SceneTree

var failures := 0


func _check(condition: bool, label: String) -> void:
	if not condition:
		failures += 1
		print("FAIL: ", label)


func _spec(op: String, life: int) -> Dictionary:
	var a := {
		"id": "alpha", "name": "Scout", "at": [0, 0], "life": 60,
		"attack": 14, "counter_attack": 6, "ranged_attack": 14,
		"defence": 0, "ranged_defence": 0, "ammo": 3, "shooting_range": 6,
		"speed": 6, "stamina": 10, "stamina_base": 10, "morale": 10,
	}
	var b := a.duplicate(true)
	b.id = "beta"
	b.at = [3, 0]
	b.life = life
	return {
		"name": "facts", "profile": "genesis", "seed": 1,
		"death_replacement_load_mode": "permissive",
		"battlefield": {"width": 6, "height": 3, "tiles": []},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 1, "units": [a]},
			{"id": 1, "leader_initiative": 0, "units": [b]},
		],
		"commands": [{"op": op, "unit": "alpha", "target": "beta"}],
	}


func _case(op: String, life: int) -> void:
	var baseline := Scenario.new(_spec(op, life))
	var battle := Scenario.new(_spec(op, life))
	_check(not baseline.battle_facts().ok, "disabled")
	_check(battle.enable_battle_facts() and not battle.enable_battle_facts(), "opt-in once")
	var result := battle.run()
	_check(result == baseline.run(), "unchanged result including log")
	var report := battle.battle_facts()
	_check(report.ok, report.error)
	if not report.ok:
		return
	var a: Dictionary = report.participants.alpha
	var b: Dictionary = report.participants.beta
	_check(a.stamina_spent > 0 and a.stamina_spent == 10 - result.final.alpha.stamina,
		"movement and attack costs")
	_check(b.start_round == 1 and b.end_round == 1, "round boundaries")
	if life == 1:
		var channel := "ranged" if op == "shoot" else "melee"
		_check(a[channel + "_kills"] == 1 and a[channel + "_damage"] == 1,
			"overkill excluded: " + op)
		_check(not b.alive and b.damage_received == 1, "death retained")
	else:
		_check(b.counter_damage > 0 and b.melee_damage == 0
			and b.counter_damage == 60 - result.final.alpha.life
			and a.damage_received == b.counter_damage, "retaliation isolated")
	a.melee_damage = 999
	_check(battle.battle_facts().participants.alpha.melee_damage != 999, "detached")


func _init() -> void:
	_case("attack", 60)
	_case("attack", 1)
	_case("shoot", 1)
	var battle := Scenario.new(_spec("attack", 60))
	_check(battle.enable_battle_facts(), "enabled")
	battle.run()
	var report: Dictionary = battle.battle_facts()
	var alpha_melee: int = int((report["participants"] as Dictionary)["alpha"]["melee_damage"])
	battle.units.alpha.life -= 1
	# Detached projection mutation must never corrupt native accounting: the
	# facts stay authoritative and unchanged (owner decision 3).
	var detached: Dictionary = battle.battle_facts()
	_check(bool(detached["ok"])
		and int((detached["participants"] as Dictionary)["alpha"]["melee_damage"]) == alpha_melee,
		"detached projection mutation leaves native accounting unchanged")
	print("battle facts failures: ", failures)
	quit(int(failures > 0))
