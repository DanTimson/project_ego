extends RefCounted

## Genesis §11 ordinary survivor subset. See CX036_A1_MEDALPLAY.md.
const Profile = preload("res://core/progression/documented_profile.gd")
# Genesis medal.var direct modifiers and upkeep. Life preserves missing HP.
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


static func _bounded(data: Dictionary, keys: Array) -> bool:
	for key in keys:
		if not data.get(key) is int or data[key] < 0 or data[key] > 1000000000:
			return false
	return true


static func _validate(row: Dictionary, unit: Dictionary, isolated := true) -> String:
	if unit.get("ordinary") != true or row.get("alive") != true or not row.get("id") is String \
			or row.id.is_empty() or row.id != unit.get("id"):
		return "expected ordinary surviving participant"
	if not _bounded(unit, ["attack", "counter", "gold_upkeep", "max_stamina"]) \
			or not _bounded(row, ["melee_damage", "stamina_spent", "damage_received"]) \
			or not unit.get("medals") is Array or not unit.get("medal_history") is Dictionary:
		return "invalid medal inputs"
	for medal in unit.medals:
		if not medal is int or medal < 1 or medal > 15:
			return "unknown Genesis medal"
	if not isolated:
		return _validate_combat(row, unit)
	for field in ["melee_kills", "counter_kills", "ranged_kills", "healing",
			"counter_damage", "ranged_damage", "casting_stamina"]:
		if not row.get(field) is int or row[field] != 0:
			return "unsupported or missing: " + field
	if row.stamina_spent == unit.max_stamina:
		return "unresolved stamina equality"
	return ""


## Earlier isolated /4 and /5 contract; not the gameplay entry point.
static func apply(profile: Profile, victory: bool, battle: String, row: Dictionary,
		unit: Dictionary, seed_value: int) -> Dictionary:
	var rules := profile.rules()
	if not victory or rules.is_empty() or battle.is_empty():
		return {"ok": false, "error": "expected configured victory"}
	var error := _validate(row, unit)
	if not error.is_empty():
		return {"ok": false, "error": error}
	if unit.medal_history.has(battle):
		return {"ok": false, "error": "already processed"}
	var excess := {
		4: row.melee_damage - 3 * (unit.attack + unit.counter),
		5: row.stamina_spent - unit.max_stamina,
	}
	var nominees := {}
	for medal in [4, 5]:
		if excess[medal] > 0:
			nominees[medal] = 21 + excess[medal]
	return _resolve(rules, battle, unit, seed_value, nominees, true)


static func _validate_combat(row: Dictionary, unit: Dictionary) -> String:
	if not unit.get("def") is String or not unit.def.begins_with("genesis:unit/") \
			or unit.get("hero") != false or row.get("summoned", false) != false:
		return "expected ordinary Genesis unit"
	if not _bounded(unit, ["life", "max_life", "defence", "ranged_defence", "resist", "morale"]) \
			or unit.life == 0 or unit.life > unit.max_life:
		return "invalid medal stats"
	if not _bounded(row, ["melee_kills", "counter_kills", "ranged_kills", "counter_damage"]):
		return "missing or invalid medal counters"
	for key in ["received_spell", "received_melee", "received_ranged", "army_start",
			"army_survivors", "end_morale", "map_bonus"]:
		if row.has(key) and not _bounded(row, [key]):
			return "invalid medal fact: " + key
	if row.get("received_spell", 0) + row.get("received_melee", 0) + row.get(
			"received_ranged", 0) > row.damage_received:
		return "invalid damage totals"
	return ""


## Caller joins a validated victory row with the matching ordinary unit after
## wound accounting, before advancement. Missing optional facts are not zeroes.
static func battle_awards(profile: Profile, battle: String, row: Dictionary,
		unit: Dictionary, seed_value: int) -> Dictionary:
	var rules := profile.rules()
	if rules.is_empty() or battle.is_empty():
		return {"ok": false, "error": "expected configured victory"}
	var error := _validate(row, unit, false)
	if not error.is_empty():
		return {"ok": false, "error": error}
	if unit.medal_history.has(battle):
		return {"ok": false, "error": "already processed"}
	var unsupported: Array[String] = [
		"/7 /3 /15: special shot effects unsupported",
		"/9: healer ability and gem upkeep unsupported",
		"/6: tavern only", "/14: spellbook attribution and gem upkeep unsupported",
	]
	var nominees := _nominate(row, unit, unsupported)
	return _resolve(rules, battle, unit, seed_value, nominees, false, unsupported)


# Ordered medal ID -> exclusive draw bound. Genesis mechanics 11, detailed
# inequalities over summaries; optional splits include retaliation in melee.
static func _nominate(row: Dictionary, unit: Dictionary, unsupported: Array[String]) -> Dictionary:
	var melee: int = row.melee_kills + row.counter_kills
	var kills: int = melee + row.ranged_kills
	var taken: int = row.damage_received
	var nominees := {}
	if kills >= 5 and 3 * taken >= 2 * unit.max_life:
		nominees[8] = 11 + kills
	var excess: int = row.melee_damage + row.counter_damage - 3 * (unit.attack + unit.counter)
	if excess > 0:
		nominees[4] = 21 + excess
	if taken >= unit.max_life and kills > 0:
		nominees[2] = 21 + taken - unit.max_life
	if not row.has_all(["army_start", "army_survivors"]) or row.army_survivors == 0:
		unsupported.append("/10: missing army counts or no ordinary survivors")
	elif kills > 0 and row.army_start >= 6 * row.army_survivors:
		nominees[10] = 21 + row.army_start + kills
	@warning_ignore("integer_division")
	var half: int = unit.life / 2
	var channels := {13: "received_spell", 12: "received_melee", 11: "received_ranged"}
	for id in channels:
		var key: String = channels[id]
		if not row.has(key):
			unsupported.append("/%d: missing %s" % [id, key])
		elif row[key] > half and (melee if id == 12 else kills) > 0:
			nominees[id] = 21 + row[key] - half
	if not row.has_all(["end_morale", "map_bonus"]):
		unsupported.append("/1: missing final morale or map bonus")
	else:
		var gain: int = row.end_morale - unit.morale
		if 2 * gain - row.map_bonus > 10 and kills > 0:
			nominees[1] = 21 + gain
	if row.stamina_spent >= unit.max_stamina:
		nominees[5] = 21 + row.stamina_spent - unit.max_stamina
	return nominees


static func _resolve(rules: Dictionary, battle: String, unit: Dictionary, seed_value: int,
		nominees: Dictionary, isolated: bool, unsupported: Array[String] = []) -> Dictionary:
	var result := {"ok": true, "candidates": nominees.keys(), "draws": [], "awards": []}
	if not isolated:
		result.unsupported = unsupported
	var rng := RandomNumberGenerator.new()
	rng.seed = JSON.stringify(["medals", seed_value, battle, unit.id]).hash()
	for medal in result.candidates:
		var count: int = result.awards.size()
		if rules.per_battle != null and count >= rules.per_battle:
			break
		if rules.lifetime != null and unit.medals.size() + count >= rules.lifetime:
			break
		if isolated and medal in unit.medals:
			return {"ok": false, "error": "repeat eligibility unresolved"}
		var bound: int = nominees[medal]
		if bound > 2147483647:
			return {"ok": false, "error": "unsupported medal RNG bound"}
		var roll := rng.randi_range(0, bound - 1)
		result.draws.append({"nominee": medal, "roll": roll, "bound": bound})
		var threshold: int = {8: 13, 1: 30}.get(medal, 20)
		if roll >= threshold:
			result.awards.append(medal)
	for medal in result.awards:
		unit.medals.append(medal)
		for key in EFFECTS[medal]:
			unit[key] += EFFECTS[medal][key]
	unit.medal_history[battle] = result.duplicate(true)
	return result
