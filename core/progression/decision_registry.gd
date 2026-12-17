extends RefCounted

# CX-036 H: ordered registry journal, no game effects, RNG, or presentation.
const SCHEMA := "decisions/1"
const FIELDS := ["id", "owner", "entity", "kind", "battle", "turn", "dependencies",
	"revision", "choices", "notification", "deadline", "restrictions"]

var _config: String
var _source: String
var _policy: String
var _rows := {}
var _journal := []


func _init(config: String, source: String, policy := "enhanced") -> void:
	_config = config
	_source = source
	_policy = policy


func _valid_identity() -> bool:
	return _text(_config) and _text(_source) and _policy in ["enhanced", "strict"]


static func _text(value: Variant) -> bool:
	return value is String and not value.strip_edges().is_empty()


static func _strings(values: Variant) -> bool:
	if not values is Array:
		return false
	var seen := {}
	for value in values:
		if not _text(value) or seen.has(value):
			return false
		seen[value] = true
	return true


static func _valid_row(row: Variant) -> bool:
	if not row is Dictionary or row.size() != FIELDS.size() or not row.has_all(FIELDS):
		return false
	for key in ["id", "owner", "entity", "kind", "battle", "revision"]:
		if not _text(row[key]):
			return false
	# Allow Godot JSON round trips of exact nonnegative turn numbers.
	if not (row.turn is int or row.turn is float) or not (
		row.turn >= 0 and row.turn <= 9007199254740991 and int(row.turn) == row.turn):
		return false
	if not (row.notification is bool and row.deadline is String
			and row.deadline in ["next_turn", "none"] and _strings(row.dependencies)
			and _strings(row.restrictions)):
		return false
	if row.notification:
		return row.choices is Array and row.choices.is_empty()
	return row.choices == null or (_strings(row.choices) and not row.choices.is_empty())


static func _fail(reason: String) -> Dictionary:
	return {"ok": false, "error": reason}


# Backward references only. This prevents cycles and strict-order deadlock.
func submit(batch: Array) -> Dictionary:
	if not _valid_identity() or batch.is_empty():
		return _fail("Invalid identity or empty batch")
	var staged := {}
	for row in batch:
		if not _valid_row(row) or _rows.has(row.id) or staged.has(row.id):
			return _fail("Malformed or duplicate row")
		for dep in row.dependencies:
			if not staged.has(dep) and not _rows.has(dep):
				return _fail("Unknown or forward dependency: " + dep)
			if not row.notification and row.choices != null and (
					staged.has(dep) or _rows[dep].selection == null):
				return _fail("Defer choices until resolved: " + dep)
		var entry: Dictionary = row.duplicate(true)
		entry.turn = int(entry.turn)
		entry.selection = null
		staged[row.id] = entry
	_rows.merge(staged)
	_journal.append(["submit", batch.duplicate(true)])
	return {"ok": true}


func _blocked(row: Dictionary) -> String:
	if row.selection != null:
		return "Already resolved"
	for dep in row.dependencies:
		if _rows[dep].selection == null:
			return "Waiting for dependency: " + dep
	if _policy == "strict":
		for key in _rows:
			if key == row.id:
				break
			if _rows[key].selection == null:
				return "Strict order: " + key
	return ""


func detail(id: String) -> Dictionary:
	if not _rows.has(id):
		return {}
	var row: Dictionary = _rows[id].duplicate(true)
	row.blocked = _blocked(row)
	return row


func pending(owner := "", kind := "") -> Array:
	var result := []
	for row in _rows.values():
		if row.selection == null and (owner == "" or owner == row.owner) and (
				kind == "" or kind == row.kind):
			result.append(detail(row.id))
	return result


func blockers(command: String, entity := "", invalidates := false) -> Array:
	var result := []
	for row in _rows.values():
		if row.selection != null:
			continue
		var mandatory: bool = row.deadline == "next_turn"
		var affected: bool = entity == "" or entity == row.entity
		var restricted: bool = command in row.restrictions or (mandatory and (
			invalidates or command in ["deploy", "transfer", "dismiss"]))
		if (mandatory and command == "next_turn") or (affected and restricted):
			result.append(row.id)
	return result


func _guard(id: String, owner: String, revision: String) -> String:
	if not _rows.has(id):
		return "Unknown decision"
	var row: Dictionary = _rows[id]
	if row.owner != owner or row.revision != revision:
		return "Wrong owner or stale revision"
	return _blocked(row)


func offer(id: String, owner: String, revision: String, choices: Array,
		live := "") -> Dictionary:
	var reason := _guard(id, owner, revision)
	if reason != "":
		return _fail(reason)
	if _rows[id].choices != null or not _strings(choices) or choices.is_empty():
		return _fail("Already offered or invalid choices")
	if live != "" and not _text(live):
		return _fail("Invalid live revision")
	_rows[id].choices = choices.duplicate()
	_rows[id].revision = revision if live == "" else live
	_journal.append(["offer", id, owner, revision, choices.duplicate(), live])
	return {"ok": true}


func resolve(id: String, owner: String, revision: String, choice: String) -> Dictionary:
	var reason := _guard(id, owner, revision)
	if reason != "":
		return _fail(reason)
	var row: Dictionary = _rows[id]
	if row.notification:
		if choice != "":
			return _fail("Notification takes no choice")
	elif row.choices == null or choice not in row.choices:
		return _fail("Choice not offered")
	row.selection = choice
	_journal.append(["resolve", id, owner, revision, choice])
	return {"ok": true, "notification": row.notification}


func snapshot() -> Dictionary:
	return {"schema": SCHEMA, "config": _config, "source": _source, "policy": _policy,
		"journal": _journal.duplicate(true)}


func _replay(event: Variant) -> Dictionary:
	if not event is Array or event.is_empty() or not event[0] is String:
		return _fail("Malformed event")
	if event[0] == "submit" and event.size() == 2 and event[1] is Array:
		return submit(event[1])
	if event.size() >= 5 and _text(event[1]) and _text(event[2]) and _text(event[3]):
		if event[0] == "resolve" and event.size() == 5 and event[4] is String:
			return resolve(event[1], event[2], event[3], event[4])
		if event[0] == "offer" and event.size() == 6 and (
				event[4] is Array and event[5] is String):
			return offer(event[1], event[2], event[3], event[4], event[5])
	return _fail("Invalid registry command")


func restore(data: Dictionary) -> Dictionary:
	if not _valid_identity() or data.size() != 5 or not data.get("journal") is Array:
		return _fail("Malformed checkpoint")
	var header := {"schema": SCHEMA, "config": _config, "source": _source, "policy": _policy}
	for key in header:
		if not data.get(key) is String or data[key] != header[key]:
			return _fail("Incompatible checkpoint: " + key)
	var staged = get_script().new(_config, _source, _policy)
	for event in data.journal:
		var result: Dictionary = staged._replay(event)
		if not result.ok:
			return result
	_rows = staged._rows
	_journal = staged._journal
	return {"ok": true}
