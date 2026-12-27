extends RefCounted

## Thin facade over the documented hero base XP table (Rust authority).
static func documented_base_xp(target_level: int) -> int:
	return EgoProgressionRules.new().hero_base_xp(target_level)
