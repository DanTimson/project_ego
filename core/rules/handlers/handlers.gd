class_name Handlers
extends RefCounted

## Binding names for the content load report. Battle dispatch is native.
static func register_all(registry: AbilityRegistry) -> void:
	for name in [
		&"stat_delta",
		&"stat_scale",
		&"armor_pierce",
		&"defence_ignore",
		&"bonus_vs_subtype",
		&"immunity",
		&"resistance",
		&"magic_immunity",
		&"grant_spell",
		&"grant_flag",
		&"terrain_knowledge",
		&"damage_type",
		&"strategic_only",
		&"regeneration",
	]:
		if not registry.has(name):
			registry.declare_native(name)
