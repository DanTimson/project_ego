extends RefCounted

## Thin facade over native province v4 checkpoint bounds/replay.
const Validation = preload("res://core/campaign/contested_validation.gd")
const MAX_EVENTS := 2000
const MAX_BATTLE_COMMANDS := 2048
const MAX_TACTICAL_COMMANDS := 32000
const MAX_COMPACT_LENGTH := 8000000


static func replay_bounds_error(data: Dictionary) -> String:
	return EgoCampaignRules.new().replay_bounds_error(data)


static func restore(c: Dictionary, data: Variant) -> Dictionary:
	var d: Variant = Validation.normalize(data)
	if (
		not d is Dictionary
		or d.size() != 6
		or d.get("version") != 4
		or d.get("mode") != "province"
		or d.get("content") != c.get("id")
		or not d.get("state") is Dictionary
		or not d.get("journal") is Array
	):
		return {"ok": false, "reason": "Malformed or cross-content province checkpoint."}
	return ContestedCampaign.from_checkpoint(c, data)
