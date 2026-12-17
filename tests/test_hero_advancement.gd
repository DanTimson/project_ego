extends SceneTree

const Hero = preload("res://core/progression/hero_advancement.gd")


func _initialize() -> void:
	if not (_first() and _route(Hero.BERSERKER) and _route(Hero.ASSASSIN)):
		push_error("Warrior advancement failed")
		quit(1)
		return
	print("PASS Warrior skills and both promotions")
	quit()


func _first() -> bool:
	var unit := Hero.create(0)
	if Hero.apply(unit, Hero.WEAPON):
		return false
	unit.xp += 1
	return (
		Hero.apply(unit, Hero.WEAPON)
		and unit.attack == 7 and unit.counter == 5
		and unit.max_life == 25 and unit.morale == 11
		and not Hero.apply(unit, Hero.WEAPON)
		and Hero.create(19).class_id == Hero.BERSERKER
	)


func _route(branch: String) -> bool:
	var unit := Hero.create(9)
	unit.xp = 50000
	unit.inventory.append("test")
	unit.life -= 4
	var before := unit.duplicate(true)
	if Hero.apply(unit, Hero.ARMOUR) or unit != before:
		return false
	if not Hero.apply(unit, branch) or unit.class_id != branch:
		return false
	if [unit.health, unit.magic, unit.leadership] != [6, 1, 3]:
		return false
	for target in range(11, 31):
		var choices: Array = Hero.offer(unit, {}, 0).choices
		if branch in choices or choices.size() < 2 or not Hero.apply(unit, choices.front()):
			return false
		if target == 20 and unit.class_id != Hero.PROMOTION[branch]:
			return false
	return (
		unit.health == 10 and unit.magic + unit.leadership == 10
		and unit.passives.size() == 2 and unit.inventory == ["test"]
		and unit.max_life - unit.life == 4 and Hero.offer(unit, {}, 0).choices.is_empty()
	)
