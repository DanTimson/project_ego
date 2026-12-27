extends RefCounted

## Thin facade over the native documented progression profile. Defaults,
## validation and identity live in `ego_core::progression::profile`; SHA-256
## stays delegated to the existing adapter-supplied digest boundary.
const Digest = preload("res://core/campaign/campaign_digest.gd")
const DEFAULT_WEIGHTS := {
	"melee_kills": 20, "ranged_kills": 10, "melee_damage": 2, "ranged_damage": 1,
	"damage_received": 1, "casting_stamina": 3, "healing": 2, "stamina_spent": 1,
}
var _native = EgoProfile.new()
var _digest := Digest.new()


static func defaults(policy := "enhanced") -> Dictionary:
	return EgoProfile.new().defaults(policy)


static func valid(config: Dictionary) -> bool:
	return EgoProfile.new().valid(config)


func configure(config: Dictionary) -> bool:
	return _native.configure(config)


func rules() -> Dictionary:
	return _native.rules()


func identity() -> String:
	return _native.identity(Callable(_digest, "sha256_hex"))
