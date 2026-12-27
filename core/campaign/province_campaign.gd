extends ContestedCampaign

## Compatibility alias: province campaign authority is the same native model
## selected by `province_rules` in the definition.
static func create_province(c: Dictionary) -> ContestedCampaign:
	return ContestedCampaign.create(c)
