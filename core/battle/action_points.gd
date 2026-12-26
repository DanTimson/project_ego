class_name ActionPoints
extends RefCounted

## Action points and per-round unit state.
##
## Activation is FREE and RE-ENTRANT before a terminal action: within its
## side's phase the player or AI may spend some movement, yield, and return to
## the same unit. A successful turn-consuming action sets `action_spent` and
## closes that unit's activation even when movement capacity remains. There is
## no initiative queue within a side.
##
## Round and accepted extra-turn refreshes are the only activation resets below.
## Ordinary yield/reselection must not reset path history or per-round limiters.

enum Refusal { OK, NO_MOVEMENT, ACTION_SPENT, EXHAUSTED, NOT_YOUR_PHASE, RESTRICTED }


## Speed after the documented stamina penalty: -1 at stamina 3-4, -2 at 2 or
## below. Adds the battle-resolved signed contribution before these guards.
## Standalone callers default to zero contribution. Floors at 1.
## Returns [value: int, trace: Trace].
static func effective_speed(u: Combatant, contribution: int = 0) -> Array:
	var t := Trace.new("%s.speed" % u.name)
	var packet: Dictionary = NativeReply.require(
		u._native.effective_speed(u.speed, contribution))
	t.base = float(packet["base"])
	_fill_trace(t, packet)
	t.result = float(packet["value"])
	return [int(packet["value"]), t]


static func begin_round(u: Combatant, contribution: int = 0) -> Trace:
	var packet: Dictionary = NativeReply.require(
		u._native.begin_round(round_inputs(u, contribution)))
	return _trace_from_packet(u, packet)


static func refresh_for_extra_turn(u: Combatant, fire_round_start: bool = false,
		reset_steps: bool = false, contribution: int = 0) -> Trace:
	var packet: Dictionary = NativeReply.require(
		u._native.refresh_for_extra_turn(round_inputs(u, contribution),
			fire_round_start, reset_steps))
	return _trace_from_packet(u, packet)


static func may_trigger_once(u: Combatant, source: StringName) -> bool:
	return bool(NativeReply.require(
		u._native.may_trigger_once(String(source))))


static func mark_triggered(u: Combatant, source: StringName) -> void:
	NativeReply.require(u._native.mark_triggered(String(source)))


static func grant_extra_turn(u: Combatant, source: StringName = &"",
		once_per_round: bool = false, fire_round_start: bool = false,
		reset_steps: bool = false, contribution: int = 0) -> Array:
	var packet: Dictionary = NativeReply.require(u._native.grant_extra_turn(
		u.alive, String(source), once_per_round, fire_round_start, reset_steps,
		round_inputs(u, contribution)))
	return [int(packet["flag"]) != 0,
		_trace_from_packet(u, packet, String(source))]


static func grant_extra_turn_to(units: Array, exclude: Array = [],
		subtype: StringName = &"", source: StringName = &"",
		once_per_round: bool = false, fire_round_start: bool = false) -> Array:
	# Stage each unit identity on one clone so duplicate entries see live
	# staged state and commit once; an error in any member leaves all untouched.
	var staged: Dictionary = {}
	var order: Array = []
	var updated: Dictionary = {}
	var traces: Array[Trace] = []
	for u in units:
		if exclude.has(u):
			continue
		if subtype != &"" and not u.has_subtype(subtype):
			continue
		var unit: Combatant = u
		var clone: EgoActivation = staged.get(unit)
		if clone == null:
			clone = EgoActivation.new()
			clone.assign(unit._native)
			staged[unit] = clone
			order.append(unit)
		var reply: Dictionary = clone.grant_extra_turn(unit.alive, String(source),
			once_per_round, fire_round_start, false, round_inputs(unit, 0))
		if not (bool(reply.get("ok")) and reply.get("value") is Dictionary):
			NativeReply.require(reply)
			return []
		var packet: Dictionary = reply["value"]
		if int(packet["flag"]) == 0:
			continue
		updated[unit] = true
		traces.append(_trace_from_packet(unit, packet, String(source)))
	for entry in order:
		if not updated.has(entry):
			continue
		var unit: Combatant = entry
		unit._native.assign(staged[entry])
	return traces


static func can_move(u: Combatant, tiles: int = 1) -> Refusal:
	var restricted := not Statuses.restriction_reason(u, Status.Capability.MOVEMENT).is_empty()
	var code: int = int(u._native.can_move(tiles, restricted))
	match code:
		Refusal.NO_MOVEMENT:
			return Refusal.NO_MOVEMENT
		Refusal.ACTION_SPENT:
			return Refusal.ACTION_SPENT
		Refusal.RESTRICTED:
			return Refusal.RESTRICTED
	return Refusal.OK


static func _stamina_mutation_suppressed(u: Combatant,
		resolved_effective_modifier: bool = false) -> bool:
	return (resolved_effective_modifier or u.has_modifier_semantic(ModifierSemantic.Query.STAMINA_MUTATION_SUPPRESSED)
		or u.has_flag(&"Неутомимый"))


static func spend_move(u: Combatant, tiles: int = 1, stamina_cost: int = 0,
		semantic_suppression_effective: bool = false) -> Trace:
	var suppressed := _stamina_mutation_suppressed(u,
		semantic_suppression_effective)
	var packet: Dictionary = NativeReply.require(
		u._native.spend_move(tiles, stamina_cost, suppressed))
	return move_trace(u, packet)


static func move_trace(u: Combatant, packet: Dictionary) -> Trace:
	return _trace_from_packet(u, packet)


static func round_inputs(u: Combatant, contribution: int) -> PackedInt64Array:
	return PackedInt64Array([u.speed, contribution, u.stamina_base,
		u.stamina_recovery, 1 if u.has_flag(&"Зуд") else 0])


static func _trace_from_packet(u: Combatant, packet: Dictionary,
		source: String = "") -> Trace:
	var labels := {
		1: "%s.speed" % u.name, 2: "%s.begin_round" % u.name,
		3: "%s.extra_turn" % u.name, 4: "%s.extra_turn refused: dead" % u.name,
		5: "%s.move" % u.name, 6: "%s.attack_cost" % u.name,
		7: "%s.ranged_attack_cost" % u.name, 8: "%s.rest" % u.name,
	}
	var t := Trace.new(String(labels.get(int(packet["label"]), u.name)))
	t.base = float(packet["base"])
	_fill_trace(t, packet, source)
	t.result = float(packet["value"])
	return t


static func _fill_trace(t: Trace, packet: Dictionary, source: String = "") -> void:
	var facts: PackedInt64Array = packet["facts"]
	for i in range(0, facts.size(), 5):
		_fill_trace_fact(t, int(facts[i]), int(facts[i + 1]),
			int(facts[i + 2]), int(facts[i + 3]), int(facts[i + 4]), source)


static func _fill_trace_fact(t: Trace, kind: int, a: int, b: int,
		c: int, d: int, source: String) -> void:
	match kind:
		1: t.step("speed provider contribution", float(a), float(b),
			"signed personal/runtime total before guarded stamina decrements")
		2: t.step("stamina %d < 5" % c, float(a), float(b))
		3: t.step("stamina %d < 3" % c, float(a), float(b))
		4: t.step("floor", float(a), float(b), "speed never drops below 1")
		5: t.step("refresh", float(a), float(b),
			"movement, steps, action, limiters")
		6: t.step("forced rest", float(a), float(b), "round consumed")
		7: t.step("refused", float(a), float(b),
			"%s already triggered this round" % source)
		8: t.step("steps reset", float(a), float(b))
		9: t.step("refresh", float(a), float(b),
			"with round-start effects" if c != 0 else "movement and action only")
		10: t.step("forced rest served", float(a), float(b),
			"round-start effects fired")
		11: t.step("-%d tiles" % c, float(a), float(b))
		12: t.step("steps_this_round", float(a), float(b),
			"cumulative path length")
		13: t.step("stamina.mutation_suppressed", float(a), float(b),
			"movement requested stamina cost %d" % c)
		14: t.step("movement stamina mutation", float(a), float(b), "terrain")
		15: t.step("live-capacity stamina discriminator", float(a), float(b),
			"effective speed %d; strict capacity < speed is %s; selected base cost %d"
			% [c, str(a < c), b])
		16: t.step("stamina.mutation_suppressed", float(a), float(b),
			"requested attack stamina cost %d" % c)
		17: t.step("attack stamina mutation", float(a), float(b),
			"selected base cost %d" % c)
		18: t.step("ranged activation capacity clear", float(a), float(b),
			"ranged executor ends activation")
		19: t.step("exhausted", float(a), float(b), "forced Rest next round")
		20: t.step("+%d" % c, float(a), float(b), "2 + %d recovery" % d)
		21: t.step("+%d" % c, float(a), float(b),
			"Зуд suppresses the recovery bonus")


static func attack_stamina_cost(u: Combatant) -> int:
	return int(NativeReply.require(u._native.attack_stamina_cost(u.speed)))


static func _spend_attack(u: Combatant, ranged_executor: bool,
		semantic_suppression_effective: bool = false, contribution: int = 0) -> Trace:
	var suppressed := _stamina_mutation_suppressed(u,
		semantic_suppression_effective)
	var packet: Dictionary = NativeReply.require(u._native.spend_attack(
		u.speed, contribution, ranged_executor, suppressed))
	return _trace_from_packet(u, packet)


static func spend_attack(u: Combatant,
		semantic_suppression_effective: bool = false) -> Trace:
	return _spend_attack(u, false, semantic_suppression_effective)


static func spend_ranged_attack(u: Combatant,
		semantic_suppression_effective: bool = false, contribution: int = 0) -> Trace:
	return _spend_attack(u, true, semantic_suppression_effective, contribution)


static func rest(u: Combatant) -> Trace:
	var packet: Dictionary = NativeReply.require(u._native.rest(
		u.stamina_base, u.stamina_recovery, u.has_flag(&"Зуд")))
	return _trace_from_packet(u, packet)


static func has_resources(u: Combatant) -> bool:
	return u._native.has_resources(u.alive)
