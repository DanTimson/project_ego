extends RefCounted

## One bounded expedition. Native owns lifecycle, journal, transactions,
## checkpoint validation and replay protocol; this facade owns local VAR
## content loading and the live native-backed tactical session projection.
const Profile = preload("res://core/progression/documented_profile.gd")
const Queue = preload("res://core/progression/advancement_queue.gd")
const Encounter = preload("res://core/progression/documented_encounter.gd")
const Digest = preload("res://core/campaign/campaign_digest.gd")
const SCHEMA := "expedition/1"
const NH := "nh-26.0620.f01"
const START := {"genesis": 0, "specialize": 9, "promote": 19, "nh": -1}

var _profile: Profile
var _encounter: Encounter
var _journal: Array = []
var _native = EgoExpedition.new()
var _digest := Digest.new()


static func _error(message: String) -> Dictionary:
	return {"ok": false, "error": message}


func _hasher() -> Callable:
	return Callable(_digest, "sha256_hex")


func start(route: String, rules: Dictionary, seed_value := 11) -> Dictionary:
	if _native.has_state():
		return _error("Invalid expedition settings or already started")
	var prepared: Dictionary = _native.prepare(route, rules)
	if not bool(prepared.get("ok", false)):
		return _error(String(prepared.get("error",
			"Invalid expedition settings or already started")))
	var vanguard: Dictionary = Queue.Units.load_unit(String(prepared.snapshot), 1)
	var result: Dictionary = _native.start(
		route, rules, seed_value, vanguard, _hasher()
	)
	if not bool(result.get("ok", false)):
		return _error(String(result.get("error",
			"Invalid expedition settings or already started")))
	_profile = Profile.new()
	_profile.configure(rules)
	_refresh_native()
	return {"ok": true}


func _refresh_journal() -> void:
	_journal = _native.journal()


func _refresh_native() -> void:
	if not _native.has_state():
		_journal = []
		return
	_refresh_journal()


func pending() -> Array:
	return _native.pending()


func session() -> ManualBattleSession:
	return _encounter.session if _encounter else null


func _phase() -> String:
	var snapshot: Dictionary = _native.view_snapshot()
	return String(snapshot.get("phase", "")) if not snapshot.is_empty() else ""


func view() -> Dictionary:
	var snapshot: Dictionary = _native.view_snapshot()
	if snapshot.is_empty():
		return {}
	var route := String(snapshot.route)
	return {"roster": snapshot.roster, "turn": int(snapshot.turn), "route": route,
		"status": "NH • native tactics • unit progression only (no hero or medals)" \
			if route == "nh" else "Genesis • documented subset",
		"phase": snapshot.phase, "log": snapshot.events, "rules": snapshot.rules}


func fight() -> Dictionary:
	var plan: Dictionary = _native.prepare_fight()
	if not bool(plan.get("ok", false)):
		return _error(String(plan.get("error",
			"Resolve mandatory notices before deploying, or start a new expedition")))
	var battle := Encounter.new()
	var result: Dictionary = battle.open_roster(_profile, String(plan.battle_id), int(plan.seed),
		[plan.deployed, [plan.opponent]], String(plan.snapshot))
	if not bool(result.get("ok", false)):
		return result
	if not bool(_native.record_fight()):
		battle.session.end()
		return _error("Cannot record encounter.")
	_encounter = battle
	_refresh_journal()
	return result


func _finish() -> Dictionary:
	var outcome: Dictionary = _encounter.preview_outcome()
	if not bool(outcome.get("ok", false)):
		return outcome
	var result: Dictionary = _native.stage_finalize(outcome, _hasher())
	if not bool(result.get("ok", false)):
		return result
	var consumed: Dictionary = _encounter.collect()
	if not bool(consumed.get("ok", false)):
		_native.discard_staged()
		return consumed
	if not bool(_native.commit_staged()):
		return _error("Cannot publish progression state")
	_encounter = null
	_refresh_native()
	return result


func retry_finalize() -> Dictionary:
	if not _encounter or not session().battle_complete():
		return _error("No completed encounter awaiting finalization")
	return _finish()


func issue(command: Dictionary) -> Dictionary:
	if not _encounter:
		return _error("No active encounter")
	if session().battle_complete():
		return _error("Battle complete; retry finalization instead")
	if not bool(_native.validate_issue(command)):
		return _error("Invalid command for journal.")
	var result: Dictionary = session().issue_command(command)
	if not bool(result.get("ok", false)):
		return _error(String(result.get("reason", "")))
	if not bool(_native.record_issue(command)):
		return _error("Cannot record accepted command.")
	_refresh_journal()
	return _finish() if session().battle_complete() else {"ok": true}


func step() -> Dictionary:
	if not _encounter:
		return _error("No active encounter")
	if session().battle_complete():
		return retry_finalize()
	var cmd := CrimsonPolicy.choose_command(session(), session().active_side_id())
	return issue({"op": "end_phase"} if cmd.is_empty() else cmd)


func auto_battle() -> Dictionary:
	if not _encounter:
		return _error("No active encounter")
	for i in 200:
		var result := step()
		if not bool(result.get("ok", false)) or not _encounter:
			return result
	return _error("Auto paused after 200 orders; continue manually")


func resolve(id: String, owner: String, revision: String, choice: String) -> Dictionary:
	var result: Dictionary = _native.resolve(id, owner, revision, choice, _hasher())
	if bool(result.get("ok", false)):
		_refresh_native()
	return result


func checkpoint() -> Dictionary:
	return _native.checkpoint(_hasher())


func _replay(event: Variant) -> bool:
	var kind: Dictionary = _native.classify_event(event)
	var name := String(kind.get("kind", ""))
	if name == "fight":
		return bool(fight().get("ok", false))
	if name == "issue":
		return bool(issue(kind.command).get("ok", false))
	if name == "resolve":
		return bool(resolve(kind.id, kind.owner, kind.revision, kind.choice).get("ok", false))
	return false


func restore(data: Dictionary) -> Dictionary:
	var envelope: Dictionary = _native.restore_validate(data)
	if not bool(envelope.get("ok", false)):
		return _error("Invalid expedition save")
	var trial = get_script().new()
	var result: Dictionary = trial.start(
		String(envelope.route), envelope.rules, int(envelope.seed)
	)
	if not bool(result.get("ok", false)) \
			or not trial._native.provenance_matches(data.get("config"), data.get("source")):
		return _error("Missing content or incompatible progression settings")
	for event in envelope.commands:
		if not trial._replay(event):
			return _error("Invalid command during replay")
	if trial.checkpoint() != data:
		return _error("Replay diverged")
	_native = trial._native
	_profile = trial._profile
	_refresh_native()
	return {"ok": true}
