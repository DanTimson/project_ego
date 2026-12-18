class_name LegacyRng
extends RefCounted

## Genesis legacy RNG — MSVC CRT compatibility generator.
##
## Specification and golden vectors: docs/LEGACY_RNG.md (EXP-R4A-001,
## EXP-R4B-001). Binding scope: legacy_behavior.
##
## This is the Microsoft CRT `rand()` paired with `_holdrand`, plus the
## decimal-extension bounded adapter at `00454C70` and the weighted roller at
## `00454E80`. It is not a better generator and is not meant to be.
##
## ONE SHARED STATE IS THE POINT. Every ordinary consumer on the main game
## thread advances the same state, so adding or removing a single random call in
## one subsystem changes later outcomes everywhere else until the next explicit
## reseed. `Rng` (named streams) is correct for native mode and differential
## tests and cannot reproduce Genesis; `LegacyRng` reproduces Genesis and gives
## up stream isolation deliberately. Both satisfy the same contract:
##
##     roll(x, stream) -> int in [0, x - 1]
##
## `stream` is accepted and ignored here.
##
## TRAP: `Rng.roll` returns 0 for x <= 1 WITHOUT consuming a value. The original
## does not do that — bound 0 consumes nothing, but bound 1 consumes one value
## and returns 0. Short-circuiting bound 1 shifts every later result.
##
var state: int:
	get: return snapshot().state
var calls: int:
	get: return snapshot().calls
var epoch: String:
	get: return snapshot().epoch
var trace: Array = []
var _native := EgoLegacy.new()
var _tracing := false


func _init(p_seed: int = 1) -> void:
	seed_with(p_seed)


func seed_with(value: int, p_epoch: String = "") -> void:
	NativeReply.require(_native.seed_with(value, p_epoch))


func next_u15() -> int:
	return NativeReply.require(_native.next_u15())


func _record(before: Dictionary, bound: int, result: int) -> void:
	var after := snapshot()
	trace.append({
		"epoch": after.epoch, "consumer": "below", "bound": bound,
		"state_before": before.state, "state_after": after.state,
		"advances": after.calls - before.calls, "value": result,
	})


func below(bound: int) -> int:
	var before := snapshot() if _tracing else {}
	var result: int = NativeReply.require(_native.below(bound))
	if _tracing and bound != 0:
		_record(before, bound, result)
	return result


func roll(x: int, _stream: StringName = &"") -> int:
	return below(x) if x > 0 else 0


func weighted(values: Array, weights: Array, remove_selected: bool = false) -> Array:
	if values.size() != weights.size() or weights.size() > 65536:
		push_error("values and weights must be parallel and bounded")
		return [null, weights]
	# Godot's JSON parser represents fixture integers as floats.
	for w in weights:
		if not (w is int or (w is float and is_finite(w) and w == int(w))):
			push_error("invalid weight")
			return [null, weights]
	var before := snapshot() if _tracing else {}
	var reply := _native.weighted(PackedInt64Array(weights))
	if not reply.ok:
		push_error("weighted selection refused: %s" % reply.error)
		return [null, weights]
	var choice: Dictionary = reply.value
	if _tracing:
		_record(before, choice.total, choice.rolled)
	var selected: Variant = values[choice.index]
	var out: Array = weights.duplicate()
	if remove_selected and selected != null:
		for i in values.size():
			if values[i] == selected:
				out[i] = 0
	return [selected, out]

func seed_map_generation(map_seed: int) -> int:
	return _native.map_seed(map_seed)


func seed_strategic_turn(map_seed: int, strategic_turn: int) -> void:
	_native.turn_seed(map_seed, strategic_turn)


func enable_trace(on: bool = true) -> void:
	_tracing = on


func snapshot() -> Dictionary:
	return _native.snapshot()


func restore(snap: Dictionary) -> void:
	NativeReply.require(_native.restore_state(int(snap.get("state", 1)),
		int(snap.get("calls", 0)), String(snap.get("epoch", epoch))))
