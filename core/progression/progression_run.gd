extends RefCounted

## One bounded expedition. Replay only accepted commands, never saved objects
## or a user-supplied outcome. No changes to campaign v1-v4 or tactical RNG.
const Profile = preload("res://core/progression/documented_profile.gd")
const Queue = preload("res://core/progression/advancement_queue.gd")
const Encounter = preload("res://core/progression/documented_encounter.gd")
const Experience = preload("res://core/progression/battle_experience.gd")
const SCHEMA := "expedition/1"
const NH := "nh-26.0620.f01"
const START := {"genesis": 0, "specialize": 9, "promote": 19, "nh": -1}

var _state: Queue
var _profile: Profile
var _route: String
var _snapshot: String
var _seed: int
var _encounter: Encounter
var _enemy: Dictionary
var _journal: Array = []
var _source: String


static func _error(message: String) -> Dictionary:
	return {"ok": false, "error": message}


func start(route: String, rules: Dictionary, seed_value := 11) -> Dictionary:
	var profile := Profile.new()
	if _state or not START.has(route) or not profile.configure(rules):
		return _error("Invalid expedition settings or already started")
	if route == "nh":
		var defaults := Profile.defaults()
		for key in ["medal_preset", "per_battle", "lifetime"]:
			if rules[key] != defaults[key]:
				return _error("NH has no medal capability; use default medal settings")
	_snapshot = NH if route == "nh" else "genesis"
	var vanguard := Queue.Units.load_unit(_snapshot, 1)
	if vanguard.is_empty():
		return _error("Prepare verified local VAR data for " + _snapshot)
	_enemy = vanguard.duplicate(true)
	vanguard.id = "guard"
	if route == "genesis":
		vanguard.life = 10
	vanguard.at = [1, 2]
	var party := {"guard": vanguard}
	if route != "nh":
		var hero := Queue.Heroes.create(START[route])
		if hero.is_empty():
			return _error("Prepare Genesis hero tables")
		hero.at = [5, 4]
		party.hero = hero
		# Near the first threshold; XP is still awarded only by victory.
		vanguard.xp = Queue.UnitXP.genesis(vanguard.exp_mod, 1) - 1
	_source = _snapshot + ":" + JSON.stringify(party).sha256_text()
	_route = route
	_profile = profile
	_seed = seed_value
	_state = Queue.new(profile, _source, _seed, party)
	return {"ok": true}


func pending() -> Array:
	return _state.pending() if _state else []


func session() -> ManualBattleSession:
	return _encounter.session if _encounter else null


func _phase() -> String:
	if _encounter:
		return "battle"
	if _state.defeated:
		return "defeat"
	if not _state.decisions.blockers("next_turn").is_empty():
		return "pending"
	return "complete" if _state.turn >= 2 else "ready"


func view() -> Dictionary:
	if not _state:
		return {}
	return {"roster": _state.roster.duplicate(true), "turn": _state.turn, "route": _route,
		"status": "NH • native tactics • unit progression only (no hero or medals)" \
			if _route == "nh" else "Genesis • documented subset",
		"phase": _phase(), "log": _state.events.duplicate(), "rules": _profile.rules()}


func fight() -> Dictionary:
	if not _state or _phase() != "ready":
		return _error("Resolve mandatory notices before deploying, or start a new expedition")
	var deployed := []
	for unit in _state.roster.values():
		if unit.life > 0:
			deployed.append(unit.duplicate(true))
	var opponent := _enemy.duplicate(true)
	opponent.id = "raider"
	opponent.at = [2, 2]
	opponent.life = 6
	var battle := Encounter.new()
	var id := "%s-%d" % [_route, _state.turn + 1]
	var result := battle.open_roster(_profile, id, _seed + _state.turn,
		[deployed, [opponent]], _snapshot)
	if result.ok:
		_encounter = battle
		_journal.append(["fight"])
	return result


func _finish() -> Dictionary:
	var outcome := _encounter.preview_outcome()
	if not outcome.ok:
		return outcome
	if _route == "nh":
		outcome.xp = Experience.nh_ordinary(_profile, outcome)
		if not outcome.xp.ok:
			return outcome.xp
	var staged: Queue = _state.fork()
	if not staged:
		return _error("Cannot stage progression state")
	var result := staged.finalize(outcome)
	if not result.ok:
		return result
	# No externally visible progression changes until the outcome is consumed.
	# No await or tactical action intervenes between preparation and consumption.
	var consumed := _encounter.collect()
	if not consumed.ok:
		return consumed
	_state = staged
	_encounter = null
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
	var result := session().issue_command(command)
	if not result.ok:
		return _error(result.reason)
	_journal.append(["issue", command.duplicate(true)])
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
		if not result.ok or not _encounter:
			return result
	return _error("Auto paused after 200 orders; continue manually")


func resolve(id: String, owner: String, revision: String, choice: String) -> Dictionary:
	if not _state or _phase() != "pending":
		return _error("No pending decisions")
	var staged: Queue = _state.fork()
	var result := staged.choose(id, owner, revision, choice)
	if result.ok:
		_state = staged
		_journal.append(["resolve", id, owner, revision, choice])
	return result


func checkpoint() -> Dictionary:
	if not _state or _encounter:
		return {}
	var state := [_state.turn, _state.roster, _state.decisions.snapshot(), _state.events]
	return {"schema": SCHEMA, "route": _route, "seed": _seed, "rules": _profile.rules(),
		"source": _source, "config": _profile.identity(), "commands": _journal.duplicate(true),
		"state": JSON.stringify(state).sha256_text()}


func _replay(event: Variant) -> bool:
	if not event is Array:
		return false
	if event == ["fight"]:
		return fight().ok
	if event.size() == 2 and event[0] == "issue" and event[1] is Dictionary:
		return issue(event[1]).ok
	if event.size() == 5 and event[0] == "resolve":
		for arg in event:
			if not arg is String:
				return false
		return resolve(event[1], event[2], event[3], event[4]).ok
	return false


func restore(data: Dictionary) -> Dictionary:
	if _state or data.get("schema") != SCHEMA or not data.get("route") is String \
			or not data.get("rules") is Dictionary or not data.get("seed") is int \
			or not data.get("commands") is Array or data.commands.size() > 4096:
		return _error("Invalid expedition save")
	var trial = get_script().new()
	var result: Dictionary = trial.start(data.route, data.rules, data.seed)
	if not result.ok or data.get("config") != trial._profile.identity() \
			or data.get("source") != trial._source:
		return _error("Missing content or incompatible progression settings")
	for event in data.commands:
		if not trial._replay(event):
			return _error("Invalid command during replay")
	if trial.checkpoint() != data:
		return _error("Replay diverged")
	_state = trial._state
	_profile = trial._profile
	_route = trial._route
	_snapshot = trial._snapshot
	_seed = trial._seed
	_enemy = trial._enemy
	_journal = trial._journal
	_source = trial._source
	return {"ok": true}
