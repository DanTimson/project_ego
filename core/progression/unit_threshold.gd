extends RefCounted
## Thin facade over native ordinary unit cumulative XP thresholds.
## -1 means unsupported, never a playable threshold.
const GENESIS_CAP := 30
const UNSUPPORTED := -1


static func genesis(exp_mod: int, level: int) -> int:
	return EgoProgressionRules.new().unit_genesis(exp_mod, level)


static func genesis_level(exp_mod: int, xp: int) -> int:
	return EgoProgressionRules.new().unit_genesis_level(exp_mod, xp)


static func nh_260620_f01(exp_mod: int, level: int) -> int:
	return EgoProgressionRules.new().unit_nh(exp_mod, level)
