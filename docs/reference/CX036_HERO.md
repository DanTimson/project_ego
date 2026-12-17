# CX-036 hero rules (partial C; F blocked)

G = Genesis docs 1.05.1, applied provisionally to 1.05.2 per owner, not verified.
N = identified NH 26.0620.f01 reference inputs. See CX036_SOURCES.json for pins.

|Rule|Evidence|Disposition|
|---|---|---|
|Base cumulative XP|G mechanics.html#10; N mechanics.html#hero_xp (STATED)|Both tables imply first cost 40, cost increase 30 for targets 2–10, 60 for 11–20, 90 for 21–30. Table controls over overlapping prose at 20 and printed expression (30 not 40 at previous level zero). No difficulty or ExpMod adjustment; N mentions first cost scaled by ExpMod/100. Exact behavior OPEN.|
|Parameters and skills|G/N heroes.html#Bases; CX-036 F|Manual player advancement per owner. Automatic parameter schedule, candidate generation and application order OPEN; no skill binding from labels.|
|Specialization|G/N heroes.html#classes; hero_class.var /5 Talent fields differ (G three slots vs N six); NH-001-OWNER_REPORT.md|NH 25.0101 owner report: choose at 10 with sprite and ability changes, promote same branch at 20 without reselection. Not evidence of either target build. Class ID transitions, sprite mapping and benefit semantics OPEN for all branches.|

Use `preload("res://core/progression/hero_thresholds.gd").documented_base_xp(level)`
for base targets 1–30 only; reject -1 before comparison. No advancement or native
route changes. `godot --headless --path . --script tests/test_hero_progression.gd`
checks monotonicity and arithmetic-series totals throughout, including both
step changes, plus three invalid levels. No tests for held paths.
See [request](../observations/requests/CX036-HERO.md).
