class_name CampaignEncounter
extends RefCounted

## Owns one tactical lifetime, detached from its source roster snapshot.
## Native encounter authority validates the roster mapping, collects detached
## results and replays finished transcripts; this facade owns the live Scenario
## and its ManualBattleSession projection only.
const Digest = preload("res://core/campaign/campaign_digest.gd")

var session: ManualBattleSession
var _native: EgoEncounter = EgoEncounter.new()
var _mapping: Dictionary = {}
var _opponent_mapping: Dictionary = {}
var _spec: Dictionary = {}
var _member_keys: Dictionary = {}
var _digest := Digest.new()


static func open(source: Dictionary, encounter_id: String, seed_value: int,
		mapping: Dictionary, battlefield: Dictionary, enemies: Array,
		attacker_side: int = 0, side_names: Array = ["Azure", "Crimson"]) -> Dictionary:
	var encounter := CampaignEncounter.new()
	var prepared: Dictionary = encounter._native.prepare_open(
		source, encounter_id, seed_value, mapping, battlefield, enemies,
		attacker_side, side_names, Callable(encounter._digest, "sha256_hex")
	)
	if not bool(prepared.get("ok", false)):
		return {"ok": false, "reason": String(prepared.get("reason", ""))}
	return encounter._build(prepared, mapping, {})


## Both strategic sides share one pinned definition snapshot. Side zero stays
## player-controlled even when side one attacks and receives tie initiative.
static func open_contest(entries: Array, rules: String, encounter_id: String,
		seed_value: int, mappings: Array, battlefield: Dictionary,
		attacker_side: int, side_names: Array = ["Azure", "Crimson"]) -> Dictionary:
	var encounter := CampaignEncounter.new()
	var prepared: Dictionary = encounter._native.prepare_contest(
		entries, rules, encounter_id, seed_value, mappings, battlefield,
		attacker_side, side_names, Callable(encounter._digest, "sha256_hex")
	)
	if not bool(prepared.get("ok", false)):
		return {"ok": false, "reason": String(prepared.get("reason", ""))}
	var mapping: Dictionary = mappings[0] if mappings is Array \
		and mappings.size() == 2 and mappings[0] is Dictionary else {}
	var opponent: Dictionary = mappings[1] if mappings is Array \
		and mappings.size() == 2 and mappings[1] is Dictionary else {}
	return encounter._build(prepared, mapping, opponent)


## Build the same public encounter facade from a native campaign request.
static func from_request(request: Dictionary) -> Dictionary:
	if request.get("prepared") is Dictionary:
		var encounter := CampaignEncounter.new()
		var adopted: Dictionary = encounter._native.adopt_prepared(request.prepared)
		if not bool(adopted.get("ok", false)):
			return {"ok": false, "reason": String(adopted.get("reason", ""))}
		var mapping: Dictionary = {}
		var opponent: Dictionary = {}
		if String(request.get("kind", "")) == "open":
			if request.get("mapping") is Dictionary:
				mapping = request.mapping
		else:
			var mappings: Variant = request.get("mappings", [])
			if mappings is Array and mappings.size() == 2:
				if mappings[0] is Dictionary:
					mapping = mappings[0]
				if mappings[1] is Dictionary:
					opponent = mappings[1]
		return encounter._build(adopted, mapping, opponent)
	if String(request.get("kind", "")) == "open":
		return open(request.source, request.encounter_id, int(request.seed),
			request.mapping, request.battlefield, request.enemies,
			int(request.attacker_side), request.side_names)
	return open_contest(request.entries, request.rules, request.encounter_id,
		int(request.seed), request.mappings, request.battlefield,
		int(request.attacker_side), request.side_names)


func _build(prepared: Dictionary, mapping: Dictionary,
		opponent_mapping: Dictionary) -> Dictionary:
	var provider := ScenarioContentProvider.new("campaign", prepared.definitions)
	var scenario := Scenario.new(prepared.spec, null, provider)
	if scenario.construction_error != "":
		return {"ok": false, "reason": scenario.construction_error}
	session = ManualBattleSession.new(scenario)
	_mapping = mapping.duplicate(true)
	_opponent_mapping = opponent_mapping.duplicate(true)
	_spec = scenario.spec.duplicate(true)
	var known := {}
	for id in _native.member_ids():
		known[String(id)] = true
	_member_keys = {}
	var initial := {}
	for side in scenario.state.sides:
		for unit in side.units:
			if known.has(unit.instance_id):
				_member_keys[unit] = unit.instance_id
	for unit in _member_keys:
		initial[String(_member_keys[unit])] = _definition_observation(unit)
	_native.bind_initial(initial)
	return {"ok": true, "encounter": self}


static func _definition_observation(unit: Combatant) -> Dictionary:
	var snap: Dictionary = unit.definition_snapshot()
	return {
		"name": snap.name,
		"content_id": snap.content_id,
		"definition_id": snap.definition_id,
		"tier": snap.tier,
		"attack": snap.attack,
		"counter_attack": snap.counter_attack,
		"ranged_attack": snap.ranged_attack,
		"shooting_range": snap.shooting_range,
		"defence": snap.defence,
		"ranged_defence": snap.ranged_defence,
		"resist": snap.resist,
		"life_base": snap.life_base,
		"stamina_base": snap.stamina_base,
		"morale_base": snap.morale_base,
		"speed": snap.speed,
		"ammo_base": snap.ammo_base,
		"flags": _membership(unit.flags),
		"subtypes": _membership(unit.subtypes),
		"modifiers": (snap.modifiers as Array).size(),
	}


static func _membership(source: Dictionary) -> Dictionary:
	var out := {}
	for key in source:
		out[String(key)] = bool(source[key])
	return out


func collect_contest() -> Dictionary:
	return _native.collect_contest(_observe())


func collect() -> Dictionary:
	return _native.collect(_observe())


func _observe() -> Dictionary:
	var scenario := session.scenario
	var construction_error := String(scenario.construction_error)
	var started: bool = session.started
	var battle_complete := false
	var winning := -1
	var units: Array = []
	var scenario_units_size := 0
	if construction_error == "" and scenario.state != null:
		battle_complete = session.battle_complete()
		winning = session.winning_side_id()
		scenario_units_size = scenario.units.size()
		for side in scenario.state.sides:
			for unit in side.units:
				units.append({
					"side": int(side.id),
					"member": String(_member_keys.get(unit, "")),
					"instance_id": String(unit.instance_id),
					"content_id": String(unit.content_id),
					"life": int(unit.life),
					"alive": bool(unit.alive),
					"discarded": bool(unit.discarded),
					"battle_owned": bool(unit.battle_owned),
					"original_definition_empty": unit.original_definition.is_empty(),
					"definition": _definition_observation(unit),
					"key_matches": scenario.units.get(unit.instance_id) == unit,
				})
	return {
		"started": started,
		"construction_error": construction_error,
		"runtime_error": String(scenario.runtime_error),
		"battle_complete": battle_complete,
		"profile": String(scenario.profile),
		"spec_unchanged": scenario.spec == _spec,
		"winning_side": winning,
		"units": units,
		"scenario_units_size": scenario_units_size,
		"commands": session.command_history.duplicate(true),
	}
