# CX-036 ordinary units — C partial, E blocked

Use `core/progression/unit_threshold.gd` with integer unit.var ExpMod
(not kill value Exp) and target level; reject -1 before XP comparisons.
Snapshot pins: CX036_SOURCES.json. No original-game verification.

| Rule and source | Implementation / limitation |
|---|---|
| Genesis 1.05.2 PROG-001, FORMULAS §11 RECOVERED; 1.05.1 mechanics #9 STATED, adjacent applicability by owner report only | `genesis`: floor(ExpMod × 5n(n+3)/100), not display summation. `genesis_level` takes cumulative XP, cap 30. Positive coefficients through observed maximum 500. |
| NH 26.0620.f01 mechanics #unit_xp STATED | `nh_260620_f01`: same expression only for integral results, positive coefficient through 600, levels 1–20 supported subset; rounding and cap not inferred. |
| Genesis PROG-002, FORMULAS §§10–11, LEVEL_UP_EDGE_AUDIT RECOVERED outline | Ordered cumulative rows through 20, six slots each. Filter prerequisites and adjust for history before weighted roll; first cumulative total above roll wins, remove every matching value for next draw. Need, Only Once and prior weighting lack executable detail here despite recovery status. See CX036-UNIT-01. Two options in NH 25.0101 do not establish Genesis count; enhanced two-choice policy cannot substitute for weighting. R15 deferred pending audit §4 consumer and fixtures. |
| Genesis PROG-003 RECOVERED; CONTENT_REFERENCE_MODEL conceptual clause | Preserve upgrade ID separately from Upg Type and Quantity (e.g. /2 life modifier). Store choice, increment level, add max-life delta. First modifier 0x3E instead halves XP, changes definition, recalculates level and clears history tail. Neither branch integrated/tested; no inferred NH bindings. |

Raw inventory: count nonzero IDs in complete semicolon-separated ID,weight
rows of unit.var Lvl upgrades. Genesis 1440 rows, 4406 occurrences, 99 IDs;
NH 5839 valid rows, 17896 occurrences, 553 IDs; reject malformed /290
level 7. Zero implemented selectable upgrades in either snapshot.

`"$GODOT_BIN" --headless --path . --script tests/test_unit_progression.gd`
passed (4.3, 12 checks including pinned /1 coefficients and synthetic rounding;
not a runtime pack or encounter test).
