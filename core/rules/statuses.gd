class_name Statuses
extends RefCounted

## Presentation only. Projected effects are never used to resolve restrictions.
static func describe_all(unit: Combatant) -> String:
	var descriptions: Array[String] = []
	for status in unit.statuses:
		descriptions.append(status.describe())
	return ", ".join(descriptions)


static func restriction_reason(unit: Combatant, capability: int) -> String:
	if unit.restriction_query.is_valid():
		return unit.restriction_query.call(unit.instance_id, capability)
	return ""
