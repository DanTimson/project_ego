extends RefCounted
## Provisional policies and bounded stat overlay: reference/CX036_A1_UNITLEVEL.md.

const NH := "nh-26.0620.f01"
const ROOTS := {
	"genesis": "res://.local/content/genesis-1.05.2/var/",
	NH: "res://.local/cx036/nh-26.0620.f01/var/",
}
const PINS := {
	"genesis": [
		"80b0095049ae49313af0683dc683e155b02d3193378769c2f22972005199d137",
		"6f48f1592e8646d904bd325d3207058e4a8f0a7c6862638649ab649323041b3d",
	],
	NH: [
		"c4a8b2846555826179a9b3651e1599f6c8cb0bc1efe44c3d5b75411608f441e5",
		"c3e01710a7e3f1e56441ee0181681e95c5b560563d1972e6f59f1ed555703161",
	],
}
const STATS := [
	"", "max_life", "attack", "counter", "defence", "ranged_defence", "resist", "speed",
	"ranged_attack", "shooting_range", "ammo", "max_stamina", "morale",
]
const FIELDS := {
	"life": "Life", "attack": "Attack", "counter": "CounterAttack", "defence": "Defence",
	"ranged_defence": "RangedDefence", "resist": "Resist", "speed": "Speed",
	"ranged_attack": "RangedAttack", "shooting_range": "ShootingRange", "ammo": "Ammo",
	"max_stamina": "Stamina", "morale": "Morale", "gold_upkeep": "GoldPayment",
	"base_xp": "Exp", "exp_mod": "ExpMod",
}


static func _records(snapshot: String, upgrades: bool) -> Array:
	var path: String = ROOTS[snapshot] + ("unit_upg.json" if upgrades else "unit.json")
	var pin: String = PINS[snapshot][int(upgrades)]
	if not FileAccess.file_exists(path) or FileAccess.get_sha256(path) != pin:
		return []
	var data = JSON.parse_string(FileAccess.get_file_as_string(path))
	return data if snapshot == NH else data.records


static func _fields(snapshot: String, record: Dictionary) -> Dictionary:
	if snapshot != NH:
		return record
	var row := {}
	for entry in record.entries:
		if not entry.has("key"):
			continue
		# Don't flatten multi-effect upgrades to the first or last modifier.
		if row.has(entry.key):
			row[entry.key] = "multiple"
		else:
			row[entry.key] = entry.value.trim_suffix(";")
	return row


static func _nh_pairs(text: String) -> Array:
	var pairs := []
	for part in text.trim_prefix("(").trim_suffix(")").split(";"):
		var pair := part.replace(" ", "").split(",")
		if pair.size() != 2 or not pair[0].is_valid_int() or not pair[1].is_valid_int():
			return []
		pairs.append([int(pair[0]), int(pair[1])])
	return pairs


static func _definition(snapshot: String, number: int, row: Dictionary) -> Dictionary:
	# Inspected scalar upgrades only. In particular NH /18 is NOT Genesis /18.
	if number > 35 or number == 26 or (number == 18 and snapshot == NH):
		return {}
	var opcode := int(row["Upg Type"])
	var power := int(row.Quantity)
	if opcode <= 0 or opcode >= STATS.size() or power <= 0 or row.Need != "(0)":
		return {}
	return {"opcode": opcode, "power": power, "once": bool(int(row["Only Once"])), "need": 0}


static func _schedule(unit: Dictionary, snapshot: String, row: Dictionary) -> bool:
	var upgrades := _records(snapshot, true)
	if upgrades.is_empty():
		return false
	for level in range(1, 21):
		var raw = row["Lvl %02d upgrades" % level]
		var pairs: Array = _nh_pairs(raw) if snapshot == NH else raw
		if pairs.is_empty():
			return false
		var options := []
		for pair in pairs:
			var number := int(pair[0])
			if number == 0 or pair[1] <= 0:
				continue
			var key := "%s:unit_upg/%d" % [snapshot, number]
			options.append([key, int(pair[1])])
			var index := number + int(snapshot == NH)
			if index < upgrades.size() and upgrades[index].index == number:
				var data := _fields(snapshot, upgrades[index])
				unit.upgrade_defs[key] = _definition(snapshot, number, data)
		unit.schedule.append(options)
	return true


static func load_unit(snapshot: String, number: int) -> Dictionary:
	if not ROOTS.has(snapshot) or number <= 0:
		return {}
	var records := _records(snapshot, false)
	var index := number + int(snapshot == NH)
	if index >= records.size() or records[index].index != number:
		return {}
	var row := _fields(snapshot, records[index])
	var key := "%s:unit/%d" % [snapshot, number]
	var unit := {
		"id": key, "def": key, "name": row.Name, "hero": false, "ordinary": true,
		"xp": 0, "level": 0, "medals": [], "medal_history": {}, "upgrades": [],
		"schedule": [], "upgrade_defs": {},
	}
	for stat in FIELDS:
		unit[stat] = int(row[FIELDS[stat]])
	unit.max_life = unit.life
	return unit if unit.exp_mod > 0 and _schedule(unit, snapshot, row) else {}


static func _eligible(unit: Dictionary, key: String, unsupported: Array) -> bool:
	var effect: Dictionary = unit.upgrade_defs.get(key, {})
	if effect.is_empty():
		unsupported.append(key + ": outside scalar upgrade subset")
		return false
	if effect.once and unit.upgrades.has(key):
		return false
	if effect.need == 0:
		return true
	for earlier in unit.upgrades:
		if unit.upgrade_defs[earlier].opcode == effect.need:
			return true
	return false


static func _weights(unit: Dictionary, policy: String, unsupported: Array) -> Dictionary:
	var pool := {}
	for i in mini(unit.level + 1, unit.schedule.size()):
		for pair in unit.schedule[i]:
			if pair[1] > 0:
				var prior: int = pool.get(pair[0], 0) if policy == "cumulative" else 0
				pool[pair[0]] = prior + pair[1]
	for key in pool.keys():
		if not _eligible(unit, key, unsupported):
			pool.erase(key)
	return pool


static func _draw(weights: Dictionary, rng: RandomNumberGenerator) -> String:
	var total := 0
	for key in weights:
		total += weights[key]
	var roll := rng.randi_range(0, total - 1)
	for key in weights:
		roll -= weights[key]
		if roll < 0:
			return key
	return ""


static func offer(unit: Dictionary, rules: Dictionary, seed_value: int) -> Dictionary:
	var result := {"choices": [], "labels": {}, "unsupported": []}
	var pool := _weights(unit, rules.get("weighting", "cumulative"), result.unsupported)
	var rng := RandomNumberGenerator.new()
	rng.seed = hash("unit.offer:%d" % seed_value)
	while result.choices.size() < 2 and not pool.is_empty():
		var key := _draw(pool, rng)
		pool.erase(key)
		result.choices.append(key)
		var effect: Dictionary = unit.upgrade_defs[key]
		result.labels[key] = "%s +%d" % [STATS[effect.opcode].capitalize(), effect.power]
	return result


static func auto_pick(choices: Array, seed_value: int) -> String:
	var rng := RandomNumberGenerator.new()
	rng.seed = hash("unit.auto:%d" % seed_value)
	return "" if choices.is_empty() else choices[rng.randi_range(0, choices.size() - 1)]


## Caller verifies the XP, cap and membership in the frozen offer.
static func apply(unit: Dictionary, choice: String) -> bool:
	if not _weights(unit, "cumulative", []).has(choice):
		return false
	var effect: Dictionary = unit.upgrade_defs[choice]
	var stat: String = STATS[effect.opcode]
	unit.upgrades.append(choice)
	unit.level += 1
	unit[stat] += effect.power
	if stat == "max_life":
		unit.life += effect.power
	return true
