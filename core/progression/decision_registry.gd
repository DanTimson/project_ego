extends RefCounted

## Thin facade over the native dependency-aware decision registry.
const SCHEMA := "decisions/1"
const FIELDS := ["id", "owner", "entity", "kind", "battle", "turn", "dependencies",
	"revision", "choices", "notification", "deadline", "restrictions"]

var _native = EgoDecisionRegistry.new()


func _init(config: String, source: String, policy := "enhanced") -> void:
	_native.set_header(config, source, policy)


func submit(batch: Array) -> Dictionary:
	return _native.submit(batch)


func detail(id: String) -> Dictionary:
	return _native.detail(id)


func pending(owner := "", kind := "") -> Array:
	return _native.pending(owner, kind)


func blockers(command: String, entity := "", invalidates := false) -> Array:
	return _native.blockers(command, entity, invalidates)


func offer(id: String, owner: String, revision: String, choices: Array,
		live := "") -> Dictionary:
	return _native.offer(id, owner, revision, choices, live)


func resolve(id: String, owner: String, revision: String, choice: String) -> Dictionary:
	return _native.resolve(id, owner, revision, choice)


func snapshot() -> Dictionary:
	return _native.snapshot()


func restore(data: Dictionary) -> Dictionary:
	return _native.restore(data)
