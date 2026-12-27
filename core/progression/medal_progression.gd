extends RefCounted

## Thin facade over native Genesis ordinary survivor medal rules.
const Profile = preload("res://core/progression/documented_profile.gd")
# Public Genesis medal direct-modifier table; authoritative application is native.
const EFFECTS := {
	1: {"attack": 1, "morale": 4, "gold_upkeep": 3},
	2: {"defence": 1, "counter": 1, "life": 4, "max_life": 4, "gold_upkeep": 4},
	8: {"attack": 2, "counter": 2, "defence": 1, "ranged_defence": 1, "resist": 1,
		"gold_upkeep": 10},
	10: {"attack": 2, "counter": 1, "morale": 3, "life": 5, "max_life": 5,
		"gold_upkeep": 10},
	11: {"ranged_defence": 2, "max_stamina": 2, "gold_upkeep": 3},
	12: {"defence": 2, "counter": 1, "gold_upkeep": 4},
	13: {"resist": 2, "morale": 2, "gold_upkeep": 3},
	4: {"attack": 2, "counter": 2, "gold_upkeep": 5},
	5: {"max_stamina": 3, "counter": 1, "gold_upkeep": 3},
}


## Earlier isolated /4 and /5 contract; not the gameplay entry point.
static func apply(profile: Profile, victory: bool, battle: String, row: Dictionary,
		unit: Dictionary, seed_value: int) -> Dictionary:
	var outcome: Dictionary = EgoProgressionRules.new().medals_apply(
		profile.rules(), victory, battle, row, unit, seed_value
	)
	var result: Dictionary = outcome.result
	if bool(result.get("ok", false)):
		var updated: Dictionary = outcome.unit
		for key in updated:
			unit[key] = updated[key]
	return result


## Caller joins a validated victory row with the matching ordinary unit after
## wound accounting, before advancement. Missing optional facts are not zeroes.
static func battle_awards(profile: Profile, battle: String, row: Dictionary,
		unit: Dictionary, seed_value: int) -> Dictionary:
	var outcome: Dictionary = EgoProgressionRules.new().medals_battle_awards(
		profile.rules(), battle, row, unit, seed_value
	)
	var result: Dictionary = outcome.result
	if bool(result.get("ok", false)):
		var updated: Dictionary = outcome.unit
		for key in updated:
			unit[key] = updated[key]
	return result
