# 03 · Internal exploration and settlement development

[Source key](01-source-index.md) · [Income and population](04-province-economy-and-population.md) · [Interactions](05-mechanic-relationships.md)

**Reading:** Taking control, knowing the interior, clearing a particular site and having space to grow are four distinct achievements. A hero can make a province more valuable without taking another one. The reason to return changes as it develops.

## 1. What a province brings with it

**Both definitions:** `province_type` /1–2 and `province_types` /1–2 link population, exploration, race, site count, terrain possibilities, local opposition and acquisition terms. Two human examples differ markedly. The free settlement specifies 8 sites, Population 300 and Explored 30; the bandit land specifies 13, 500 and 35. Each has a second pair: LevelPop and LevelExplored (+300/+10 versus −100/−5). These are not `province_level` ceilings. The negative values caution against reading the second pair as actual people or explored area. Terrain and race have additional inputs (04). No confirmed generation equation follows from the fields; even a site count need not guarantee that many usable locations.

**Implication:** A promising initial population need not predict the best long-term territory. Site opportunities, initial knowledge and the price of securing it matter separately. The key distinction is between advantages visible at acquisition and those discovered by investing more time.

## 2. A hero searches the interior

**Both:** `phrases` /24, /527, /540 distinguish explored amount and sorting by it. `dialog` /21 reports a percentage and offers further work or orders. /22 adds inspection when something is found. /25 specifically blames a housing shortage on residents' reluctance to settle unknown land and directs the ruler to send a hero. This is internal development, not merely revealing an adjacent province. `heroes` → Егерь (see `hero_class` /12) lists +10 to exploration speed; neither that number nor `terrain.Explore` states the resulting percentage per action.

**N report, M#exploration:** A hero without the relevant bonus covers about 2–4 percentage points. The guide *hypothesizes* roughly 10% more speed per skill point, not ten points of land. Even its high-skill example at 38 varies from 7 to 18 points. It reports reverse hero processing order, about one hero experience per point explored, no corresponding army gain, and occasional extra experience from an encounter. Near a level boundary, entering without attacking can differ from passing by for immediate promotion despite normally similar awards. Neither exact order key nor rounding is established for G.

**N interruption:** Sites sit at exploration marks; rarer, costlier resources tend to require deeper exploration. A find two points away stops progress there even when the player chooses to continue. Thus inspection and resuming work are distinct from spending unused progress. G /22 supports the choice, not this truncation rule. **Reading:** A specialist saves time across open stretches, not necessarily through a cluster of discoveries. Repeated orders, foregone campaigning and the value of advance notice all depend on whether discoveries interrupt work.

## 3. Finding something is not the same as making it work

| Local evidence | Hidden → guarded → clear | Consequence |
|---|---|---|
| Both `site` /1 + `sites` /1; `dialog` /36–37 links | Iron: WorkHide 0, WorkGuard 0, WorkFree 1; guard chance field 40, hills flagged. G lists one guard option, N several. | Discovery may reveal only a fight. Once free, the location offers iron and +1 income. CanEnter and SelfDestroy are both off; this is not just a one-time treasure visit. |
| Both `site` /23 + `sites` /23 | Bandit lair: works hidden and guarded, not free. | An unseen site can already depress income and threaten raids. Clearing it can remove a loss without adding a productive building. |

N M#sites distinguishes the hidden placement type (requires scouting) from difficulty: difficulty 2 excluded from the home province, 3 also from the first ring. These are not the WorkHide flag, which describes whether the effect operates. M#provinces_ring describes stronger opposition farther by land from the nearest home, with four bands and exceptions for ungraded guards. Do not equate ring, site MinLevel/MaxLevel, exploration mark and settlement tier. G `site` /1 lacks N's Difficult field.

**Reading:** The value of searching includes diagnosis, removing harm and enabling supply, not just immediate loot. The evidence leaves open what is remembered after conquest, whether income starts on discovery or the next settlement, and whether a ruler can infer hidden harms from totals.

## 4. A tier has a population ceiling and a separate growth condition

**Both:** `province_level` /1–11, M#Level_p, G M#p2 and N M#p3. Eleven named levels include two depleted states. The table gives a maximum population for each level; the exploration column applies to **continued growth at the current level**. It is not a one-for-one conversion of exploration into people or a requirement to explore everything before a city can form.

* /3 has a ceiling of 100 and no exploration requirement. /4 has 250 and 20%; /5 has 500 and 25%. A /5 settlement at 24% has a land problem even if a growth bonus is available. Reaching 25% addresses that problem, not an adverse mood or a lack of residents.
* /7 has 2,000 and 40%. G calls it a large village; N uses that name for /8. Compare **numbers**, not translations. /10 and /11 both specify 70%, despite ceilings of 15,000 and 30,000. Deeper work can still matter for discoveries. The final row does not establish overflow behavior.
* Income changes in steps as well. Both M#p1 and `rituals` /3 explicitly connect level to gold from the enchanted chest. The ritual requires inhabitants and worsens mood; the page gives zero duration and a four-turn interval. A population gain can therefore change both future recurring income and the value of immediate extraction.

**Reading:** Accelerating growth can bring forward a housing shortage. Advance exploration frees the hero for later duties but delays other action now. Neither the warning nor the table establishes whether a blocked turn loses growth, saves it, or allows some special gains through. See [04](04-province-economy-and-population.md) for positive and negative growth components.

## 5. Loss, depopulation and recovery

**Both:** `province_level` /1 and /2 define cursed and dead lands with Max_pop −10 and 0, Income −100 and no exploration minimum. Treat negative population as a development marker, not a literal head count. `dialog` /64 offers destruction, a curse costing 15 crystals, or waiting after severe plunder. N adds a fourth answer to resettle; it is absent from G /64.

**N M#provinces_robbery:** Plunder converts part of the future base into an uncertain immediate return. The guide estimates losses of roughly 20–30% of residents for plunder or suppression, potentially up to 80% in new lands. Suppression is distinguished from plunder: the latter also worsens relations, sometimes more in large towns, and costs 5 karma. The guide associates proceeds with population, army, hero, time and specialist bonuses; it does not claim an exact payout formula.

At an empty new-lands bar the guide describes dead land recovering over time with race and poor relations retained; cursed land takes longer. Waiting permits gradual growth. In nonhuman provinces N reports a 250-gold switch to human /4 with mood and unrest reset. **Conflict:** /64's narrative suggests no more plunder is possible; the N guide says waiting permits more even at zero. Do not infer the available actions from the narrative alone or project N's recovery rules onto G.

**Reading:** The choice concerns how long land, local identity and political damage outlast a short-term gain. The resettlement option changes several economic inputs at once; it is not simply another growth payment.
