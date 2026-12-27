extends RefCounted

## Opt-in XP outcome for a single roster engagement. Deployment composition and
## projection stay here; participant validation, outcome collection and XP
## distribution live in native progression authority.
const Profile = preload("res://core/progression/documented_profile.gd")
const Digest = preload("res://core/campaign/campaign_digest.gd")
const NH := "nh-26.0620.f01"
const STATS := ["attack", "defence", "resist", "ranged_attack", "ranged_defence",
	"shooting_range", "ammo", "counter", "speed", "max_life", "morale", "max_stamina", "life"]
var session: ManualBattleSession
var _profile: Profile
var _definitions := {}
var _spec: Dictionary
var _closed := false
var _native = EgoProgressionEncounter.new()
var _digest := Digest.new()


## Input: already resolved entities, not raw records or arbitrary scenario specs.
## Source validation lives with the roster builder; only deploy its stat subset.
func open_roster(profile: Profile, battle: String, seed_value: int, groups: Array,
		snapshot: String) -> Dictionary:
	if session or battle.is_empty() or profile.identity().is_empty() or groups.size() != 2 \
			or snapshot not in ["genesis", NH]:
		return {"ok": false, "error": "invalid engagement"}
	var setup := _compose(groups, snapshot)
	if not setup.ok:
		return setup
	var provider: ScenarioContentProvider = setup.provider
	var spec := {"name": battle, "seed": seed_value, "content": provider.content_provenance(),
		"profile": "genesis" if snapshot == "genesis" else "native",
		"battlefield": {"width": 6, "height": 5, "tiles": []}, "sides": setup.sides}
	if snapshot == "genesis":
		spec.death_replacement_load_mode = GenesisDeathReplacementResolver.PERMISSIVE
	var scenario := Scenario.new(spec, null, provider)
	if scenario.construction_error != "":
		return {"ok": false, "error": scenario.construction_error}
	if not scenario.enable_battle_facts():
		return {"ok": false, "error": "cannot enable battle accounting"}
	if not bool(_native.configure(setup.definitions, profile.rules(),
			String(scenario.spec.name), String(scenario.spec.profile),
			scenario.spec.content)):
		return {"ok": false, "error": "invalid encounter configuration"}
	_definitions = setup.definitions
	_profile = profile
	_spec = scenario.spec.duplicate(true)
	_closed = false
	session = ManualBattleSession.new(scenario)
	return session.begin()


static func _compose(groups: Array, snapshot: String) -> Dictionary:
	var sides := []
	var definitions := {}
	var models := {}
	var taken := []
	var pack := "genesis" if snapshot == "genesis" else "nh_26_0620_f01"
	for group in groups:
		if not group is Array or group.is_empty():
			return {"ok": false, "error": "empty deployment"}
		var units := []
		for u in group:
			if not u is Dictionary or not _deployable(u) or u.at in taken or definitions.has(u.id):
				return {"ok": false, "error": "requires unique, living, stat-only participants"}
			var key := _projection(u, snapshot, pack)
			if key == "":
				return {"ok": false, "error": "unsupported tactical definition: " + u.def}
			var fact := {"def": u.def, "projection": key, "side": sides.size(),
				"level": u.level, "base_xp": u.base_xp, "hero": u.hero,
				"summoned": u.get("summoned", false)}
			if u.hero:
				fact.army_bonus = u.army_bonus
				fact.personal_bonus = u.personal_bonus
			definitions[u.id] = fact
			taken.append(u.at)
			var model := _model(u)
			if not models.has(key):
				models[key] = model
			units.append({"id": u.id, "def": key, "overrides": model, "at": u.at.duplicate()})
		sides.append({"id": sides.size(), "is_attacker": sides.is_empty(), "units": units})
	var provider := ScenarioContentProvider.new(pack, models, snapshot, "roster", "", {},
		"genesis" if snapshot == "genesis" else "new_horizons")
	return {"ok": true, "sides": sides, "provider": provider, "definitions": definitions}


static func _deployable(u: Dictionary) -> bool:
	if not u.get("id") is String or u.id.is_empty() or not u.get("name") is String \
			or u.name.is_empty() or not u.get("def") is String or not u.get("hero") is bool \
			or not u.get("at") is Array or u.at.size() != 2 or not u.at[0] is int \
			or not u.at[1] is int or u.at[0] not in range(6) or u.at[1] not in range(5):
		return false
	for key in ["flags", "abilities", "Abilityes", "actions", "statuses", "modifiers", "auras"]:
		if u.get(key):
			return false
	var required := STATS + ["level", "base_xp"]
	if u.hero:
		required.append_array(["army_bonus", "personal_bonus"])
	for key in required:
		if not u.get(key) is int or absi(u[key]) > 100000:
			return false
	return u.life > 0 and u.life <= u.max_life and u.max_stamina > 0


# Tactical identity requires unit/N and an alphanumeric/underscore pack.
# Reserve upper half of the projection space for hero classes only.
static func _projection(u: Dictionary, snapshot: String, pack: String) -> String:
	var cid := ContentId.parse(u.def.replace(snapshot + ":", pack + ":"))
	if not cid or u.def != ContentId.make(snapshot, cid.kind, cid.number) or cid.number >= 10000:
		return ""
	# This route has only one reviewed ordinary NH definition. Reject
	# unsupported participant types before creating a tactical session.
	if snapshot == NH and (u.hero or u.get("summoned", false) \
			or cid.kind != "unit" or cid.number != 1):
		return ""
	if cid.kind == "hero_class" and u.hero:
		return ContentId.make(pack, "unit", 10000 + cid.number)
	if cid.kind != "unit" or cid.number <= 0:
		return ""
	# Genesis unit.var positive records without Abilityes (fixed snapshot).
	if snapshot == "genesis" and cid.number not in [1, 4, 40, 41, 42, 43]:
		return ""
	return str(cid)


static func _model(u: Dictionary) -> Dictionary:
	var model := {"name": u.name, "stamina": u.max_stamina, "life_base": u.max_life,
		"counter_attack": u.counter}
	for key in STATS:
		if key not in ["counter", "max_stamina", "max_life"]:
			model[key] = u[key]
	return model


func _hasher() -> Callable:
	return Callable(_digest, "sha256_hex")


func _observe(result: Dictionary) -> Dictionary:
	var units := {}
	for id in result.participants:
		var unit: Combatant = session.scenario.units[id]
		units[id] = {"content_id": unit.content_id, "discarded": unit.discarded,
			"battle_owned": unit.battle_owned,
			"original_definition_empty": unit.original_definition.is_empty(),
			"life": unit.life}
	return {"participants": result.participants, "units": units}


func _preview(collecting: bool) -> Dictionary:
	if _closed or not session or not session.battle_complete() \
			or session.scenario.spec != _spec:
		return {"ok": false, "error": "closed, altered or unfinished battle"}
	var result := session.scenario.battle_facts()
	if not result.ok:
		return result
	var observation := _observe(result)
	var winner := session.winning_side_id()
	if collecting:
		var outcome: Dictionary = _native.collect(observation, winner, _hasher())
		if bool(outcome.get("ok", false)):
			_closed = true
		return outcome
	return _native.preview(observation, winner, _hasher())


## Read-only prepare step. A failed progression transaction can retry it.
func preview_outcome() -> Dictionary:
	return _preview(false)


## Preserve standalone apply-once collection. The expedition consumes only
## after all progression effects have succeeded on a detached queue.
func collect() -> Dictionary:
	return _preview(true)
