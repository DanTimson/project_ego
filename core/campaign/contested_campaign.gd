class_name ContestedCampaign
extends RefCounted

## Thin facade over native contested/province campaign authority. Rules, state,
## rival policy and checkpoint replay live in Rust; this facade preserves the
## public command surface and owns only the live pending encounter handle.
const Validation = preload("res://core/campaign/contested_validation.gd")
const Digest = preload("res://core/campaign/campaign_digest.gd")
const SAVE_VERSION := 3

var _native: EgoContestedCampaign = EgoContestedCampaign.new()
var _digest := Digest.new()
var _pending: CampaignEncounter


static func create(definition: Dictionary) -> ContestedCampaign:
	var model := ContestedCampaign.new()
	var result: Dictionary = model._native.create(definition, model._hasher())
	if not bool(result.get("ok", false)):
		return null
	return model


static func opening_state(definition: Dictionary) -> Dictionary:
	return EgoCampaignRules.new().opening_contested_state(definition)


func _hasher() -> Callable:
	return Callable(_digest, "sha256_hex")


func content() -> Dictionary:
	return _native.content()


func snapshot() -> Dictionary:
	return _native.snapshot()


func in_battle() -> bool:
	return _pending != null or _native.in_battle()


func pending_encounter() -> CampaignEncounter:
	return _pending


func contest() -> Dictionary:
	return _native.contest()


func active_faction() -> String:
	return _native.active_faction()


func rival_order() -> Array:
	return _native.rival_order()


func members(army: String, province: String = "") -> Array:
	return _native.members(army, province)


func field_at(province: String) -> String:
	return _native.field_at(province)


func army_count(faction: String) -> int:
	return int(_native.army_count(faction))


func query(command: Dictionary) -> Dictionary:
	return _native.query(command, _hasher())


func execute(command: Dictionary) -> Dictionary:
	return _accept_result(_native.execute(command, _hasher()))


func _accept_result(result: Dictionary, ending: CampaignEncounter = null) -> Dictionary:
	if not bool(result.get("ok", false)):
		return result
	var request = result.get("encounter_request", null)
	if request != null:
		result.erase("encounter_request")
		var built := CampaignEncounter.from_request(request)
		if not bool(built.get("ok", false)):
			_native.discard_staged()
			return {"ok": false, "reason": String(built.get("reason", ""))}
		if not bool(_native.commit_staged()):
			built.encounter.session.end()
			return {"ok": false, "reason": "Cannot publish encounter."}
		if ending != null:
			ending.session.end()
		_pending = built.encounter
		result["encounter"] = _pending
	else:
		if ending != null:
			ending.session.end()
		if not _native.in_battle():
			_pending = null
	return result


func finish(encounter: CampaignEncounter) -> Dictionary:
	if encounter == null or encounter != _pending:
		return _refuse("No matching in-flight encounter.")
	var result: Dictionary = _native.finish(
		encounter._native.token(), encounter._observe(),
		encounter._native.initial_definitions(), _hasher()
	)
	return _accept_result(result, encounter)


func abandon(encounter: CampaignEncounter) -> Dictionary:
	var token := "__no_matching_encounter__"
	if encounter != null and encounter == _pending:
		token = encounter._native.token()
	var result: Dictionary = _native.abandon(token, _hasher())
	return _accept_result(result, encounter)


func concede() -> Dictionary:
	var result: Dictionary = _native.concede(_hasher())
	return _accept_result(result, _pending)


func province_income(id: String, payout: bool = false) -> int:
	return int(_native.province_income(id, payout))


func checkpoint() -> Dictionary:
	return _native.checkpoint()


static func from_checkpoint(definition: Dictionary, data: Variant) -> Dictionary:
	var model := ContestedCampaign.new()
	var result: Dictionary = model._native.restore(definition, data, model._hasher())
	if not bool(result.get("ok", false)):
		return _refuse(String(result.get("reason", "")))
	return {"ok": true, "campaign": model}


static func _refuse(reason: String) -> Dictionary:
	return {"ok": false, "reason": reason}


func faction_view(faction: String) -> Dictionary:
	return _native.faction_view(faction)


func hero_stats(id: String) -> Dictionary:
	return _native.hero_stats(id)


func yields(id: String, delayed: bool = true) -> Dictionary:
	return _native.yields(id, delayed)


func encounter_choice() -> Dictionary:
	return _native.encounter_choice()


func _price(command: Dictionary) -> Dictionary:
	return _native.price(command)


func choose_faction(faction: String) -> Dictionary:
	return _native.choose(faction, _hasher())


func choose_province_action(faction: String) -> Dictionary:
	return choose_faction(faction)
