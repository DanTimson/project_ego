extends RefCounted

## Thin facade over the native transactional post-battle advancement queue.
## Rules, state, decision registry and staging live in Rust; this object keeps
## the detached legacy mirrors used by tests, UI and checkpoint framing.
const Profile = preload("res://core/progression/documented_profile.gd")
const Decisions = preload("res://core/progression/decision_registry.gd")
const Units = preload("res://core/progression/unit_advancement.gd")
const Heroes = preload("res://core/progression/hero_advancement.gd")
const Medals = preload("res://core/progression/medal_progression.gd")
const UnitXP = preload("res://core/progression/unit_threshold.gd")
const HeroXP = preload("res://core/progression/hero_thresholds.gd")
const Digest = preload("res://core/campaign/campaign_digest.gd")
const OWNER := "player"

var decisions: Decisions
var roster: Dictionary = {}
var events: Array = []
var turn := 0
var defeated := false
var _profile: Profile
var _source: String
var _seed: int
var _details := {}
var _battle := ""
var _native = null
var _digest := Digest.new()


func _init(profile: Profile = null, source: String = "", seed_value: int = 0,
		party: Dictionary = {}) -> void:
	_profile = profile
	_source = source
	_seed = seed_value
	if profile != null:
		_native = EgoAdvancementQueue.new()
		_native.build(profile.rules(), profile.identity(), source, seed_value, party)
		decisions = Decisions.new(profile.identity(), source, profile.rules().resolution)
		_refresh()
	else:
		roster = party


func _hasher() -> Callable:
	return Callable(_digest, "sha256_hex")


func _refresh() -> void:
	if _native == null:
		return
	_sync_mirror(_native.snapshot())


func _sync_mirror(snapshot: Dictionary) -> void:
	if snapshot.is_empty():
		return
	roster = snapshot.get("roster", {})
	events = snapshot.get("events", [])
	turn = int(snapshot.get("turn", 0))
	defeated = bool(snapshot.get("defeated", false))
	_battle = String(snapshot.get("battle", ""))
	_details = snapshot.get("details", {})
	var decision_snapshot: Variant = snapshot.get("decisions", null)
	if _profile != null and decisions != null and decision_snapshot is Dictionary \
			and not decision_snapshot.is_empty():
		decisions.restore(decision_snapshot)


func fork():
	if _profile == null or _native == null:
		return null
	var staged = get_script().new(_profile, _source, _seed, {})
	staged._native = _native.fork()
	staged._refresh()
	return staged


func pending() -> Array:
	return _native.pending() if _native != null else []


func choose(id: String, owner: String, revision: String, choice: String) -> Dictionary:
	if _native == null:
		return {"ok": false, "error": "Unknown decision"}
	var result: Dictionary = _native.choose(id, owner, revision, choice, _hasher())
	_refresh()
	return result


func finalize(outcome: Dictionary) -> Dictionary:
	if _native == null:
		return {"ok": false, "error": "Already collected or awaiting decisions"}
	var result: Dictionary = _native.finalize(outcome, _hasher())
	_refresh()
	return result
