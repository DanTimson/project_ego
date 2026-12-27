class_name CampaignRoster
extends RefCounted

## Thin facade over the native campaign roster value authority.
const Digest = preload("res://core/campaign/campaign_digest.gd")

var _native: EgoCampaignRoster = EgoCampaignRoster.new()
var _digest := Digest.new()


static func values_only(value: Variant) -> bool:
	return EgoCampaignRules.new().roster_values_only(value)


static func create(entries: Array, rules_identity: String) -> Dictionary:
	var roster := CampaignRoster.new()
	var result: Dictionary = roster._native.build(
		entries, rules_identity, Callable(roster._digest, "sha256_hex")
	)
	if not bool(result.get("ok", false)):
		return {"ok": false, "reason": String(result.get("reason", ""))}
	return {"ok": true, "roster": roster}


func snapshot() -> Dictionary:
	return _native.snapshot()


func apply(outcome: Dictionary) -> Dictionary:
	return _native.apply(outcome)
