extends SceneTree

# Built-in scripting and GDExtension share the timer and serialization boundary.
var grid: Variant
var bridge: Variant
var req: Dictionary
var whole: String
var singles := []
var field: Variant
var rows: Array
var specs: Dictionary
var live: Variant
var policy: Variant
var scenario: Variant
var session_type: Variant


func session(spec: Dictionary) -> Variant:
	var s: Variant = session_type.new(scenario.new(spec))
	var result: Dictionary = s.begin()
	assert(result.ok)
	return s


func crossing(mode: String) -> Variant:
	match mode:
		"batch": return bridge.run_json(whole)
		"singles":
			var all := []
			for text in singles:
				all.append(bridge.run_json(text))
			return all
		"roundtrip": return JSON.parse_string(bridge.run_json(JSON.stringify(req)))
		"gd_json":
			var data: Dictionary = JSON.parse_string(whole)
			var result: Array = grid.query(grid.build(data), data.queries, false)
			return JSON.stringify({"results": grid.encode(result)})
	return null


func tactical(mode: String) -> Variant:
	match mode:
		"battle": return scenario.new(specs.skirmish).run()
		"action": return scenario.new(specs.actions).run()
		"choose": return policy.choose_command(live)
		"phase":
			var current: Variant = session(specs.skirmish)
			var report: Dictionary = policy.run_phase(current)
			current.end()
			return report
	return null


func call_one(mode: String) -> Variant:
	match mode:
		"setup": return grid.build(req)
		"sorted", "heap": return grid.query(field, req.queries, mode == "heap")
		"convert": return grid.encode(rows)
		"battle", "action", "phase", "choose": return tactical(mode)
	return crossing(mode)


func fingerprint(mode: String) -> String:
	var result: Dictionary = call_one(mode)
	assert(not result.is_empty() and not result.has("error"))
	if mode == "phase":
		assert(result.commands.size() > 1 and result.reason == "")
		for entry in result.results:
			assert(entry.accepted)
			# Observation object IDs are not part of command/log identity.
			var encoded := []
			for obs in entry.observations:
				encoded.append(obs.to_dict())
			entry.observations = encoded
	return JSON.stringify(result).sha256_text()


# JSON parser supplies floats even for integer tokens. Restore the typed
# benchmark input before measuring outbound serialization, not in the adapter.
func typed(value: Variant) -> Variant:
	if value is Dictionary:
		for k in value:
			value[k] = typed(value[k])
	elif value is Array:
		for i in value.size():
			value[i] = typed(value[i])
	elif value is float:
		assert(value == int(value))
		return int(value)
	return value


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	var config: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(args[0]))
	req = typed(config.request)
	whole = config.wire
	var modes: Array
	var outcomes := {}
	if ClassDB.class_exists("Cx037Bridge"):
		bridge = ClassDB.instantiate("Cx037Bridge")
		modes = ["batch", "singles", "roundtrip"]
		singles = config.singles
		outcomes.batch = JSON.parse_string(call_one("batch"))
		outcomes.roundtrip = call_one("roundtrip")
		outcomes.singles = []
		for text in call_one("singles"):
			outcomes.singles.append(JSON.parse_string(text).results[0])
	else:
		grid = load("res://cx037_grid.gd")
		field = grid.build(req)
		rows = call_one("sorted")
		modes = ["setup", "sorted", "heap", "convert", "gd_json"]
		outcomes.batch = {"results": grid.encode(rows)}
		assert(outcomes.batch.results == grid.encode(call_one("heap")))
		if config.tactical:
			specs = config.tactical
			scenario = load("res://core/battle/scenario.gd")
			session_type = load("res://core/battle/manual_battle_session.gd")
			policy = load("res://core/battle/ai/policy.gd")
			live = session(specs.skirmish)
			for mode in ["action", "battle", "choose", "phase"]:
				modes.append(mode)
				outcomes[mode] = fingerprint(mode)
				assert(outcomes[mode] == fingerprint(mode))
	var samples := []
	if not config.smoke:
		for rep in 8:
			for i in modes.size():
				var mode: String = modes[(i + rep) % modes.size()]
				var start := Time.get_ticks_usec()
				var count := 0
				while Time.get_ticks_usec() - start < 105000:
					call_one(mode)
					count += 1
				samples.append([rep, mode, count, Time.get_ticks_usec() - start])
	if live != null:
		live.end()
	var out := FileAccess.open(args[1], FileAccess.WRITE)
	out.store_string(JSON.stringify({"samples": samples, "outcomes": outcomes}))
	out.close()
	quit()
