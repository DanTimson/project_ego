extends RefCounted

## Genesis documentation 1.05.1; not a LegacyRng or exact compatibility profile.
const DEFAULT_WEIGHTS := {
	"melee_kills": 20, "ranged_kills": 10, "melee_damage": 2, "ranged_damage": 1,
	"damage_received": 1, "casting_stamina": 3, "healing": 2, "stamina_spent": 1,
}
var _rules: Dictionary


static func defaults(policy := "enhanced") -> Dictionary:
	return {
		"version": "genesis-doc-1.05.1/floor-final-v1",
		"resolution": policy, "unit_choice": "manual", "medal_preset": policy,
		"weighting": "cumulative", "exhaustion": "defer",
		"per_battle": 1 if policy == "strict" else null, "lifetime": 3,
		"direct_percent": 30, "duration_percent": 40,
		"weights": DEFAULT_WEIGHTS.duplicate(), "base": 1,
	}


static func valid(config: Dictionary) -> bool:
	if config.get("resolution") not in ["enhanced", "strict"] \
			or config.get("weighting") not in ["cumulative", "latest"] \
			or config.get("exhaustion") not in ["advance", "defer"] \
			or config.get("medal_preset") not in ["enhanced", "strict"]:
		return false
	if config.medal_preset == "strict" and (
		config.get("per_battle") != 1 or config.get("lifetime") != 3):
		return false
	if config.size() != defaults().size() or not config.has_all(defaults().keys()) \
			or config.version != defaults().version or config.unit_choice not in ["manual", "auto"]:
		return false
	for limit in [config.lifetime, config.per_battle]:
		if limit != null and (not limit is int or limit < 0):
			return false
	if not config.weights is Dictionary or config.weights.size() != DEFAULT_WEIGHTS.size() \
			or not config.weights.has_all(DEFAULT_WEIGHTS.keys()):
		return false
	for number in config.weights.values() + [config.direct_percent,
			config.duration_percent, config.base]:
		if not number is int or number < 0 or number > 100:
			return false
	return true


func configure(config: Dictionary) -> bool:
	if not _rules.is_empty() or not valid(config):
		return false
	_rules = config.duplicate(true)
	return true


func rules() -> Dictionary:
	return _rules.duplicate(true)


func identity() -> String:
	return "" if _rules.is_empty() else JSON.stringify(_rules, "", true).sha256_text()
