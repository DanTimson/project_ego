extends PanelContainer

const Profile = preload("res://core/progression/documented_profile.gd")
const ROUTES := ["genesis", "specialize", "promote", "nh"]
const GOLD := Color("ffd67e")
const TEAL := Color("98ded2")

var slot := "user://chronicle.save"
var run
var rules := Profile.defaults()
var selected := ""
var filter := "All"
var sequential := false
var banner: Label
var left: VBoxContainer
var center: VBoxContainer
var right: VBoxContainer


func _ready() -> void:
	theme = PresentationTheme.create()
	add_theme_stylebox_override("panel", PresentationTheme.frame(Color("191619")))
	_render()


func _text(parent, value: String, tint := Color("efe3c9"), size_pt := 16) -> Label:
	var label := Label.new()
	label.text = value
	label.add_theme_color_override("font_color", tint)
	label.add_theme_font_size_override("font_size", size_pt)
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.size_flags_horizontal = SIZE_EXPAND_FILL
	parent.add_child(label)
	return label


func _button(parent, caption: String, action: Callable) -> Button:
	var button := Button.new()
	button.text = caption
	button.pressed.connect(action)
	button.clip_text = parent is VBoxContainer
	button.tooltip_text = caption
	parent.add_child(button)
	return button


func _column(parent, ratio: float, color: String) -> VBoxContainer:
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", PresentationTheme.frame(Color(color)))
	panel.size_flags_horizontal = SIZE_EXPAND_FILL
	panel.size_flags_stretch_ratio = ratio
	parent.add_child(panel)
	var scroll := ScrollContainer.new()
	scroll.follow_focus = true
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	panel.add_child(scroll)
	var stack := VBoxContainer.new()
	stack.add_theme_constant_override("separation", 9)
	stack.size_flags_horizontal = SIZE_EXPAND_FILL
	scroll.add_child(stack)
	return stack


func _render(note := "") -> void:
	for child in get_children():
		remove_child(child)
		child.queue_free()
	var box := VBoxContainer.new()
	add_child(box)
	var bar := HBoxContainer.new()
	box.add_child(bar)
	_text(bar, "FIELD   /   CHRONICLE", GOLD, 24)
	if run:
		_button(bar, "Save", _save).disabled = run.view().phase == "battle"
		_button(bar, "End run", _confirm.bind(_reset))
	var load_action := _confirm.bind(_load_slot) if run else _load_slot
	_button(bar, "Load", load_action).disabled = not FileAccess.file_exists(slot)
	_button(bar, "Menu", _confirm.bind(_exit) if run else _exit)
	var columns := HBoxContainer.new()
	columns.size_flags_vertical = SIZE_EXPAND_FILL
	box.add_child(columns)
	left = _column(columns, 1.0, "222729")
	center = _column(columns, 1.32, "332923")
	right = _column(columns, 1.0, "222729")
	banner = _text(box, note if note else "Click or Tab + Enter    /    Save between battles", GOLD)
	banner.size_flags_vertical = SIZE_SHRINK_BEGIN
	if run:
		_campaign(run.view())
	else:
		_setup()


func _exit() -> void:
	get_tree().change_scene_to_file("res://game/demo/demo_main.tscn")


func _confirm(action: Callable) -> void:
	var dialog := ConfirmationDialog.new()
	dialog.dialog_text = "Discard unsaved progress?"
	dialog.confirmed.connect(action)
	dialog.canceled.connect(dialog.queue_free)
	add_child(dialog)
	dialog.popup_centered()


func _reset() -> void:
	run = null
	_render()


func _option(title: String, values: Array, current, commit: Callable) -> OptionButton:
	_text(center, title, GOLD)
	var menu := OptionButton.new()
	for value in values:
		menu.add_item("Unlimited" if value == null else str(value).capitalize())
	menu.selected = values.find(current)
	menu.item_selected.connect(func(index): commit.call(values[index]))
	center.add_child(menu)
	return menu


func _setup() -> void:
	_text(left, "01    Select expedition", GOLD, 20)
	_text(left, "Genesis   /   Documented subset")
	var titles := ["Start Genesis", "Specialize • level 10", "Promote • level 20", "Start NH"]
	for i in ROUTES.size():
		if i == 3:
			_text(left, "NH   /   26.0620.f01 • unit progression only; no heroes or medals")
		var launch := _button(left, titles[i], _begin.bind(ROUTES[i]))
		if i == 0:
			launch.grab_focus()
	_text(center, "02    Rules for new runs", GOLD, 20)
	_option("Decision order", ["enhanced", "strict"], rules.resolution,
		func(value): rules.resolution = value)
	_option("Unit upgrades", ["manual", "auto"], rules.unit_choice,
		func(value): rules.unit_choice = value)
	var presets := ["enhanced", "strict"]
	_option("Medal preset", presets, rules.medal_preset, _preset)
	_limit("Awards per battle", "per_battle")
	_limit("Lifetime awards", "lifetime")
	_text(right, "Field notes", TEAL, 20)
	_text(right, "Enhanced order lets you choose which independent decision to settle first.")
	_text(right, "Strict order requires one at a time. Heroes always choose manually.")
	_text(right, "Genesis only: strict medals lock both limits. Enhanced medals allow custom limits per unit. "
		+ "For NH, use default medal settings (enhanced, unlimited, lifetime 3).")
	_text(right, "Local content required. Provisional mechanics and original text-only badges.", GOLD)


func _preset(value) -> void:
	var config := Profile.defaults(value)
	for key in ["medal_preset", "per_battle", "lifetime"]:
		rules[key] = config[key]
	_render()


func _limit(title: String, key: String) -> void:
	var menu := _option(title, [null, 0, 1, 2, 3, 4, 5], rules[key],
		func(value): rules[key] = value)
	menu.disabled = rules.medal_preset == "strict"


func _begin(route: String) -> void:
	var candidate = _script().new()
	_accept(candidate, candidate.start(route, rules.duplicate(true)))


func _accept(candidate, result: Dictionary) -> void:
	if result.ok:
		run = candidate
	_handled(result)


func _handled(result: Dictionary) -> void:
	if not result.ok:
		var note := str(result.get("error", "Action unavailable"))
		if run and run.session() and run.session().battle_complete():
			_render(note)
		else:
			banner.text = note
		return
	selected = ""
	filter = "All"
	_render()


func _save() -> void:
	var data: Dictionary = run.checkpoint()
	var file := FileAccess.open(slot + ".tmp", FileAccess.WRITE)
	if not file or data.is_empty():
		banner.text = "Cannot save"
		return
	file.store_var(data)
	file.flush()
	var ok := file.get_error() == OK
	file.close()
	if ok and DirAccess.rename_absolute(slot + ".tmp", slot) == OK:
		_render("Saved • one local slot")
	else:
		banner.text = "Save failed"


func _load_slot() -> void:
	var file := FileAccess.open(slot, FileAccess.READ)
	var data = file.get_var() if file else null
	if not data is Dictionary:
		banner.text = "Unreadable save"
		return
	var candidate = _script().new()
	_accept(candidate, candidate.restore(data))


func _campaign(state: Dictionary) -> void:
	if state.phase == "battle":
		_battle(run.session())
		return
	_text(left, "%s   /   %d fought" % [state.route.capitalize(), state.turn], GOLD, 21)
	for unit in state.roster.values():
		_text(left, "%s  •  Lv %d" % [unit.name, unit.level], TEAL, 19)
		_text(left, "%s   /   %d XP" % [unit.get("class_name", unit.id), unit.xp])
		_text(left, "HP %d/%d   ATK %d   DEF %d   RNG %d" % [unit.life,
			unit.max_life, unit.attack, unit.defence, unit.ranged_attack])
		_text(left, "Medals %d   /   Upkeep %d" % [unit.medals.size(), unit.gold_upkeep])
		left.add_child(HSeparator.new())
	_text(center, state.phase.capitalize(), GOLD, 24)
	_text(center, state.status)
	if state.phase == "pending":
		_inbox(run.pending())
	elif state.phase == "ready":
		_button(center, "Fight", func(): _handled(run.fight())).grab_focus()
	_text(right, "Field journal", GOLD, 20)
	for i in range(state.log.size() - 1, -1, -1):
		_text(right, str(state.log[i]), Color("ded2bf"), 14)


func _browse(mode: String, id := "") -> void:
	filter = mode
	selected = id
	_render()


func _toggle() -> void:
	sequential = not sequential
	_browse("All")


func _inbox(rows: Array) -> void:
	_text(center, "Resolve before next battle • %d left" % rows.size(), TEAL)
	_button(right, "Browse all" if sequential else "Show one at a time", _toggle)
	if not sequential:
		for mode in ["All", "Choices", "Notices"]:
			_button(right, mode, _browse.bind(mode)).disabled = filter == mode
	var current := {}
	for row in rows:
		if filter != "All" and row.notification != (filter == "Notices"):
			continue
		if selected == row.id or current.is_empty():
			current = row
		if sequential:
			break
		var title := "%s  /  %s" % [row.entity, row.kind.capitalize()]
		_button(right, title, _browse.bind(filter, row.id)).disabled = current.id == row.id \
			and (selected == row.id or not selected)
	if current.is_empty():
		_text(center, "Nothing in this filter.")
		return
	_text(center, "%s   /   %s" % [current.entity, current.kind.capitalize()], GOLD, 19)
	_text(center, current.message)
	if current.blocked:
		_text(center, current.blocked, GOLD)
	elif current.notification:
		_text(center, "Notice only • already applied", TEAL)
		_button(center, "Acknowledge", _resolve.bind(current, "")).grab_focus()
	else:
		for i in current.choices.size():
			var key = current.choices[i]
			_text(center, current.labels.get(key, key))
			var pick := _button(center, "Choose %d" % (i + 1), _resolve.bind(current, key))
			if i == 0:
				pick.grab_focus()


func _resolve(row: Dictionary, choice: String) -> void:
	_handled(run.resolve(row.id, "player", row.revision, choice))


func _battle(session: ManualBattleSession) -> void:
	if session.battle_complete():
		_text(center, "Battle complete • progression not committed", GOLD)
		_button(center, "Retry finalization", func(): _handled(run.retry_finalize())).grab_focus()
		return
	for side in session.scenario.state.sides:
		_text(left, side.name, GOLD, 20)
		for unit in side.living():
			_text(left, "%s • %s" % [unit.instance_id, unit.name], TEAL)
			_text(left, "%s   HP %d   Stamina %d" % [
				session.unit_position(unit), unit.life, unit.stamina])
	var active := session.active_side_id()
	_text(center, "%s   /   Round %d" % [session.side_name(active),
		session.scenario.state.round_number], GOLD, 21)
	_button(center, "AI step", func(): _handled(run.step())).grab_focus()
	_button(center, "Auto battle", func(): _handled(run.auto_battle()))
	if active == 0:
		_action("End phase", {"op": "end_phase"})
		for unit in session.selectable_units():
			_text(center, unit.instance_id, TEAL, 19)
			for target in session.legal_melee_targets(unit):
				_action("Attack " + target.instance_id, {"op": "attack",
					"unit": unit.instance_id, "target": target.instance_id})
			for target in session.legal_ranged_targets(unit):
				_action("Shoot " + target.instance_id, {"op": "shoot",
					"unit": unit.instance_id, "target": target.instance_id})
			for cell in session.reachable_cells(unit):
				_action("Move " + str(cell), {"op": "move",
					"unit": unit.instance_id, "to": [cell.x, cell.y]})
	_text(right, "Battle record", GOLD, 20)
	var lines := session.scenario.log.duplicate()
	lines.reverse()
	for line in lines:
		_text(right, line)


func _action(title: String, command: Dictionary) -> void:
	_button(center, title, func(): _handled(run.issue(command)))


func _script():
	return load("res://core/progression/progression_run.gd")
