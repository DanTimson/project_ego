extends SceneTree

## CX-016 profile-qualified Genesis death-replacement acceptance coverage.

var failures := 0


func _check(ok: bool, label: String, detail: Variant = "") -> void:
	print("  %s  %s%s" % ["PASS" if ok else "FAIL", label,
		(" — " + str(detail)) if detail != "" else ""])
	if not ok:
		failures += 1


func _definition(name: String, life: int) -> Dictionary:
	return {"name": name, "tier": 1, "life_base": life,
		"stamina_base": 7, "morale_base": 9, "ammo_base": 3,
		"speed": 2, "modifiers": []}


func _provider(pack: String = "balance_mod", compatibility: String = "genesis",
		missing: Array = [], malformed: Array = []) -> ScenarioContentProvider:
	var definitions: Dictionary = {}
	for source in [21, 37, 56, 65]:
		if missing.has(source):
			continue
		var definition := _definition("modified-%d" % source, 100 + source)
		if malformed.has(source):
			definition["modifiers"] = ["malformed"]
		definitions["%s:unit/%d" % [pack, source]] = definition
	return ScenarioContentProvider.new(pack, definitions, "", "", "", {},
		compatibility)


func _fatal(tier: int, provider: Variant, profile := "genesis", override := "",
		with_marker := true) -> Scenario:
	var spec := _fatal_scenario_spec()
	spec.profile = profile
	spec.content_compatibility_override = override
	var victim: Dictionary = spec.sides[1].units[0]
	victim.tier = tier
	if not with_marker:
		victim.erase("statuses")
	var battle := Scenario.new(spec, null, provider)
	_check(battle.begin_battle().ok, "start fatal scenario")
	var result := battle.cmd_attack(battle.units.actor, battle.units.victim)
	_check(result.accepted and battle.units.victim.damage_received[0] > 0,
		"real fatal exchange")
	return battle


func _test_fixed_mapping_and_modded_pack() -> void:
	print("\n[A/B] fixed mapping and modified compatible pack")
	_check([GenesisDeathReplacementResolver.source_record_for_tier(1),
		GenesisDeathReplacementResolver.source_record_for_tier(2),
		GenesisDeathReplacementResolver.source_record_for_tier(3),
		GenesisDeathReplacementResolver.source_record_for_tier(4)] == [21, 37, 56, 65],
		"dedicated resolver owns exact Genesis mapping")
	_check(GenesisDeathReplacementResolver.source_record_for_tier(0) == -1,
		"invalid tier fails explicit lookup")
	var resolver := GenesisDeathReplacementResolver.new("genesis", _provider())
	_check(resolver.configuration_error == "", "strict compatible preflight succeeds")
	var battle := _fatal(1, _provider())
	var unit: Combatant = battle.units.victim
	_check(unit.definition_id == 21 and unit.name == "modified-21",
		"tier 1 resolves modified source record 21")
	_check(unit.alive and unit.life == 121 and unit.content_id == "balance_mod:unit/21",
		"generic lifecycle restores selected modified definition")


func _test_collision_independence_and_override() -> void:
	print("\n[C/D] numeric collision, rules independence, explicit override")
	var collision := _provider("unrelated", "unspecified")
	var mismatch := GenesisDeathReplacementResolver.new("genesis", collision)
	_check(mismatch.configuration_error.contains("Genesis-compatible"),
		"Genesis rules reject non-compatible numeric collision")
	for provider in [collision, _provider()]:
		var battle := _fatal(1, provider, "native")
		_check(not battle.units.victim.alive and battle.runtime_error.is_empty(),
			"native ignores matching source numbers even with compatible content")
	var override := GenesisDeathReplacementResolver.new("genesis",
		_provider("odd_name", "new_horizons"), "genesis")
	var state := override.normalized_state()
	_check(state.compatibility_override and state.compatibility_source == "load_override",
		"explicit override is normalized and observable")
	_check(_fatal(4, _provider("odd_name", "new_horizons"), "genesis", "genesis").units.victim.definition_id == 65,
		"override retains fixed mapping")


func _test_strict_and_permissive() -> void:
	print("\n[E/F] strict validation and permissive incomplete content")
	var missing := GenesisDeathReplacementResolver.new(
		"genesis", _provider("partial", "genesis", [56]))
	_check(missing.configuration_error != ""
		and missing.diagnostics.any(func(d): return d.get("source_record") == 56),
		"strict preflight validates all targets and fails closed")
	var malformed := GenesisDeathReplacementResolver.new(
		"genesis", _provider("bad", "genesis", [], [37]))
	_check(malformed.configuration_error != ""
		and malformed.diagnostics.any(func(d): return d.get("source_record") == 37),
		"malformed target fails strict preflight")
	var permissive := GenesisDeathReplacementResolver.new(
		"genesis", _provider("partial", "genesis", [56]), "", "permissive")
	_check(permissive.configuration_error == ""
		and permissive.diagnostics.any(func(d): return d.get("source_record") == 56),
		"permissive retains durable missing-target diagnostic")
	var provider := _provider("partial", "genesis", [56])
	_check(_fatal(1, provider).units.victim.definition_id == 21, "present tier resolves")
	var unrelated := _fatal(3, provider, "genesis", "", false)
	_check(unrelated.runtime_error.is_empty() and not unrelated.units.victim.alive,
		"unrelated path remains usable")
	_check(_fatal(3, provider).runtime_error.contains("source record 56"),
		"missing tier fails explicitly only when exercised")
	_check(not _fatal(5, provider).runtime_error.is_empty(), "unsupported tier fails explicitly")


func _fatal_scenario_spec() -> Dictionary:
	return {"name": "deferred replacement failure", "profile": "genesis", "seed": 3,
		"death_replacement_load_mode": "permissive",
		"battlefield": {"width": 2, "height": 1},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 1,
				"units": [{"id": "actor", "name": "actor", "at": [0, 0],
					"attack": 100, "counter_attack": 0, "life": 10,
					"stamina": 10, "morale": 10, "speed": 2}]},
			{"id": 1, "leader_initiative": 0,
				"units": [{"id": "victim", "name": "victim", "at": [1, 0],
					"tier": 5, "life": 1, "counter_attack": 0,
					"stamina": 10, "morale": 10, "speed": 1,
					"statuses": [{"id": "replacement-bearing", "modifiers": [{
						"ability": GenesisDeathReplacementResolver.GENESIS_REPLACEMENT_MARKER,
						"handler": "noop"}]}]}]},
		], "commands": []}


func _test_permissive_scenario_failure_is_visible_and_coherent() -> void:
	print("\n[CX-018 B integration] deferred unresolved replacement")
	var scenario := Scenario.new(_fatal_scenario_spec(), null, _provider())
	var session := ManualBattleSession.new(scenario)
	var begun := session.begin()
	var result := session.issue_command({
		"op": "attack", "unit": "actor", "target": "victim"})
	var victim: Combatant = scenario.units["victim"]
	_check(bool(begun["ok"]) and bool(result["errored"])
			and String(result["runtime_error"]).contains("tier 1..4"),
		"Scenario command exposes deferred replacement failure",
		str(result))
	_check(not victim.alive and victim.life == 0
			and not scenario.field.has_unit(victim)
			and not scenario.state.sides[1].living().has(victim),
		"fail-closed victim has coherent life, living, and occupancy state")
	_check(not session.selectable_units().has(victim)
			and session.battle_complete() and session.winning_side_id() == 0,
		"activation/selectability and battle-over ignore the failed victim")
	var follow_up := session.issue_command({"op": "end_phase"})
	_check(not bool(follow_up["accepted"])
			and String(follow_up["reason"]).contains("fatal resolution failure"),
		"manual session halts after the visible lifecycle error")


func _scenario_spec() -> Dictionary:
	return {"name": "replacement composition", "profile": "genesis", "seed": 1,
		"battlefield": {"width": 2, "height": 1},
		"sides": [
			{"id": 0, "units": [{"name": "actor", "at": [0, 0]}]},
			{"id": 1, "units": [{"name": "target", "at": [1, 0]}]},
		], "commands": []}


func _test_scenario_composition_root() -> void:
	print("\n[integration] Scenario strict/permissive composition root")
	var mismatch := Scenario.new(_scenario_spec(), null,
		_provider("collision", "unspecified"))
	_check(mismatch.construction_error.contains("Genesis-compatible")
		and mismatch.field == null,
		"strict mismatch fails before battle construction")
	var strict := Scenario.new(_scenario_spec(), null, _provider())
	_check(strict.construction_error == ""
		and strict.death_replacement_state.content_compatibility == "genesis",
		"strict compatible Scenario validates all targets")
	var missing := Scenario.new(_scenario_spec(), null,
		_provider("partial", "genesis", [65]))
	_check(missing.construction_error != "" and missing.field == null,
		"strict missing target fails before commands")
	var permissive_spec := _scenario_spec()
	permissive_spec["death_replacement_load_mode"] = "permissive"
	var permissive := Scenario.new(permissive_spec, null,
		_provider("partial", "genesis", [65]))
	permissive.cmd_rest(permissive.units["actor"])
	_check(permissive.construction_error == "" and permissive.units["actor"].resting,
		"permissive missing target preserves unrelated battle operation")
	var override_spec := _scenario_spec()
	override_spec["content_compatibility_override"] = "genesis"
	var overridden := Scenario.new(override_spec, null,
		_provider("odd", "new_horizons"))
	_check(overridden.construction_error == ""
		and overridden.death_replacement_state.compatibility_override,
		"Scenario exposes explicit compatibility override")


func _init() -> void:
	_test_fixed_mapping_and_modded_pack()
	_test_collision_independence_and_override()
	_test_strict_and_permissive()
	_test_scenario_composition_root()
	_test_permissive_scenario_failure_is_visible_and_coherent()
	print("\n%s" % ("ALL PASS" if failures == 0 else "%d FAILURES" % failures))
	quit(0 if failures == 0 else 1)
