class_name RoundLoop
extends RefCounted

## Round -> whole-side phase -> freely ordered unit activations.
##
## A side retains control across ordinary unit commands. Partial movement may be
## yielded and resumed before a terminal action; a successful turn-consuming
## action closes only its actor's activation. Control changes only on side pass
## or exhaustion of every current-side unit.

class Side extends RefCounted:
	var id: int = 0
	var name: String = ""
	var units: Array[Combatant] = []
	var leader_initiative: int = 0
	var is_attacker: bool = false
	## The side has declared itself finished for this round. A voluntary pass is
	## still needed when eligible units remain but the player chooses not to use
	## their remaining movement/action capacity.
	var passed: bool:
		get:
			return _native.get_passed()
		set(value):
			_native.set_passed(value)
	var _native := EgoSidePass.new()

	func living() -> Array[Combatant]:
		var out: Array[Combatant] = []
		for u in units:
			if u.alive and u.life > 0:
				out.append(u)
		return out


class BattleState extends RefCounted:
	var sides: Array = []
	var log: Array[String] = []
	var round_number: int:
		get:
			return int(_native.get_round_number())
		set(value):
			_native.set_round_number(value)
	var active_side: int:
		get:
			return int(_native.get_active_side())
		set(value):
			_native.set_active_side(value)
	var _native := EgoSchedule.new()

	func side(sid: int) -> RoundLoop.Side:
		for s in sides:
			if s.id == sid:
				return s
		return null

	func other(sid: int) -> RoundLoop.Side:
		for s in sides:
			if s.id != sid:
				return s
		return null


## «Первый ход в бою получает отряд, у лидера которого выше инициатива. Если
## инициатива равна, первым ходит атакующий.» Army-level, one comparison at
## battle start — not a per-unit stat.
static func first_side(sides: Array) -> int:
	var meta := PackedInt64Array()
	for item in sides:
		var side: RoundLoop.Side = item
		meta.append(side.id)
		meta.append(side.leader_initiative)
		meta.append(1 if side.is_attacker else 0)
	return int(NativeReply.require(EgoSchedule.first_side(meta)))


static func _pack_state_base(state: BattleState) -> Dictionary:
	var meta := PackedInt64Array()
	var cells: Array[EgoSidePass] = []
	var activations: Array[EgoActivation] = []
	var flags := PackedInt64Array()
	for item in state.sides:
		var side: RoundLoop.Side = item
		meta.append(side.id)
		meta.append(side.leader_initiative)
		meta.append(1 if side.is_attacker else 0)
		meta.append(side.units.size())
		cells.append(side._native)
		for entry in side.units:
			var unit: Combatant = entry
			activations.append(unit._native)
			flags.append(1 if unit.alive else 0)
			flags.append(1 if unit.alive and unit.life > 0 else 0)
	return {"meta": meta, "cells": cells, "activations": activations, "flags": flags}


static func _pack_round_inputs(state: BattleState, speed_provider: Callable,
		with_refresh: bool) -> PackedInt64Array:
	var inputs := PackedInt64Array()
	for item in state.sides:
		var side: RoundLoop.Side = item
		for entry in side.units:
			var unit: Combatant = entry
			if with_refresh and unit.alive:
				var contribution: int = speed_provider.call(unit) if speed_provider.is_valid() else 0
				inputs.append_array(ActionPoints.round_inputs(unit, contribution))
			else:
				for _i in 5:
					inputs.append(0)
	return inputs


static func _pack_state(state: BattleState, speed_provider: Callable,
		with_refresh: bool = true) -> Dictionary:
	var packed := _pack_state_base(state)
	packed["inputs"] = _pack_round_inputs(state, speed_provider, with_refresh)
	return packed


static func _pack_units(roster: Array) -> Dictionary:
	var activations: Array[EgoActivation] = []
	var flags := PackedInt64Array()
	for entry in roster:
		var unit: Combatant = entry
		activations.append(unit._native)
		flags.append(1 if unit.alive else 0)
		flags.append(1 if unit.alive and unit.life > 0 else 0)
	return {"activations": activations, "flags": flags}


static func begin_battle(state: BattleState, speed_provider: Callable = Callable()) -> void:
	var packed := _pack_state(state, speed_provider)
	NativeReply.require(state._native.begin_battle(packed["meta"], packed["cells"],
		packed["activations"], packed["flags"], packed["inputs"]))
	state.log.append("round %d begins, side %d first" % [state.round_number, state.active_side])


static func begin_new_round(state: BattleState, speed_provider: Callable = Callable()) -> void:
	var packed := _pack_state(state, speed_provider)
	NativeReply.require(state._native.begin_new_round(packed["meta"], packed["cells"],
		packed["activations"], packed["flags"], packed["inputs"]))
	state.log.append("round %d begins, side %d first" % [state.round_number, state.active_side])


## Units the player may select right now. Free choice among them, and a unit may
## be selected again later in the round while it still has resources — that
## re-entry is the whole point of the model.
static func activatable(state: BattleState, side_id: int) -> Array[Combatant]:
	var out: Array[Combatant] = []
	var side: RoundLoop.Side = state.side(side_id)
	var packed := _pack_units(side.units)
	var indices: PackedInt64Array = NativeReply.require(state._native.activatable(
		packed["activations"], packed["flags"]))
	for index in indices:
		out.append(side.units[int(index)])
	return out


static func phase_done(state: BattleState, side_id: int) -> bool:
	var side: RoundLoop.Side = state.side(side_id)
	var packed := _pack_units(side.units)
	return bool(NativeReply.require(state._native.phase_done(
		packed["activations"], packed["flags"])))


## The active side declares itself finished. Returns true if a new round started.
##
## A new round begins once BOTH sides are finished — each having either passed
## voluntarily or exhausted all eligible unit activations.
## R7's second transition path: exhaustion, not only an explicit pass.
##
## `004F20AE..004F214D` scans all 37 roster slots and, finding no remaining
## selectable/actionable unit on the current side, calls the same phase helper
## with `(1,1)` that the explicit pass input uses. The toggle therefore has TWO
## triggers; this engine previously implemented only the first, so a side that
## ran out of units stayed active until the driver passed for it.
##
## Returns true when a new round started, matching `end_phase`.
static func auto_end_phase_if_exhausted(state: BattleState, speed_provider: Callable = Callable()) -> bool:
	var base := _pack_state_base(state)
	var plan: Dictionary = NativeReply.require(state._native.auto_end_phase_plan(
		base["meta"], base["cells"], base["activations"], base["flags"]))
	if not bool(plan["should_end"]):
		return false
	var inputs := _pack_round_inputs(state, speed_provider, bool(plan["new_round"]))
	var outcome: Dictionary = NativeReply.require(state._native.auto_end_phase_if_exhausted(
		base["meta"], base["cells"], base["activations"], base["flags"], inputs))
	if not bool(outcome["ended"]):
		return false
	if bool(outcome["new_round"]):
		state.log.append("round %d begins, side %d first" % [state.round_number, state.active_side])
	else:
		state.log.append("side %d takes over" % state.active_side)
	return bool(outcome["new_round"])


static func end_phase(state: BattleState, speed_provider: Callable = Callable()) -> bool:
	var base := _pack_state_base(state)
	var plan: bool = bool(NativeReply.require(state._native.end_phase_plan(
		base["meta"], base["cells"], base["activations"], base["flags"])))
	var inputs := _pack_round_inputs(state, speed_provider, plan)
	var outcome: Dictionary = NativeReply.require(state._native.end_phase(
		base["meta"], base["cells"], base["activations"], base["flags"], inputs))
	var new_round := bool(outcome["new_round"])
	if new_round:
		state.log.append("round %d begins, side %d first" % [state.round_number, state.active_side])
	else:
		state.log.append("side %d takes over" % state.active_side)
	return new_round


static func battle_over(state: BattleState) -> bool:
	var counts := PackedInt64Array()
	for item in state.sides:
		var side: RoundLoop.Side = item
		counts.append(side.living().size())
	return bool(NativeReply.require(state._native.battle_over(counts)))
