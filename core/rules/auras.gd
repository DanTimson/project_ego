class_name Auras
extends RefCounted

## Passive source descriptors for Scenario. Rust resolves reach, stacking and ticks.
enum Scope {
	ADJACENT,     ## «вокруг воина» / «рядом с воином»
	BATTLEFIELD,  ## «все союзники на поле боя»
	SELF,
}

enum Side { ALLY, ENEMY, ALL }

enum Stacking {
	CUMULATIVE,   ## «эффекты всех лидеров складываются»
	MAXIMUM,      ## «действует только самая сильная аура»
}


class Aura extends RefCounted:
	var id: StringName = &""
	var name: String = ""
	var scope: Auras.Scope = Auras.Scope.ADJACENT
	var affects: Auras.Side = Auras.Side.ALLY
	var stacking: Auras.Stacking = Auras.Stacking.MAXIMUM
	var power: int = 0
	## Modifiers granted to each affected unit.
	var modifiers: Array = []
	## Per-round deltas: {"life": 2} for Аура жизни, {"stamina": -1} for увядания.
	var tick: Dictionary = {}
	## Only these subtypes are affected, if given.
	var only_subtypes: Array[StringName] = []
	## These subtypes are spared even if otherwise eligible.
	var except_subtypes: Array[StringName] = []
	## The unit projecting it. A dead source projects nothing.
	var source: Combatant = null
