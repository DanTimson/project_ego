class_name Battlefield
extends RefCounted

## The hex grid.
##
## ORIENTATION IS A RENDERING CONCERN, NOT A RULES ONE. The field is hexagonal;
## whether the hexes are pointy-top or flat-top changes only how axial
## coordinates project to pixels. Adjacency, distance and range are identical
## either way under axial coordinates, so core/ never needs to know and game/
## decides at draw time. That is why nothing here mentions orientation.
##
## Axial coordinates (q, r), with the implied cube coordinate s = -q - r.
## Hexes are packed into a single int key so they can be Dictionary keys
## cheaply; Vector2i would work too but keys must hash identically in both
## implementations for fixtures to line up.
##
## DIMENSIONS ARE CONFIGURABLE BY DESIGN. The original's field is one size, but
## mods will want another, so width and height are parameters everywhere and
## nothing hardcodes a bound. No variable-size behaviour is implemented — this
## is allowance, not a feature.

## Axial neighbour offsets in a FIXED order. The order is part of the contract:
## anything that iterates neighbours and rolls dice must do so identically in
## both implementations, or replays diverge.
const NEIGHBOURS: Array[Vector2i] = [
	Vector2i(1, 0), Vector2i(1, -1), Vector2i(0, -1),
	Vector2i(-1, 0), Vector2i(-1, 1), Vector2i(0, 1),
]

const IMPASSABLE := 0   ## bf_object MoveCost 0
const _BIG := 1 << 30


class Tile extends RefCounted:
	## Public metadata; writes do not retarget the stable spatial key `_key`.
	var hex: Vector2i:
		get:
			return _hex
		set(value):
			_hex = value

	var bf_object: int:
		get:
			return _spatial.tile_bf_object(_key)
		set(value):
			_spatial.set_tile_bf_object(_key, value)

	var move_cost: int:
		get:
			return _spatial.tile_move_cost(_key)
		set(value):
			_spatial.set_tile_move_cost(_key, value)

	var stam_cost: int:
		get:
			return _spatial.tile_stam_cost(_key)
		set(value):
			_spatial.set_tile_stam_cost(_key, value)

	var occupant: Variant:
		get:
			var token: int = _spatial.occupant_token(_key)
			if token == 0:
				return null
			return _occupants.get(token)
		set(value):
			var old_token: int = _spatial.occupant_token(_key)
			if value == null:
				if old_token != 0:
					_spatial.remove_occupant(_key)
					_occupants.erase(old_token)
				return
			var reply: Dictionary = _spatial.overwrite_occupant(_key)
			var new_token: int = int(NativeReply.require(reply))
			if old_token != 0:
				_occupants.erase(old_token)
			_occupants[new_token] = value

	var _spatial: EgoSpatial
	var _occupants: Dictionary
	var _key: Vector2i
	var _hex: Vector2i

	func _init(p_spatial: EgoSpatial = null, p_hex: Vector2i = Vector2i.ZERO,
			p_occupants: Dictionary = {}) -> void:
		_key = p_hex
		_hex = p_hex
		if p_spatial != null:
			_spatial = p_spatial
			_occupants = p_occupants
		else:
			_spatial = EgoSpatial.new()
			NativeReply.require(_spatial.setup(1, 1))
			_occupants = {}

	func passable() -> bool:
		return move_cost != IMPASSABLE

	func is_free() -> bool:
		return passable() and occupant == null


var width: int:
	get:
		return _native.width()
	set(value):
		_native.set_width(value)

var height: int:
	get:
		return _native.height()
	set(value):
		_native.set_height(value)

## Read-only topology mapping; the native Spatial owns the ordered topology.
var tiles: Dictionary:
	get:
		return _tiles

var _native := EgoSpatial.new()
var _tiles: Dictionary = {}    ## Vector2i -> Tile (immutable topology proxies)
var _occupants: Dictionary = {}    ## token -> occupant Variant


func _init(p_width: int = 1, p_height: int = 1) -> void:
	var coords: Array = NativeReply.require(
		_native.setup(maxi(1, p_width), maxi(1, p_height)))
	for value in coords:
		var h: Vector2i = value
		_tiles[h] = Tile.new(_native, h, _occupants)
	_tiles.make_read_only()


# -- coordinates -------------------------------------------------------------

static func offset_to_axial(col: int, row: int) -> Vector2i:
	## Rectangular storage -> axial. Odd rows shift, which is what makes a
	## rectangular array of hexes tile correctly.
	return Vector2i(col - (row - (row & 1)) / 2, row)


static func axial_to_offset(h: Vector2i) -> Vector2i:
	return Vector2i(h.x + (h.y - (h.y & 1)) / 2, h.y)


static func distance(a: Vector2i, b: Vector2i) -> int:
	return EgoSpatial.distance(a, b)


static func neighbour_of(h: Vector2i, i: int) -> Vector2i:
	return h + NEIGHBOURS[i]


# -- queries -----------------------------------------------------------------

func contains(h: Vector2i) -> bool:
	return _native.contains(h)


func tile(h: Vector2i) -> Tile:
	return _tiles.get(h)


## In-bounds neighbours, in the fixed NEIGHBOURS order.
func neighbours(h: Vector2i) -> Array[Vector2i]:
	return _native.neighbours(h)


## Backs Круговая атака ("all enemies on adjacent tiles") and the adjacency
## triggers in the morale rules.
func adjacent_occupants(h: Vector2i) -> Array:
	var out: Array = []
	for n in neighbours(h):
		var occ: Variant = (_tiles[n] as Tile).occupant
		if occ != null:
			out.append(occ)
	return out


## Every in-bounds hex at distance <= radius. Shooting range and aura radius are
## the same metric, so both use this.
func within(centre: Vector2i, radius: int) -> Array[Vector2i]:
	return _native.within(centre, radius)


func ring(centre: Vector2i, radius: int) -> Array[Vector2i]:
	return _native.ring(centre, radius)


## Hexes from a to b inclusive. Ties are nudged by a fixed epsilon so the result
## is deterministic — a line that flips between runs would desynchronise
## anything that walks it.
func line(a: Vector2i, b: Vector2i) -> Array[Vector2i]:
	var n: int = distance(a, b)
	var out: Array[Vector2i] = []
	if n == 0:
		out.append(a)
		return out
	for i in n + 1:
		var t: float = float(i) / float(n)
		var q: float = float(a.x) + float(b.x - a.x) * t + 1e-6
		var r: float = float(a.y) + float(b.y - a.y) * t + 1e-6
		out.append(_round_axial(q, r))
	return out


static func _round_axial(q: float, r: float) -> Vector2i:
	var s: float = -q - r
	var rq: int = int(round(q))
	var rr: int = int(round(r))
	var rs: int = int(round(s))
	var dq: float = absf(float(rq) - q)
	var dr: float = absf(float(rr) - r)
	var ds: float = absf(float(rs) - s)
	if dq > dr and dq > ds:
		rq = -rr - rs
	elif dr > ds:
		rr = -rq - rs
	return Vector2i(rq, rr)


# -- pathfinding -------------------------------------------------------------

## Cheapest path by MoveCost, or an empty array when unreachable.
##
## Returns the hexes AFTER `start`, so size() is the number of steps recorded in
## trace-visible `steps_this_round`. Charge and attack stamina use command-entry
## coordinates and live capacity respectively.
##
## Ties break on the fixed NEIGHBOURS order via an insertion counter, not on
## sort accident: equal-cost routes must resolve the same way every run.
func path(start: Vector2i, goal: Vector2i, ignore_occupants: bool = false,
		max_cost: int = -1) -> Array[Vector2i]:
	return NativeReply.require(_native.path(start, goal, ignore_occupants, max_cost))


## hex -> cost in first discovery order, including start.
func reachable(start: Vector2i, budget: int, ignore_occupants: bool = false) -> Dictionary:
	return NativeReply.require(_native.reachable(start, budget, ignore_occupants))


## Tooling/test compatibility snapshot. Active searches use `_native` directly.
func _projection() -> PackedInt64Array:
	return _native.projection()


# -- occupancy ---------------------------------------------------------------

func place(unit: Variant, h: Vector2i) -> bool:
	if unit == null:
		var t: Tile = _tiles.get(h)
		return t != null and t.is_free()
	var reply: Dictionary = _native.place(h)
	if not bool(reply.get("ok", false)):
		var error := String(reply.get("error", ""))
		if error == "InvalidRequest" or error == "InvalidTile":
			return false
		NativeReply.require(reply)
		return false
	var token: int = int(reply["value"])
	_occupants[token] = unit
	return true


func remove_occupant(h: Vector2i) -> void:
	var t: Tile = _tiles.get(h)
	if t != null:
		t.occupant = null


func find_unit(unit: Variant) -> Vector2i:
	var tokens := PackedInt64Array()
	if unit == null:
		tokens.append(0)
	else:
		for token in _occupants:
			if _same_variant(_occupants[token], unit):
				tokens.append(int(token))
		if tokens.is_empty():
			return Vector2i(_BIG, _BIG)
	var found: Variant = NativeReply.require(_native.first_token_location(tokens))
	if found == null:
		return Vector2i(_BIG, _BIG)
	return found


static func _same_variant(a: Variant, b: Variant) -> bool:
	if a == null or b == null:
		return a == null and b == null
	var ta := typeof(a)
	var tb := typeof(b)
	if ta == tb:
		return a == b
	var numeric_a := ta == TYPE_INT or ta == TYPE_FLOAT
	var numeric_b := tb == TYPE_INT or tb == TYPE_FLOAT
	if numeric_a and numeric_b:
		return a == b
	var string_a := ta == TYPE_STRING or ta == TYPE_STRING_NAME
	var string_b := tb == TYPE_STRING or tb == TYPE_STRING_NAME
	if string_a and string_b:
		return String(a) == String(b)
	return false


func has_unit(unit: Variant) -> bool:
	return find_unit(unit) != Vector2i(_BIG, _BIG)


## Native occupancy token at a tile; 0 means absent or empty.
func occupant_token(at: Vector2i) -> int:
	return _native.occupant_token(at)


## Move an occupant atomically; the token and GD registry stay unchanged.
func relocate_occupant(from: Vector2i, to: Vector2i, expected_token: int) -> bool:
	var reply: Dictionary = _native.relocate(from, to, expected_token)
	if bool(reply.get("ok", false)):
		return true
	var error := String(reply.get("error", ""))
	if error == "InvalidTile" or error == "InvalidRequest":
		return false
	NativeReply.require(reply)
	return false


## Pure spatial movement plan for command owners (action/rest rules are external).
func move_plan(start: Vector2i, goal: Vector2i, budget: int) -> Dictionary:
	var plan: Variant = NativeReply.require(_native.move_plan(start, goal, budget))
	if plan == null:
		return {"ok": false}
	var data: Dictionary = plan
	return {
		"ok": true,
		"start": start,
		"goal": goal,
		"path": data["path"],
		"cost": int(data["cost"]),
		"stamina_cost": int(data["stamina_cost"]),
	}


## Pure melee approach plan; adjacent targets keep the special early success.
func approach_plan(start: Vector2i, target: Vector2i, budget: int) -> Dictionary:
	var plan: Variant = NativeReply.require(_native.approach_plan(start, target, budget))
	if plan == null:
		return {"ok": false}
	var data: Dictionary = plan
	if bool(data.get("already_adjacent", false)):
		return {"ok": true, "already_adjacent": true}
	return {
		"ok": true,
		"already_adjacent": false,
		"destination": data["destination"],
		"path": data["path"],
		"cost": int(data["cost"]),
		"stamina_cost": int(data["stamina_cost"]),
	}
