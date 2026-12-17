# CX-036 amendment 1 — playable medals

`medal_progression.gd:battle_awards` is for caller-validated ordinary Genesis
survivors after victory, wounds updated but before advancement. `apply` retains
the earlier isolated test scope. See [the evidence matrix](CX036_MEDAL.md)
for each condition, probability, priority and source anchor. Genesis 1.05.1
mechanics §11 is STATED, not verified for 1.05.2. The following interpretations
are provisional for both resolution modes. Test references below are to
`tests/test_medal_progression.gd` (`_combat` unless noted).

Source or gap | Default | Alternative seam and follow-up | Test
---|---|---|---
§11 detail vs summaries | Prefer explicit inequalities, including equality for /2 and /5; /8 rational two-thirds, /1 exact half map adjustment. Count actual HP lost for both received totals. Counters are melee. | `_nominate`: compare net wounds vs cumulative damage and equality cases per CX036-MEDAL-01 | bounds and priority
§11 /13 /12 /11 | Floor half of **end** life for integer bounds. Require measured incoming channel and kill gate. | `_nominate`: check max life alternative and odd rounding | odd life, absent split
§11 /10 | Opening allies including hero vs surviving nonheroes, no summons in slice, integer ratio at least six | Confirm summons and threshold before widening | ratio six
Unknown repeat and draw order | Permit stacking across battles where no count gate stated. Godot RNG named medals by seed, battle and unit. Evaluate supported nominees in documented order until cap. | `_resolve`: compare uniqueness or diminishing returns and actual draw sequence | repeated /4, early exit, boundaries also in isolated test
§11 limits vs task G | Strict preset 1/3, enhanced unlimited/3, enhanced accepts independent nonnegative caps or null. No player selection. | Profile limits independent of strict interaction; verify lifetime slot reuse | crossed policies, multi, isolated cap
Genesis medal.var direct modifiers and gold upkeep | Add once, life preserves missing HP. Battle history includes draws and unsupported inventory even for no award. | `EFFECTS`: check injury and stacking behavior in original | stacked defence, wounds, duplicate refusal, isolated upkeep

Implemented priority subset: /8 /4 /2 /10 /13 /12 /11 /1 /5. Missing optional
facts are reported, not assumed zero: army counts, incoming channels, final
morale and map bonus. In particular spell and morale vectors in the test do
not imply production attribution; /2 generally needs healing to be reachable.
No awards for /7 /3 /15 (special shot modifiers), /9 /14 (ability-specific
accounting and gem upkeep), /6 (recruitment). Resolve their effects and
ambiguous shot draw domain before widening. No NH fallback (negative test);
identified NH needs its own predicates, catalogue and effect handlers.
