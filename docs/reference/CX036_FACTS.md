# CX-036 tactical facts

Call `Scenario.enable_battle_facts()` once before round one; require true.
Read `battle_facts()` after combat. Require `ok`; join detached `participants`
by explicit instance ID to campaign hero, summon and XP metadata. A snapshot
does not certify victory or apply outcomes.

Genesis 1.05.1 mechanics §8 (STATED; applicability to 1.05.2 by owner
report): rounds alive, activity including ranged shots (also magical),
stamina spent, casting and Healer healing. Ordinary exchanges measure HP
lost without overkill and track final deaths. Counter totals stay separate;
partial-round credit and retaliation attribution remain OPEN. Movement and
attack costs use actual stamina decreases. Executed actions, aura upkeep
and fatal survival invalidate accounting; casting and healing zeros apply
only to the supported ordinary subset. No inferred secondary damage credit.

`godot --headless --path . --script tests/test_battle_facts.gd` checks
unchanged results, isolated snapshots, melee and ranged overkill, counter,
stamina, round boundaries and refusal of unaccounted HP changes.
