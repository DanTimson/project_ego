extends RefCounted

## Thin facade over native campaign validation rules.
static func normalize(value: Variant) -> Variant:
	return EgoCampaignRules.new().normalize(value)


static func definition_error(c: Dictionary) -> String:
	return EgoCampaignRules.new().contested_definition_error(c)


static func state_error(c: Dictionary, s: Dictionary) -> String:
	return EgoCampaignRules.new().contested_state_error(c, s)
