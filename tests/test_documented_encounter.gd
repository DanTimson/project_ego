extends SceneTree

const Encounter = preload("res://core/progression/documented_encounter.gd")
const Profile = preload("res://core/progression/documented_profile.gd")


func _init() -> void:
	var battle := Encounter.new()
	if battle.collect().ok or battle.preview_outcome().ok:
		push_error("collected without starting")
		quit(1)
		return
	if not _nh_boundaries():
		push_error("NH unsupported projection admitted")
		quit(1)
		return
	if not FileAccess.file_exists("res://packs/genesis/data/unit.json"):
		print("PASS unopened refusal; content extension not installed")
		quit()
		return
	var registry := AbilityRegistry.new()
	Handlers.register_all(registry)
	var db := ContentDb.load_pack("genesis", "res://packs/genesis", registry, {
		"unit": "unit.json", "unit_upg": "unit_upg.json", "ability_num": "ability_num.json",
	}, "genesis")
	var profile := Profile.new()
	profile.configure(Profile.defaults())
	if not (_boundaries(db, profile) and _ranged(db, profile) and _counter(db, profile)):
		push_error("documented encounter assertion failed")
		quit(1)
		return
	print("PASS Genesis boundaries, ranged, retaliation and partial duration")
	quit()


func _nh_boundaries() -> bool:
	var a := {"def": Encounter.NH + ":unit/1", "hero": false}
	var pack := "nh_26_0620_f01"
	if Encounter._projection(a, Encounter.NH, pack).is_empty():
		return false
	a.summoned = true
	if not Encounter._projection(a, Encounter.NH, pack).is_empty():
		return false
	a.summoned = false
	a.hero = true
	a.def = Encounter.NH + ":hero_class/1"
	if not Encounter._projection(a, Encounter.NH, pack).is_empty():
		return false
	a.hero = false
	a.def = Encounter.NH + ":unit/2"
	return Encounter._projection(a, Encounter.NH, pack).is_empty()


func _entity(db: ContentDb, index: int, id: String, at: Array) -> Dictionary:
	var key := ContentId.make("genesis", "unit", index)
	var model: Dictionary = db.resolve_definition(key)
	var out := {"id": id, "def": key, "name": model.name, "at": at, "hero": false,
		"level": 0, "base_xp": int(db.pack.tables.unit[index].Exp),
		"max_life": model.life, "max_stamina": model.stamina, "counter": model.counter_attack}
	for k in Encounter.STATS:
		if not out.has(k):
			out[k] = model[k]
	return out


func _boundaries(db: ContentDb, profile: Profile) -> bool:
	var a := _entity(db, 1, "a", [1, 0])
	var b := _entity(db, 4, "b", [2, 0])
	var groups := [[a], [b]]
	var setup := Encounter._compose(groups, "genesis")
	var strict := GenesisDeathReplacementResolver.new("genesis", setup.provider)
	var permissive := GenesisDeathReplacementResolver.new("genesis", setup.provider,
		"", GenesisDeathReplacementResolver.PERMISSIVE)
	a.def = "genesis:unit/21"
	return strict.configuration_error != "" and permissive.configuration_error == "" \
		and permissive.diagnostics.size() == 4 and permissive.compatibility == "genesis" \
		and not Encounter.new().open_roster(profile, "missing", 7, groups, "genesis").ok


func _ranged(db: ContentDb, profile: Profile) -> bool:
	var battle := Encounter.new()
	var setup := battle.open_roster(profile, "ranged", 7, [
		[_entity(db, 4, "a", [0, 0])], [_entity(db, 1, "b", [3, 0])]], "genesis")
	if not setup.ok or battle.collect().ok:
		push_error(str(setup))
		return false
	var session := battle.session
	for step in range(24):
		if session.battle_complete():
			break
		var shot := {"op": "shoot", "unit": "a", "target": "b"}
		var command := shot if session.query_command(shot).ok else {"op": "end_phase"}
		var result := session.issue_command(command)
		if not result.ok:
			push_error(str(result))
			return false
	var preview := battle.preview_outcome()
	var repeated := battle.preview_outcome()
	var outcome := battle.collect()
	if not preview.ok or repeated != preview or outcome != preview or battle.preview_outcome().ok:
		return false
	if not outcome.ok or outcome.winner != 0 or outcome.xp.awards.a.xp != int(
			db.pack.tables.unit[1].Exp) or outcome.participants.a.ranged_kills != 1 \
			or battle.collect().ok:
		push_error(str(outcome))
		return false
	return true


func _counter(db: ContentDb, profile: Profile) -> bool:
	var battle := Encounter.new()
	var a := _entity(db, 1, "a", [1, 0])
	var b := _entity(db, 4, "b", [2, 0])
	var c := _entity(db, 4, "c", [4, 0])
	var backup := _entity(db, 4, "d", [5, 0])
	b.life = 1
	backup.attack = 12
	c.life = 1
	a.level = 2
	a.ammo = 10
	a.ranged_attack = 12
	a.shooting_range = 5
	if not battle.open_roster(profile, "return", 7, [[a, c], [b, backup]], "genesis").ok:
		return false
	var session := battle.session
	for step in range(32):
		if session.battle_complete():
			break
		var command := {"op": "end_phase"}
		for attack in [{"op": "attack", "unit": "b", "target": "a"},
			{"op": "attack", "unit": "d", "target": "c"},
			{"op": "shoot", "unit": "a", "target": "d"}]:
			if attack.unit == "a" and session.scenario.state.round_number == 1:
				continue
			if session.query_command(attack).ok:
				command = attack
				break
		if not session.issue_command(command).ok:
			return false
	var outcome := battle.collect()
	if not outcome.ok or outcome.winner != 0:
		return false
	var row: Dictionary = outcome.participants.a
	var rating: int = 1 + row.damage_received + row.stamina_spent + 22
	return row.level == 2 and row.counter_damage == 1 and row.counter_kills == 1 \
		and row.rounds > outcome.participants.c.rounds and not outcome.participants.c.alive \
		and outcome.xp.activity.a == rating + row.ranged_damage + 10 \
		and outcome.xp.awards.a.xp > 0 and not outcome.xp.awards.has("c")
