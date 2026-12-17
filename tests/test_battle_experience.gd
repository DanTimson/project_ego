extends SceneTree

const Profile = preload("res://core/progression/documented_profile.gd")
const XP = preload("res://core/progression/battle_experience.gd")
var failures := 0


func check(condition: bool, label: String) -> void:
	if not condition:
		push_error(label)
		failures += 1


func _init() -> void:
	var profile := Profile.new()
	var settings := Profile.defaults()
	check(profile.configure(settings), "default")
	var key := profile.identity()
	settings.weights.healing = 0
	profile.rules().weights.healing = 1
	check(profile.identity() == key and not profile.configure(settings), "immutable")
	var strict := Profile.defaults("strict")
	check(Profile.valid(strict), "strict")
	strict.per_battle = null
	check(not Profile.valid(strict), "strict limits")
	for bad in [-1, 0.1, true, "3"]:
		settings.lifetime = bad
		check(not Profile.valid(settings), "invalid limit")
	var enemies := [{"hero": true, "level": 4},
		{"hero": false, "level": 2, "base_xp": 50, "summoned": true}]
	var unit := {"hero": false, "summoned": false, "alive": true, "rounds": 1}
	for field in Profile.DEFAULT_WEIGHTS:
		unit[field] = 0
	var hero := unit.duplicate()
	hero.merge({"hero": true, "army_bonus": 20, "personal_bonus": 50, "rounds": 3}, true)
	hero.melee_damage = 1
	var army := {"h": hero, "u": unit}
	var result := XP.distribute(profile, true, enemies, army)
	# 120 pool; direct 54; h gets 3/4 of 84, u gets 1/4.
	check(result.awards.h.xp == 117 and result.awards.u.xp == 21, "bonus and shares")
	hero.alive = false
	result = XP.distribute(profile, true, enemies, army)
	check(result.awards.h == {"xp": 97, "deferred": true} and result.awards.u.xp == 17
		and result.unallocated == result.denominator, "dead hero; floor final only")
	check(XP.distribute(profile, false, enemies, army).awards.is_empty(), "defeat")
	var dead := unit.duplicate()
	dead.alive = false
	var summon := unit.duplicate()
	summon.summoned = true
	army = {"u": unit, "d": dead, "s": summon}
	result = XP.distribute(profile, true, enemies, army)
	check(result.awards.size() == 1 and result.awards.u.xp == 33
		and result.lost * 3 == result.denominator * 200, "lost shares")
	for field in Profile.DEFAULT_WEIGHTS:
		unit[field] = 1
	result = XP.distribute(profile, true, enemies, army)
	check(result.activity.u == 41 and result.awards.u.xp == 70, "activity vector")
	unit.erase("healing")
	check(not XP.distribute(profile, true, enemies, army).ok, "missing activity")
	var alternate := Profile.new()
	settings.lifetime = 0
	settings.base = 0
	dead.rounds = 0
	check(alternate.configure(settings) and alternate.identity() != key, "variant")
	result = XP.distribute(alternate, true, enemies, {"d": dead})
	check(result.unallocated == 100 * result.denominator, "empty denominators")
	print("Battle experience failures: ", failures)
	quit(failures)
