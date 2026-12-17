extends RefCounted

## STATED base table only; no difficulty or ExpMod adjustment. See CX036_HERO.md.
## Returns cumulative XP for a target level or -1 outside the documented domain.
static func documented_base_xp(target_level: int) -> int:
	if target_level < 1 or target_level > 30:
		return -1
	var cost := 40
	var total := cost
	for level in range(2, target_level + 1):
		if level <= 10:
			cost += 30
		elif level <= 20:
			cost += 60
		else:
			cost += 90
		total += cost
	return total
