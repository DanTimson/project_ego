extends RefCounted

## Optional CX-036 ordinary-combat accounting. No references to scenario,
## logs, presentation, or RNG. Only opening participants are supported.
var error := ""
var _rows := {}
var _hp := {}


func _init(state: RoundLoop.BattleState) -> void:
	for side in state.sides:
		for unit in side.units:
			var id: String = unit.instance_id
			if id.is_empty() or _rows.has(id) or not unit.alive or unit.life <= 0:
				refuse("invalid opening participant")
				return
			_hp[id] = unit.life
			_rows[id] = {
				"id": id, "side": side.id, "alive": true, "start_round": 1, "end_round": 0,
				"melee_damage": 0, "melee_kills": 0, "counter_damage": 0, "counter_kills": 0,
				"ranged_damage": 0, "ranged_kills": 0, "damage_received": 0,
				"stamina_spent": 0, "casting_stamina": 0, "healing": 0,
			}


func refuse(reason: String) -> void:
	if error.is_empty():
		error = reason


func spend(unit: Combatant, before: int) -> void:
	if not error.is_empty():
		return
	if not _rows.has(unit.instance_id) or unit.stamina > before:
		refuse("unsupported stamina source")
		return
	_rows[unit.instance_id].stamina_spent += before - unit.stamina


func exchange(unit: Combatant, target: Combatant, kind: Combatant.AttackKind,
		ex: Counterattack.Exchange, round_number: int) -> void:
	if not error.is_empty():
		return
	if (ex.attacker_fatal_event and not ex.attacker_died) or (
			ex.defender_fatal_event and not ex.defender_died):
		refuse("unsupported survival after fatal damage")
		return
	if not _rows.has(target.instance_id) or _rows[unit.instance_id].side == (
			_rows[target.instance_id].side):
		refuse("unsupported target")
		return
	# Ordinary exchanges allow at most one hit per direction. Record actual
	# life lost, never the requested damage or channel accumulator.
	_loss(unit, target, "ranged" if kind == Combatant.AttackKind.RANGED else "melee",
		round_number)
	_loss(target, unit, "counter", round_number)


func _loss(source: Combatant, victim: Combatant, channel: String, round_number: int) -> void:
	var row: Dictionary = _rows[victim.instance_id]
	var attacker: Dictionary = _rows[source.instance_id]
	var delta := int(_hp[row.id]) - victim.life
	if delta < 0 or not row.alive:
		refuse("unsupported life change")
		return
	_hp[row.id] = victim.life
	row.damage_received += delta
	attacker[channel + "_damage"] += delta
	if not victim.alive:
		row.alive = false
		row.end_round = round_number
		attacker[channel + "_kills"] += 1


func snapshot(round_number: int, units: Dictionary) -> Dictionary:
	var rows := _rows.duplicate(true)
	for id in rows:
		var unit: Combatant = units.get(id)
		if not unit or unit.life != _hp[id] or unit.alive != rows[id].alive:
			return {"ok": false, "error": "unaccounted participant change", "participants": {}}
		if rows[id].alive:
			rows[id].end_round = round_number
	return {"ok": true, "error": "", "participants": rows}
