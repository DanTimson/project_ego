# gdlint: disable=max-returns
# core/battle/scenario.gd
class_name Scenario
extends RefCounted

## Deterministic battles as data.
##
## A scenario is a seed, a battlefield, two sides, and a command list. Running it
## produces a LOG: an ordered list of plain strings, compared line for line
## against the Python oracle.
##
## WHY A LOG AND NOT A FINAL STATE. A final state can match while the route to it
## differs — two implementations that disagree about pathfinding tie-breaks, or
## about when stamina is charged, can still land the same unit on the same hex
## with the same HP. The log catches the divergence at the step where it happens.
##
## THIS IS THE INTEGRATION POINT. Pathfinding updates live capacity and
## command-entry coordinates; the composed profile rule resolves primary-melee
## charge; stamina scales the ordinary attack; the RNG rolls it; defence reduces
## it; then charge is added. Reproduction is evidence the whole chain agrees.

const PROFILE_GENESIS := "genesis"
const PROFILE_NEW_HORIZONS := "new_horizons"
const PROFILE_NATIVE := "native"
const PROFILE_REQUIRED := "scenario configuration requires explicit \"profile\"; the omitted-profile native fallback was removed"
const RNG_REMOVED := "scenario configuration key \"rng\" was removed; use explicit \"profile\" (\"genesis\" for LegacyRng or \"native\" for named streams)"
const NEW_HORIZONS_INCOMPLETE := "scenario profile \"new_horizons\" is incomplete: minimum rules assignment is not defined"
const CANONICAL_UNIT_KEYS := {"id": true, "def": true, "at": true, "overrides": true}
const RESOLVED_CONTENT_ID := "__scenario_resolved_content_id"
const SERIALIZED_IDENTITY_FIELDS := {
	"content_id": true, "instance_id": true,
	"__scenario_resolved_content_id": true,
}
const FORBIDDEN_OVERRIDE_FIELDS := {
	"id": true, "def": true, "at": true, "overrides": true,
	"instance_id": true, "content_id": true, "definition_id": true,
	"__scenario_resolved_content_id": true, "content": true,
	"pack": true, "version": true, "build": true, "fingerprint": true,
	"provenance": true,
}
const SETTABLE_UNIT_FIELDS := {
	"name": true, "attack": true, "counter_attack": true,
	"ranged_attack": true, "shooting_range": true, "defence": true,
	"ranged_defence": true, "resist": true, "life_base": true,
	"life": true, "stamina_base": true, "stamina": true,
	"morale_base": true, "morale": true, "speed": true,
	"attack_bonus": true, "defence_bonus": true, "conditional_bonus": true,
	"modifiers": true, "flags": true, "subtypes": true, "auras": true,
	"ammo": true, "action_spent": true, "movement_remaining": true,
	"forced_rest": true, "resting": true, "stamina_recovery": true,
	"alive": true, "once_per_round": true, "steps_this_round": true,
	"ammo_base": true, "tier": true,
}

## Explicit deterministic test fake: every native roll returns its maximum.
class MaxRollRng:
	extends RefCounted

	func roll(x: int, _stream: StringName = &"combat") -> int:
		return maxi(0, x - 1)


var spec: Dictionary = {}
var scenario_name: String = "unnamed"
var seed_value: int = 0
## Normalized rules-profile identity selected at this composition root.
var profile: String = ""
var construction_error: String = ""
## Narrow fatal-lifecycle failure diagnostic. A battle with this set is halted.
var runtime_error: String = ""
var log: Array[String] = []
## Either Rng (named streams) or LegacyRng (Genesis compatibility).
var catalogue: Dictionary = {}
var unit_catalogues: Dictionary = {}
var action_refusals: Dictionary = {}
var action_diagnostics: Array = []
var action_load_mode: String = ActionDefinitionComposer.STRICT
var death_replacement_load_mode: String = GenesisDeathReplacementResolver.STRICT
var death_replacement_diagnostics: Array = []
var death_replacement_state: Dictionary = {}
## Additive detached facts; text traces remain the deterministic contract.
var observations: Array[BattleObservation] = []
var _death_replacement_resolver: GenesisDeathReplacementResolver
var _action_composition: Dictionary = {}
## The single authoritative native battle. Every mutation routes through it;
## the GDScript containers below are detached projections.
var _battle: EgoBattle

var rng: Variant
## Profile-composed primary-melee charge. Ordinary damage rules never receive
## it and never branch on profile identity.
var field: Battlefield
var units: Dictionary = {}          ## name -> Combatant
var state: RoundLoop.BattleState
## unit -> its projected auras. Passive, so built once; which units an aura
## REACHES is recomputed on every query.
var auras_by_source: Dictionary = {}
var _side_specs: Array = []
## Native setup-only restrictions, tracked by exact runtime instance and original side.
var _log_cursor := 0
var _trace_cursor := 0

var _content_provider: Variant = null

static func profile_configuration(p_spec: Dictionary) -> Dictionary:
	# Serialized configuration is strict. The constructor's injected_rng
	# argument remains a separate dependency-injection seam for tests.
	if p_spec.has("rng"):
		return {"profile": "", "error": RNG_REMOVED}
	if not p_spec.has("profile"):
		return {"profile": "", "error": PROFILE_REQUIRED}

	var normalized := String(p_spec["profile"]).strip_edges().to_lower()
	if normalized != PROFILE_GENESIS \
			and normalized != PROFILE_NEW_HORIZONS \
			and normalized != PROFILE_NATIVE:
		var unknown_profile := 'unknown scenario profile "%s"' % normalized
		return {"profile": "", "error": unknown_profile}

	if normalized == PROFILE_NEW_HORIZONS:
		return {"profile": normalized, "error": NEW_HORIZONS_INCOMPLETE}
	return {"profile": normalized, "error": ""}

static func prepare_content(p_spec: Dictionary, provider: Variant = null) -> Dictionary:
	var sides: Array = p_spec.get("sides", [])
	var has_references := false
	var inline_instance_ids: Dictionary = {}
	for side in sides:
		for unit in side.get("units", []):
			if unit.has("def"):
				has_references = true
				continue
			for field in SERIALIZED_IDENTITY_FIELDS:
				if unit.has(field):
					return {"sides": [], "error":
						"inline unit '%s' cannot contain serialized identity field: %s"
						% [unit.get("id", unit.get("name", "?")), field]}
			var inline_id := String(unit.get("id", unit.get("name", "")))
			if inline_instance_ids.has(inline_id):
				return {"sides": [],
					"error": "duplicate unit instance id '%s'" % inline_id}
			inline_instance_ids[inline_id] = true
	if not has_references:
		return {"sides": sides, "error": ""}

	var declaration: Variant = p_spec.get("content")
	if typeof(declaration) != TYPE_DICTIONARY:
		return {"sides": [],
			"error": 'scenario units using "def" require a scenario-level "content" object'}
	var declared: Dictionary = declaration
	for key in declared:
		if String(key) not in ["pack", "version", "build", "fingerprint"]:
			return {"sides": [], "error": "unknown scenario content provenance field: %s" % key}
	var pack_v: Variant = declared.get("pack")
	if typeof(pack_v) != TYPE_STRING or String(pack_v) == "":
		return {"sides": [], "error": 'scenario content provenance requires non-empty "pack"'}
	var pack := String(pack_v)
	var discriminators: Array[String] = []
	for key in ["version", "build", "fingerprint"]:
		if declared.get(key) != null and String(declared.get(key)) != "":
			if typeof(declared[key]) != TYPE_STRING:
				return {"sides": [], "error": 'scenario content provenance field "%s" must be a string' % key}
			discriminators.append(key)
	if discriminators.is_empty():
		return {"sides": [],
			"error": "scenario content provenance requires version, build, and/or fingerprint"}
	if "fingerprint" in discriminators:
		var fingerprint_re := RegEx.new()
		fingerprint_re.compile("^sha256:[0-9a-f]{64}$")
		if fingerprint_re.search(String(declared["fingerprint"])) == null:
			return {"sides": [],
				"error": 'scenario content fingerprint must use "sha256:" plus 64 lowercase hex digits'}
	if provider == null:
		return {"sides": [],
			"error": "scenario canonical definitions require an injected content provider"}
	if typeof(provider) != TYPE_OBJECT:
		return {"sides": [], "error": "content provider must be an object"}
	var provider_capable: bool = provider.has_method("content_provenance") \
		and provider.has_method("resolve_definition") \
		and provider.has_method("compose_actions")
	if not provider_capable:
		return {"sides": [], "error": (
			"content provider must report provenance, resolve canonical definitions, and compose actions")}
	var observed_v: Variant = provider.call("content_provenance")
	if typeof(observed_v) != TYPE_DICTIONARY:
		return {"sides": [], "error": "content provider returned malformed provenance"}
	var observed: Dictionary = observed_v
	if String(observed.get("error", "")) != "":
		return {"sides": [], "error": "content provider provenance error: %s"
			% observed["error"]}
	var verified: Array[String] = ["pack"]
	verified.append_array(discriminators)
	for key in verified:
		var expected := String(declared.get(key, ""))
		var actual := String(observed.get(key, ""))
		if actual != expected:
			if actual == "":
				actual = "<missing>"
			return {"sides": [], "error":
				"content provenance mismatch for %s: expected '%s', observed '%s'"
				% [key, expected, actual]}

	var prepared: Array = sides.duplicate(true)
	var seen_instance_ids: Dictionary = inline_instance_ids.duplicate()
	for side in prepared:
		var side_units: Array = side.get("units", [])
		for index in side_units.size():
			var unit: Dictionary = side_units[index]
			if not unit.has("def"):
				continue
			for key in unit:
				if not CANONICAL_UNIT_KEYS.has(String(key)):
					return {"sides": [], "error":
						"canonical unit '%s' mixes undeclared inline field '%s'; use overrides"
						% [unit.get("id", "?"), key]}
			var instance_v: Variant = unit.get("id")
			if typeof(instance_v) != TYPE_STRING or String(instance_v) == "":
				return {"sides": [], "error": 'canonical unit requires a non-empty battle-instance "id"'}
			var instance_id := String(instance_v)
			if seen_instance_ids.has(instance_id):
				return {"sides": [], "error": "duplicate unit instance id '%s'" % instance_id}
			seen_instance_ids[instance_id] = true
			var content_id := String(unit.get("def", ""))
			var cid := ContentId.parse(content_id)
			if cid == null or cid.kind != "unit":
				return {"sides": [], "error": "canonical unit definition id is malformed: '%s'" % content_id}
			if cid.pack != pack:
				return {"sides": [], "error":
					"canonical definition namespace mismatch: '%s' uses pack '%s', scenario declares '%s'"
					% [content_id, cid.pack, pack]}
			var at: Variant = unit.get("at")
			if typeof(at) != TYPE_ARRAY or (at as Array).size() != 2:
				return {"sides": [], "error":
					'canonical unit "%s" requires battle placement "at"' % instance_id}
			var overrides_v: Variant = unit.get("overrides", {})
			if typeof(overrides_v) != TYPE_DICTIONARY:
				return {"sides": [], "error": "canonical unit '%s' overrides must be an object" % instance_id}
			var overrides: Dictionary = overrides_v
			for key in overrides:
				var field := String(key)
				if FORBIDDEN_OVERRIDE_FIELDS.has(field):
					return {"sides": [], "error":
						"canonical unit '%s' overrides forbidden field: %s"
						% [instance_id, field]}
				if not SETTABLE_UNIT_FIELDS.has(field):
					return {"sides": [], "error":
						"canonical unit '%s' overrides unknown or non-settable field: %s"
						% [instance_id, field]}
			var definition_v: Variant = provider.call("resolve_definition", content_id)
			if definition_v == null:
				return {"sides": [], "error":
					"canonical definition '%s' was not found in content pack '%s'"
					% [content_id, pack]}
			if typeof(definition_v) != TYPE_DICTIONARY:
				return {"sides": [], "error":
					"canonical definition '%s' did not resolve to an object" % content_id}
			var definition: Dictionary = definition_v.duplicate(true)
			for key in definition:
				var field := String(key)
				if field == "__scenario_action_grants":
					continue
				if FORBIDDEN_OVERRIDE_FIELDS.has(field):
					return {"sides": [], "error":
						"canonical definition '%s' contains scenario-owned field: %s"
						% [content_id, field]}
				if not SETTABLE_UNIT_FIELDS.has(field):
					return {"sides": [], "error":
						"canonical definition '%s' contains unknown construction field: %s"
						% [content_id, field]}
			for key in overrides:
				var override_value: Variant = overrides[key]
				definition[key] = override_value.duplicate(true) \
					if typeof(override_value) in [TYPE_ARRAY, TYPE_DICTIONARY] \
					else override_value
			if typeof(definition.get("name")) != TYPE_STRING or String(definition.get("name")) == "":
				return {"sides": [], "error": "canonical definition '%s' has no display name" % content_id}
			definition["id"] = instance_id
			definition["at"] = (at as Array).duplicate(true)
			definition[RESOLVED_CONTENT_ID] = content_id
			side_units[index] = definition
		# Preserve replacement if a caller supplied a non-reference Array.
		side["units"] = side_units
	return {"sides": prepared, "error": ""}




func _init(p_spec: Dictionary, injected_rng: Variant = null,
		injected_content_provider: Variant = null) -> void:
	spec = p_spec
	scenario_name = String(spec.get("name", "unnamed"))
	seed_value = int(spec.get("seed", 0))
	var profile_config := profile_configuration(spec)
	profile = String(profile_config["profile"])
	var profile_error := String(profile_config["error"])
	if profile_error != "":
		construction_error = profile_error
		push_error(profile_error)
		return
	death_replacement_load_mode = String(spec.get(
		"death_replacement_load_mode", GenesisDeathReplacementResolver.STRICT))
	# Content-boundary diagnostics stay GDScript; the native resolver is the
	# authoritative decision-maker below.
	_death_replacement_resolver = GenesisDeathReplacementResolver.new(
		profile, injected_content_provider,
		String(spec.get("content_compatibility_override", "")),
		death_replacement_load_mode)
	death_replacement_diagnostics = _death_replacement_resolver.diagnostics.duplicate(true)
	death_replacement_state = _death_replacement_resolver.normalized_state()
	if _death_replacement_resolver.configuration_error != "":
		construction_error = _death_replacement_resolver.configuration_error
		push_error(construction_error)
		return
	action_load_mode = String(spec.get("action_load_mode", ActionDefinitionComposer.STRICT))
	if action_load_mode != ActionDefinitionComposer.STRICT \
			and action_load_mode != ActionDefinitionComposer.PERMISSIVE:
		construction_error = "unknown action load mode '%s'" % action_load_mode
		push_error(construction_error)
		return
	if injected_content_provider != null \
			and typeof(injected_content_provider) == TYPE_OBJECT \
			and injected_content_provider.has_method("compose_actions"):
		_action_composition = injected_content_provider.call(
			"compose_actions", profile, action_load_mode)
	else:
		_action_composition = ActionDefinitionComposer.empty_result(profile, action_load_mode)
	action_diagnostics = _action_composition.get("diagnostics", []).duplicate(true)
	if not bool(_action_composition.get("ok", false)):
		var messages: PackedStringArray = []
		for diagnostic in action_diagnostics:
			messages.append(String(diagnostic.get("message", "action composition error")))
		construction_error = "action composition failed: %s" % "; ".join(messages)
		push_error(construction_error)
		return
	var prepared := prepare_content(spec, injected_content_provider)
	construction_error = String(prepared["error"])
	if construction_error != "":
		push_error(construction_error)
		return
	_side_specs = prepared["sides"]
	_content_provider = injected_content_provider
	catalogue = (_action_composition.get("definitions", {}) as Dictionary).duplicate()
	for entry in spec.get("actions", []):
		var a := Action.from_dict(entry)
		catalogue[a.id] = a
	# Present the same profile-composed RNG facade to callers. The native battle
	# is the authority; this facade is synced from it after each mutation.
	if injected_rng != null:
		if typeof(injected_rng) != TYPE_OBJECT \
				or not (injected_rng is Rng or injected_rng is LegacyRng \
					or injected_rng is MaxRollRng) \
				or (injected_rng is Rng and injected_rng.get_script() != Rng) \
				or (injected_rng is LegacyRng \
					and injected_rng.get_script() != LegacyRng):
			construction_error = "injected RNG must be Rng, LegacyRng, or Scenario.MaxRollRng"
			push_error(construction_error)
			return
		rng = injected_rng
	elif profile == PROFILE_GENESIS:
		rng = LegacyRng.new(seed_value)
	else:
		rng = Rng.new(seed_value)
	# Build the single authoritative native battle from the normalized spec.
	_battle = EgoBattle.new()
	var native_spec := _native_spec(prepared["sides"])
	var build_result: Dictionary = _battle.build(native_spec)
	if not bool(build_result.get("ok", false)):
		construction_error = String(build_result.get("error", "native build failed"))
		_battle = null
		push_error(construction_error)
		return
	var native_construction_error := String(build_result.get("construction_error", ""))
	if native_construction_error != "":
		construction_error = native_construction_error
		_battle = null
		push_error(construction_error)
		return
	# Battle-instance grants, refusals and diagnostics come from native state.
	_apply_action_binding()
	# Build detached projections from the authoritative native state.
	_build_projections()


func _apply_action_binding() -> void:
	var binding: Dictionary = _battle.action_binding()
	unit_catalogues = {}
	var unit_actions: Dictionary = binding.get("unit_actions", {})
	for unit_id in unit_actions:
		var available: Dictionary = {}
		var actions: Dictionary = unit_actions[unit_id]
		for action_id in actions:
			available[StringName(String(action_id))] = Action.from_dict(actions[action_id])
		unit_catalogues[String(unit_id)] = available
	action_refusals = {}
	var refusals: Dictionary = binding.get("action_refusals", {})
	for unit_id in refusals:
		action_refusals[String(unit_id)] = (refusals[unit_id] as Dictionary).duplicate(true)
	action_diagnostics = (binding.get("diagnostics", []) as Array).duplicate(true)

func _native_spec(prepared_sides: Array) -> Dictionary:
	var resolver_inputs := _resolver_inputs()
	var out: Dictionary = {
		"name": scenario_name,
		"seed": seed_value,
		"profile": profile,
		"battlefield": (spec.get("battlefield", {}) as Dictionary).duplicate(true),
		"sides": prepared_sides,
		"actions": (spec.get("actions", []) as Array).duplicate(true),
		"action_composition": _serialized_composition(),
		"content_compatibility": resolver_inputs["content_compatibility"],
		"replacement_sources": resolver_inputs["replacement_sources"],
		"provider_can_resolve_sources": resolver_inputs["provider_can_resolve_sources"],
		"death_replacement_load_mode": death_replacement_load_mode,
		"action_load_mode": action_load_mode,
	}
	if spec.has("content_compatibility_override"):
		out["content_compatibility_override"] = String(spec["content_compatibility_override"])
	# Explicit supported RNG injection: transfer the actual owned state and
	# tracing preference; never infer fake behavior from arbitrary subclassing.
	if rng != null and typeof(rng) == TYPE_OBJECT:
		if rng is MaxRollRng:
			out["rng_override"] = {"kind": "max_roll"}
		elif rng is LegacyRng:
			var legacy := rng as LegacyRng
			var snap := legacy.snapshot()
			out["rng_override"] = {
				"kind": "legacy",
				"state": int(snap["state"]),
				"calls": int(snap["calls"]),
				"epoch": String(snap["epoch"]),
				"tracing": legacy.is_tracing(),
				"trace": legacy.trace.duplicate(true),
			}
		elif rng is Rng:
			var named := rng as Rng
			out["rng_override"] = {
				"kind": "named",
				"seed": int(named.seed_value),
				"streams": named._streams.duplicate(true),
				"calls": named.calls.duplicate(true),
			}
	return _untype(out)


func _untype(value: Variant) -> Variant:
	if value is Array:
		var out: Array = []
		for item in value:
			out.append(_untype(item))
		return out
	if value is Dictionary:
		var out: Dictionary = {}
		for key in value:
			out[key] = _untype(value[key])
		return out
	# JSON loaders deliver every number as a float; the native bridge requires
	# exact integers for integer fields. Normalize integral floats back to int.
	if value is float and is_finite(float(value)) \
			and float(value) == floor(float(value)) \
			and absf(float(value)) < 9007199254740992.0:
		return int(value)
	return value


func _serialized_composition() -> Dictionary:
	var composition: Dictionary = _action_composition.duplicate(true)
	var definitions: Variant = composition.get("definitions", {})
	if definitions is Dictionary:
		var serialized: Dictionary = {}
		for key in definitions:
			var value: Variant = definitions[key]
			serialized[key] = (value as Action).to_dict() if value is Action else value
		composition["definitions"] = serialized
	elif definitions is Array:
		var serialized: Array = []
		for value in definitions:
			serialized.append((value as Action).to_dict() if value is Action else value)
		composition["definitions"] = serialized
	return composition


func _resolver_inputs() -> Dictionary:
	var compat: Dictionary = {}
	if _content_provider != null \
			and typeof(_content_provider) == TYPE_OBJECT \
			and _content_provider.has_method("content_compatibility"):
		var observed: Variant = _content_provider.call("content_compatibility")
		if typeof(observed) == TYPE_DICTIONARY:
			compat = (observed as Dictionary).duplicate(true)
	var can_resolve: bool = _content_provider != null \
			and typeof(_content_provider) == TYPE_OBJECT \
			and _content_provider.has_method("resolve_source_definition")
	var sources: Dictionary = {}
	if can_resolve and profile == PROFILE_GENESIS:
		for tier in GenesisDeathReplacementResolver.GENESIS_SOURCE_BY_TIER:
			var record: int = int(GenesisDeathReplacementResolver.GENESIS_SOURCE_BY_TIER[tier])
			var resolved: Variant = _content_provider.call(
				"resolve_source_definition", "unit", record)
			if typeof(resolved) == TYPE_DICTIONARY \
					and (resolved as Dictionary).has("content_id") \
					and (resolved as Dictionary).has("definition"):
				sources[str(record)] = {
					"content_id": String(resolved["content_id"]),
					"definition": ((resolved["definition"] as Dictionary)).duplicate(true),
				}
			else:
				sources[str(record)] = null
	return {
		"content_compatibility": compat,
		"provider_can_resolve_sources": can_resolve,
		"replacement_sources": sources,
	}


func _build_projections() -> void:
	var snap: Dictionary = _battle.snapshot()
	# Field topology + occupancy.
	field = _project_field(snap)
	# Stable Combatant facades keyed by instance id.
	units = {}
	for unit_snap in snap.get("units", []):
		var facade := Combatant.new()
		facade.restriction_query = _battle.restriction_reason
		facade.flag_query = _battle.display_flags
		_apply_unit_snapshot(unit_snap, facade)
		units[facade.instance_id] = facade
	# Schedule facade.
	state = RoundLoop.BattleState.new()
	_project_state(snap)
	_place_units(snap)
	auras_by_source = _project_auras(snap)
	# Sync the RNG facade + log from the freshly built native state.
	_sync_rng(snap)
	log.assign(_battle.log())
	_log_cursor = log.size()
	runtime_error = String(_battle.runtime_error())


func _project_field(snap: Dictionary) -> Battlefield:
	var fd: Dictionary = snap.get("field", {})
	var bf := Battlefield.new(int(fd.get("width", 7)), int(fd.get("height", 7)))
	for t in fd.get("tiles", []):
		var h := Vector2i(int(t.get("q", 0)), int(t.get("r", 0)))
		var tile: Battlefield.Tile = bf.tile(h)
		if tile == null:
			continue
		if t.has("bf_object"):
			tile.bf_object = int(t["bf_object"])
		if t.has("move_cost"):
			tile.move_cost = int(t["move_cost"])
		if t.has("stam_cost"):
			tile.stam_cost = int(t["stam_cost"])
	return bf


func _project_state(snap: Dictionary) -> void:
	for side_snap in snap.get("sides", []):
		var side := state.side(side_snap.id)
		if side == null:
			side = RoundLoop.Side.new()
			state.sides.append(side)
		side.units.clear()
		side.id = int(side_snap.get("id", 0))
		side.name = String(side_snap.get("name", ""))
		side.leader_initiative = int(side_snap.get("leader_initiative", 0))
		side.is_attacker = bool(side_snap.get("is_attacker", false))
		side.passed = bool(side_snap.get("passed", false))
		for uid in side_snap.get("units", []):
			var facade: Combatant = units.get(String(uid))
			if facade != null:
				side.units.append(facade)
	state.round_number = int(snap.get("round", 0))
	state.active_side = int(snap.get("active_side", 0))


func _project_auras(snap: Dictionary) -> Dictionary:
	var out: Dictionary = {}
	for entry in snap.get("auras", []):
		var source: Combatant = units.get(String(entry.get("source", "")))
		if source == null:
			continue
		var built: Array = []
		for a in entry.get("auras", []):
			var aura := Auras.Aura.new()
			aura.id = StringName(String(a.get("id", "")))
			aura.name = String(a.get("name", a.get("id", "")))
			aura.scope = Auras.Scope[String(a.get("scope", "ADJACENT"))]
			aura.affects = Auras.Side[String(a.get("affects", "ALLY"))]
			aura.stacking = Auras.Stacking[String(a.get("stacking", "MAXIMUM"))]
			aura.power = int(a.get("power", 0))
			aura.tick = (a.get("tick", {}) as Dictionary).duplicate(true)
			for st in a.get("only_subtypes", []):
				aura.only_subtypes.append(StringName(String(st)))
			for st in a.get("except_subtypes", []):
				aura.except_subtypes.append(StringName(String(st)))
			aura.source = source
			for m in a.get("modifiers", []):
				var modifier := Modifier.from_dict(m, int(a.get("power", 0)), aura.name)
				if modifier != null:
					aura.modifiers.append(modifier)
			built.append(aura)
		out[source] = built
	return out


func _apply_unit_snapshot(snap: Dictionary, unit: Combatant) -> void:
	unit.name = String(snap.get("name", "unit"))
	unit.instance_id = String(snap.get("instance_id", unit.name))
	unit.content_id = String(snap.get("content_id", ""))
	unit.definition_id = int(snap.get("definition_id", 0))
	unit.tier = int(snap.get("tier", 1))
	if snap.has("original_definition"):
		var definition: Variant = snap.original_definition
		unit.original_definition = (definition as Dictionary).duplicate(true) \
			if definition is Dictionary else {}
	unit.battle_owned = bool(snap.get("battle_owned", false))
	unit.discarded = bool(snap.get("discarded", false))
	var lp: Variant = snap.get("last_position", null)
	unit.last_position = (lp as Array).duplicate(true) if lp is Array else null
	unit.attack = int(snap.get("attack", 0))
	unit.counter_attack = int(snap.get("counter_attack", 0))
	unit.ranged_attack = int(snap.get("ranged_attack", 0))
	unit.shooting_range = int(snap.get("shooting_range", 0))
	unit.defence = int(snap.get("defence", 0))
	unit.ranged_defence = int(snap.get("ranged_defence", 0))
	unit.resist = int(snap.get("resist", 0))
	unit.life_base = int(snap.get("life_base", 1))
	unit.life = int(snap.get("life", 1))
	unit.stamina_base = int(snap.get("stamina_base", 10))
	unit.morale_base = int(snap.get("morale_base", 10))
	unit.morale = int(snap.get("morale", 10))
	unit.speed = int(snap.get("speed", 1))
	unit.attack_bonus = int(snap.get("attack_bonus", 0))
	unit.defence_bonus = int(snap.get("defence_bonus", 0))
	unit.conditional_bonus = int(snap.get("conditional_bonus", 0))
	unit.ammo_base = int(snap.get("ammo_base", 0))
	unit.morale_break_accumulator = int(snap.get("morale_break_accumulator", 0))
	unit.stamina_recovery = int(snap.get("stamina_recovery", 0))
	unit.alive = bool(snap.get("alive", true))
	unit.damage_received.assign((snap.get("damage_received", [0, 0, 0, 0]) as Array))
	unit.flags = {}
	for f in snap.get("flags", []):
		unit.flags[StringName(String(f))] = true
	unit.subtypes = {}
	for st in snap.get("subtypes", []):
		unit.subtypes[StringName(String(st))] = true
	unit.modifiers = []
	for m in snap.get("modifiers", []):
		var modifier := Modifier.from_dict(m, 0, String(m.get("handler", "")))
		if modifier != null:
			unit.modifiers.append(modifier)
	unit.statuses = []
	for st in snap.get("statuses", []):
		var status := Status.from_dict(st)
		if status != null:
			unit.statuses.append(status)
	unit.stamina = int(snap.get("stamina", 0))
	unit.ammo = int(snap.get("ammo", 0))
	unit.movement_remaining = int(snap.get("movement_remaining", 0))
	unit.steps_this_round = int(snap.get("steps_this_round", 0))
	unit.action_spent = bool(snap.get("action_spent", false))
	unit.forced_rest = bool(snap.get("forced_rest", false))
	unit.resting = bool(snap.get("resting", false))
	var limiters: Dictionary = {}
	for source in snap.get("once_per_round", []):
		limiters[StringName(String(source))] = true
	unit.once_per_round = limiters


func _place_units(snap: Dictionary) -> void:
	# Preserve occupancy handles on refusals and moves. A whole phase can
	# vacate and reuse the same cell; defer placement until it is free.
	var pending := {}
	for data in snap.units:
		var unit: Combatant = units[data.instance_id]
		var old := field.find_unit(unit)
		var pos: Variant = data.position
		if pos == null:
			if field.contains(old):
				field.remove_occupant(old)
			continue
		var dest := Vector2i(pos[0], pos[1])
		if old == dest:
			continue
		if field.contains(old):
			if field.occupant_token(dest) == 0 and field.relocate_occupant(
					old, dest, field.occupant_token(old)):
				continue
			field.remove_occupant(old)
		pending[unit] = dest
	for unit in pending:
		field.place(unit, pending[unit])


func _sync_projections() -> void:
	var reply := _battle.projection(_log_cursor)
	var snap: Dictionary = reply["value"]
	for unit_snap in snap.units:
		var unit: Combatant = units[unit_snap.instance_id]
		_apply_unit_snapshot(unit_snap, unit)
	_project_state(snap)
	_place_units(snap)
	log.append_array(snap.events)
	_log_cursor += snap.events.size()
	_sync_rng(snap)
	runtime_error = _battle.runtime_error()


func _sync_rng(snap: Dictionary) -> void:
	if rng == null:
		return
	var rng_state: Variant = snap.get("rng", {})
	if not rng_state is Dictionary:
		return
	var kind := String(rng_state.get("kind", ""))
	if kind == "named" and rng is Rng:
		(rng as Rng)._native.restore(
			int(rng_state.get("seed", 0)),
			(rng_state.get("streams", {}) as Dictionary),
			(rng_state.get("calls", {}) as Dictionary))
	elif rng is LegacyRng:
		_trace_cursor = _battle.project_legacy(rng._native, _trace_cursor)


# -- presentation helpers ---------------------------------------------------

func side_of(unit: Combatant) -> RoundLoop.Side:
	return _side_of(unit)


func _side_of(unit: Combatant) -> RoundLoop.Side:
	if state == null:
		return null
	for s in state.sides:
		if s.units.has(unit):
			return s
	return null


func unit_position_offset(unit: Combatant) -> Vector2i:
	var axial := field.find_unit(unit)
	return Battlefield.axial_to_offset(axial) if field.contains(axial) \
		else Vector2i(-1, -1)


func environment(unit: Combatant) -> Array:
	var out: Array = []
	for data in _battle.environment_modifiers(unit.instance_id):
		out.append(Modifier.from_dict(data))
	return out


func current_attack(unit: Combatant, kind: Combatant.AttackKind) -> float:
	return _battle.attack_preview(unit.instance_id, kind)


func roster(side_id: int, selectable: bool = false) -> Array[Combatant]:
	var out: Array[Combatant] = []
	for id in _battle.roster(side_id, selectable):
		out.append(units[id])
	return out


func _command_state() -> Dictionary:
	var snapshot := {
		"round": round_number(),
		"active_side": active_side(),
		"units": {},
	}
	var ids: Array = units.keys()
	ids.sort()
	for id in ids:
		var unit: Combatant = units[id]
		snapshot["units"][id] = {
			"alive": unit.alive,
			"life": unit.life,
			"stamina": unit.stamina,
			"ammo": unit.ammo,
			"action_spent": unit.action_spent,
			"movement_remaining": unit.movement_remaining,
			"steps_this_round": unit.steps_this_round,
			"position": unit_position_offset(unit),
		}
	return snapshot


# -- native delegation ------------------------------------------------------

func _sync_rng_preference() -> void:
	if _battle != null and rng is LegacyRng:
		_battle.enable_rng_trace((rng as LegacyRng).is_tracing())


func begin_battle() -> Dictionary:
	if _battle == null:
		return {"ok": false, "error": construction_error}
	_sync_rng_preference()
	var result: Dictionary = _battle.begin_battle()
	if bool(result.get("ok", false)):
		_sync_projections()
	return result


func battle_over() -> bool:
	return _battle != null and _battle.battle_over()


func winning_side() -> int:
	return _battle.winning_side() if _battle != null else -1


func active_side() -> int:
	return _battle.active_side() if _battle != null else 0


func round_number() -> int:
	return _battle.round_number() if _battle != null else 0


func enable_battle_facts() -> bool:
	return _battle != null and _battle.enable_battle_facts()


func battle_facts() -> Dictionary:
	if _battle == null:
		return {"ok": false, "error": "battle facts disabled", "participants": {}}
	return _battle.battle_facts()


func setup_opening_restriction(unit_id: String, effect: Status) -> String:
	if _battle == null:
		return "opening restriction requires a valid battle"
	if construction_error != "" or runtime_error != "":
		return "opening restriction requires a valid battle"
	if effect == null:
		return "opening restriction requires a nonzero-duration typed restriction"
	# Native owns the restriction; the facade is refreshed from native state.
	var result: Dictionary = _battle.setup_opening_restriction(unit_id, effect.to_dict())
	_sync_projections()
	return String(result.get("error", "")) if not bool(result.get("ok", false)) else ""


func opening_restriction_description(unit: Combatant) -> String:
	if _battle == null:
		return ""
	var result: Variant = _battle.opening_restriction_description(unit.instance_id)
	return String(result)


func ai_choose_command(side_id: int = 1) -> Dictionary:
	if _battle == null:
		return {}
	var command: Variant = _battle.ai_choose_command(side_id)
	return command if command is Dictionary else {}


func has_unit_action(unit_id: String, action_id: String) -> bool:
	return _battle != null and _battle.has_unit_action(unit_id, action_id)


func ai_run_phase() -> Dictionary:
	if _battle == null:
		return {"commands": [], "results": [], "reason": construction_error}
	_sync_rng_preference()
	var report: Dictionary = _battle.ai_run_phase()
	_sync_projections()
	return report


func query_command(command: Dictionary) -> Dictionary:
	if _battle == null:
		return {"accepted": false, "command": _command_name(String(command.get("op", ""))),
			"reason": "scenario construction failed: %s" % construction_error}
	var normalized: Dictionary = _untype(command.duplicate(true)) as Dictionary
	var reply: Dictionary = _battle.query_command(normalized)
	if not bool(reply.get("ok", false)):
		return {"accepted": false,
			"command": _command_name(String(command.get("op", ""))),
			"reason": String(reply.get("error", ""))}
	var value: Dictionary = reply["value"]
	return {
		"accepted": bool(value.get("accepted", false)),
		"command": String(value.get("command", "")),
		"reason": String(value.get("reason", "")),
	}


func execute_command(command: Dictionary) -> Dictionary:
	if _battle == null:
		return _command_result(false, _command_name(String(command.get("op", ""))),
			"scenario construction failed: %s" % construction_error, [], false)
	observations = []
	_sync_rng_preference()
	var normalized: Dictionary = _untype(command.duplicate(true)) as Dictionary
	var reply: Dictionary = _battle.execute_command(normalized)
	if not bool(reply.get("ok", false)):
		return _command_result(false, _command_name(String(command.get("op", ""))),
			String(reply.get("error", "")), [], false)
	var value: Dictionary = reply["value"]
	_sync_projections()
	observations = _observations_from_native(value.get("observations", []))
	return _command_result(
		bool(value.get("accepted", false)),
		String(value.get("command", "")),
		String(value.get("reason", "")),
		(value.get("events", []) as Array).duplicate(true),
		bool(value.get("state_changed", false)))


func _observations_from_native(values: Array) -> Array[BattleObservation]:
	var out: Array[BattleObservation] = []
	for observation in values:
		var d: Dictionary = observation
		out.append(BattleObservation.new(
			int(d.get("kind", 0)),
			(d.get("state", {}) as Dictionary).duplicate(true),
			String(d.get("source", "")),
			String(d.get("target", "")),
			int(d.get("amount", 0))))
	return out


func run() -> Dictionary:
	if construction_error != "" or _battle == null:
		return {"name": scenario_name, "seed": seed_value, "log": [],
			"final": {}, "error": "scenario construction failed: %s" % construction_error}
	_sync_rng_preference()
	var commands: Array = _untype((spec.get("commands", []) as Array).duplicate(true)) as Array
	var reply: Dictionary = _battle.run(commands)
	if not bool(reply.get("ok", false)):
		return {"name": scenario_name, "seed": seed_value, "log": [],
			"final": {}, "error": String(reply.get("error", ""))}
	var value: Dictionary = reply["value"]
	_sync_projections()
	return {
		"name": scenario_name,
		"seed": seed_value,
		"log": (value.get("log", []) as Array).duplicate(true),
		"final": (value.get("final", {}) as Dictionary).duplicate(true),
	}


func final_state() -> Dictionary:
	if _battle == null:
		return {}
	return _battle.final_state()


func movement_plan(unit: Combatant, col: int, row: int) -> Dictionary:
	var plan: Dictionary = _battle.movement_plan(unit.instance_id, col, row).value
	if plan.ok:
		plan.start = Vector2i(plan.start[0], plan.start[1])
		plan.goal = Vector2i(plan.goal[0], plan.goal[1])
		var path: Array[Vector2i] = []
		for cell in plan.path:
			path.append(Vector2i(cell[0], cell[1]))
		plan.path = path
	return plan


func _command_name(op: String) -> String:
	return {"attack": "melee", "shoot": "ranged", "end_phase": "pass"}.get(op, op)


func _command_result(accepted: bool, command: String, reason: String,
		events: Array, state_changed: bool) -> Dictionary:
	var message := reason
	if accepted and not events.is_empty():
		message = " | ".join(events)
	return {
		"accepted": accepted,
		"command": command,
		"reason": reason,
		"events": events,
		"state_changed": state_changed,
		"observations": observations.duplicate() if accepted else [],
		"errored": runtime_error != "",
		"runtime_error": runtime_error,
		"ok": accepted,
		"message": message,
		"log": events,
	}


func cmd_move(unit: Combatant, col: int, row: int) -> Dictionary:
	return execute_command({"op": "move", "unit": unit.instance_id, "to": [col, row]})


func cmd_attack(unit: Combatant, target: Combatant) -> Dictionary:
	return execute_command({"op": "attack", "unit": unit.instance_id,
		"target": target.instance_id})


func cmd_shoot(unit: Combatant, target: Combatant) -> Dictionary:
	return execute_command({"op": "shoot", "unit": unit.instance_id,
		"target": target.instance_id})


func cmd_rest(unit: Combatant) -> Dictionary:
	return execute_command({"op": "rest", "unit": unit.instance_id})


func cmd_extra_turn(unit: Combatant, c: Dictionary) -> Dictionary:
	return execute_command(c.duplicate(true).merged({"op": "extra_turn",
		"unit": unit.instance_id}, true))


func cmd_action(unit: Combatant, action_id: String,
		target: Combatant = null) -> Dictionary:
	return execute_command({"op": "action", "unit": unit.instance_id,
		"action": action_id, "target": target.instance_id if target != null else ""})


func cmd_end_phase() -> Dictionary:
	return execute_command({"op": "end_phase"})
