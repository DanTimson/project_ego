extends RefCounted

## Thin facade over native Genesis Warrior advancement rules.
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


## Scenario starts are built through the same native level resolver as live decisions.
static func create(level: int) -> Dictionary:
	return EgoProgressionRules.new().heroes_create(level)


static func offer(unit: Dictionary, rules: Dictionary, seed_value: int) -> Dictionary:
	return EgoProgressionRules.new().heroes_offer(unit, rules, seed_value)


static func apply(unit: Dictionary, choice: String) -> bool:
	var result: Dictionary = EgoProgressionRules.new().heroes_apply(unit, choice)
	if not bool(result.get("ok", false)):
		return false
	var updated: Dictionary = result.unit
	for key in updated:
		unit[key] = updated[key]
	return true
