extends RefCounted

## Native strategic policy facade. Visible-state decisions live in Rust; the
## tactical command wrapper delegates to the native Scenario AI.
static func choose(model: RefCounted, faction: String) -> Dictionary:
	if model == null or not model.has_method("choose_faction"):
		return {}
	return model.choose_faction(faction)


static func tactical_command(session: ManualBattleSession) -> Dictionary:
	var command := CrimsonPolicy.choose_command(session, session.active_side_id())
	return command if not command.is_empty() else {"op": "end_phase"}
