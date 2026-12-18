extends SceneTree


func _initialize() -> void:
	assert(EgoGrid.identity() == "ego_core/1")
	var start := Vector2i.ZERO
	var goal := Vector2i.RIGHT
	var field := Battlefield.new(2, 0)
	assert(field.height == 1)
	field.tile(start).move_cost = 0
	assert(field.place(1, goal))
	assert(field.path(start, goal, false, -2) == [goal])
	assert(field.reachable(start, 1).keys() == [start])
	field.remove_occupant(goal)
	assert(field.reachable(start, 1).keys() == [start, goal])
	field.tile(goal).move_cost = 1 << 30
	assert(field.path(start, goal).is_empty())
	for bad in [[0], [1, 0, -1, 0], [1, 0, 0, 2], [1 << 32, 0, 1, 0]]:
		var reply := EgoGrid.path(PackedInt64Array(bad), start, goal, true, 0)
		assert(not reply.ok and reply.error == "InvalidTile")
	var rng := EgoLegacy.new()
	var before := rng.snapshot()
	assert(not rng.restore_state(12, -1, "bad").ok)
	for bad in [[0], [-1], [1, 9223372036854775807]]:
		assert(not rng.weighted(PackedInt64Array(bad)).ok)
	assert(rng.snapshot() == before)
	var named := Rng.new(42)
	assert(named.roll(100, &"attack") == 72)
	named.calls.clear()
	assert(named.calls.attack == 1)
	assert(Rng.new(42).calls.is_empty())
	print("PASS native refusal, projection freshness and state isolation")
	quit()
