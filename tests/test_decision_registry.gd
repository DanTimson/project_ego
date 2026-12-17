extends SceneTree

const Registry = preload("res://core/progression/decision_registry.gd")
var failures := 0
var checks := 0


func check(condition: bool, message: String) -> void:
	checks += 1
	if not condition:
		failures += 1
		push_error(message)


func row(id: String) -> Dictionary:
	return {"id": id, "owner": "blue", "entity": "scout", "kind": "level", "battle": "b",
		"turn": 2, "dependencies": [], "revision": "v1", "choices": ["a", "b"],
		"notification": false, "deadline": "next_turn", "restrictions": ["edit"]}


func batch() -> Array:
	var later := row("second")
	later.dependencies = ["first"]
	later.choices = null
	var province := row("visit")
	province.kind = "province"
	province.entity = "port"
	var note := row("award")
	note.kind = "medal"
	note.notification = true
	note.deadline = "none"
	note.choices = []
	note.restrictions = []
	return [row("first"), later, province, note]


func rejection() -> void:
	var r := Registry.new("config", "content")
	var bad := batch()
	bad[0].dependencies = ["second"]
	check(not r.submit(bad).ok, "cycle")
	bad = batch()
	bad[1].dependencies = ["absent"]
	check(not r.submit(bad).ok, "missing dependency")
	bad = batch()
	bad[1].choices = ["a"]
	check(not r.submit(bad).ok, "premature choices")
	check(not r.submit([row("x"), row("x")]).ok and r.pending().is_empty(), "atomic")
	var rows := batch()
	check(r.submit(rows).ok, "submit")
	var before := r.snapshot()
	rows[0].choices.clear()
	r.pending()[0].choices.clear()
	check(r.detail("first").choices == ["a", "b"], "detached")
	check(not r.submit(batch()).ok, "duplicate")
	check(not r.resolve("first", "red", "v1", "a").ok, "owner")
	check(not r.resolve("missing", "blue", "v1", "a").ok, "unknown")
	check(not r.resolve("first", "blue", "v1", "c").ok, "not offered")
	check(not r.resolve("award", "blue", "v1", "a").ok, "already applied")
	check(not r.offer("second", "blue", "v1", ["a"]).ok, "dependency pending")
	check(r.snapshot() == before, "no change")


func replay() -> void:
	var r := Registry.new("config", "content")
	check(r.submit(batch()).ok, "enhanced")
	check(r.pending("blue", "medal").size() == 1, "filtered count")
	for action in ["deploy", "transfer", "dismiss", "edit"]:
		check(r.blockers(action, "scout") == ["first", "second"], action)
	check(r.blockers("other", "port", true) == ["visit"], "invalidating")
	check(r.resolve("visit", "blue", "v1", "a").ok, "province independent")
	check(r.resolve("first", "blue", "v1", "b").ok, "first")
	check(r.blockers("next_turn") == ["second"], "deferred still mandatory")
	check(r.offer("second", "blue", "v1", ["c"], "v2").ok, "offer")
	var data: Dictionary = JSON.parse_string(JSON.stringify(r.snapshot()))
	var loaded := Registry.new("config", "content")
	check(loaded.restore(data).ok and loaded.pending() == r.pending(), "mid replay")
	data.journal.append(data.journal.back())
	check(not loaded.restore(data).ok and loaded.pending() == r.pending(), "double offer")
	check(not loaded.resolve("first", "blue", "v1", "a").ok, "duplicate resolution")
	check(not loaded.resolve("second", "blue", "v1", "c").ok, "stale revision")
	check(loaded.resolve("second", "blue", "v2", "c").ok, "resume")
	check(loaded.blockers("next_turn").is_empty(), "only optional note")
	check(loaded.resolve("award", "blue", "v1", "").notification, "ack")
	check(loaded.pending().is_empty() and loaded.detail("first").selection == "b", "history")
	check(not Registry.new("other", "content").restore(r.snapshot()).ok, "config mismatch")
	check(not Registry.new("config", "other").restore(r.snapshot()).ok, "source mismatch")
	var strict := Registry.new("config", "content", "strict")
	check(not strict.restore(r.snapshot()).ok, "policy mismatch")
	check(strict.submit(batch()).ok and not strict.resolve("visit", "blue", "v1", "a").ok,
		"strict order")
	check(strict.resolve("first", "blue", "v1", "b").ok, "strict head")


func _initialize() -> void:
	rejection()
	replay()
	print("Decision registry: %d checks, %d failures" % [checks, failures])
	quit(0 if failures == 0 else 1)
