extends SceneTree

const Thresholds = preload("res://core/progression/hero_thresholds.gd")


func _initialize() -> void:
	for invalid in [-1, 0, 31]:
		if Thresholds.documented_base_xp(invalid) != -1:
			push_error("Accepted invalid target %d" % invalid)
			quit(1)
			return
	var previous := 0
	for level in range(1, 31):
		# Independently sum arithmetic series in each decade (twice the total).
		var a := mini(level, 10)
		var b := clampi(level - 10, 0, 10)
		var c := maxi(level - 20, 0)
		var expected := a * (80 + 30 * (a - 1))
		expected += b * (740 + 60 * (b - 1))
		expected += c * (2000 + 90 * (c - 1))
		var actual := Thresholds.documented_base_xp(level)
		if actual <= previous or 2 * actual != expected:
			push_error("Unexpected cumulative XP at level %d: %d" % [level, actual])
			quit(1)
			return
		previous = actual
	print("PASS hero base thresholds and bounds")
	quit()
