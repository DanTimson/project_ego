extends SceneTree

## CX-042 workstream I1: exact typed native boundary tests.
##
## Exercises the GDExtension boundary directly: exact i64 integers above 2^53,
## strict rejection of malformed inputs and partial snapshots (atomically),
## native legacy RNG trace, per-unit action grants/refusals/provenance, and
## focused adapter parity between the public Scenario path and the native
## EgoBattle. This is adapter parity, not an independent simulation; sealed
## baseline probe comparison belongs to the migration gate.

var failures: int = 0

func _melee_spec() -> Dictionary:
	return {
		"name": "adapter melee parity", "profile": "native", "seed": 20260726,
		"battlefield": {"width": 5, "height": 2},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
				_unit("actor", "Actor", [0, 0], {"attack": 8, "counter_attack": 3,
					"life": 30, "speed": 3, "stamina": 10})]},
			{"id": 1, "leader_initiative": 1, "units": [
				_unit("target", "Target", [1, 0], {"attack": 5,
					"counter_attack": 4, "life": 30, "speed": 2, "stamina": 10})]},
		],
		"commands": [
			{"op": "attack", "unit": "actor", "target": "target"},
			{"op": "end_phase"},
			{"op": "move", "unit": "target", "to": [2, 0]},
		],
	}


func _genesis_spec() -> Dictionary:
	return {
		"name": "adapter genesis parity", "profile": "genesis", "seed": 42,
		"death_replacement_load_mode": "permissive",
		"battlefield": {"width": 4, "height": 2},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
				_unit("actor", "Actor", [0, 0], {"attack": 8, "counter_attack": 0,
					"life": 30, "speed": 3, "stamina": 10})]},
			{"id": 1, "leader_initiative": 1, "units": [
				_unit("target", "Target", [1, 0], {"attack": 0,
					"counter_attack": 0, "life": 30, "speed": 1, "stamina": 10})]},
		],
		"commands": [{"op": "attack", "unit": "actor", "target": "target"}],
	}


func _manual_spec() -> Dictionary:
	return {
		"name": "adapter manual parity", "profile": "native", "seed": 7,
		"battlefield": {"width": 5, "height": 3},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 2, "units": [
				_unit("actor", "Actor", [0, 0], {"speed": 3, "attack": 8,
					"life": 30, "stamina": 10}),
				_unit("ally", "Ally", [0, 2], {"speed": 1, "life": 20})]},
			{"id": 1, "leader_initiative": 1, "units": [
				_unit("target", "Target", [3, 0], {"speed": 2, "life": 30})]},
		],
	}


func _ai_spec() -> Dictionary:
	return {
		"name": "adapter AI parity", "profile": "native", "seed": 42,
		"battlefield": {"width": 5, "height": 2},
		"sides": [
			{"id": 0, "name": "Azure", "is_attacker": true, "leader_initiative": 2,
				"units": [_unit("azure", "Azure", [0, 0], {"life": 50,
					"speed": 2, "attack": 8, "counter_attack": 6, "defence": 2,
					"stamina": 10})]},
			{"id": 1, "name": "Crimson", "leader_initiative": 1,
				"units": [_unit("crimson", "Crimson", [4, 0], {"life": 50,
					"speed": 2, "attack": 7, "counter_attack": 5, "defence": 2,
					"stamina": 10})]},
		],
	}


func _check(ok: bool, what: String) -> void:
	print("  %s  %s" % ["PASS" if ok else "FAIL", what])
	if not ok:
		failures += 1


func _canonical(value: Variant) -> String:
	match typeof(value):
		TYPE_DICTIONARY:
			var keys: Array = (value as Dictionary).keys()
			keys.sort_custom(func(a: Variant, b: Variant) -> bool:
				return String(a) < String(b))
			var parts: Array[String] = []
			for key in keys:
				parts.append("%s:%s" % [JSON.stringify(String(key)),
					_canonical(value[key])])
			return "{" + ",".join(parts) + "}"
		TYPE_ARRAY:
			var items: Array[String] = []
			for item in value:
				items.append(_canonical(item))
			return "[" + ",".join(items) + "]"
		TYPE_INT:
			return "i:" + str(value)
		TYPE_FLOAT:
			return "f:" + str(value)
		TYPE_STRING_NAME:
			return "s:" + String(value)
		TYPE_STRING:
			return "s:" + String(value)
		TYPE_VECTOR2I:
			return _canonical([int(value.x), int(value.y)])
		TYPE_BOOL:
			return "b:" + str(value)
		TYPE_NIL:
			return "n:"
		_:
			return "?" + var_to_str(value)


func _unit(id: String, name: String, at: Array, extra: Dictionary = {}) -> Dictionary:
	var out := {"id": id, "name": name, "at": at, "life": 20, "attack": 5,
		"counter_attack": 0, "defence": 1, "stamina": 10, "morale": 10, "speed": 2}
	out.merge(extra, true)
	return out


func _exact_integers() -> void:
	print("\n[exact integers above 2^53]")
	var big: int = 9007199254740993
	var negative_big: int = -9007199254740995
	var spec := {
		"name": "exact identities", "profile": "native", "seed": big,
		"battlefield": {"width": 3, "height": 2},
		"sides": [
			{"id": big, "is_attacker": true, "leader_initiative": 5, "units": [
				_unit("actor", "Actor", [0, 0], {
					"definition_id": big, "tier": negative_big,
					"original_definition": {"definition_id": big, "tier": negative_big},
					"morale_break_accumulator": big,
					"damage_received": [big, negative_big, 0, 2]})
			]},
			{"id": negative_big, "units": [_unit("target", "Target", [1, 0])]},
		],
	}
	var battle := EgoBattle.new()
	var built: Dictionary = battle.build(spec)
	_check(bool(built["ok"]) and String(built["construction_error"]) == "",
		"typed build with >2^53 identities succeeds")
	_check(typeof(built["seed"]) == TYPE_INT and int(built["seed"]) == big,
		"build reply seed stays an exact TYPE_INT")
	_check(battle.seed() == big, "Battle.seed preserves 2^53+1")
	var final: Dictionary = battle.final_state()
	_check(typeof(final["actor"]["damage_received"][0]) == TYPE_INT
		and int(final["actor"]["damage_received"][0]) == big,
		"final state damage_received preserves exact >2^53 int")
	_check(typeof(final["actor"]["damage_received"][1]) == TYPE_INT
		and int(final["actor"]["damage_received"][1]) == negative_big,
		"final state preserves exact negative >2^53 int")
	var snap: Dictionary = battle.snapshot()
	var snap_units: Array = snap["units"]
	var actor_snap: Dictionary = {}
	for unit in snap_units:
		if String(unit["instance_id"]) == "actor":
			actor_snap = unit
			break
	_check(typeof(snap["seed"]) == TYPE_INT and int(snap["seed"]) == big,
		"snapshot seed stays exact TYPE_INT")
	_check(typeof(actor_snap["definition_id"]) == TYPE_INT
		and int(actor_snap["definition_id"]) == big,
		"snapshot definition_id stays exact TYPE_INT")
	_check(typeof(actor_snap["tier"]) == TYPE_INT
		and int(actor_snap["tier"]) == negative_big,
		"snapshot tier stays exact TYPE_INT")
	_check(typeof(actor_snap["morale_break_accumulator"]) == TYPE_INT
		and int(actor_snap["morale_break_accumulator"]) == big,
		"snapshot morale accumulator stays exact TYPE_INT")
	_check(int(snap["sides"][0]["id"]) == big
		and int(snap["sides"][1]["id"]) == negative_big,
		"side ids stay exact signed i64")
	var restored := EgoBattle.new()
	restored.build(spec)
	var restore_reply: Dictionary = restored.restore(snap)
	_check(bool(restore_reply["ok"]), "restore accepts exact snapshot")
	_check(_canonical(restored.snapshot()) == _canonical(snap),
		"restored snapshot is byte-exact by typed value")
	_check(_canonical(restored.final_state()) == _canonical(final),
		"restored final state matches")

	# Float where integer is required must be rejected, not rounded/cast,
	# and a rejected build leaves the existing battle untouched.
	var before := _canonical(battle.snapshot())
	var float_spec: Dictionary = spec.duplicate(true)
	float_spec["seed"] = 9007199254740992.0
	var rejected: Dictionary = battle.build(float_spec)
	_check(not bool(rejected["ok"])
		and String(rejected["error"]).contains("seed must be an integer, found float"),
		"float seed rejected without casting")
	_check(_canonical(battle.snapshot()) == before,
		"rejected build leaves installed battle unchanged")
	var float_stat: Dictionary = spec.duplicate(true)
	float_stat["sides"][0]["units"][0]["life"] = 20.5
	rejected = battle.build(float_stat)
	_check(not bool(rejected["ok"])
		and String(rejected["error"]).contains("life must be an integer, found float"),
		"float unit stat rejected")
	var string_stat: Dictionary = spec.duplicate(true)
	string_stat["sides"][0]["units"][0]["attack"] = "5"
	rejected = battle.build(string_stat)
	_check(not bool(rejected["ok"])
		and String(rejected["error"]).contains("attack must be an integer, found string"),
		"string integer field rejected")
	var huge_at: Dictionary = spec.duplicate(true)
	huge_at["sides"][0]["units"][0]["at"] = [9007199254740993, 0]
	rejected = battle.build(huge_at)
	_check(not bool(rejected["ok"])
		and String(rejected["error"]).contains("32-bit coordinate range"),
		"out-of-range coordinate rejected")
	var zero_width: Dictionary = spec.duplicate(true)
	zero_width["battlefield"]["width"] = 0
	rejected = battle.build(zero_width)
	_check(not bool(rejected["ok"])
		and String(rejected["error"]).contains("dimensions must be positive"),
		"zero field dimension rejected")


func _malformed_and_atomicity() -> void:
	print("\n[malformed inputs and refusal atomicity]")
	var spec := {
		"name": "atomic", "profile": "native", "seed": 5,
		"battlefield": {"width": 3, "height": 2},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 5, "units": [
				_unit("actor", "Actor", [0, 0])]},
			{"id": 1, "units": [_unit("target", "Target", [1, 0])]},
		],
	}
	var battle := EgoBattle.new()
	_check(bool(battle.build(spec)["ok"]), "valid battle builds")
	_check(bool(battle.begin_battle()["ok"]), "battle begins")
	_check(bool(battle.execute_command({"op": "rest", "unit": "actor"})["ok"]),
		"command executes")
	var before := _canonical(battle.snapshot())

	for missing in ["units", "rng", "field", "action_provenance", "resolver", "actions"]:
		var partial: Dictionary = battle.snapshot().duplicate(true)
		partial.erase(missing)
		var reply: Dictionary = battle.restore(partial)
		_check(not bool(reply["ok"])
			and String(reply.get("error", "")).contains("missing required field"),
			"partial snapshot missing '%s' rejected" % missing)
		_check(_canonical(battle.snapshot()) == before,
			"rejected partial snapshot leaves state unchanged (%s)" % missing)

	var wrong_seed: Dictionary = battle.snapshot().duplicate(true)
	wrong_seed["seed"] = 5.0
	var reply: Dictionary = battle.restore(wrong_seed)
	_check(not bool(reply["ok"])
		and String(reply.get("error", "")).contains("seed must be an integer"),
		"snapshot with float seed rejected")
	_check(_canonical(battle.snapshot()) == before, "wrong-type snapshot atomic")

	var wrong_rng: Dictionary = battle.snapshot().duplicate(true)
	wrong_rng["rng"]["kind"] = "bogus"
	reply = battle.restore(wrong_rng)
	_check(not bool(reply["ok"])
		and String(reply.get("error", "")).contains("rng.kind"),
		"snapshot with invalid rng kind rejected")
	_check(_canonical(battle.snapshot()) == before, "invalid rng snapshot atomic")

	var wrong_life: Dictionary = battle.snapshot().duplicate(true)
	wrong_life["units"][0]["life"] = 20.5
	reply = battle.restore(wrong_life)
	_check(not bool(reply["ok"])
		and String(reply.get("error", "")).contains("life must be an integer"),
		"snapshot with float unit life rejected")
	_check(_canonical(battle.snapshot()) == before, "float unit snapshot atomic")

	# A command list is validated in full before any command executes.
	var commands := [
		{"op": "end_phase"},
		{"op": "move", "unit": "actor", "to": [1.5, 0]},
	]
	var run_reply: Dictionary = battle.run(commands)
	_check(not bool(run_reply["ok"])
		and String(run_reply.get("error", "")).contains("commands[1]"),
		"malformed second command rejects entire command list")
	_check(_canonical(battle.snapshot()) == before,
		"rejected command list executes nothing")

	var bad_command: Dictionary = battle.execute_command({"op": 7, "unit": "actor"})
	_check(not bool(bad_command["ok"])
		and String(bad_command.get("error", "")).contains("command.op must be a string"),
		"malformed single command rejected")
	_check(_canonical(battle.snapshot()) == before,
		"malformed single command does not mutate state")

	var unknown_field: Dictionary = spec.duplicate(true)
	unknown_field["sides"][0]["units"][0]["mystery"] = 1
	var failed := EgoBattle.new()
	var built: Dictionary = failed.build(unknown_field)
	_check(bool(built["ok"])
		and String(built["construction_error"]).contains("unknown construction field"),
		"unknown unit field is a construction error")
	_check((failed.final_state() as Dictionary).is_empty(),
		"failed construction exposes no playable state")

	# Wrong top-level input type is rejected without touching the battle.
	reply = battle.build([])
	_check(not bool(reply["ok"]), "array spec rejected at build")
	_check(_canonical(battle.snapshot()) == before, "array spec atomic")


func _legacy_trace() -> void:
	print("\n[legacy RNG trace at the consumption seam]")
	var native := EgoLegacy.new()
	native.seed_with(1, "")
	native.enable_trace(true)
	var rolled: Dictionary = native.below(7)
	_check(bool(rolled["ok"]) and int(rolled["value"]) == 6, "EgoLegacy below draw")
	var trace: Array = native.trace()
	_check(trace.size() == 1, "native records one trace entry")
	if trace.size() == 1:
		var entry: Dictionary = trace[0]
		_check(typeof(entry["bound"]) == TYPE_INT and int(entry["bound"]) == 7
			and int(entry["state_before"]) == 1
			and int(entry["state_after"]) == 2745024
			and int(entry["advances"]) == 1
			and int(entry["value"]) == 6
			and String(entry["consumer"]) == "below"
			and String(entry["epoch"]) == "unseeded",
			"trace entry matches sealed genesis_charge baseline exactly")
		_check(typeof(entry["state_before"]) == TYPE_INT
			and typeof(entry["state_after"]) == TYPE_INT,
			"trace state values stay exact TYPE_INT")

	var legacy := LegacyRng.new(1)
	_check(legacy.trace.is_empty(), "GD wrapper trace starts empty")
	legacy.enable_trace(true)
	_check(legacy.roll(7, &"combat") == 6, "GD wrapper delegates draw")
	_check(_canonical(legacy.trace) == _canonical(trace),
		"GD wrapper exposes the native trace unchanged")
	var saved_trace := legacy.trace.duplicate(true)
	var snap := legacy.snapshot()
	_check(_canonical(snap) == _canonical({"state": 2745024, "calls": 1, "epoch": "unseeded"}),
		"public snapshot shape preserved")
	legacy.restore(snap)
	_check(_canonical(legacy.trace) == _canonical(saved_trace),
		"public restore preserves accumulated trace")
	legacy.roll(9, &"combat")
	_check(legacy.trace.size() == 2
		and int(legacy.trace[1]["state_before"]) == 2745024,
		"draw after restore records restored state_before")
	var no_trace := LegacyRng.new(1)
	no_trace.roll(7, &"combat")
	_check(no_trace.trace.is_empty(), "tracing disabled records no entry")

	var weighted := EgoLegacy.new()
	weighted.seed_with(5, "epoch-a")
	weighted.enable_trace(true)
	var choice: Dictionary = weighted.weighted(PackedInt64Array([3, 4]))
	_check(bool(choice["ok"]), "weighted draw ok")
	if bool(choice["ok"]):
		var value: Dictionary = choice["value"]
		var entries: Array = weighted.trace()
		_check(entries.size() == 1
			and int(entries[0]["bound"]) == int(value["total"])
			and int(entries[0]["value"]) == int(value["rolled"])
			and String(entries[0]["epoch"]) == "epoch-a",
			"weighted selection records one ordered trace entry")

	# Battle-level legacy capture and restore from a self-contained fixture.
	var genesis_spec: Dictionary = _genesis_spec()
	var battle := EgoBattle.new()
	_check(bool(battle.build(genesis_spec)["ok"]), "genesis spec builds typed")
	battle.enable_rng_trace(true)
	var result_reply: Dictionary = battle.run(genesis_spec["commands"])
	_check(bool(result_reply["ok"]), "genesis scripted run ok")
	var result: Dictionary = result_reply["value"]
	var rng: Dictionary = result["rng"]
	_check(String(rng["kind"]) == "legacy" and int(rng["calls"]) >= 1
		and String(rng["epoch"]) == "unseeded",
		"battle legacy RNG snapshot preserved")
	_check(rng.has("trace") and not (rng["trace"] as Array).is_empty()
		and String((rng["trace"] as Array)[0]["consumer"]) == "below",
		"battle legacy trace records at the consumption seam")
	var battle_snap: Dictionary = battle.snapshot()
	var restored := EgoBattle.new()
	restored.build(genesis_spec)
	_check(bool(restored.restore(battle_snap)["ok"]),
		"legacy battle snapshot restores")
	_check(_canonical(restored.snapshot()) == _canonical(battle_snap),
		"legacy trace/tracing state round-trips in snapshot")
	_check(bool(restored.snapshot()["rng"]["tracing"])
		and not (restored.snapshot()["rng"]["trace"] as Array).is_empty(),
		"restored legacy trace and tracing flag survive")
	# Other profile: enabling legacy trace is a harmless no-op on named RNG.
	var named_spec: Dictionary = _melee_spec()
	var named := EgoBattle.new()
	named.build(named_spec)
	named.enable_rng_trace(true)
	var named_reply: Dictionary = named.run([])
	_check(bool(named_reply["ok"])
		and String(named_reply["value"]["rng"]["kind"]) == "named",
		"named RNG invariants unaffected by legacy trace plumbing")

	# Zero/no-draw boundaries, ordered contiguous state, enable/disable
	# preservation, and the public wrapper's weighted path.
	var zero := LegacyRng.new(1)
	zero.enable_trace(true)
	_check(zero.roll(0) == 0 and zero.calls == 0 and zero.trace.is_empty(),
		"roll(0) consumes nothing and records no trace")
	_check(zero.below(0) == 0 and zero.calls == 0 and zero.trace.is_empty(),
		"below(0) consumes nothing and records no trace")
	_check(zero.below(1) == 0 and zero.calls == 1 and zero.trace.size() == 1
		and typeof(zero.trace[0]["bound"]) == TYPE_INT
		and int(zero.trace[0]["bound"]) == 1
		and int(zero.trace[0]["advances"]) == 1
		and int(zero.trace[0]["state_before"]) == 1,
		"below(1) consumes one value and records its trace entry")

	var ordered := LegacyRng.new(1)
	ordered.enable_trace(true)
	ordered.roll(7)
	var first_after := int(ordered.trace[0]["state_after"])
	ordered.roll(9)
	_check(ordered.trace.size() == 2
		and int(ordered.trace[1]["bound"]) == 9
		and int(ordered.trace[1]["state_before"]) == first_after,
		"multiple draws record ordered contiguous trace entries")

	var toggled := LegacyRng.new(1)
	toggled.enable_trace(true)
	toggled.roll(7)
	var recorded := toggled.trace.duplicate(true)
	toggled.enable_trace(false)
	toggled.roll(7)
	_check(_canonical(toggled.trace) == _canonical(recorded),
		"disabling trace keeps existing entries")
	var enabled_from := int(toggled.snapshot()["state"])
	toggled.enable_trace(true)
	toggled.roll(7)
	_check(toggled.trace.size() == 2
		and int(toggled.trace[1]["state_before"]) == enabled_from,
		"re-enabling trace resumes from the current state")

	var off_restore := LegacyRng.new(1)
	off_restore.roll(7)
	var off_snapshot := off_restore.snapshot()
	off_restore.enable_trace(true)
	off_restore.roll(9)
	var off_trace := off_restore.trace.duplicate(true)
	off_restore.enable_trace(false)
	off_restore.restore(off_snapshot)
	_check(_canonical(off_restore.trace) == _canonical(off_trace),
		"restore preserves accumulated trace when tracing is disabled")
	off_restore.roll(9)
	_check(_canonical(off_restore.trace) == _canonical(off_trace),
		"restore preserves the disabled tracing flag")

	var direct := EgoLegacy.new()
	direct.seed_with(5, "epoch-a")
	direct.enable_trace(true)
	var direct_choice: Dictionary = direct.weighted(PackedInt64Array([3, 4]))
	var wrapper_weighted := LegacyRng.new(5)
	wrapper_weighted.seed_with(5, "epoch-a")
	wrapper_weighted.enable_trace(true)
	var wrapper_choice: Array = wrapper_weighted.weighted(["alpha", "beta"], [3, 4])
	_check(_canonical(wrapper_weighted.trace) == _canonical(direct.trace()),
		"public weighted wrapper matches native trace")
	_check(bool(direct_choice["ok"])
		and int(direct_choice["value"]["index"])
			== ["alpha", "beta"].find(wrapper_choice[0]),
		"public weighted selection matches native choice")


func _grant_spec(profile_mode: String) -> Dictionary:
	var actions := [
		{"id": "crushing_blow", "source_id": 59, "name": "Crushing",
			"target": "enemy_melee", "cost_stamina": 0, "cost_ammo": 0,
			"consumes_action": true, "attack_surcharge": true,
			"free_action_for": [], "magnitude": 0, "is_attack": true,
			"damage_scale": 1.5, "suppresses": [], "scales": [],
			"excluded_targets": [], "grants": [], "notes": ""},
		{"id": "shield_bash", "source_id": 388, "name": "Shield Bash",
			"target": "enemy_melee", "cost_stamina": 1, "cost_ammo": 0,
			"consumes_action": true, "attack_surcharge": true,
			"free_action_for": [], "magnitude": 2, "is_attack": true,
			"damage_scale": 0.0, "suppresses": [], "scales": [],
			"excluded_targets": [], "grants": [], "notes": ""},
		{"id": "alpha:action/700", "source_id": 700, "name": "Declared",
			"target": "enemy_melee", "cost_stamina": 0, "cost_ammo": 0,
			"consumes_action": true, "attack_surcharge": false,
			"free_action_for": [], "magnitude": 2, "is_attack": false,
			"damage_scale": 1.0, "suppresses": [], "scales": [],
			"excluded_targets": [], "grants": [], "notes": "",
			"__validated_declarative_recipe": {
				"version": 1,
				"operations": [{"kind": "resource_delta",
					"amount_kind": "negative_action_magnitude"}],
			}},
	]
	var spec := {
		"name": "grants", "profile": "native", "seed": 7,
		"battlefield": {"width": 4, "height": 2},
		"actions": actions,
		"action_load_mode": profile_mode,
		"action_composition": {
			"pack": "alpha", "profile": "native", "mode": profile_mode,
			"ok": true,
			"source_map": {59: "crushing_blow", 388: "shield_bash",
				700: "alpha:action/700"},
			"grants": {
				"alpha:unit/1": [
					{"canonical_id": "crushing_blow", "overrides": {}},
					{"canonical_id": "alpha:action/700",
						"overrides": {"magnitude": 5}},
				],
				"alpha:unit/2": [
					{"canonical_id": "shield_bash",
						"overrides": {"magnitude": 4}},
				],
			},
			"refusals": {
				"alpha:unit/2": {"ghost:action/9": "unresolved required grant"},
			},
			"diagnostics": [],
		},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 5, "units": [
				_unit("actor", "Actor", [0, 0], {
					"life": 40, "life_base": 40, "attack": 9,
					"defence": 3, "speed": 3,
					"__scenario_resolved_content_id": "alpha:unit/1",
					"__scenario_action_grants": [{"source_id": 388}],
				}),
				_unit("inline", "Inline", [0, 1], {"life": 40, "life_base": 40}),
			]},
			{"id": 1, "units": [
				_unit("target", "Target", [1, 0], {
					"life": 40, "life_base": 40,
					"__scenario_resolved_content_id": "alpha:unit/2",
				}),
			]},
		],
	}
	return spec


func _grants_and_provenance() -> void:
	print("\n[per-unit grants, refusals and provenance]")
	var spec := _grant_spec("strict")
	var battle := EgoBattle.new()
	var built: Dictionary = battle.build(spec)
	_check(bool(built["ok"]) and String(built["construction_error"]) == "",
		"normalized grant spec builds")
	var snap: Dictionary = battle.snapshot()
	var provenance: Dictionary = snap["action_provenance"]
	_check(String(provenance["pack"]) == "alpha"
		and String(provenance["mode"]) == "strict"
		and provenance["inline_actions"].has("crushing_blow"),
		"provenance records pack/mode/inline identities")
	var actor_prov: Dictionary = provenance["units"]["actor"]
	var target_prov: Dictionary = provenance["units"]["target"]
	_check(int(snap["unit_actions"]["actor"]["alpha:action/700"]["magnitude"]) == 5,
		"per-unit magnitude override is isolated")
	_check(int(snap["unit_actions"]["target"]["shield_bash"]["magnitude"]) == 4,
		"composition grant override applies per unit")
	_check(snap["unit_actions"]["inline"].has("crushing_blow"),
		"inline fixture actions are granted to every battle unit")
	_check(String(snap["action_refusals"]["target"]["ghost:action/9"])
		== "unresolved required grant", "composition refusal retained")

	_check(bool(battle.begin_battle()["ok"]), "grant battle begins")
	var inline_reply: Dictionary = battle.execute_command({
		"op": "action", "unit": "inline", "action": "crushing_blow",
		"target": "target"})
	_check(bool(inline_reply["ok"])
		and String(inline_reply["value"]["reason"]) == "",
		"granted inline action executes per unit")
	var target_before: int = int(battle.final_state()["target"]["stamina"])
	var declared: Dictionary = battle.execute_command({
		"op": "action", "unit": "actor", "action": "alpha:action/700",
		"target": "target"})
	_check(bool(declared["ok"]) and bool(declared["value"]["accepted"]),
		"declarative per-unit action executes")
	_check(int(battle.final_state()["target"]["stamina"]) == target_before - 5,
		"declarative magnitude 5 drain applies only to that unit's grant")
	var end_phase: Dictionary = battle.execute_command({"op": "end_phase"})
	_check(bool(end_phase["ok"]), "end phase switches active side")
	# Inline fixture actions are granted to every battle unit (production
	# content normalization); per-unit isolation is expressed through grant
	# magnitude overrides, not through withholding the inline catalogue.
	var target_refusal: Dictionary = battle.execute_command({
		"op": "action", "unit": "target", "action": "crushing_blow",
		"target": "actor"})
	_check(bool(target_refusal["ok"])
		and String(target_refusal["value"]["reason"]) != "action is not granted",
		"inline action is available to every battle unit")

	# Strict malformed unit grant fails construction atomically; permissive
	# retains the refusal and unrelated operation.
	var malformed: Dictionary = _grant_spec("strict")
	malformed["sides"][0]["units"][0]["__scenario_action_grants"] = [
		{"source_id": 388,
			"error": "action grant source 388 (shield_bash) requires integer Quantity"},
		{"source_id": 99},
	]
	var strict := EgoBattle.new()
	var strict_built: Dictionary = strict.build(malformed)
	_check(bool(strict_built["ok"])
		and String(strict_built["construction_error"]).contains(
			"action composition failed: action grant source 388 (shield_bash) requires integer Quantity"),
		"strict malformed grant fails construction")
	_check((strict.final_state() as Dictionary).is_empty(),
		"strict failed construction exposes no playable state")

	var permissive_spec: Dictionary = malformed.duplicate(true)
	permissive_spec["action_load_mode"] = "permissive"
	permissive_spec["action_composition"]["mode"] = "permissive"
	var permissive := EgoBattle.new()
	var perm_built: Dictionary = permissive.build(permissive_spec)
	_check(bool(perm_built["ok"]) and String(perm_built["construction_error"]) == "",
		"permissive malformed grant builds")
	_check(bool(permissive.begin_battle()["ok"]), "permissive begins")
	var refused: Dictionary = permissive.execute_command({
		"op": "action", "unit": "actor", "action": "shield_bash",
		"target": "target"})
	_check(String(refused["value"]["reason"]).contains("unresolved action grant"),
		"permissive malformed grant refuses explicitly")
	var perm_snap: Dictionary = permissive.snapshot()
	_check(perm_snap["action_provenance"]["diagnostics"].any(
		func(d): return String(d.get("code", "")) == "malformed_grant"),
		"permissive retains durable malformed_grant diagnostic")
	var rest_reply: Dictionary = permissive.execute_command({
		"op": "rest", "unit": "inline"})
	_check(bool(rest_reply["ok"]) and bool(rest_reply["value"]["accepted"]),
		"permissive diagnostics preserve unrelated operation")

	# Composition diagnostics: strict fails, permissive retains.
	var diagnostic_spec: Dictionary = _grant_spec("strict")
	diagnostic_spec["sides"][0]["units"][0].erase("__scenario_action_grants")
	diagnostic_spec["action_composition"]["diagnostics"] = [
		{"code": "malformed_binding",
			"message": "action source 1 has a malformed binding"}]
	var bad := EgoBattle.new()
	var bad_built: Dictionary = bad.build(diagnostic_spec)
	_check(bool(bad_built["ok"])
		and String(bad_built["construction_error"])
			== "action composition failed: action source 1 has a malformed binding",
		"strict composition diagnostics fail construction")
	var perm_diag: Dictionary = diagnostic_spec.duplicate(true)
	perm_diag["action_load_mode"] = "permissive"
	perm_diag["action_composition"]["mode"] = "permissive"
	var diag_battle := EgoBattle.new()
	var diag_built: Dictionary = diag_battle.build(perm_diag)
	_check(bool(diag_built["ok"]) and String(diag_built["construction_error"]) == "",
		"permissive composition diagnostics construct")
	_check(diag_battle.snapshot()["action_provenance"]["diagnostics"].size() == 1,
		"permissive retains composition diagnostics")


func _unsupported_actions() -> void:
	print("\n[unsupported actions]")
	var spec := {
		"name": "novel", "profile": "native", "seed": 4,
		"battlefield": {"width": 3, "height": 2},
		"actions": [{"id": "alpha:action/700", "source_id": 700, "name": "Novel",
			"target": "enemy_melee"}],
		"action_composition": {
			"pack": "alpha", "profile": "native", "mode": "strict", "ok": true,
			"source_map": {700: "alpha:action/700"},
			"grants": {}, "refusals": {}, "diagnostics": [],
		},
		"sides": [
			{"id": 0, "is_attacker": true, "leader_initiative": 5, "units": [
				_unit("actor", "Actor", [0, 0], {
					"__scenario_resolved_content_id": "alpha:unit/1",
					"__scenario_action_grants": [{"source_id": 700}]}),
				_unit("inline", "Inline", [0, 1]),
			]},
			{"id": 1, "units": [_unit("target", "Target", [1, 0])]},
		],
	}
	var battle := EgoBattle.new()
	var built: Dictionary = battle.build(spec)
	_check(bool(built["ok"]) and String(built["construction_error"]) == "",
		"unsupported action spec builds typed")
	var snap: Dictionary = battle.snapshot()
	var provenance: Dictionary = snap["action_provenance"]
	_check(provenance["inline_actions"].has("alpha:action/700"),
		"unsupported novel action recorded in inline catalogue provenance")
	_check(snap["unit_actions"]["actor"].has("alpha:action/700")
		and String(provenance["units"]["actor"]["alpha:action/700"]["origin"]) == "grant",
		"unsupported novel action grant is per-unit and attributed")
	_check(snap["unit_actions"]["inline"].has("alpha:action/700"),
		"inline fixture action is granted to every battle unit")
	_check(bool(battle.begin_battle()["ok"]), "unsupported action battle begins")
	var before := _canonical(battle.snapshot())
	var query_reply: Dictionary = battle.query_command({
		"op": "action", "unit": "actor", "action": "alpha:action/700",
		"target": "target"})
	_check(bool(query_reply["ok"])
		and not bool(query_reply["value"]["accepted"])
		and String(query_reply["value"]["reason"]).contains("known but unsupported"),
		"unsupported action query refuses without synthesized semantics")
	var reply: Dictionary = battle.execute_command({
		"op": "action", "unit": "actor", "action": "alpha:action/700",
		"target": "target"})
	_check(bool(reply["ok"])
		and not bool(reply["value"]["accepted"])
		and String(reply["value"]["reason"]).contains("known but unsupported"),
		"unsupported action execute refuses explicitly")
	_check(_canonical(battle.snapshot()) == before,
		"unsupported action refusal leaves state unchanged")
	var scripted := EgoBattle.new()
	scripted.build(spec)
	var run_reply: Dictionary = scripted.run([
		{"op": "action", "unit": "actor", "action": "alpha:action/700",
			"target": "target"}])
	_check(bool(run_reply["ok"])
		and (run_reply["value"]["log"] as Array).any(
			func(line): return String(line).contains(
				"action alpha:action/700 is known but unsupported")),
		"scripted unsupported action records the refusal in the ordered log")


func _normalize_native_spec(base: Dictionary, provider: Variant = null) -> Dictionary:
	var spec: Dictionary = base.duplicate(true)
	if spec.has("actions") and not spec.has("action_composition"):
		var source_map := {}
		var grants := []
		for action in spec["actions"]:
			var source_id := int(action.get("source_id", -1))
			if source_id >= 0:
				source_map[source_id] = String(action["id"])
				grants.append({"source_id": source_id})
		var map_profile := String(spec.get("profile", "native"))
		spec["action_composition"] = {
			"pack": "", "profile": map_profile, "mode": "strict", "ok": true,
			"source_map": source_map, "grants": {}, "refusals": {},
			"diagnostics": [],
		}
		for side in spec["sides"]:
			for unit in side["units"]:
				unit["__scenario_action_grants"] = grants.duplicate(true)
	if provider != null and String(spec.get("profile", "")) == "genesis":
		spec["content_compatibility"] = provider.content_compatibility()
		spec["provider_can_resolve_sources"] = true
		var sources := {}
		for record in [21, 37, 56, 65]:
			var resolved: Variant = provider.resolve_source_definition("unit", record)
			if resolved != null:
				sources[str(record)] = resolved
		spec["replacement_sources"] = sources
	return spec


func _native_rng_projection(rng: Dictionary) -> Dictionary:
	if String(rng.get("kind", "")) == "legacy":
		var snapshot := {"state": int(rng["state"]), "calls": int(rng["calls"]),
			"epoch": String(rng["epoch"])}
		return {"kind": "legacy", "snapshot": snapshot,
			"trace": rng.get("trace", [])}
	return {"kind": "named", "calls": rng.get("calls", {}),
		"streams": rng.get("streams", {})}


func _compare_reply(label: String, gd: Dictionary, native: Dictionary) -> void:
	for key in ["accepted", "command", "reason", "state_changed", "errored",
			"runtime_error", "events", "battle_over", "winner"]:
		if gd.has(key):
			_check(_canonical(gd[key]) == _canonical(native.get(key)),
				"%s %s matches" % [label, key])
	var gd_obs: Array = []
	for observation in gd.get("observations", []):
		if typeof(observation) == TYPE_OBJECT and observation.has_method("to_dict"):
			gd_obs.append(observation.to_dict())
		else:
			gd_obs.append(observation)
	if _canonical(gd_obs) != _canonical(native.get("observations", [])):
		print("  DEBUG obs GD %s: %s" % [label, _canonical(gd_obs)])
		print("  DEBUG obs NV %s: %s" % [label, _canonical(native.get("observations", []))])
	_check(_canonical(gd_obs) == _canonical(native.get("observations", [])),
		"%s observations match" % label)


func _scripted_case(label: String, base: Dictionary, facts: bool = false,
		provider: Variant = null) -> Dictionary:
	var scenario := Scenario.new(base.duplicate(true), null, provider)
	var expected := {
		"construction_error": scenario.construction_error,
		"profile": scenario.profile, "seed": scenario.seed_value,
		"name": scenario.scenario_name,
	}
	if facts:
		expected["facts_enabled"] = scenario.enable_battle_facts()
	if scenario.rng is LegacyRng:
		(scenario.rng as LegacyRng).enable_trace(true)
	if scenario.construction_error == "":
		var gd_result: Dictionary = scenario.run()
		expected["runtime_error"] = scenario.runtime_error
		expected["log"] = gd_result["log"]
		expected["final"] = gd_result["final"]
		expected["rng"] = _gd_rng_state(scenario.rng)
		if facts:
			expected["facts"] = scenario.battle_facts()
	else:
		expected["runtime_error"] = ""
		expected["log"] = []
		expected["final"] = {}
		expected["rng"] = {"kind": "unavailable"}
		if facts:
			expected["facts"] = scenario.battle_facts()

	var normalized := _normalize_native_spec(base, provider)
	var battle := EgoBattle.new()
	var built: Dictionary = battle.build(normalized)
	_check(bool(built["ok"]), "%s native build ok" % label)
	_check(String(built["construction_error"]) == String(expected["construction_error"]),
		"%s construction_error matches" % label)
	_check(String(built["profile"]) == String(expected["profile"])
		and int(built["seed"]) == int(expected["seed"])
		and String(built["name"]) == String(expected["name"]),
		"%s identity fields match" % label)
	if String(expected["construction_error"]) != "":
		_check((battle.final_state() as Dictionary).is_empty()
			and battle.log().is_empty(),
			"%s failed construction exposes no playable state" % label)
		return expected
	if facts:
		_check(battle.enable_battle_facts() == bool(expected["facts_enabled"]),
			"%s facts_enabled matches" % label)
	if String(expected["profile"]) == "genesis":
		battle.enable_rng_trace(true)
	var reply: Dictionary = battle.run(base.get("commands", []))
	_check(bool(reply["ok"]), "%s native run ok" % label)
	if not bool(reply["ok"]):
		return expected
	var result: Dictionary = reply["value"]
	_check(String(result["runtime_error"]) == String(expected["runtime_error"]),
		"%s runtime_error matches" % label)
	_check(result["log"] == expected["log"], "%s ordered log matches" % label)
	_check(_canonical(result["final"]) == _canonical(expected["final"]),
		"%s final state matches" % label)
	_check(_canonical(_native_rng_projection(result["rng"]))
		== _canonical(expected["rng"]), "%s RNG state matches" % label)
	if facts:
		_check(_canonical(battle.battle_facts()) == _canonical(expected["facts"]),
			"%s battle facts match" % label)
	return expected


func _gd_rng_state(rng: Variant) -> Dictionary:
	if rng is LegacyRng:
		var legacy := rng as LegacyRng
		return {"kind": "legacy", "snapshot": legacy.snapshot(),
			"trace": legacy.trace.duplicate(true)}
	var named := rng as Rng
	return {"kind": "named", "calls": named.calls.duplicate(true),
		"streams": named._streams.duplicate(true)}


func _manual_case(label: String, base: Dictionary, commands: Array) -> void:
	var scenario := Scenario.new(base.duplicate(true), null, null)
	var session := ManualBattleSession.new(scenario)
	var begin: Dictionary = session.begin()
	var battle := EgoBattle.new()
	var built: Dictionary = battle.build(_normalize_native_spec(base))
	_check(bool(built["ok"]) and String(built["construction_error"]) == "",
		"%s native build ok" % label)
	var native_begin: Dictionary = battle.begin_battle()
	_check(bool(begin.get("ok", false)) == bool(native_begin.get("ok", false)),
		"%s begin matches" % label)
	for index in commands.size():
		var command: Dictionary = commands[index]
		var gd_query: Dictionary = session.query_command(command.duplicate(true))
		var native_query_reply: Dictionary = battle.query_command(command.duplicate(true))
		_check(bool(native_query_reply["ok"]), "%s query[%d] ok" % [label, index])
		var native_query: Dictionary = native_query_reply["value"]
		for key in ["accepted", "command", "reason"]:
			_check(_canonical(gd_query.get(key)) == _canonical(native_query.get(key)),
				"%s query[%d] %s matches" % [label, index, key])
		var gd_result: Dictionary = session.issue_command(command.duplicate(true))
		var native_result_reply: Dictionary = battle.execute_command(command.duplicate(true))
		_check(bool(native_result_reply["ok"]), "%s execute[%d] ok" % [label, index])
		_compare_reply("%s result[%d]" % [label, index], gd_result,
			native_result_reply["value"])
	_check(scenario.log == battle.log(), "%s ordered log matches" % label)
	_check(_canonical(scenario.final_state()) == _canonical(battle.final_state()),
		"%s final state matches" % label)
	var gd_named := _gd_rng_state(scenario.rng)
	var native_rng: Dictionary = battle.snapshot()["rng"]
	_check(_canonical(gd_named) == _canonical(_native_rng_projection(native_rng)),
		"%s RNG state matches" % label)


func _ai_case(label: String, base: Dictionary) -> void:
	var scenario := Scenario.new(base.duplicate(true), null, null)
	var session := ManualBattleSession.new(scenario)
	session.begin()
	var gd_pass: Dictionary = session.issue_command({"op": "end_phase"})
	var gd_report: Dictionary = CrimsonPolicy.run_phase(session)
	var battle := EgoBattle.new()
	battle.build(_normalize_native_spec(base))
	battle.begin_battle()
	var native_pass_reply: Dictionary = battle.execute_command({"op": "end_phase"})
	var native_pass: Dictionary = native_pass_reply["value"]
	_check(bool(gd_pass.get("accepted")) == bool(native_pass.get("accepted"))
		and String(gd_pass.get("reason", "")) == String(native_pass.get("reason", "")),
		"%s pass matches" % label)
	var native_report: Dictionary = battle.ai_run_phase()
	_check(native_report.has("commands") and native_report.has("results")
		and native_report.has("reason"), "%s AI report shape" % label)
	_check(_canonical(gd_report.get("commands", []))
		== _canonical(native_report.get("commands", [])),
		"%s AI commands match" % label)
	var gd_results: Array = gd_report.get("results", [])
	var native_results: Array = native_report.get("results", [])
	_check(gd_results.size() == native_results.size(),
		"%s AI result count matches" % label)
	for index in mini(gd_results.size(), native_results.size()):
		_compare_reply("%s ai[%d]" % [label, index], gd_results[index],
			native_results[index])
	_check(String(gd_report.get("reason", ""))
		== String(native_report.get("reason", "")), "%s AI reason matches" % label)
	_check(scenario.log == battle.log(), "%s ordered log matches" % label)
	_check(_canonical(scenario.final_state()) == _canonical(battle.final_state()),
		"%s final state matches" % label)
	var native_rng: Dictionary = battle.snapshot()["rng"]
	_check(_canonical(_gd_rng_state(scenario.rng))
		== _canonical(_native_rng_projection(native_rng)),
		"%s RNG state matches" % label)


func _adapter_parity() -> void:
	print("\n[public Scenario adapter parity with the native battle]")
	_scripted_case("native_melee", _melee_spec(), false, null)
	_scripted_case("native_melee_facts", _melee_spec(), true, null)
	_scripted_case("genesis_legacy", _genesis_spec(), false, null)
	_manual_case("manual_refusal", _manual_spec(), [
		{"op": "move", "unit": "actor", "to": [1, 0]},
		{"op": "move", "unit": "actor", "to": [5, 0]},
		{"op": "attack", "unit": "actor", "target": "target"},
		{"op": "dance", "unit": "actor"},
		{"op": "end_phase"},
		{"op": "move", "unit": "target", "to": [2, 0]},
		{"op": "end_phase"},
	])
	_ai_case("ai_phase", _ai_spec())


func _init() -> void:
	_exact_integers()
	_malformed_and_atomicity()
	_legacy_trace()
	_grants_and_provenance()
	_unsupported_actions()
	_adapter_parity()
	print("CX042_BRIDGE_%s" % ("PASS" if failures == 0 else "FAIL"))
	quit(1 if failures > 0 else 0)
