extends RefCounted

## Thin facade over native battle experience distribution. STATED mechanics
## and the ordinary NH scope check live in `ego_core::progression::experience`.
const Profile = preload("res://core/progression/documented_profile.gd")


static func distribute(profile: Profile, victory: bool, enemies: Array,
		army: Dictionary) -> Dictionary:
	return EgoProgressionRules.new().experience_distribute(
		profile.rules(), profile.identity(), victory, enemies, army
	)


static func nh_ordinary(profile: Profile, outcome: Dictionary) -> Dictionary:
	return EgoProgressionRules.new().experience_nh_ordinary(
		profile.rules(), profile.identity(), outcome
	)
