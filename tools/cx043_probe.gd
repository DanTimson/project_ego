# tools/cx043_probe.gd
# CX-043 differential baseline probe for campaign and progression simulation.
#
# Standalone SceneTree script. Drives the CURRENT PUBLIC GODOT PATH only and
# writes deterministic canonical JSON (sorted keys, single line, no timestamps
# or host paths):
#
#     "$GODOT_BIN" --headless --path . --script tools/cx043_probe.gd -- OUT.json
#
# It uses only project-authored campaign content and synthetic progression
# values. No local packs, private sources or implementation internals are read.
extends SceneTree

const StrategicAuthoring = preload("res://content/campaign/native_campaign.gd")
const ContestedAuthoring = preload("res://content/campaign/contested_campaign.gd")
const ProvinceAuthoring = preload("res://content/campaign/province_campaign.gd")
const Strategic = preload("res://core/campaign/strategic_campaign.gd")
const Contested = preload("res://core/campaign/contested_campaign.gd")
const Policy = preload("res://core/campaign/strategic_policy.gd")
const Profile = preload("res://core/progression/documented_profile.gd")
const UnitXP = preload("res://core/progression/unit_threshold.gd")
const HeroXP = preload("res://core/progression/hero_thresholds.gd")
const Experience = preload("res://core/progression/battle_experience.gd")
const Units = preload("res://core/progression/unit_advancement.gd")
const Heroes = preload("res://core/progression/hero_advancement.gd")
const Medals = preload("res://core/progression/medal_progression.gd")
const Decisions = preload("res://core/progression/decision_registry.gd")
const Queue = preload("res://core/progression/advancement_queue.gd")

var output_path := ""


func _initialize() -> void:
	_run.call_deferred()


static func _canonical(value: Variant) -> Variant:
	match typeof(value):
		TYPE_DICTIONARY:
			var source: Dictionary = value
			var keys: Array = source.keys()
			keys.sort_custom(func(a: Variant, b: Variant) -> bool:
				return String(a) < String(b))
			var out := {}
			for key in keys:
				out[str(key)] = _canonical(source[key])
			return out
		TYPE_ARRAY:
			var out_array: Array = []
			for item in value:
				out_array.append(_canonical(item))
			return out_array
		TYPE_VECTOR2I:
			return [int(value.x), int(value.y)]
		TYPE_VECTOR2:
			return [value.x, value.y]
		TYPE_STRING_NAME:
			return String(value)
		TYPE_FLOAT:
			if is_nan(value):
				return "nan"
			if is_inf(value):
				return "inf" if value > 0.0 else "-inf"
			return value
		_:
			return value


func _write_json(path: String, payload: Variant) -> void:
	var text: String = JSON.stringify(_canonical(payload))
	if text.is_empty():
		push_error("cx043_probe: JSON encoding produced an empty document")
		quit(2)
		return
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		push_error("cx043_probe: cannot open output %s" % path)
		quit(2)
		return
	file.store_string(text)
	file.close()


static func _reason(result: Dictionary) -> Dictionary:
	if result.has("encounter"):
		return {
			"ok": bool(result.ok), "reason": String(result.get("reason", "")),
			"opened": result.encounter != null,
		}
	return {"ok": bool(result.ok), "reason": String(result.get("reason", ""))}


static func _atomic_refusal(model: RefCounted, action: Callable) -> Dictionary:
	var before: Dictionary = model.snapshot()
	var result: Dictionary = action.call()
	return {
		"result": _reason(result), "snapshot_unchanged": model.snapshot() == before,
	}


static func _unit_by_content(encounter: CampaignEncounter, side: int,
		content_id: String) -> Combatant:
	var units: Array = encounter.session.living_units(side)
	units.sort_custom(func(a: Combatant, b: Combatant) -> bool:
		return a.instance_id < b.instance_id)
	for unit in units:
		if unit.content_id == content_id:
			return unit
	return null


static func _issue(encounter: CampaignEncounter, command: Dictionary) -> Dictionary:
	var result := encounter.session.issue_command(command)
	return {
		"accepted": bool(result.accepted), "reason": String(result.reason),
		"winner": int(result.winner), "battle_over": bool(result.battle_over),
	}


static func _tactical_loop(encounter: CampaignEncounter) -> Dictionary:
	var count := 0
	var refused := ""
	if not encounter.session.started:
		var began := encounter.session.begin()
		if not began.ok:
			return {"begin_ok": false, "begin": began}
	for index in 256:
		if encounter.session.battle_complete():
			break
		var command := Policy.tactical_command(encounter.session)
		var result := encounter.session.issue_command(command)
		count += 1
		if not result.accepted:
			refused = String(result.reason)
			break
	return {
		"begin_ok": true, "commands": count, "refused": refused,
		"battle_over": encounter.session.battle_complete(),
		"winner": encounter.session.winning_side_id(),
	}


static func _contest_fight(model: ContestedCampaign) -> Dictionary:
	var encounter := model.pending_encounter()
	if encounter == null:
		return {"encounter": false}
	var tactical := _tactical_loop(encounter)
	var collected := encounter.collect_contest()
	var finish := model.finish(encounter)
	return {
		"encounter": true, "tactical": tactical,
		"collect": collected, "finish": _reason(finish),
	}


static func _strategic_win(model: StrategicCampaign, destination: String,
		sacrifice_scout := false) -> Dictionary:
	var opened := model.travel(destination)
	var entry := {"travel": _reason(opened)}
	if not opened.ok or not opened.has("encounter"):
		return entry
	var encounter: CampaignEncounter = opened.encounter
	var begin := encounter.session.begin()
	entry["begin_ok"] = begin.ok
	var guard := encounter.session.living_units(1)[0]
	var scout := _unit_by_content(encounter, 0, "campaign:unit/2")
	var vanguard := _unit_by_content(encounter, 0, "campaign:unit/1")
	if sacrifice_scout and scout != null:
		entry["scout_attack"] = _issue(encounter, {
			"op": "attack", "unit": scout.instance_id, "target": guard.instance_id,
		})
	entry["vanguard_attack"] = _issue(encounter, {
		"op": "attack", "unit": vanguard.instance_id, "target": guard.instance_id,
	})
	entry["tactical"] = {
		"battle_over": encounter.session.battle_complete(),
		"winner": encounter.session.winning_side_id(),
	}
	entry["finish"] = _reason(model.finish(encounter))
	entry["snapshot"] = model.snapshot()
	return entry


static func _campaign_roundtrip(content: Dictionary, model: RefCounted) -> Dictionary:
	var checkpoint: Dictionary = model.checkpoint()
	if not checkpoint.ok:
		return {"checkpoint": _reason(checkpoint)}
	var payload: Variant = checkpoint.data.duplicate(true)
	if model is ContestedCampaign:
		payload = JSON.parse_string(JSON.stringify(checkpoint.data))
	var restored: Dictionary
	if model is ContestedCampaign:
		restored = Contested.from_checkpoint(content, payload)
	else:
		restored = Strategic.from_checkpoint(content, payload)
	var roundtrip := {
		"checkpoint": {"ok": true, "version": checkpoint.data.version},
		"checkpoint_data": checkpoint.data.duplicate(true),
		"restore_ok": restored.ok,
		"snapshot_equal": restored.ok and restored.campaign.snapshot() == model.snapshot(),
	}
	if restored.ok:
		var exported: Dictionary = restored.campaign.checkpoint()
		var restored_snapshot: Dictionary = restored.campaign.snapshot()
		var current_snapshot: Dictionary = model.snapshot()
		roundtrip["checkpoint_equal"] = exported.ok and exported.data == checkpoint.data
		if restored_snapshot.has("roster"):
			roundtrip["roster_entries_equal"] = (
				restored_snapshot.roster.entries == current_snapshot.roster.entries)
	return roundtrip


static func _strategic_case() -> Dictionary:
	var content: Dictionary = StrategicAuthoring.definition()
	var model: StrategicCampaign = Strategic.create(content)
	var out := {"id": "strategic_campaign", "kind": "campaign"}
	out["initial"] = model.snapshot()
	out["initial_checkpoint"] = _campaign_roundtrip(content, model)
	out["refusals"] = {
		"nonadjacent": _atomic_refusal(model, func() -> Dictionary: return model.travel("keep")),
		"unknown_destination": _atomic_refusal(model, func() -> Dictionary:
			return model.travel("missing")),
		"recover": _atomic_refusal(model, func() -> Dictionary: return model.recover()),
		"unknown_building": _atomic_refusal(model, func() -> Dictionary:
			return model.build("missing")),
	}
	var first := _strategic_win(model, "ford", true)
	out["ford"] = first
	out["travel_home"] = _reason(model.travel("home"))
	out["recover"] = _reason(model.recover())
	out["recruit"] = _reason(model.recruit())
	out["checkpoint_services"] = _campaign_roundtrip(content, model)
	out["travel_ford"] = _reason(model.travel("ford"))
	out["watchpost"] = _strategic_win(model, "watchpost")
	out["keep"] = _strategic_win(model, "keep")
	out["terminal"] = {
		"snapshot": model.snapshot(),
		"checkpoint": _campaign_roundtrip(content, model),
		"travel_refused": _atomic_refusal(model, func() -> Dictionary:
			return model.travel("home")),
	}
	return out


static func _contested_case() -> Dictionary:
	var content: Dictionary = ContestedAuthoring.definition()
	var model: ContestedCampaign = Contested.create(content)
	var out := {"id": "contested_campaign", "kind": "campaign"}
	out["initial"] = model.snapshot()
	out["build_market"] = {
		"query": model.query({"op": "build", "id": "market"}),
		"execute": _reason(model.execute({"op": "build", "id": "market"})),
		"snapshot": model.snapshot(),
	}
	out["refusals"] = {
		"second_service": _atomic_refusal(model, func() -> Dictionary:
			return model.execute({"op": "recruit", "id": content.recruit_def})),
		"nonadjacent": _atomic_refusal(model, func() -> Dictionary:
			return model.execute({"op": "travel", "army": "azure-first", "to": "watchpost"})),
	}
	out["travel_ford"] = _reason(model.execute({
		"op": "travel", "army": "azure-first", "to": "ford",
	}))
	var end_turn := model.execute({"op": "end_turn"})
	out["end_turn"] = {
		"result": _reason(end_turn), "phase": model.snapshot().phase,
		"suspended": model.in_battle(), "checkpoint": _reason(model.checkpoint()),
		"abandon_refused": _atomic_refusal(model, func() -> Dictionary:
			return model.abandon(model.pending_encounter())),
	}
	out["defense"] = _contest_fight(model)
	out["defense"]["snapshot"] = model.snapshot()
	out["after_defense"] = {
		"recruit": _reason(model.execute({"op": "recruit", "id": content.recruit_def})),
		"form": _reason(model.execute({"op": "form", "province": "home",
			"units": ["azure-guard", "recruited-1"]})),
		"transfer": _reason(model.execute({
			"op": "transfer", "unit": "azure-guard", "army": "",
		})),
		"snapshot": model.snapshot(),
		"checkpoint": _campaign_roundtrip(content, model),
	}
	# Separate branch: a player defense may be conceded and resumed.
	var conceded: ContestedCampaign = Contested.create(content)
	conceded.execute({"op": "travel", "army": "azure-first", "to": "ford"})
	conceded.execute({"op": "end_turn"})
	var concede_result := conceded.concede()
	out["concession"] = {
		"concede": _reason(concede_result),
		"snapshot": conceded.snapshot(),
		"checkpoint": _campaign_roundtrip(content, conceded),
		"concede_again": _reason(conceded.concede()),
	}
	return out


static func _province_case() -> Dictionary:
	var content: Dictionary = ProvinceAuthoring.definition()
	content.factions.azure.gold = 40
	content.factions.azure.crystals = 10
	content.province_rules.policy = {"explore": 0, "site": 0, "travel": 0, "service": 0}
	var model: ContestedCampaign = Contested.create(content)
	var out := {"id": "province_campaign", "kind": "campaign"}
	out["initial_view"] = model.faction_view("azure")
	out["hire"] = {
		"result": _reason(model.execute({
			"op": "hire", "id": "warden", "province": "home",
		})),
		"snapshot_units": model.snapshot().units,
	}
	out["assign"] = _reason(model.execute({
		"op": "assign", "hero": "azure:warden", "army": "azure-first",
	}))
	out["order"] = _reason(model.execute({
		"op": "order", "army": "azure-first", "units": ["azure:warden", "azure-vanguard"],
	}))
	out["end_round_1"] = _reason(model.execute({"op": "end_turn"}))
	out["buy"] = _reason(model.execute({
		"op": "buy", "id": "steel", "hero": "azure:warden", "province": "home",
	}))
	out["equip"] = _reason(model.execute({
		"op": "equip", "hero": "azure:warden", "item": "azure:warden:steel",
	}))
	out["hero_after_equip"] = model.hero_stats("azure:warden")
	out["explore"] = {
		"result": _reason(model.execute({"op": "explore", "army": "azure-first"})),
		"knowledge_home": model.snapshot().knowledge.azure.home,
	}
	out["end_round_2"] = {
		"result": _reason(model.execute({"op": "end_turn"})),
		"snapshot": model.snapshot(),
		"yields_home": model.yields("home", true),
	}
	out["site_choice_open"] = {
		"result": _reason(model.execute({"op": "site", "army": "azure-first"})),
		"choice": model.encounter_choice(),
	}
	var token: String = model.encounter_choice().token
	var decision := model.execute({"op": "decide", "choice": "fight", "token": token})
	out["site_choice_fight"] = _reason(decision)
	out["site_battle"] = _contest_fight(model)
	out["site_battle"]["snapshot"] = model.snapshot()
	out["site_battle"]["hero"] = model.hero_stats("azure:warden")
	out["end_round_3"] = _reason(model.execute({"op": "end_turn"}))
	var travel := model.execute({"op": "travel", "army": "azure-first", "to": "quarry"})
	out["travel_choice_open"] = {
		"result": _reason(travel), "choice": model.encounter_choice(),
	}
	var travel_token: String = model.encounter_choice().token
	out["negotiate"] = {
		"result": _reason(model.execute({
			"op": "decide", "choice": "negotiate", "token": travel_token,
		})),
		"snapshot": model.snapshot(),
	}
	out["end_round_4"] = _reason(model.execute({"op": "end_turn"}))
	out["build_farm"] = {
		"result": _reason(model.execute({
			"op": "build", "id": "farm", "province": "quarry",
		})),
		"snapshot": model.snapshot(),
	}
	out["checkpoint"] = _campaign_roundtrip(content, model)
	var saved: Dictionary = model.checkpoint().data
	var bad_state := saved.duplicate(true)
	bad_state.state.units["azure:warden"].life = 999
	out["tamper_state"] = _reason(Contested.from_checkpoint(content, bad_state))
	var bad_journal := saved.duplicate(true)
	bad_journal.journal.pop_back()
	out["tamper_journal"] = _reason(Contested.from_checkpoint(content, bad_journal))
	return out


static func _synthetic_unit() -> Dictionary:
	return {
		"id": "guard", "def": "genesis:unit/1", "name": "Guard",
		"hero": false, "ordinary": true, "xp": 0, "level": 0,
		"medals": [], "medal_history": {}, "upgrades": [],
		"schedule": [
			[["genesis:unit_upg/1", 3], ["genesis:unit_upg/2", 1]],
			[["genesis:unit_upg/2", 2], ["genesis:unit_upg/3", 3]],
		],
		"upgrade_defs": {
			"genesis:unit_upg/1": {"opcode": 2, "power": 1, "once": false, "need": 0},
			"genesis:unit_upg/2": {"opcode": 4, "power": 2, "once": true, "need": 0},
			"genesis:unit_upg/3": {"opcode": 3, "power": 1, "once": false, "need": 0},
		},
		"life": 20, "max_life": 20, "stamina": 10, "stamina_base": 10, "max_stamina": 10,
		"morale": 10, "morale_base": 10, "attack": 8, "counter": 4, "counter_attack": 4,
		"defence": 2, "ranged_defence": 1, "resist": 1, "ranged_attack": 0,
		"shooting_range": 0, "ammo": 0, "ammo_base": 0, "speed": 2,
		"gold_upkeep": 2, "base_xp": 10, "exp_mod": 100, "army_bonus": 0,
		"personal_bonus": 0,
	}


static func _synthetic_activity() -> Dictionary:
	return {
		"id": "guard", "alive": true, "summoned": false, "hero": false, "rounds": 3,
		"melee_kills": 2, "ranged_kills": 0, "melee_damage": 12, "ranged_damage": 0,
		"damage_received": 8, "casting_stamina": 0, "healing": 0, "stamina_spent": 5,
		"counter_kills": 1, "counter_damage": 4,
		"received_spell": 0, "received_melee": 8, "received_ranged": 0,
		"end_morale": 10, "map_bonus": 0, "life": 12,
	}


static func _threshold_case() -> Dictionary:
	var genesis := []
	for exp_mod in [0, 1, 100, 500, 501]:
		var row := []
		for level in [0, 1, 10, 30, 31]:
			row.append([exp_mod, level, UnitXP.genesis(exp_mod, level)])
		genesis.append(row)
	var levels := []
	for pair in [[1, 0], [1, 19], [1, 20], [1, 9999], [100, 10000], [100, 0]]:
		levels.append([pair[0], pair[1], UnitXP.genesis_level(pair[0], pair[1])])
	var nh := []
	for pair in [[1, 1], [20, 1], [21, 1], [600, 20], [601, 1], [20, 21]]:
		nh.append([pair[0], pair[1], UnitXP.nh_260620_f01(pair[0], pair[1])])
	var hero := []
	for level in [0, 1, 2, 10, 11, 20, 21, 30, 31]:
		hero.append([level, HeroXP.documented_base_xp(level)])
	return {"id": "progression_thresholds", "kind": "progression",
		"genesis": genesis, "genesis_level": levels, "nh": nh, "hero": hero}


static func _advancement_case() -> Dictionary:
	var profile := Profile.new()
	var enhanced: Dictionary = Profile.defaults()
	var strict: Dictionary = Profile.defaults("strict")
	var configured: bool = profile.configure(enhanced)
	var strict_profile := Profile.new()
	var strict_configured: bool = strict_profile.configure(strict)
	var bad: Dictionary = Profile.defaults()
	bad.weights.melee_kills = -1
	var out := {
		"id": "progression_advancement", "kind": "progression",
		"profile": {
			"enhanced": enhanced, "strict": strict,
			"configured": configured, "identity": profile.identity(),
			"strict_configured": strict_configured,
			"strict_identity": strict_profile.identity(),
			"invalid": Profile.new().configure(bad),
			"reconfigure": profile.configure(enhanced),
		},
	}
	var unit := _synthetic_unit()
	var offer: Dictionary = Units.offer(unit, enhanced, 7)
	out["unit_offer"] = offer
	out["unit_auto_pick"] = Units.auto_pick(offer.choices, 7)
	out["unit_apply_ok"] = Units.apply(unit, offer.choices[0])
	out["unit_after"] = unit.duplicate(true)
	var latest: Dictionary = enhanced.duplicate(true)
	latest.weighting = "latest"
	var offer_latest: Dictionary = Units.offer(unit, latest, 7)
	out["unit_offer_latest"] = offer_latest
	out["unit_apply_latest"] = Units.apply(unit, offer_latest.choices[0])
	out["unit_after_latest"] = {
		"level": unit.level, "attack": unit.attack, "defence": unit.defence,
		"upgrades": unit.upgrades.duplicate(),
	}
	var entries := {}
	for level in [0, 9, 19]:
		var hero: Dictionary = Heroes.create(level)
		entries[str(level)] = {
			"level": hero.level, "class_id": hero.class_id, "xp": hero.xp,
			"attack": hero.attack, "counter": hero.counter, "life": hero.life,
			"max_life": hero.max_life, "defence": hero.defence,
		}
	var milestone: Dictionary = Heroes.create(9)
	milestone.xp = HeroXP.documented_base_xp(10)
	var hero_offer: Dictionary = Heroes.offer(milestone, enhanced, 0)
	var hero_choice: String = hero_offer.choices[0]
	var hero_apply: bool = Heroes.apply(milestone, hero_choice)
	var promotion: Dictionary = Heroes.create(19)
	promotion.xp = HeroXP.documented_base_xp(20)
	var promotion_offer: Dictionary = Heroes.offer(promotion, enhanced, 0)
	var promotion_apply: bool = Heroes.apply(promotion, promotion_offer.choices[0])
	out["heroes"] = {
		"table": entries, "offer": hero_offer, "choice": hero_choice,
		"apply": hero_apply,
		"after": {"level": milestone.level, "class_id": milestone.class_id,
			"name": milestone.name, "attack": milestone.attack,
			"counter": milestone.counter, "passives": milestone.passives,
			"skills": milestone.skills, "life": milestone.life},
		"promotion_offer": promotion_offer, "promotion_apply": promotion_apply,
		"promotion_after": {"level": promotion.level, "class_id": promotion.class_id,
			"name": promotion.name, "attack": promotion.attack,
			"counter": promotion.counter, "passives": promotion.passives},
	}
	return out


static func _experience_case() -> Dictionary:
	var profile := Profile.new()
	profile.configure(Profile.defaults())
	var activity := _synthetic_activity()
	var enemy := {"id": "raider", "alive": true, "summoned": false, "hero": false,
		"rounds": 0, "melee_kills": 0, "ranged_kills": 0, "melee_damage": 0,
		"ranged_damage": 0, "damage_received": 0, "casting_stamina": 0, "healing": 0,
		"stamina_spent": 0, "level": 0, "base_xp": 20}
	var loss := Experience.distribute(profile, false, [enemy], {"guard": activity})
	var payout := Experience.distribute(profile, true, [enemy], {"guard": activity})
	var hero_activity: Dictionary = activity.duplicate(true)
	hero_activity["id"] = "hero"
	hero_activity["hero"] = true
	hero_activity["army_bonus"] = 10
	hero_activity["personal_bonus"] = 5
	var with_hero := Experience.distribute(profile, true, [enemy],
		{"guard": activity, "hero": hero_activity})
	var medal_unit := _synthetic_unit()
	medal_unit.life = 12
	var medal_row := _synthetic_activity()
	var award := Medals.battle_awards(profile, "case-battle", medal_row, medal_unit,
		hash(["cx043", 7]))
	return {
		"id": "progression_experience", "kind": "progression",
		"loss": loss, "payout": payout, "with_hero": with_hero,
		"medal": award, "medal_after": {
			"medals": medal_unit.medals, "attack": medal_unit.attack,
			"defence": medal_unit.defence, "life": medal_unit.life,
			"max_life": medal_unit.max_life, "gold_upkeep": medal_unit.gold_upkeep,
			"medal_history": medal_unit.medal_history,
		},
	}


static func _registry_case() -> Dictionary:
	var registry := Decisions.new("config-cx043", "source-cx043")
	var first := {"id": "first", "owner": "player", "entity": "guard", "kind": "unit",
		"battle": "battle-1", "turn": 1, "dependencies": [], "revision": "rev-1",
		"choices": ["a", "b"], "notification": false, "deadline": "next_turn",
		"restrictions": ["deploy", "transfer", "dismiss"]}
	var second := {"id": "second", "owner": "player", "entity": "hero", "kind": "hero",
		"battle": "battle-1", "turn": 1, "dependencies": ["first"], "revision": "rev-2",
		"choices": null, "notification": false, "deadline": "next_turn",
		"restrictions": ["deploy"]}
	var note := {"id": "note", "owner": "player", "entity": "guard", "kind": "medal",
		"battle": "battle-1", "turn": 1, "dependencies": [], "revision": "rev-3",
		"choices": [], "notification": true, "deadline": "none", "restrictions": []}
	var out := {"id": "progression_decisions", "kind": "progression"}
	out["submit"] = registry.submit([first, second, note])
	out["pending_initial"] = registry.pending()
	out["blockers"] = {
		"next_turn": registry.blockers("next_turn"),
		"deploy_hero": registry.blockers("deploy", "hero"),
		"invalidating": registry.blockers("other", "guard", true),
	}
	out["resolve_first"] = registry.resolve("first", "player", "rev-1", "b")
	out["offer_second"] = registry.offer("second", "player", "rev-2", ["c", "d"], "rev-2b")
	out["resolve_note"] = registry.resolve("note", "player", "rev-3", "")
	out["resolve_second"] = registry.resolve("second", "player", "rev-2b", "c")
	out["refusals"] = {
		"stale": registry.resolve("second", "player", "rev-2b", "c"),
		"not_offered": registry.resolve("first", "player", "rev-1", "a"),
		"unknown": registry.resolve("missing", "player", "rev-1", "a"),
		"duplicate": registry.submit([first]),
	}
	var snapshot: Dictionary = JSON.parse_string(JSON.stringify(registry.snapshot()))
	var restored := Decisions.new("config-cx043", "source-cx043")
	out["snapshot_restore"] = {
		"ok": restored.restore(snapshot),
		"pending_equal": restored.pending() == registry.pending(),
		"wrong_config": Decisions.new("other", "source-cx043").restore(snapshot),
		"strict_policy": Decisions.new("config-cx043", "source-cx043", "strict").restore(
			snapshot),
	}
	var strict := Decisions.new("config-cx043", "source-cx043", "strict")
	strict.submit([first, second, note])
	out["strict"] = {
		"resolve_second": strict.resolve("second", "player", "rev-2", "c"),
		"resolve_first": strict.resolve("first", "player", "rev-1", "a"),
	}
	return out


static func _queue_case() -> Dictionary:
	var profile := Profile.new()
	var settings: Dictionary = Profile.defaults()
	var configured: bool = profile.configure(settings)
	var xp_unit: Dictionary = _synthetic_unit()
	var activity := _synthetic_activity()
	var enemy := {"id": "raider", "alive": true, "summoned": false, "hero": false,
		"rounds": 0, "melee_kills": 0, "ranged_kills": 0, "melee_damage": 0,
		"ranged_damage": 0, "damage_received": 0, "casting_stamina": 0, "healing": 0,
		"stamina_spent": 0, "level": 0, "base_xp": 20}
	var payout := Experience.distribute(profile, true, [enemy], {"guard": activity})
	var party := {"guard": xp_unit}
	var queue = Queue.new(profile, "source-cx043", 7, party)
	var outcome := {
		"battle": "battle-1", "winner": 0, "participants": {"guard": activity},
		"xp": payout,
	}
	var out := {
		"id": "progression_queue", "kind": "progression",
		"configured": configured, "payout": payout,
	}
	var finalized := queue.finalize(outcome)
	out["finalize"] = finalized
	out["pending"] = queue.pending()
	out["events"] = queue.events.duplicate()
	out["fork"] = queue.fork() != null
	out["duplicate_finalize"] = queue.finalize(outcome)
	var resolutions := []
	for step in 8:
		var rows: Array = queue.pending()
		if rows.is_empty():
			break
		var row: Dictionary = rows[0]
		var choice: String = "" if row.notification else String(row.choices[0])
		var before: Dictionary = queue.decisions.snapshot()
		var result := queue.choose(row.id, row.owner, row.revision, choice)
		resolutions.append({
			"id": row.id, "kind": row.kind, "choice": choice,
			"ok": bool(result.ok), "error": String(result.get("error", "")),
			"snapshot_changed": queue.decisions.snapshot() != before,
		})
	out["resolutions"] = resolutions
	out["final_roster"] = queue.roster.duplicate(true)
	out["final_events"] = queue.events.duplicate()
	out["final_pending"] = queue.pending()
	return out


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() != 1:
		push_error("Usage: --script tools/cx043_probe.gd -- OUTPUT.json")
		quit(2)
		return
	output_path = String(args[0])
	var payload := {
		"probe": "cx043",
		"cases": [
			_strategic_case(),
			_contested_case(),
			_province_case(),
			_threshold_case(),
			_advancement_case(),
			_experience_case(),
			_registry_case(),
			_queue_case(),
		],
	}
	_write_json(output_path, payload)
	quit(0)
