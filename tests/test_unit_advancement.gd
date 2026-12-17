extends SceneTree

const Units = preload("res://core/progression/unit_advancement.gd")


func _initialize() -> void:
	if not _policy() or not _content():
		printerr("FAIL unit advancement")
		quit(1)
		return
	print("PASS unit advancement")
	quit()


func _policy() -> bool:
	var unit := {
		"level": 0, "xp": 99, "upgrades": [], "life": 8, "max_life": 13, "speed": 1,
		"schedule": [[["a", 7], ["a", 3], ["b", 2], ["z", 0]], [["c", 5]]],
		"upgrade_defs": {
			"a": {"once": true, "opcode": 1, "power": 2, "need": 0},
			"b": {"once": true, "opcode": 7, "power": 1, "need": 1},
		},
	}
	var checks := [
		Units._weights(unit, "cumulative", []) == {"a": 10},
		Units._weights(unit, "latest", []) == {"a": 3},
		Units.offer(unit, {}, 5).choices == ["a"],
		not Units.apply(unit, "b"),
		Units.apply(unit, "a"), not Units.apply(unit, "a"),
		unit.life == 10 and unit.max_life == 15,
		Units.offer(unit, {}, 5).choices == ["b"],
		Units.apply(unit, "b"), unit.speed == 2,
		unit.level == 2 and unit.xp == 99 and unit.upgrades == ["a", "b"],
		not Units.apply(unit, "c"),
		Units.offer(unit, {}, 5).unsupported.size() == 1,
		Units.offer(unit, {}, 5).choices.is_empty(),
	]
	unit.schedule.clear()
	var empty := Units.offer(unit, {}, 5)
	return empty.choices.is_empty() and empty.unsupported.is_empty() and not checks.has(false)


func _content() -> bool:
	for snapshot in Units.ROOTS:
		if not FileAccess.file_exists(Units.ROOTS[snapshot] + "unit.json"):
			continue
		var unit := Units.load_unit(snapshot, 1)
		if unit.is_empty() or unit.exp_mod != (70 if snapshot == "genesis" else 35):
			return false
		var choices: Array = Units.offer(unit, {}, 17).choices
		if choices.size() != 2 or choices[0] == choices[1]:
			return false
		var picked := Units.auto_pick(choices, 7)
		if picked != Units.auto_pick(Units.offer(unit, {}, 17).choices, 7):
			return false
		if not picked.begins_with(snapshot + ":unit_upg/") or not Units.apply(unit, picked):
			return false
		if unit.level != 1 or unit.life + unit.counter + unit.max_stamina + unit.morale <= 41:
			return false
	return true
