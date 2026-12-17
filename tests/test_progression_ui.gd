extends SceneTree

var ui


func _initialize() -> void:
	_check.call_deferred()


func _click(label: String) -> void:
	for button in ui.find_children("*", "Button", true, false):
		if button.text == label and not button.disabled:
			button.pressed.emit()
			return
	push_error("Missing action: " + label)


func _capture(stage: String) -> void:
	if DisplayServer.get_name() != "headless":
		await process_frame
		await RenderingServer.frame_post_draw
		root.get_texture().get_image().save_png("res://.local/cx036/ui-" + stage + ".png")


func _check() -> void:
	ui = preload("res://game/progression/chronicle.tscn").instantiate()
	ui.slot = "res://.local/cx036/ui-test.save"
	root.add_child(ui)
	await process_frame
	await _capture("setup")
	var options = ui.find_children("*", "OptionButton", true, false)
	options[2].item_selected.emit(1)
	if ui.rules.resolution != "enhanced" or ui.rules.per_battle != 1:
		quit(1)
		return
	ui.find_children("*", "OptionButton", true, false)[2].item_selected.emit(0)
	if DirAccess.dir_exists_absolute("res://packs/genesis/data"):
		DirAccess.make_dir_recursive_absolute("res://.local/cx036")
		_click("Start Genesis")
		_click("Fight")
		await _capture("battle")
		_click("Auto battle")
		await _capture("pending")
		_click("Choices")
		_click("All")
		_click("Save")
		ui._reset()
		_click("Load")
		if not ui.run or ui.run.pending().is_empty():
			quit(1)
			return
		_click("Acknowledge" if ui.run.pending()[0].notification else "Choose 1")
	ui.queue_free()
	print("PASS progression interface")
	quit()
