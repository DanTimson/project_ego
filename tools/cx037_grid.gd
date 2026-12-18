extends SceneTree

const HeapGrid = preload("res://heap.gd")


static func point(p: Array) -> Vector2i:
	return Vector2i(p[0], p[1])


static func build(req: Dictionary) -> Battlefield:
	var field := Battlefield.new(req.width, req.height)
	var i := 0
	for cell in field.tiles:
		var pair: Array = req.tiles[i]
		field.tiles[cell].move_cost = int(pair[0])
		if pair[1]:
			field.tiles[cell].occupant = true
		i += 1
	return field


static func query(field: Battlefield, batch: Array, heap: bool) -> Array:
	var results := []
	for q in batch:
		var start := point(q.start)
		if q.op == "path":
			var goal := point(q.goal)
			if heap:
				results.append(HeapGrid.path(field, start, goal, q.ignore_occupants, q.max_cost))
			else:
				results.append(field.path(start, goal, q.ignore_occupants, q.max_cost))
		elif heap:
			results.append(HeapGrid.reachable(field, start, q.budget, q.ignore_occupants))
		else:
			results.append(field.reachable(start, q.budget, q.ignore_occupants))
	return results


static func encode(rows: Array) -> Array:
	var results := []
	for row in rows:
		var result := []
		if row is Dictionary:
			var cells: Array = row.keys()
			cells.sort()
			for cell in cells:
				result.append([cell.x, cell.y, row[cell]])
		else:
			for cell in row:
				result.append([cell.x, cell.y])
		results.append(result)
	return results


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	var requests: Array = JSON.parse_string(FileAccess.get_file_as_string(args[0]))
	var replies := []
	for req in requests:
		var field := build(req)
		var original := JSON.stringify(req)
		var expected := encode(query(field, req.queries, false))
		for heap in [true, false, true]:
			assert(expected == encode(query(field, req.queries, heap)))
		assert(original == JSON.stringify(req))
		var i := 0
		for tile in field.tiles.values():
			assert(tile.move_cost == req.tiles[i][0])
			assert((tile.occupant != null) == req.tiles[i][1])
			i += 1
		replies.append({"results": expected})
	var out := FileAccess.open(args[1], FileAccess.WRITE)
	out.store_string(JSON.stringify(replies))
	out.close()
	quit()
