extends SceneTree


func _initialize() -> void:
	var bridge := Cx037Bridge.new()
	var args := OS.get_cmdline_user_args()
	var requests: Array = JSON.parse_string(FileAccess.get_file_as_string(args[0]))
	var replies := []
	for text in requests:
		replies.append(bridge.run_json(text))
	var out := FileAccess.open(args[1], FileAccess.WRITE)
	out.store_string(JSON.stringify(replies))
	out.close()
	quit()
