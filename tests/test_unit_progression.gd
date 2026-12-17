extends SceneTree

const Threshold = preload("res://core/progression/unit_threshold.gd")


func _initialize() -> void:
	# Pinned unit.var /1 ExpMod facts, not interchangeable by ordinal.
	var checks := [
		Threshold.genesis(70, 1) == 14,  # Genesis 1.05.2
		Threshold.nh_260620_f01(35, 1) == 7,
		Threshold.nh_260620_f01(35, 2) == -1,
		Threshold.nh_260620_f01(60, 2) == 30,
		Threshold.genesis(77, 3) == 69,  # 15.4 + 23.1 + 30.8
		Threshold.genesis_level(77, 68) == 2,
		Threshold.genesis_level(77, 69) == 3,
		Threshold.genesis_level(100, 4949) == 29,
		Threshold.genesis_level(100, 4950) == 30,
		Threshold.genesis_level(100, 99999) == 30,
		Threshold.genesis_level(0, 0) == -1,
		Threshold.genesis(100, 31) == -1,
	]
	if checks.has(false):
		printerr("FAIL unit threshold vector ", checks.find(false))
		quit(1)
		return
	print("PASS unit thresholds")
	quit()
