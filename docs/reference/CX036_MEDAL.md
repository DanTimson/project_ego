# CX-036 C/G — unit awards

Evidence inventory, not an implementation claim. To audit, use the ZIPs pinned in
[CX036_SOURCES.json](CX036_SOURCES.json), under `eadoropedia/`. In Genesis
1.05.1 `mechanics.html#11`, count condition blocks from 1, stopping before
shard awards. Each number below is that priority, followed by its corresponding
`medals.html#N` and Genesis `medal.var` /N (DATA-MEDAL). Rules STATED;
applicability to 1.05.2 provisional by owner report, not VERIFIED. Explanatory
mechanics, not the catalogue, gives the selection algorithm.

## Genesis matrix

All gates on a line are required. First success wins per unit, at most one
per battle and three held. Use enemy melee and shot kills M and R, K=M+R;
shots include magical shots. D and S are melee and ranged damage dealt.
A,C,B are prebattle attack, counter and ranged attack excluding hero and
morale. U is prebattle ammo (exclude hero bonus explicitly for /3 and /15),
J magical shot ability. L=max life, F=end life. Keep W (damage received)
distinct from T (cumulative damage received) pending clarification.

`P(n,t)` requires a random integer in [0,n) at least t; for positive integer
n and nonnegative t, success fraction max(0,n−t)/n, not the rounded example
percentages. `E(x)` means P(21+x,20). `Q` means P(21+S+5R−3BU,30).
`again` additionally requires a zero draw with bound one plus previous count
of this specific medal. Undefined or fractional bounds are OPEN, never clamp.

1. /8: K≥5, W≥2L/3, P(11+K,13). Division and W scope open.
2. /7: J>0, S≥3B, R≥2, Q, again. Hero ammo inclusion unclear.
3. /3: U>2, J=0, S≥3B, R≥2, Q, again. Both here and /7 simplified
   prose suggests one kill suffices; Q can even have nonpositive bound.
4. /9: healing ability h>0, actual life restored by that ability y≥3h,
   E(y−3h), again. Generic healing totals insufficient.
5. /4: x=D−3(A+C)>0, E(x). Does not require a kill.
6. /2: T≥L, K>0, E(T−L). Summary suggests strict excess and omits kill.
7. /10: floor(start army including hero / end survivors excluding hero)>5,
   K>0, E(start army including hero + K). Not equivalent to generic 80%
   losses; zero survivors and summon accounting unresolved.
8. /13: incoming spell damage z excluding magic shots, z>F/2, K>0,
   E(z−F/2). Here and next two: author questions end vs max life;
   odd F rounding unspecified.
9. /12: as priority 8 with incoming melee z and M>0 instead of K>0.
10. /11: as priority 8 with incoming ranged z including magical shots.
11. /1: g=end morale minus starting base maximum; g−map bonus/2>5,
    K>0, P(21+g,30). Summary suggests ≥5 without map adjustment.
12. /5: x=spent stamina minus max excluding hero, x≥0, E(x).
    Summary implies x>0; avoid equality pending resolution.
13. /6: tavern recruitment, not a battle roll. Slot interaction open.
14. /14: spellbook stamina s≥3, R>0, P(10+s+R,10), again.
15. /15: U>2, B>0, S≥3B, J=0, R≥2, W≥2L/3, Q, again.
    Shares Q domain problem and /8 damage ambiguity.

**Data cross-check.** REF-001 and LAYOUT-002 (PROVEN, not observation)
establish direct modifier numbers with Power under Effects and three persistent
medal record indexes, not eligibility. Use numeric effects even with the /11
label typo. GoldSpent and GemSpent describe upkeep; no Rarity-based chance
in §11. For example /4 adds two each to attack and counter (2,3) and five
gold upkeep; /5 adds three stamina (11), one counter (3) and three gold upkeep.
/8 has both defence modifiers in VAR and mechanics despite less explicit
catalogue prose. No independent Genesis Text distribution assumed.

**Test scope.** REPL inspection of pinned pages (zipfile + HTML parsing) and
CP1251 data: 15 Genesis blocks, 15 Genesis and 26 NH numbered catalogue
anchors with matching VAR number/name pairs excluding /0. No gameplay tests
in this evidence pass. Suggested isolated /4 vector: victorious ordinary
survivor, no previous awards, shots, healing, kills, overkill or secondary
sources; stamina below threshold. A=3,C=2,D=16 gives bound 22: 19 fails,
20 and 21 pass. D=15 fails before draw. A second eligible /5 with excess 1
must not draw after strict /4 success. Unsupported contenders must not be
silently dropped. CX-036 G (owner policy): enhanced deterministic priority,
independent RNG, limits per battle/lifetime default unlimited/3, configurable
nonnegative or null; award once, acknowledge separately. No legacy draw or
category order claim. See [request](../observations/requests/CX036-MEDAL-01.md)
for conflicts and repeat awards outside explicit count gates.

## Identified NH only

26.0620.f01 `mechanics.html#unit_medals` (STATED) retains caps and priority
principle, explicitly warns the following list describes the original only,
and notes a level-30 exclusion lifted from 25.0101.f01. `Text/tutorial.txt`
(CP1251 lines 409,411,417,423,427,435) supports mortal and demon eligibility
and exclusions for animals, undead, mechanisms and elemental spirits.
`Text/medal.txt` headings /0 through /26 (lines 1–219 for heading starts)
match NH VAR names except capitalization at /10; heading comparison only,
not grammar. Even /1 is now a hire marker with an XP modifier, not Genesis
/1. Neither these descriptions nor `medals.html#1` through `#26` establish
new predicates or priority. Hold the full NH award list; no fallback to
Genesis, earlier archive, or [25.0101 owner report](NH-001-OWNER_REPORT.md)
(sequential confirmations and competing nominations, not controlled evidence).

## G production helper (partial)

`core/progression/medal_progression.gd static apply(profile, victory:bool,battle:String,row:Dictionary,unit:Dictionary,seed_value:int) -> {ok,error} or {ok,candidates,draws,awards}. row successful BattleFacts participant. unit mutable {id,ordinary:true,attack,counter,max_stamina,gold_upkeep,medals:[],medal_history:{}} prebattle no morale/hero. Genesis known eligible mortal only. Refuses kills/counter damage/ranged/heal/cast/stamina equality/repeat contender.

Caller guarantees ordinary excludes heroes and summons, valid snapshot and
no secondary effects. Integer stats and counters limited to 0..10⁹ for
arithmetic safety. Persist updated unit including history; notification
acknowledgement must never call apply. Independent medals stream keyed by
seed, battle and unit. Only /4 and /5 implemented; app wiring separate.

`godot --headless --path . --script tests/test_medal_progression.gd` passed synthetic vectors
including both awards together, threshold draws and strict early exit
(2048 seeds), effects, cap, duplicate and unsupported cases.
