extends RefCounted

## Transactional post-battle state. Commands stage a detached copy. Only a
## successful command replaces the run's active queue and roster together.
const Profile = preload("res://core/progression/documented_profile.gd")
const Decisions = preload("res://core/progression/decision_registry.gd")
const Units = preload("res://core/progression/unit_advancement.gd")
const Heroes = preload("res://core/progression/hero_advancement.gd")
const Medals = preload("res://core/progression/medal_progression.gd")
const UnitXP = preload("res://core/progression/unit_threshold.gd")
const HeroXP = preload("res://core/progression/hero_thresholds.gd")
const OWNER := "player"

var decisions: Decisions
var roster: Dictionary
var events: Array = []
var turn := 0
var defeated := false
var _profile: Profile
var _source: String
var _seed: int
var _details := {}
var _battle := ""


func _init(profile: Profile, source: String, seed_value: int, party: Dictionary) -> void:
	_profile = profile
	_source = source
	_seed = seed_value
	roster = party
	decisions = Decisions.new(profile.identity(), source, profile.rules().resolution)


func fork():
	var staged = get_script().new(_profile, _source, _seed, roster.duplicate(true))
	staged.events = events.duplicate()
	staged.turn = turn
	staged.defeated = defeated
	staged._battle = _battle
	staged._details = _details.duplicate(true)
	if not staged.decisions.restore(decisions.snapshot()).ok:
		return null
	return staged


func pending() -> Array:
	var rows := decisions.pending()
	for row in rows:
		row.merge(_details[row.id].duplicate(true))
	return rows


func _submit(unit: Dictionary, kind: String, message: String,
		offer: Dictionary = {}, after := "") -> Dictionary:
	var id := "%s/%s/%s/%d" % [_battle, unit.id, kind, unit.level + 1]
	var row := {"id": id, "owner": OWNER, "battle": _battle, "turn": turn,
		"entity": unit.id, "kind": kind, "notification": offer.is_empty(),
		"revision": (_source + _profile.identity() + id + str(_seed)).sha256_text(),
		"dependencies": [] if after == "" else [after], "deadline": "next_turn",
		"restrictions": ["deploy", "transfer", "dismiss"], "choices": offer.get("choices", [])}
	_details[id] = {"message": message, "labels": offer.get("labels", {})}
	return decisions.submit([row])


func _threshold(unit: Dictionary) -> int:
	if unit.hero:
		return HeroXP.documented_base_xp(unit.level + 1)
	if unit.def.begins_with("nh-"):
		# Provisional final floor; bound the supported NH slice to the 20 rows.
		var n: int = unit.level + 1
		@warning_ignore("integer_division")
		return unit.exp_mod * 5 * n * (n + 3) / 100 if n <= 20 else -1
	return UnitXP.genesis(unit.exp_mod, unit.level + 1)


func _schedule(unit: Dictionary, after := "") -> Dictionary:
	var rules := _profile.rules()
	while unit.life > 0:
		var cost := _threshold(unit)
		if cost < 0 or unit.xp < cost:
			break
		var title := "%s • Level %d" % [unit.name, unit.level + 1]
		var stream := hash([_seed, _battle, unit.id, unit.level, "offer"])
		var offer: Dictionary = Heroes.offer(unit, rules, stream) if unit.hero else (
			Units.offer(unit, rules, stream))
		if not offer.unsupported.is_empty():
			events.append(title + " • unavailable: " + "; ".join(offer.unsupported))
		if not offer.choices.is_empty():
			return _submit(unit, "hero" if unit.hero else "unit", title, offer, after)
		if unit.hero or not offer.unsupported.is_empty() or rules.exhaustion == "defer":
			events.append(title + " deferred; XP retained")
			break
		unit.level += 1
		unit.upgrades.append("")
		events.append(title + " • exhausted, no upgrade")
	return {"ok": true}


func _apply(row: Dictionary, choice: String) -> Dictionary:
	var unit: Dictionary = roster[row.entity]
	var level: int = unit.level
	var applied := Heroes.apply(unit, choice) if unit.hero else Units.apply(unit, choice)
	if not applied or unit.level != level + 1:
		return {"ok": false, "error": "Invalid level or unsupported effect"}
	events.append(_details[row.id].message + ": " + _details[row.id].labels[choice])
	return _schedule(unit, row.id)


func _automatic() -> Dictionary:
	if _profile.rules().unit_choice == "auto":
		for index in range(31 * roster.size()):
			var ready := false
			for row in decisions.pending(OWNER, "unit"):
				if row.blocked != "":
					continue
				var choice := Units.auto_pick(row.choices, hash([_seed, row.id, "auto"]))
				var result := decisions.resolve(row.id, OWNER, row.revision, choice)
				if not result.ok:
					return result
				result = _apply(row, choice)
				if not result.ok:
					return result
				ready = true
				break
			if not ready:
				break
	return {"ok": true}


func choose(id: String, owner: String, revision: String, choice: String) -> Dictionary:
	var result := decisions.resolve(id, owner, revision, choice)
	if result.ok and not result.notification:
		result = _apply(decisions.detail(id), choice)
	return _automatic() if result.ok else result


func _medals(unit: Dictionary, row: Dictionary) -> Dictionary:
	# The expedition pairs only melee definitions (no ranged, magical or
	# secondary damage), and deploys a single ordinary troop plus its hero.
	row.received_melee = row.damage_received
	row.received_ranged = 0
	row.army_start = roster.size()
	row.army_survivors = 1
	var result := Medals.battle_awards(_profile, _battle, row, unit,
		hash([_seed, _battle, unit.id, "medals"]))
	if not result.ok:
		return result
	if not result.awards.is_empty():
		var text := "%s • Medals awarded: %s" % [unit.name, result.awards]
		events.append(text)
		return _submit(unit, "medal", text)
	return {"ok": true}


func finalize(outcome: Dictionary) -> Dictionary:
	if _battle == outcome.battle or not decisions.blockers("next_turn").is_empty():
		return {"ok": false, "error": "Already collected or awaiting decisions"}
	turn += 1
	_battle = outcome.battle
	defeated = outcome.winner != 0
	events.append(_battle + (" • Defeat" if defeated else " • Victory"))
	for unit in roster.values():
		if not outcome.participants.has(unit.id):
			continue
		var row: Dictionary = outcome.participants[unit.id]
		unit.life = row.life
		if not outcome.xp.awards.has(unit.id):
			continue
		var award: Dictionary = outcome.xp.awards[unit.id]
		unit.xp += award.xp
		events.append("%s +%d XP" % [unit.name, award.xp])
		if not unit.hero and unit.ordinary and unit.def.begins_with("genesis:"):
			var medals := _medals(unit, row)
			if not medals.ok:
				return medals
		if not award.deferred:
			var result := _schedule(unit)
			if not result.ok:
				return result
	return _automatic()
