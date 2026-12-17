extends RefCounted

## STATED mechanics.html#8. Denominator shared across all three components;
## bounds below keep the largest product <= 4e18 even with both hero bonuses.
const Profile = preload("res://core/progression/documented_profile.gd")


static func distribute(profile: Profile, victory: bool, enemies: Array,
		army: Dictionary) -> Dictionary:
	var rules := profile.rules()
	if rules.is_empty():
		return {"ok": false, "error": "no documented profile"}
	if not victory:
		return {"ok": true, "awards": {}, "reason": "not the winning army"}
	var tenths := _pool(enemies)
	var totals := _activities(army, rules)
	if tenths < 0 or totals.is_empty():
		return {"ok": false, "error": "unsupported XP input, missing facts or range exceeded"}
	var pool: int = tenths * (100 + totals.bonus)
	var direct: int = 0 if totals.hero == "" else rules.direct_percent
	var duration: int = (100 - direct) * rules.duration_percent
	var activity: int = (100 - direct) * (100 - rules.duration_percent)
	var turns: int = maxi(1, totals.turns)
	var rating: int = maxi(1, totals.rating)
	var denominator := 1000 * 10000 * turns * rating
	var available: int = pool * (10000 + direct * totals.personal) * turns * rating
	var awards := {}
	var lost := 0
	for id in army:
		var unit: Dictionary = army[id]
		var share: int = duration * unit.rounds * rating + activity * totals.scores[id] * turns
		if unit.hero:
			share += direct * (100 + totals.personal) * turns * rating
		elif not unit.alive or unit.summoned:
			lost += pool * share
			continue
		@warning_ignore("integer_division")
		var amount := pool * share / denominator
		available -= amount * denominator
		awards[id] = {"xp": amount, "deferred": not unit.alive}
	return {"ok": true, "awards": awards, "config": profile.identity(),
		"pool_thousandths": pool, "denominator": denominator, "lost": lost,
		"unallocated": available - lost, "activity": totals.scores}


static func _bounded(row: Dictionary, key: String, maximum: int) -> bool:
	return row.get(key) is int and row[key] >= 0 and row[key] <= maximum


static func _pool(enemies: Array) -> int:
	var amount := 0
	var seen_hero := false
	for enemy in enemies:
		if not enemy is Dictionary or not enemy.get("hero") is bool \
				or not _bounded(enemy, "level", 30):
			return -1
		if enemy.hero and not seen_hero:
			seen_hero = true
			amount += 100 * enemy.level
		elif not enemy.hero and _bounded(enemy, "base_xp", 1000):
			amount += enemy.base_xp * (10 + enemy.level)
		else:
			return -1
		if amount > 10000:
			return -1
	return amount


static func _activities(army: Dictionary, rules: Dictionary) -> Dictionary:
	var totals := {"turns": 0, "rating": 0, "scores": {},
		"hero": "", "bonus": 0, "personal": 0}
	for id in army:
		var unit: Variant = army[id]
		if not id is String or id.is_empty() or not unit is Dictionary \
				or not _bounded(unit, "rounds", 1000) or not unit.get("alive") is bool \
				or not unit.get("summoned") is bool or not unit.get("hero") is bool:
			return {}
		if unit.hero:
			if totals.hero != "" or unit.summoned or not _bounded(unit, "army_bonus", 100) \
					or not _bounded(unit, "personal_bonus", 100):
				return {}
			totals.hero = id
			totals.bonus = unit.army_bonus if unit.alive else 0
			totals.personal = unit.personal_bonus
		var score: int = rules.base
		for key in rules.weights:
			if not _bounded(unit, key, 100000):
				return {}
			score += unit[key] * rules.weights[key]
		totals.scores[id] = score
		totals.turns += unit.rounds
		totals.rating += score
		if totals.turns > 1000 or totals.rating > 100000:
			return {}
	return totals


## NH 26.0620.f01 mechanics #xp: without a hero, summons, fleeing or rebirth,
## ordinary sub-cap troops use the same pool, durations and activity arithmetic.
static func nh_ordinary(profile: Profile, outcome: Dictionary) -> Dictionary:
	var army := {}
	var enemies := []
	for row in outcome.participants.values():
		if row.hero or row.summoned or row.level >= 30 or not row.def.begins_with("nh-26.0620.f01:"):
			return {"ok": false, "error": "Outside ordinary NH XP scope"}
		if row.side == 1:
			enemies.append(row)
		else:
			var unit: Dictionary = row.duplicate()
			unit.melee_damage += row.counter_damage
			unit.melee_kills += row.counter_kills
			army[row.id] = unit
	var payout := distribute(profile, outcome.winner == 0, enemies, army)
	payout.policy = "nh-26.0620.f01/ordinary"
	return payout
