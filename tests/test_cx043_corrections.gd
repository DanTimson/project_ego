extends SceneTree

## Focused CX-043 owner-authorized correction regressions.
const StrategicAuthoring = preload("res://content/campaign/native_campaign.gd")
const ContestedAuthoring = preload("res://content/campaign/contested_campaign.gd")
const ProvinceAuthoring = preload("res://content/campaign/province_campaign.gd")
const ProvinceCheckpoint = preload("res://core/campaign/province_checkpoint.gd")
const Policy = preload("res://core/campaign/strategic_policy.gd")
const Digest = preload("res://core/campaign/campaign_digest.gd")
const Profile = preload("res://core/progression/documented_profile.gd")
const Queue = preload("res://core/progression/advancement_queue.gd")
var failures := 0


class BadDigest:
	extends RefCounted

	func sha256_hex(_text: String) -> Variant:
		return 42


func check(condition: bool, label: String) -> void:
	if not condition:
		push_error(label)
		failures += 1


func _unit_id(encounter: CampaignEncounter, roster_id: String) -> String:
	return encounter._mapping[roster_id].instance_id


func _win_strategic(model: StrategicCampaign, destination: String) -> CampaignEncounter:
	var opened := model.travel(destination)
	check(opened.ok and opened.has("encounter"), "strategic open " + destination)
	if not opened.ok or not opened.has("encounter"):
		return null
	var encounter: CampaignEncounter = opened.encounter
	check(encounter.session.begin().ok, "strategic begin " + destination)
	check(
		(
			encounter.session.issue_command({
				"op": "attack",
				"unit": _unit_id(encounter, "azure-vanguard"),
				"target": encounter.session.living_units(1)[0].instance_id,
			}).accepted
			and encounter.session.winning_side_id() == 0
		),
		"strategic tactical win " + destination
	)
	return encounter


func _test_strategic_finish_lifetime() -> void:
	var model := StrategicCampaign.create(StrategicAuthoring.definition())
	var encounter := _win_strategic(model, "ford")
	check(encounter != null, "lifetime encounter")
	if encounter == null:
		return
	check(model.finish(encounter).ok, "lifetime finish succeeds")
	check(encounter.session.started, "strategic finish retains completed session")
	check(not model.in_battle(), "strategic finish detaches campaign")
	check(encounter.collect().ok, "completed encounter remains readable after finish")
	check(not model.finish(encounter).ok, "second strategic finish refused")
	var second := model.travel("watchpost")
	check(second.ok and second.has("encounter"), "second strategic encounter")
	if second.ok and second.has("encounter"):
		var closing: CampaignEncounter = second.encounter
		check(model.abandon(closing).ok, "strategic abandon succeeds")
		check(not closing.session.started, "strategic abandon closes session")
		check(not closing.collect().ok, "abandoned encounter is not readable")
		check(not model.finish(closing).ok, "finish after abandon refused")


func _test_province_action_and_checkpoint_guard() -> void:
	var c := ProvinceAuthoring.definition()
	var model := ContestedCampaign.create(c)
	check(model != null, "province model")
	if model == null:
		return
	var travel := model.execute({"op": "travel", "army": "azure-first", "to": "quarry"})
	check(travel.ok and not model.encounter_choice().is_empty(), "province choice opened")
	var quote: Dictionary = model.encounter_choice()
	var action: Dictionary = model.choose_province_action("azure")
	check(
		(
			action.get("op") == "decide"
			and action.get("token") == quote.token
			and action.get("choice") == "fight"
			and model.query(action).ok
		),
		"province choose_province_action forwards pending choice"
	)
	check(
		model.execute({"op": "decide", "choice": "withdraw", "token": quote.token}).ok,
		"pending choice withdraw"
	)
	var tie_config := c.duplicate(true)
	tie_config.province_rules.policy = {"explore": 0, "site": 0, "travel": 10, "service": 10}
	var tie := ContestedCampaign.create(tie_config)
	check(tie != null, "tie model")
	if tie != null:
		check(
			tie.choose_province_action("azure") == {
				"op": "travel", "army": "azure-first", "to": "ford"
			},
			"province map tie chooses stable lowest key"
		)
	var contested := ContestedCampaign.create(ContestedAuthoring.definition())
	check(contested != null, "contested model")
	if contested != null:
		var save: Dictionary = contested.checkpoint()
		check(save.ok and contested.checkpoint().data.version == 3, "contested v3 checkpoint")
		check(
			ContestedCampaign.from_checkpoint(
				ContestedAuthoring.definition(), save.data
			).ok,
			"contested codec accepts v3"
		)
		check(
			not ProvinceCheckpoint.restore(ContestedAuthoring.definition(), save.data).ok,
			"province codec refuses contested v3"
		)
	var province_save: Dictionary = model.checkpoint()
	check(province_save.ok, "province v4 checkpoint")
	if province_save.ok:
		check(
			ContestedCampaign.from_checkpoint(c, province_save.data).ok
			and ProvinceCheckpoint.restore(c, province_save.data).ok,
			"province v4 accepted by contested and province codecs"
		)
		var cross_data: Dictionary = tie.checkpoint().data if tie != null else c
		check(
			not ProvinceCheckpoint.restore(c, cross_data).ok,
			"province codec rejects cross-content province save"
		)


func _test_f1_strategic_atomic() -> void:
	var c := StrategicAuthoring.definition()
	c.battlefield.width = 1
	var model := StrategicCampaign.create(c)
	check(model != null, "failed placement model")
	if model == null:
		return
	var before: Dictionary = model.snapshot()
	var checkpoint_before: Dictionary = model.checkpoint()
	var failed := model.travel("ford")
	check(not failed.ok and String(failed.get("reason", "")).contains("cannot place"),
		"failed strategic placement refused")
	check(
		(
			model.snapshot() == before
			and model.checkpoint() == checkpoint_before
			and not model.in_battle()
			and model.query("travel", "ford").ok
			and model.snapshot().battle_serial == 0
		),
		"failed strategic placement leaves no pending or consumed state"
	)
	check(model.recruit().ok, "failed placement leaves model usable")


func _test_f1_contested_atomic() -> void:
	var attack_config := ContestedAuthoring.definition()
	attack_config.provinces.ford.owner = "crimson"
	attack_config.armies["crimson-first"].province = "ford"
	for unit in attack_config.units:
		if unit.id == "crimson-raider":
			unit.province = "ford"
	attack_config.definitions["campaign:unit/7"] = {"life": 8}
	var attack := ContestedCampaign.create(attack_config)
	check(attack != null, "failing attack model")
	if attack != null:
		var before: Dictionary = attack.snapshot()
		var checkpoint_before: Dictionary = attack.checkpoint()
		var failed := attack.execute({"op": "travel", "army": "azure-first", "to": "ford"})
		check(
			not failed.ok and String(failed.get("reason", "")).contains("no display name"),
			"failed attack construction refused"
		)
		check(
			(
				attack.snapshot() == before
				and attack.checkpoint() == checkpoint_before
				and not attack.in_battle()
				and attack.pending_encounter() == null
				and attack.query({"op": "travel", "army": "azure-first", "to": "ford"}).ok
			),
			"failed attack construction leaves no pending or consumed state"
		)
	var site_config := ProvinceAuthoring.definition()
	site_config.province_rules.policy = {"explore": 0, "site": 0, "travel": 0, "service": 0}
	site_config.definitions["campaign:unit/8"] = {"life": 10}
	var site := ContestedCampaign.create(site_config)
	check(site != null, "failing site model")
	if site != null:
		check(site.execute({"op": "explore", "army": "azure-first"}).ok, "discover site")
		check(site.execute({"op": "end_turn"}).ok, "refresh site exploration move")
		check(site.execute({"op": "site", "army": "azure-first"}).ok, "open site choice")
		var before: Dictionary = site.snapshot()
		var quote: Dictionary = site.encounter_choice()
		var journal_before: Variant = site._native.journal()
		var failed := site.execute({
			"op": "decide", "choice": "fight", "token": quote.token
		})
		check(
			not failed.ok and String(failed.get("reason", "")).contains("no display name"),
			"failed site construction refused"
		)
		check(
			(
				site.snapshot() == before
				and site.encounter_choice() == quote
				and site._native.journal() == journal_before
				and not site.in_battle()
				and site.pending_encounter() == null
				and site.query({"op": "decide", "choice": "fight", "token": quote.token}).ok
			),
			"failed site decision preserves quote, serial, trace and journal"
		)
	# Chained defense construction failure preserves the completed old handle.
	var chain_config := ContestedAuthoring.definition()
	chain_config.provinces.ford.owner = "azure"
	chain_config.provinces.quarry.owner = "azure"
	chain_config.armies["azure-first"].province = "ford"
	chain_config.armies["crimson-first"].province = "watchpost"
	chain_config.armies["crimson-second"].province = "mill"
	for unit in chain_config.units:
		if unit.id == "azure-vanguard":
			unit.province = "ford"
		elif unit.id == "azure-guard":
			unit.province = "quarry"
			unit.army = ""
		elif unit.id == "crimson-raider":
			unit.province = "watchpost"
		elif unit.id == "crimson-patrol":
			unit.province = "mill"
			unit.def = "campaign:unit/13"
	chain_config.definitions["campaign:unit/13"] = {"life": 8}
	var chain := ContestedCampaign.create(chain_config)
	check(chain != null, "chained defense model")
	if chain == null:
		return
	var opened := chain.execute({"op": "end_turn"})
	check(opened.ok and chain.pending_encounter() != null, "first defense opened")
	var encounter := chain.pending_encounter()
	if encounter == null:
		return
	check(encounter.session.begin().ok, "first defense begins")
	for i in 64:
		if encounter.session.battle_complete():
			break
		check(
			encounter.session.issue_command(Policy.tactical_command(encounter.session)).accepted,
			"first defense tactical command"
		)
	check(encounter.session.battle_complete(), "first defense complete")
	var before: Dictionary = chain.snapshot()
	var journal_before: Variant = chain._native.journal()
	var failed := chain.finish(encounter)
	check(
		not failed.ok and String(failed.get("reason", "")).contains("no display name"),
		"chained defense continuation construction failed"
	)
	check(
		(
			chain.snapshot() == before
			and chain._native.journal() == journal_before
			and chain.pending_encounter() == encounter
			and chain.in_battle()
			and encounter.session.started
			and encounter.session.battle_complete()
		),
		"chained defense failure preserves old handle and all pre-command state"
	)
	var again := chain.finish(encounter)
	check(
		not again.ok and chain.snapshot() == before and chain.pending_encounter() == encounter,
		"failed chained defense retry remains atomic"
	)




func _test_f3_hash_provider_and_content_identity() -> void:
	var digest := Digest.new()
	check(
		digest.sha256_hex("abc") ==
		"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
		"known SHA-256 vector through adapter"
	)
	var good := Callable(digest, "sha256_hex")
	var bad := Callable(BadDigest.new(), "sha256_hex")
	var content := {"b": 2, "a": 1}
	check(
		EgoCampaignRules.new().content_fingerprint(content, good)
		== JSON.stringify(content).sha256_text(),
		"canonical content digest matches Godot canonical JSON"
	)
	check(
		EgoCampaignRules.new().content_fingerprint(content, bad) == "",
		"failed digest provider returns no fingerprint"
	)
	check(
		not str(EgoCampaignRules.new().replay_bounds_error(RefCounted.new())).is_empty(),
		"bounds conversion failure is not reported as clean"
	)
	check(
		not bool(EgoStrategicCampaign.new().create(
			StrategicAuthoring.definition(), bad
		).get("ok", false)),
		"failed provider refuses strategic publication"
	)
	check(
		not bool(EgoContestedCampaign.new().create(
			ContestedAuthoring.definition(), bad
		).get("ok", false)),
		"failed provider refuses contested publication"
	)
	var rules: Dictionary = Profile.defaults()
	var entries: Array = StrategicCampaign.create(StrategicAuthoring.definition()).snapshot().roster.entries.values()
	check(
		not bool(EgoCampaignRoster.new().build(entries, "rules", bad).get("ok", false)),
		"failed provider refuses roster publication"
	)
	var native_contested := EgoContestedCampaign.new()
	check(
		bool(native_contested.create(ContestedAuthoring.definition(), good).get("ok", false)),
		"native contested create with good provider"
	)
	var c := ContestedAuthoring.definition()
	var contested := ContestedCampaign.create(c)
	var saved: Dictionary = contested.checkpoint().data
	var changed := c.duplicate(true)
	changed.factions.azure.gold += 1
	check(
		(
			contested != null
			and not ContestedCampaign.from_checkpoint(changed, saved).ok
			and ContestedCampaign.from_checkpoint(c, saved).ok
		),
		"changed same-ID content fingerprint refused"
	)
	var native_province := EgoContestedCampaign.new()
	var province_def := ProvinceAuthoring.definition()
	province_def.province_rules.policy = {"explore": 0, "site": 0, "travel": 0, "service": 0}
	check(
		bool(native_province.create(province_def, good).get("ok", false)),
		"native province create"
	)
	check(
		bool(native_province.execute({"op": "explore", "army": "azure-first"}, good)
			.get("ok", false)),
		"native province explore"
	)
	check(
		bool(native_province.execute({"op": "end_turn"}, good).get("ok", false)),
		"native province end turn"
	)
	check(
		bool(native_province.execute({"op": "site", "army": "azure-first"}, good)
			.get("ok", false)),
		"native province site quote"
	)
	var quote: Dictionary = native_province.encounter_choice()
	var decide := {"op": "decide", "choice": "withdraw", "token": quote.token}
	var before: Dictionary = native_province.snapshot()
	check(not bool(native_province.query(decide, bad).get("ok", false)),
		"failed provider refuses decision query")
	check(not bool(native_province.execute(decide, bad).get("ok", false)),
		"failed provider refuses decision application")
	check(native_province.snapshot() == before,
		"failed provider publishes no partial decision state")
	check(bool(native_province.execute(decide, good).get("ok", false)),
		"decision remains retryable with a good provider")
	# Conversion failures reject before consuming an encounter outcome.
	var encounter_native := EgoProgressionEncounter.new()
	var empty_defs: Dictionary = {}
	check(
		not encounter_native.configure(
			empty_defs, rules, "case", "genesis", {"pack": "genesis"}
		),
		"documented encounter refuses invalid configuration"
	)


func _test_f5_queue_transaction_facade() -> void:
	var profile := Profile.new()
	check(profile.configure(Profile.defaults()), "queue profile configured")
	var unit := {
		"id": "guard", "def": "genesis:unit/1", "name": "Guard", "hero": false,
		"ordinary": true, "xp": 0, "level": 0, "medals": [], "medal_history": {},
		"upgrades": [], "schedule": [[["genesis:unit_upg/1", 1]]],
		"upgrade_defs": {"genesis:unit_upg/1": {"opcode": 2, "power": 1, "once": false, "need": 0}},
		"life": 10, "max_life": 10, "attack": 3, "counter": 2, "defence": 0,
		"ranged_defence": 0, "resist": 0, "morale": 10, "max_stamina": 10,
		"gold_upkeep": 1, "base_xp": 10, "exp_mod": 70,
	}
	var queue := Queue.new(profile, "source-correction", 7, {"guard": unit})
	check(queue != null, "queue facade")
	var bad := {
		"battle": "battle-bad", "winner": 0,
		"participants": {"guard": {"id": "guard", "alive": true, "life": 1}},
		"xp": {"awards": {"guard": {"xp": 1, "deferred": false}}},
	}
	var before_snapshot: Variant = queue._native.snapshot()
	var failed: Dictionary = queue.finalize(bad)
	check(not bool(failed.get("ok", false)), "queue facade rejects late medal failure")
	check(
		(
			queue._native.snapshot() == before_snapshot
			and queue.turn == 0 and queue.events.is_empty()
			and queue.roster.guard.life == 10 and queue.pending().is_empty()
		),
		"queue facade publishes no partial failure state"
	)
	check(not bool(queue.finalize(bad).get("ok", false)), "failed retry is not duplicate")
	var good_row := {
		"id": "guard", "alive": true, "side": 0, "summoned": false, "hero": false,
		"level": 0, "rounds": 1, "melee_kills": 0, "ranged_kills": 0,
		"melee_damage": 0, "ranged_damage": 0, "damage_received": 0,
		"casting_stamina": 0, "healing": 0, "stamina_spent": 0,
		"counter_kills": 0, "counter_damage": 0, "received_spell": 0,
		"received_melee": 0, "received_ranged": 0, "end_morale": 10,
		"map_bonus": 0, "life": 10,
	}
	var good := {
		"battle": "battle-1", "winner": 0,
		"participants": {"guard": good_row},
		"xp": {"awards": {"guard": {"xp": 1, "deferred": false}}},
	}
	check(bool(queue.finalize(good).get("ok", false)), "corrected outcome commits once")
	check(queue.turn == 1 and queue.events.size() > 0, "corrected outcome published")


func _initialize() -> void:
	_test_strategic_finish_lifetime()
	_test_province_action_and_checkpoint_guard()
	_test_f1_strategic_atomic()
	_test_f1_contested_atomic()
	_test_f3_hash_provider_and_content_identity()
	_test_f5_queue_transaction_facade()
	print("CX-043 corrections failures: ", failures)
	quit(failures)
