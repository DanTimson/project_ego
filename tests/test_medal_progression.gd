extends SceneTree

const Profile = preload("res://core/progression/documented_profile.gd")
const Medals = preload("res://core/progression/medal_progression.gd")
var failures := 0


func check(condition: bool, label: String) -> void:
	if not condition:
		push_error(label)
		failures += 1


func _init() -> void:
	var profile := Profile.new()
	var strict := Profile.new()
	profile.configure(Profile.defaults())
	strict.configure(Profile.defaults("strict"))
	var base := {"id": "u", "ordinary": true, "attack": 3, "counter": 2, "max_stamina": 10,
		"gold_upkeep": 1, "medals": [], "medal_history": {}}
	var row := {"id": "u", "alive": true, "counter_damage": 0, "counter_kills": 0}
	for field in Profile.DEFAULT_WEIGHTS:
		row[field] = 0
	row.melee_damage = 16
	row.stamina_spent = 11
	var seen := {}
	var multi := false
	for key in 2048:
		var unit := base.duplicate(true)
		var result := Medals.apply(profile, true, "a", row, unit, key)
		var first: int = result.draws[0].roll
		seen[first] = true
		check(result.draws[0].bound == 22 and (4 in result.awards) == (first >= 20), "E")
		if result.awards == [4, 5]:
			multi = true
			check(unit.attack == 5 and unit.counter == 5 and unit.max_stamina == 13
				and unit.gold_upkeep == 9, "effects")
			check(not Medals.apply(profile, true, "a", row, unit, key).ok, "duplicate")
			var one := Medals.apply(strict, true, "a", row, base.duplicate(true), key)
			check(one.awards == [4] and one.draws.size() == 1, "strict stops")
	check(multi and seen.has_all([19, 20, 21]), "coverage")
	base.medals = [4, 7, 9]
	check(Medals.apply(strict, true, "b", row, base, 1).draws.is_empty(), "cap")
	base.medals = [4]
	check(not Medals.apply(profile, true, "a", row, base, 1).ok, "repeat")
	row.melee_damage = 15
	row.stamina_spent = 9
	check(Medals.apply(profile, true, "a", row, base, 1).draws.is_empty(), "below")
	row.stamina_spent = 10
	check(not Medals.apply(profile, true, "c", row, base, 1).ok, "ambiguous")
	row.stamina_spent = 9
	row.melee_kills = 1
	check(not Medals.apply(profile, true, "c", row, base, 1).ok, "other candidates")
	_combat(base, row)
	print("Medals failures: ", failures)
	quit(failures)


func _combat(base: Dictionary, row: Dictionary) -> void:
	base.merge({"def": "genesis:unit/1", "hero": false, "life": 5, "max_life": 12,
		"morale": 10, "defence": 1, "ranged_defence": 0, "resist": 1})
	row.merge({"army_start": 6, "army_survivors": 1, "received_melee": 4,
		"received_spell": 3, "received_ranged": 5, "end_morale": 20, "map_bonus": 1})
	row.counter_kills = 4
	row.counter_damage = 10
	row.damage_received = 12
	row.stamina_spent = 10
	var config := Profile.defaults()
	config.resolution = "strict"
	config.lifetime = null
	var all := Profile.new()
	all.configure(config)
	var one := Profile.new()
	config = Profile.defaults("strict")
	config.resolution = "enhanced"
	one.configure(config)
	var bounds := [16, 31, 21, 32, 22, 23, 24, 31, 21]
	var priority := [8, 4, 2, 10, 13, 12, 11, 1, 5]
	var granted := {}
	var multi := false
	for key in 256:
		var unit := base.duplicate(true)
		var result := Medals.battle_awards(all, "d", row, unit, key)
		check(result.candidates == priority, "counter, stamina and damage equality")
		check(result.draws.size() == bounds.size(), "no limits")
		var expected := []
		for i in bounds.size():
			var draw: Dictionary = result.draws[i]
			check(draw.bound == bounds[i], "probability denominator")
			if draw.roll >= [13, 20, 20, 20, 20, 20, 20, 30, 20][i]:
				expected.append(priority[i])
				granted[priority[i]] = true
		check(result.awards == expected and unit.medals == [4] + expected, "allow repeats")
		check(unit.defence == 1 + expected.count(8) + expected.count(2)
			+ 2 * expected.count(12), "stack defence")
		check(unit.life == 5 + 4 * expected.count(2) + 5 * expected.count(10)
			and unit.max_life - unit.life == 7, "preserve wounds")
		check(not Medals.battle_awards(all, "d", row, unit, key).ok
			and unit.medals == [4] + expected, "consumed once")
		if expected.size() >= 3:
			multi = true
			var limited := Medals.battle_awards(one, "d", row, base.duplicate(true), key)
			check(limited.awards == [expected[0]]
				and limited.draws.size() == priority.find(expected[0]) + 1, "stop on first")
	check(granted.has_all(priority) and multi, "combat coverage")
	row.erase("received_melee")
	var partial := Medals.battle_awards(one, "e", row, base, 1)
	check(12 not in partial.candidates and "/12: missing received_melee" in partial.unsupported,
		"unknown incoming split distinct from known zero")
	base.def = "nh-26.0620.f01:unit/1"
	check(not Medals.battle_awards(all, "f", row, base, 1).ok, "no version fallback")
