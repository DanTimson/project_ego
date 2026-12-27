extends RefCounted

## Thin facade over native province authored-definition validation.
static func whole(value: Variant, low: int = 0, high: int = 1000000) -> bool:
	return EgoCampaignRules.new().province_whole(value, low, high)


static func money(value: Variant) -> bool:
	return EgoCampaignRules.new().province_money(value)


static func definition_error(c: Dictionary) -> String:
	return EgoCampaignRules.new().province_definition_error(c)
