extends RefCounted
## Ordinary unit cumulative XP only. -1 means unsupported, never a playable threshold.

const GENESIS_CAP := 30
const UNSUPPORTED := -1


static func genesis(exp_mod: int, level: int) -> int:
	if exp_mod < 1 or exp_mod > 500 or level < 1 or level > GENESIS_CAP:
		return UNSUPPORTED
	# FORMULAS §11: a single final division, not a sum of rounded terms.
	@warning_ignore("integer_division")
	return exp_mod * 5 * level * (level + 3) / 100


static func genesis_level(exp_mod: int, xp: int) -> int:
	if xp < 0 or genesis(exp_mod, 1) == UNSUPPORTED:
		return UNSUPPORTED
	for level in range(1, GENESIS_CAP + 1):
		if xp < genesis(exp_mod, level):
			return level - 1
	return GENESIS_CAP


static func nh_260620_f01(exp_mod: int, level: int) -> int:
	# Documentation subset: no assumed rounding or cap.
	if exp_mod < 1 or exp_mod > 600 or level < 1 or level > 20:
		return UNSUPPORTED
	var numerator := exp_mod * 5 * level * (level + 3)
	if numerator % 100 != 0:
		return UNSUPPORTED
	@warning_ignore("integer_division")
	return numerator / 100
