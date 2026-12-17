extends RefCounted

## Genesis Warrior slice. Authored policies: see CX036_A1_HEROLEVEL.md.
const Thresholds = preload("res://core/progression/hero_thresholds.gd")
const BODY := "genesis:unit/40"
const WARRIOR := "genesis:hero_class/1"
const BERSERKER := "genesis:hero_class/5"
const ASSASSIN := "genesis:hero_class/6"
const CHIEF := "genesis:hero_class/21"
const MASTER := "genesis:hero_class/22"
const PROMOTION := {BERSERKER: CHIEF, ASSASSIN: MASTER}
const TITLES := {
	WARRIOR: "Warrior", BERSERKER: "Berserker", ASSASSIN: "Assassin",
	CHIEF: "Chieftain", MASTER: "Master Assassin",
}
const WEAPON := "genesis:skill/8"
const ARMOUR := "genesis:skill/9"
const BUILD := "genesis:skill/10"
const WILL := "genesis:skill/11"
const SKILLS := {WEAPON: "Arms", ARMOUR: "Guard", BUILD: "Conditioning", WILL: "Will"}
const LIMITS := [
	"Melee subset: no regeneration, conditional talents, spell or recruitment slots.",
	"Other classes and skills unavailable. Class passives are adaptations.",
]


## Scenario starts are built through the same level resolver as live decisions.
static func create(level: int) -> Dictionary:
	if level not in [0, 9, 19]:
		return {}
	var unit := {
		"id": "hero", "def": BODY, "name": TITLES[WARRIOR], "class_id": WARRIOR,
		"level": 0, "xp": Thresholds.documented_base_xp(level + 1) - 1,
		"hero": true, "ordinary": false, "inventory": [], "skills": {}, "passives": [],
		"health": 0, "magic": 0, "leadership": 0,
		"life": 22, "max_life": 22, "attack": 6, "counter": 4, "defence": 0,
		"ranged_attack": 0, "ranged_defence": 0, "resist": 1, "ammo": 0,
		"shooting_range": 0, "max_stamina": 10, "morale": 10, "speed": 2,
		"gold_upkeep": 0, "medals": [], "medal_history": {}, "upgrades": [],
		"exp_mod": 130, "base_xp": 30, "army_bonus": 0, "personal_bonus": 0,
	}
	for previous in level:
		var available: Array = offer(unit, {}, 0).choices
		var pick: String = BERSERKER if previous == 9 else available[previous % available.size()]
		if not apply(unit, pick):
			return {}
	return unit


static func offer(unit: Dictionary, _rules: Dictionary, _seed_value: int) -> Dictionary:
	var choices: Array[String] = []
	var labels := {}
	var result := {"choices": choices, "labels": labels, "unsupported": LIMITS.duplicate()}
	if unit.get("def") != BODY or not unit.get("hero", false):
		return result
	var target: int = unit.level + 1
	var required := Thresholds.documented_base_xp(target)
	if required < 0 or unit.xp < required or unit.life <= 0:
		return result
	if not _valid_branch(unit.level, unit.class_id):
		return result
	var auto := _growth(unit, target)
	var suffix := " / " + _describe(auto)
	if target == 20:
		suffix += " / " + _transition(PROMOTION[unit.class_id]).label
	if target == 10:
		for branch in PROMOTION:
			labels[branch] = _transition(branch).label + suffix
	else:
		var cap := 5 if unit.class_id in [BERSERKER, CHIEF] else 3
		for skill in SKILLS:
			var rank: int = unit.skills.get(skill, 0) + 1
			if rank <= cap:
				var effect := _describe(_skill(skill, rank))
				labels[skill] = "%s %d: %s%s" % [SKILLS[skill], rank, effect, suffix]
		# Keep a meaningful choice when this small catalogue runs short.
		if labels.size() < 2:
			labels["training:stamina"] = "Extra drill: +1 stamina" + suffix
		if labels.size() < 2:
			labels["training:life"] = "Extra drill: +2 life" + suffix
	choices.assign(labels.keys())
	return result


static func apply(unit: Dictionary, choice: String) -> bool:
	if choice not in offer(unit, {}, 0).choices:
		return false
	var target: int = unit.level + 1
	_add(unit, _growth(unit, target))
	if target == 10 or target == 20:
		var branch: String = choice if target == 10 else PROMOTION[unit.class_id]
		var transition := _transition(branch)
		unit.class_id = branch
		unit.name = TITLES[branch]
		unit.passives.append(transition.passive)
		_add(unit, transition.effect)
	if choice in SKILLS:
		var rank: int = unit.skills.get(choice, 0) + 1
		unit.skills[choice] = rank
		_add(unit, _skill(choice, rank))
	elif choice == "training:life":
		_add(unit, {"max_life": 2})
	elif choice == "training:stamina":
		_add(unit, {"max_stamina": 1})
	unit.level = target
	return true


static func _valid_branch(level: int, branch: String) -> bool:
	if level < 10:
		return branch == WARRIOR
	if level < 20:
		return branch in PROMOTION
	return branch in PROMOTION.values()


static func _transition(branch: String) -> Dictionary:
	# Substitute always-on passives for unsupported conditional effects.
	var fury := branch in [BERSERKER, CHIEF]
	var passive := "Fury" if fury else "Riposte"
	var effect := {"attack": 2} if fury else {"counter": 2}
	var label := "%s: %s %s" % [TITLES[branch], passive, _describe(effect)]
	return {"passive": passive, "effect": effect, "label": label}


static func _skill(skill: String, rank: int) -> Dictionary:
	match skill:
		WEAPON:
			return {"attack": 1 if rank in [1, 3] else 2, "counter": 1 if rank < 3 else 2}
		ARMOUR:
			return {"defence": 2 if rank == 5 else 1, "ranged_defence": 2 if rank == 4 else 1}
		BUILD:
			return {"max_life": maxi(2, rank), "max_stamina": 1 if rank < 4 else 2}
		WILL:
			return {"resist": 1, "morale": 1 if rank < 4 else 2}
	return {}


static func _growth(unit: Dictionary, target: int) -> Dictionary:
	if target > 20:
		return {"max_life": 1}
	var hybrid: bool = unit.class_id == ASSASSIN
	if target in [5, 14, 18] or (target == 20 and hybrid):
		return {"magic": 1}
	if target in [3, 7, 9, 12, 16, 19] or (target == 20 and not hybrid):
		return {"leadership": 1}
	var health: int = unit.health + 1
	return {
		"health": 1, "max_life": 3 + floori((health - 1) / 2.0),
		"max_stamina": 1 + floori((health - 1) / 3.0), "morale": 1 if health <= 5 else 2,
	}


static func _add(unit: Dictionary, changes: Dictionary) -> void:
	for stat in changes:
		unit[stat] += changes[stat]
	unit.life += changes.get("max_life", 0)


static func _describe(changes: Dictionary) -> String:
	var parts := PackedStringArray()
	for stat in changes:
		parts.append("+%d %s" % [changes[stat], stat.trim_prefix("max_").replace("_", " ")])
	return ", ".join(parts)
