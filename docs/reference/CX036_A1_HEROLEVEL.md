# CX-036 amendment 1 — melee hero decisions

Genesis 1.05.2 sealed VAR facts and adjacent 1.05.1 Eadoropedia (STATED,
applicability by owner report only). See CX036_HERO for XP and conflicts.
Defaults below are provisional gameplay choices, not recovered bindings.
Tests refer to `tests/test_hero_advancement.gd`.

|Source / gap|Default and reason|Alternative seam; test; follow-up|
|---|---|---|
|unit.var /40 UnitKind 5; tables/heroes.html /1 matching role and combat fields|Use Warrior body, empty inventory; scenario level independent of unit tier. XP one short of 1/10/20 to reach via ordinary battle; build earlier levels by rotating available choices and specializing as /5.|`create`: replace starting loadout; `_first`, `_route`; verify original starting bonuses.|
|heroes.html#Bases; stat_progress.var /1,5,6; stat.var ordered Health fields|Fixed spread to meet class totals at 10 and 20, then life +1 per level. Health gains increase combat stats with missing life constant. Leadership and magic tracked only, no recruitment or spell slots.|`_growth`: compare randomized ordering; both tests; observe parameter order and healing.|
|heroes.html Warrior skills; skill.var /8–11 Class and rank fields|All available manual options, additive documented stat components only (no /10 regeneration). Rank cap three, five on pure branch after specialization. If under two options add authored repeatable small stamina then life drills to retain choice.|`offer`, `_skill`: broader catalogue or sampled subset; both tests; observe option counts, repeats and ranks.|
|heroes.html#classes; hero_class.var /1→5→21 or /1→6→22 Talent fields; NH-001 owner report (25.0101 only)|Automatic growth first. At ten choose branch instead of skill. At twenty promote before applying skill, no second class choice. Substitute stacking attack or counter passives (+2 per milestone) to distinguish offensive and reactive melee builds, not original frenzy, poison or precision. Other paths unsupported; use fallback art.|`PROMOTION`, `_transition`: replace with conditional talents; `_route`; verify mapping, sprites and whether ten also awards a skill (CX036-HERO).|
