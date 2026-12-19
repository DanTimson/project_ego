extends SceneTree

## CX-040 workstream B spatial persistence/adapter test (no content fixtures).

var failures: int = 0


func _check(ok: bool, what: String) -> void:
	print("  %s  %s" % ["PASS" if ok else "FAIL", what])
	if not ok:
		failures += 1


func _occupancy_cases() -> void:
	var field := Battlefield.new(4, 3)
	var a := Battlefield.offset_to_axial(0, 0)
	var b := Battlefield.offset_to_axial(1, 0)
	var c := Battlefield.offset_to_axial(2, 0)
	var zero: Variant = 0
	var shared := RefCounted.new()
	_check(field.place(zero, a), "place int zero occupant")
	_check(field.place(shared, b), "place object occupant")
	_check(field.place(shared, c), "duplicate equal occupant allowed")
	_check(field.find_unit(shared) == b, "find_unit returns first matching cell")
	_check(field.occupant_token(b) != 0 and field.occupant_token(a) != 0,
		"native tokens published")
	field.remove_occupant(b)
	_check(field.find_unit(shared) == c, "removal reveals duplicate equality")
	_check(not field.place(null, a), "place null on occupied fails")
	field.remove_occupant(a)
	_check(field.place(null, a), "place null on free applies no token")
	var tile: Battlefield.Tile = field.tile(a)
	tile.occupant = shared
	var missing := Vector2i(1 << 30, 1 << 30)
	_check(field.occupant_token(a) != 0 and field.find_unit(zero) == missing,
		"direct Tile.occupant overwrite routes native")
	tile.occupant = null
	_check(field.occupant_token(a) == 0, "direct null clears occupant")
	_check(field.find_unit(null) == a, "null find matches first free cell")
	_check(field.find_unit("absent") == missing and not field.has_unit("absent"),
		"missing sentinel preserved")
	var alias_field := Battlefield.new(3, 1)
	var alias_a := Vector2i.ZERO
	var alias_b := Vector2i(1, 0)
	_check(alias_field.place(&"name", alias_b), "place StringName occupant")
	_check(alias_field.find_unit("name") == alias_b
		and alias_field.find_unit(&"name") == alias_b, "find_unit string alias")
	_check(alias_field.place(0.0, alias_a) and alias_field.find_unit(0) == alias_a,
		"find_unit numeric alias")
	var standalone := Battlefield.Tile.new()
	standalone.hex = Vector2i(4, 5)
	standalone.bf_object = 9
	standalone.move_cost = 3
	standalone.stam_cost = 2
	standalone.occupant = "solo"
	_check(standalone.hex == Vector2i(4, 5) and standalone.bf_object == 9
		and standalone.move_cost == 3 and standalone.stam_cost == 2
		and standalone.occupant == "solo", "standalone Tile.new() supported")
	standalone.occupant = null
	_check(standalone.occupant == null, "standalone occupant clear")


func _relocate_cases() -> void:
	var field := Battlefield.new(3, 3)
	var from := Battlefield.offset_to_axial(0, 0)
	var to := Battlefield.offset_to_axial(2, 0)
	var other := Battlefield.offset_to_axial(1, 0)
	var unit := RefCounted.new()
	_check(field.place(unit, from), "relocate setup")
	var token := field.occupant_token(from)
	_check(not field.relocate_occupant(from, to, token + 99),
		"wrong token refused atomically")
	_check(field.occupant_token(from) == token and field.occupant_token(to) == 0,
		"wrong token leaves state unchanged")
	_check(field.relocate_occupant(from, to, token), "relocate succeeds")
	_check(field.occupant_token(from) == 0 and field.occupant_token(to) == token,
		"relocate keeps token")
	_check(field.find_unit(unit) == to, "registry follows relocate unchanged")
	_check(field.place(RefCounted.new(), from)
		and not field.relocate_occupant(from, to, field.occupant_token(from)),
		"occupied destination refused")
	_check(field.occupant_token(from) != 0, "occupied refusal leaves source")
	field.remove_occupant(other)
	_check(field.occupant_token(other) == 0, "remove empty remains safe")


func _plan_cases() -> void:
	var field := Battlefield.new(5, 5)
	var start := Battlefield.offset_to_axial(0, 0)
	var goal := Battlefield.offset_to_axial(2, 0)
	var blocked := Battlefield.offset_to_axial(1, 0)
	var tile: Battlefield.Tile = field.tile(goal)
	tile.stam_cost = 3
	var plan := field.move_plan(start, goal, 10)
	_check(bool(plan["ok"]) and plan["cost"] == 2 and plan["stamina_cost"] == 3,
		"move_plan returns cost and stamina")
	_check(plan["path"] == field.path(start, goal), "move_plan path matches kernel")
	_check(not bool(field.move_plan(start, goal, 1)["ok"]), "budget refusal")
	field.tile(blocked).move_cost = 0
	var around := field.move_plan(start, goal, 10)
	_check(bool(around["ok"]) and not (around["path"] as Array).has(blocked),
		"impassable tile avoided by move plan")
	field.tile(blocked).move_cost = 1
	var unit := RefCounted.new()
	field.place(unit, goal)
	_check(not bool(field.move_plan(start, goal, 10)["ok"]),
		"occupied goal refused")
	field.remove_occupant(goal)
	var target := Battlefield.offset_to_axial(4, 2)
	var adjacent := field.approach_plan(target, field.neighbours(target)[0], 10)
	_check(bool(adjacent["ok"]) and bool(adjacent["already_adjacent"]),
		"already-adjacent special")
	var approach := field.approach_plan(start, target, 20)
	_check(bool(approach["ok"]) and not bool(approach["already_adjacent"]),
		"approach plan succeeds")
	var in_order := field.neighbours(target).has(approach["destination"])
	_check(in_order and approach["stamina_cost"] is int, "approach destination/cost shape")


func _geometry_and_proxy_cases() -> void:
	var field := Battlefield.new(7, 7)
	var centre := Battlefield.offset_to_axial(3, 3)
	_check(field.neighbours(centre).size() == 6, "neighbours")
	_check(field.within(centre, 1).size() == 7, "within radius 1")
	_check(field.ring(centre, 1).size() == 6, "ring radius 1")
	_check(field.within(centre, 9223372036854775807) == field.within(centre, 100)
		and field.ring(centre, 9223372036854775807).is_empty(),
		"within/ring extreme radius clipped")
	_check(field.within(centre, -9223372036854775807 - 1).is_empty(),
		"within extreme negative radius")
	_check(Battlefield.distance(centre, Battlefield.offset_to_axial(4, 3)) == 1,
		"native distance")
	var keys: Dictionary = field.tiles
	_check(keys.is_read_only() and keys.size() == 49 and keys.has(centre)
		and not field.contains(Vector2i(99, 99)), "tiles view is read-only topology")
	var tile: Battlefield.Tile = field.tile(centre)
	field.tile(centre).bf_object = 7
	_check(tile.bf_object == 7, "Tile property proxy")
	var other_hex := Battlefield.offset_to_axial(4, 3)
	var other_tile: Battlefield.Tile = field.tile(other_hex)
	tile.hex = other_hex
	tile.move_cost = 4
	_check(tile.move_cost == 4 and other_tile.move_cost == 1
		and field.tile(centre).move_cost == 4 and tile.hex == other_hex,
		"Tile hex metadata does not retarget native state")
	tile.hex = centre
	tile = field.tile(centre)
	field = null
	_check(tile.bf_object == 7 and tile.move_cost == 4,
		"proxy remains valid after field release")
	var other := Battlefield.new(2, 2)
	_check(not other.contains(centre), "independent fields isolated")


func _init() -> void:
	_occupancy_cases()
	_relocate_cases()
	_plan_cases()
	_geometry_and_proxy_cases()
	print("CX040_SPATIAL_%s" % ("PASS" if failures == 0 else "FAIL"))
	quit(1 if failures > 0 else 0)
