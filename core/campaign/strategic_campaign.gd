class_name StrategicCampaign
extends RefCounted

## Thin facade over the native strategic campaign authority. Persistence framing
## and presentation split remain in GDScript; rules and state live in Rust.
const SAVE_VERSION := 2
const MAX_GOLD := 1000000
const MAX_SERIAL := 1000000
const Digest = preload("res://core/campaign/campaign_digest.gd")

var _native: EgoStrategicCampaign = EgoStrategicCampaign.new()
var _digest := Digest.new()
var _pending: CampaignEncounter


static func create(content: Dictionary) -> StrategicCampaign:
	var model := StrategicCampaign.new()
	var result: Dictionary = model._native.create(content, model._hasher())
	if not bool(result.get("ok", false)):
		return null
	return model


func _hasher() -> Callable:
	return Callable(_digest, "sha256_hex")


func content() -> Dictionary:
	return _native.content()


func snapshot() -> Dictionary:
	return _native.snapshot()


func in_battle() -> bool:
	return _pending != null or _native.in_battle()


func query(command: String, destination: String = "") -> Dictionary:
	return _native.query(command, destination)


func travel(destination: String) -> Dictionary:
	var result: Dictionary = _native.travel(destination, _hasher())
	if bool(result.get("ok", false)) and result.has("encounter_request"):
		var request: Dictionary = result.encounter_request
		result.erase("encounter_request")
		var built := CampaignEncounter.from_request(request)
		if not bool(built.get("ok", false)):
			_native.discard_staged()
			return {"ok": false, "reason": String(built.get("reason", ""))}
		if not bool(_native.commit_staged()):
			built.encounter.session.end()
			return _refuse("Cannot publish encounter.")
		_pending = built.encounter
		result["encounter"] = _pending
	return result


func finish(encounter: CampaignEncounter) -> Dictionary:
	if encounter == null or encounter != _pending:
		return _refuse("No matching in-flight encounter.")
	var result: Dictionary = _native.finish(
		encounter._native.token(), encounter._observe(),
		encounter._native.initial_definitions(), _hasher()
	)
	if bool(result.get("ok", false)):
		_pending = null
	return result


func abandon(encounter: CampaignEncounter) -> Dictionary:
	if encounter == null or encounter != _pending:
		return _refuse("No matching in-flight encounter.")
	var result: Dictionary = _native.abandon(encounter._native.token())
	if bool(result.get("ok", false)):
		encounter.session.end()
		_pending = null
	return result


func recover() -> Dictionary:
	return _native.recover(_hasher())


func recruit(type: String = "") -> Dictionary:
	return _native.recruit(type, _hasher())


func checkpoint() -> Dictionary:
	return _native.checkpoint()


static func from_checkpoint(content_definition: Dictionary, data: Variant) -> Dictionary:
	var model := StrategicCampaign.new()
	var result: Dictionary = model._native.restore(content_definition, data, model._hasher())
	if not bool(result.get("ok", false)):
		return _refuse(String(result.get("reason", "")))
	return {"ok": true, "campaign": model}


static func _refuse(reason: String) -> Dictionary:
	return {"ok": false, "reason": reason}


func has_building(id: String) -> bool:
	return _native.has_building(id)


func recruit_options() -> Dictionary:
	return _native.recruit_options()


func province_income(id: String) -> int:
	return int(_native.province_income(id))


func recovery_life() -> int:
	return int(_native.recovery_life())


func build(id: String) -> Dictionary:
	return _native.build(id)


func catalogue() -> Array:
	return _native.catalogue()


static func validate_definition(definition: Dictionary) -> String:
	return EgoCampaignRules.new().strategic_definition_error(definition)
