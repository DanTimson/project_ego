# 05 · How province mechanics interact

[Source key](01-source-index.md) · [Discovery](03-province-exploration-and-development.md) · [Economy](04-province-economy-and-population.md) · [Owner discussion](06-owner-questions.md)

These are paths through the evidence, **not** a proposed turn order. In the event examples, numbers refer to both `event.var` and the matching `events` entry unless otherwise stated. The latter decodes conditions, outgoing choices and effects. A dialogue sets the scene; a check on an answer does not necessarily gate the whole incident. A percentage on an explicit random branch is better evidence than an isolated Possibility field.

## 1. Choosing a local investment

**Both:** `outer_build` is a province installation. Building can refer back to a castle unlock; Upgrade can point to an earlier local installation. Neither alone describes all conditions. Compare `outer_buildings` descriptions and effects, `inner_build` and `inner_buildings` at the IDs below.

| Decision | Requirements and direct effects | Reading for the player |
|---|---|---|
| Put a sawmill in the right place | Outer /1 needs forest and castle /27, costs 60 gold plus resource /2. Base gold +5 G vs +7 N. The separate ResourceBonus names /2 and +2. Castle /27 itself adds +3 to income from that material. | The building requirement, extra yield from a resource and general access to the material are three different questions. Do not promise the combined bonus without knowing locality and stacking. |
| Grow rather than collect now | Outer /8 needs castle /36. For 20 gold it gives +2 growth and a −50% famine chance modifier (Ability 7 → event /1), not immediate gold. All six terrain flags are on. | The granary protects against one kind of loss while bringing a land shortage forward. Its prevention benefit depends on eligibility (§3), not just turns held. |
| Improve an existing inn | Outer /15 upgrades /14 and lists Building 45. Gold +3 G vs +6 N. Base Mood 0 hides a +1 condition on castle /44 (theater); N adds +1 for /47 (brewery) independently. Defender morale +2 G vs +4 N. | A distant castle decision can improve many local investments. The N M#outer_buildings restriction to the garrison means the hero and province guard cannot be counted on for this morale benefit. |
| Contain resentment | Outer /29 trades mood for gold percentage, slower unrest and local corruption relief (04 §4). A guard can further alter mood and income. | Restraining revolt is not the same as making the province grow. Calculate the opportunity cost in foregone local improvements and imported marble as well as gold. |

N outer /15 also points to event /666 with −25%. Both `events` /666 name the **inn**, a minimum /4 settlement and a −3 relation shock. The N tavern upgrade has a preventive link that G /15 lacks. Whether an upgraded inn still satisfies the original trigger is not settled by these two entries. Likewise, the word “upgrade” does not establish additive yields from both levels.

## 2. Buildings outside the ordinary purchase path

**Both /664 → `dialog` /948 → `outer_build` /40 → /665:** The shaman event requires swamp, level ≥4, room to build outside the home province and no existing shaman hut. The event places the hut; the installation pays three crystals per turn and helps troops recover. `outer_buildings` /40 also lists a blueprint. Its listed construction cost is not proof of an event charge. One response requests a land tax: /665 gives **50 gold once**. This distinction resolves why the narrative mentions crystal tribute while the answer's effect grants gold.

**Reading:** An empty construction space has option value. Immediate filling can exclude a later opportunity, while waiting for an uncertain incident sacrifices reliable output. One evidenced space check does not imply a universal slot count or a particular demolition rule.

## 3. Famine: prevention, eligibility and response

**Both /1 → `dialog` /66 → /2, /1021 or /4; compare outer /8.** The incident requires at least a small settlement (/5). The 100-gold check is attached to the aid answer, not the population condition. The granary alters event chance; it does not promise immunity. Its −50% cannot safely be subtracted as points from the entry's Possibility 20.

* Aid /2 spends 100 gold for +1 local relations and +5 karma. Profiteering /4 instead pays 30–60 gold times the level, costs one relation point and 5 karma, and reduces population by 15–25%.
* Ordering merchants to act follows /1021, an explicit 70% route to /3 (−1 relations), otherwise refusal /1020. On refusal a hero or guard makes intervention available; aid still requires money. The intervention /1022 leads to distribution /1023 or profiteering /4. Inaction /1024 still costs population and relations.

**Reading:** Solvency and local security buy different options. A mature province can make the damaging choice look especially lucrative, yet losing residents can also lower its future tier. The sources do not show when a resulting demotion first affects income.

## 4. Developing iron: immediate, delayed or hidden

**Both /514, `dialog` /761:** Only non-home hills without a resource qualify. The 50-gold condition is for answer one. Possibility changes from 1 G to 5 N; that is not proof of a fivefold observed incidence. Compare the site-creation fields in /515–520 to `sites` /1.

| Route | Both | Difference |
|---|---|---|
| Pay /515 | Spend 50 gold, +1 karma, reveal iron | G default guard setting; N explicitly unguarded. |
| Compel /516 | −1 local relations and −3 karma, reveal iron | Same guard distinction. Free of the cash payment does not mean politically free. |
| Request /517 | Both replies lead to /519. Its two flag effects schedule /520 once after five turns and bind it to this province. Completion creates visible, unguarded iron. | Same documented result. No proof of what survives a change of ruler during the wait. |
| Decline /518 | No immediate productive location demonstrated | G points to site 0 (empty), not proof of deletion. N explicitly adds hidden, guarded iron. |

**Reading:** In N a rejected opportunity can become a future search and fight. In G even paying leaves the documented default guard question open. A ruler under price pressure may value guaranteed early access more than either a discounted project or a chance to discover it later. The same choice changes demand on the shared market (04 §6).

## 5. Geography and security feed back into development

**Both `province_type` /2 → /16 → `dialog` /79 → defeat /17:** The bandit province lists event 16 with Possibility 90, while /16 itself has Possibility 0. Its decoded checks include at least 500 player gold and level ≥4. Defeat costs 40–45 gold times level, one relation point and 10–15% of residents; the guide notes treasury protection in the loss. This is a linked invasion, not evidence that every bandit province rolls 90% per turn. N M#provinces_raids explicitly describes neighboring targets; the G link alone does not establish target selection.

**Both /689, `dialog` /962:** A tax collector robbery requires ≥600 gold and lists a loss of 150–300. Another check of ≥500 applies to answer two. N adds an answer gated by a guard or hero. Despite the title, the listed checks are not a requirement for `outer_build` /29. Whether payment eligibility precedes the loss matters and is not specified.

**Reading:** A prosperous border may become eligible for threats that poorer land avoids. A stationed force can reduce damage or simply expand available responses. This is a reason to compare the cost of guarding the location with the value at risk, even apart from conquest.

## 6. A population-specific crisis and temporary interventions

**N only, /1266–70, /1272–73; `dialog` /1783, /1785:** A clan dispute requires Alvars, tier ≥5, mood no higher than satisfied, and at least three empty treasury spaces. An attempted prohibition /1267 has a 65% route to compliance /1268, still costing 20–30% of residents and one relation point while adding 75–125 **units** of accumulated unrest. Defiance /1269 offers intervention /1272 only with a guard or hero. The alternative /1270 can lose 50–100% of residents and three relation points yet **remove** 50 unrest units. Do not convert these units into percentages. G lacks this race and chain. This is direct evidence that a falling unrest meter can accompany a worsening political and economic situation.

**Both `ritual` and `rituals` /7, /10, /24:** A ten-turn allied intervention /7 helps mood and growth as well as troops; /10 boosts both currencies for ten turns. Each uses mandrake, but the first costs 30 crystals and the second 20. Hostile /24 needs inhabitants, damages population and depresses mood and growth for ten turns; it points to event /149 and uses resource /9. The point for provincial development is the difference between lost people, a temporary rate change and the time it takes to regain a tier. Expiry need not undo past losses. The order of overlapping effects and renewal is unknown.

## 7. What to compare at review

* **Before an order:** Which scarce input constrains the plan — hero time, open land, local space, a castle prerequisite, material access, cash or resident support? A growth bonus cannot be valued from its number alone.
* **While waiting:** Distinguish an installed benefit, a scheduled local project, a short intervention and the gradual repair of relations. They have different exposure to interruption or conquest.
* **After a shock:** Separate residents lost now from slower future growth; distinguish a treasury transfer from changed income, lost supply and effects on market prices. This explains why two seemingly equal cash choices can leave very different provinces.

These last comparisons are interpretations of the cases above, not additional reference rules.
