extends RefCounted

## Binary min-heap queue version of Battlefield.path and reachable.
## Tile, occupancy and cost rules match; only the frontier structure differs.

const _BIG: int = 1 << 30

static func path(field: Battlefield, start: Vector2i, goal: Vector2i,
		ignore_occupants: bool = false, max_cost: int = -1) -> Array[Vector2i]:
	var empty: Array[Vector2i] = []
	var tiles: Dictionary = field.tiles
	if not tiles.has(start) or not tiles.has(goal) or start == goal:
		return empty
	var hc: Array[int] = []
	var hs: Array[int] = []
	var hx: Array[Vector2i] = []
	_push(hc, hs, hx, 0, 0, start)
	var came_from: Dictionary = {start: null}
	var cost_so_far: Dictionary = {start: 0}
	var counter: int = 0
	var found: bool = false
	while not hc.is_empty():
		var cost: int = hc[0]
		var current: Vector2i = hx[0]
		_pop_root(hc, hs, hx)
		if current == goal:
			found = true
			break
		if cost > int(cost_so_far.get(current, _BIG)):
			continue
		var adj: Array[Vector2i] = field.neighbours(current)
		for nxt in adj:
			var nh: Vector2i = nxt
			var t: Battlefield.Tile = tiles[nh]
			if not t.passable():
				continue
			if not ignore_occupants and t.occupant != null and nh != goal:
				continue
			var new_cost: int = cost + t.move_cost
			if max_cost >= 0 and new_cost > max_cost:
				continue
			if new_cost < int(cost_so_far.get(nh, _BIG)):
				cost_so_far[nh] = new_cost
				came_from[nh] = current
				counter += 1
				_push(hc, hs, hx, new_cost, counter, nh)
	if not found and not came_from.has(goal):
		return empty
	var out: Array[Vector2i] = []
	var node: Vector2i = goal
	while node != start:
		out.append(node)
		var prev: Vector2i = came_from[node]
		node = prev
	out.reverse()
	return out

static func reachable(field: Battlefield, start: Vector2i, budget: int,
		ignore_occupants: bool = false) -> Dictionary:
	var tiles: Dictionary = field.tiles
	var hc: Array[int] = []
	var hs: Array[int] = []
	var hx: Array[Vector2i] = []
	_push(hc, hs, hx, 0, 0, start)
	var cost_so_far: Dictionary = {start: 0}
	var counter: int = 0
	while not hc.is_empty():
		var cost: int = hc[0]
		var current: Vector2i = hx[0]
		_pop_root(hc, hs, hx)
		if cost > int(cost_so_far.get(current, _BIG)):
			continue
		var adj: Array[Vector2i] = field.neighbours(current)
		for nxt in adj:
			var nh: Vector2i = nxt
			var t: Battlefield.Tile = tiles[nh]
			if not t.passable():
				continue
			if not ignore_occupants and t.occupant != null:
				continue
			var new_cost: int = cost + t.move_cost
			if new_cost > budget:
				continue
			if new_cost < int(cost_so_far.get(nh, _BIG)):
				cost_so_far[nh] = new_cost
				counter += 1
				_push(hc, hs, hx, new_cost, counter, nh)
	return cost_so_far

static func _push(hc: Array[int], hs: Array[int], hx: Array[Vector2i],
		c: int, s: int, h: Vector2i) -> void:
	var i: int = hc.size()
	hc.append(c)
	hs.append(s)
	hx.append(h)
	while i > 0:
		var p: int = (i - 1) >> 1
		if not _less(c, s, hc[p], hs[p]):
			break
		hc[i] = hc[p]
		hs[i] = hs[p]
		hx[i] = hx[p]
		i = p
	hc[i] = c
	hs[i] = s
	hx[i] = h

static func _pop_root(hc: Array[int], hs: Array[int], hx: Array[Vector2i]) -> void:
	var last: int = hc.size() - 1
	if last <= 0:
		hc.clear()
		hs.clear()
		hx.clear()
		return
	var c: int = hc[last]
	var s: int = hs[last]
	var h: Vector2i = hx[last]
	hc.resize(last)
	hs.resize(last)
	hx.resize(last)
	var i: int = 0
	while true:
		var left: int = i * 2 + 1
		if left >= last:
			break
		var child: int = left
		var right: int = left + 1
		if right < last and _less(hc[right], hs[right], hc[left], hs[left]):
			child = right
		if not _less(hc[child], hs[child], c, s):
			break
		hc[i] = hc[child]
		hs[i] = hs[child]
		hx[i] = hx[child]
		i = child
	hc[i] = c
	hs[i] = s
	hx[i] = h

static func _less(c1: int, s1: int, c2: int, s2: int) -> bool:
	return c1 < c2 or (c1 == c2 and s1 < s2)
