class_name CrimsonPolicy
extends RefCounted

## Project EGO demo policy; no legacy AI or random selection.
const CRIMSON := 1
const COMMAND_LIMIT := 64


static func _live(session: ManualBattleSession, round_number: int,
		side_id: int = CRIMSON) -> bool:
	if session == null or session.scenario == null or not session.started:
		return false
	return session.scenario.runtime_error == "" \
		and not session.battle_complete() and session.active_side_id() == side_id \
		and session.scenario.state.round_number == round_number


static func choose_command(session: ManualBattleSession, side_id: int = CRIMSON) -> Dictionary:
	if session == null or session.scenario == null:
		return {}
	var round_number: int = session.scenario.round_number()
	if not _live(session, round_number, side_id):
		return {}
	return session.scenario.ai_choose_command(side_id)


static func run_phase(session: ManualBattleSession) -> Dictionary:
	if session == null or session.scenario == null or not session.started:
		return {"commands": [], "results": [], "reason": ""}
	# The tactical decision-maker is native; the GDScript policy is a thin
	# adapter over the authoritative native phase runner. Accepted native
	# commands are mirrored into the session's command history so checkpoint
	# replay stays byte-identical (the AI phase is part of the tactical
	# transcript, not a hidden native side effect).
	var report: Dictionary = session.scenario.ai_run_phase()
	var results: Array = report.get("results", [])
	var commands: Array = (report.get("commands", []) as Array).duplicate(true)
	for index in commands.size():
		if index < results.size() and bool((results[index] as Dictionary).get("accepted", false)):
			session.command_history.append((commands[index] as Dictionary).duplicate(true))
	var converted: Array = []
	for result in results:
		var d: Dictionary = result
		converted.append(_result_view(d, session.scenario))
	return {"commands": commands, "results": converted,
		"reason": String(report.get("reason", ""))}


static func _result_view(d: Dictionary, scenario: Scenario) -> Dictionary:
	var events: Array = (d.get("events", []) as Array).duplicate(true)
	return {
		"accepted": bool(d.get("accepted", false)),
		"command": String(d.get("command", "")),
		"reason": String(d.get("reason", "")),
		"state_changed": bool(d.get("state_changed", false)),
		"errored": bool(d.get("errored", false)),
		"runtime_error": String(d.get("runtime_error", "")),
		"events": events,
		"observations": scenario._observations_from_native(d.get("observations", [])),
		"ok": bool(d.get("accepted", false)),
		"message": " | ".join(events),
		"log": events,
	}
