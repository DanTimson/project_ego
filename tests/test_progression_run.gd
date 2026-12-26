extends SceneTree

const Run = preload("res://core/progression/progression_run.gd")
var failures := 0


func check(condition: bool, label: String) -> void:
	if not condition:
		push_error(label)
		failures += 1


func _battle(route: String, rules: Dictionary) -> Run:
	var run := Run.new()
	check(run.start(route, rules).ok, route)
	check(run.fight().ok and run.checkpoint().is_empty(), "deployment")
	check(run.auto_battle().ok and not run.auto_battle().ok, "collect once")
	return run


func _pick(run: Run, row: Dictionary) -> bool:
	return run.resolve(row.id, row.owner, row.revision,
		"" if row.notification else row.choices[0]).ok


func _complete(run: Run) -> void:
	for n in 10:
		if run.pending().is_empty():
			return
		check(_pick(run, run.pending()[0]), "resolve eligible")
	check(false, "resolution loop")


func _genesis() -> void:
	var settings := Run.Profile.defaults()
	var run := _battle("genesis", settings)
	var rows := run.pending()
	check(rows.size() == 3 and not run.fight().ok, "mandatory")
	var hero: Dictionary = rows.back()
	var before := run.checkpoint()
	check(not run.resolve(hero.id, "rival", hero.revision, hero.choices[0]).ok
		and not run.resolve(hero.id, "player", "stale", hero.choices[0]).ok
		and run.checkpoint() == before, "atomic owner and stale checks")
	check(hero.kind == "hero" and _pick(run, hero) and not _pick(run, hero), "hero first")
	var data := run.checkpoint()
	var resumed := Run.new()
	check(resumed.restore(bytes_to_var(var_to_bytes(data))).ok
		and resumed.pending() == run.pending(), "mid-resolution replay")
	data.rules.per_battle = 0
	check(not Run.new().restore(data).ok, "settings fingerprint")
	_complete(resumed)
	settings.resolution = "strict"
	var strict := _battle("genesis", settings)
	check(not _pick(strict, strict.pending().back()), "strict order")
	_complete(strict)
	var roster: Dictionary = resumed.view().roster
	check(strict.view().roster == roster and roster.guard.level == 1 and roster.hero.level == 1
		and roster.guard.medals == [12] and roster.guard.upgrades.size() == 1, "same awards")
	check(resumed.fight().ok, "second encounter")
	var field: Combatant = resumed.session().scenario.units.guard
	check(field.life == roster.guard.life and field.life_base == roster.guard.max_life
		and field.defence == roster.guard.defence and field.counter_attack == roster.guard.counter
		and field.attack == roster.guard.attack, "persistent wounds and effects")
	check(resumed.auto_battle().ok, "finish second")
	_complete(resumed)
	check(resumed.view().phase == "complete", "two victories")
	settings.unit_choice = "auto"
	settings.weighting = "latest"
	settings.per_battle = 0
	var variant := _battle("genesis", settings)
	check(variant.view().roster.guard.medals.is_empty() and variant.view().roster.guard.level == 1,
		"independent limits and automatic upgrade")


func _policy_parity() -> void:
	var run := Run.new()
	check(run.start("genesis", Run.Profile.defaults()).ok and run.fight().ok,
		"policy parity setup")
	var session: ManualBattleSession = run.session()
	var side := session.active_side_id()
	var before := session.scenario.final_state()
	var native_choice: Dictionary = session.scenario.ai_choose_command(side)
	check(before == session.scenario.final_state(),
		"native single-choice query does not mutate")
	var expected: Dictionary = native_choice if not native_choice.is_empty() \
		else {"op": "end_phase"}
	var orders: int = run._journal.size()
	var stepped := run.step()
	check(stepped.ok and run._journal.size() == orders + 1 \
		and run._journal.back() == ["issue", expected],
		"progression caller forwards the native command")


func _transaction_retry() -> void:
	var run := Run.new()
	if not run.start("genesis", Run.Profile.defaults()).ok or not run.fight().ok:
		check(false, "transaction setup")
		return
	# Test-only injection: make detached finalize reject the outcome, after the
	# real tactical session completes. Remove the blocker before retrying.
	var previous: String = run._state._battle
	run._state._battle = "genesis-1"
	var before := run.view()
	var rejected := run.auto_battle()
	check(not rejected.ok and run.session() != null and run.session().battle_complete(), "finalize rejected")
	check(run.view() == before and run.pending().is_empty() and run.checkpoint().is_empty(),
		"no partial commit on rejection")
	var encounter := run._encounter
	check(encounter.preview_outcome().ok, "outcome remains available")
	var orders: int = run._journal.size()
	check(not run.issue({"op": "end_phase"}).ok and run._journal.size() == orders,
		"no tactical action after completion")
	run._state._battle = previous
	check(run.retry_finalize().ok and run.view().turn == 1 and run._journal.size() == orders,
		"retry commits exactly once without extra order")
	check(not run.retry_finalize().ok and not encounter.collect().ok, "duplicate refusal")
	var copy := Run.new()
	check(copy.restore(run.checkpoint()).ok and copy.checkpoint() == run.checkpoint(), "retry replay")


func _init() -> void:
	var defaults := Run.Profile.defaults()
	check(not Run.new().retry_finalize().ok, "retry without encounter")
	var unsupported := defaults.duplicate(true)
	unsupported.per_battle = 0
	var denied := Run.new().start("nh", unsupported)
	check(not denied.ok and denied.error.contains("no medal capability"), "unsupported NH medal policy")
	if FileAccess.file_exists("res://packs/genesis/data/unit.json"):
		_policy_parity()
		_genesis()
		_transaction_retry()
		for route in ["specialize", "promote"]:
			var milestone := _battle(route, defaults)
			_complete(milestone)
			var hero: Dictionary = milestone.view().roster.hero
			check(hero.level == (10 if route == "specialize" else 20)
				and hero.class_id != "genesis:hero_class/1", route)
	if FileAccess.file_exists("res://.local/cx036/nh-26.0620.f01/manifest.json"):
		var nh := _battle("nh", defaults)
		_complete(nh)
		var veteran: Dictionary = nh.view().roster.guard
		check(veteran.level == 1 and veteran.upgrades[0].begins_with("nh-26.0620.f01:"),
			"identified NH index")
	print("Expedition failures: ", failures)
	quit(failures)
